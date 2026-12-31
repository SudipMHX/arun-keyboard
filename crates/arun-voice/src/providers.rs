//! Concrete Speech-to-Text (STT) provider implementations for অরুণ : ARUN.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;
use std::time::Duration;

use crate::audio::encode_wav_pcm16_16khz;
use crate::error::VoiceError;
use crate::provider::{SttProvider, SttProviderDetails, SttProviderInfo};

static TEMP_WAV_SEQ: AtomicU64 = AtomicU64::new(0);

/// RAII guard for temporary WAV files passed to local CLI transcription subprocesses.
struct TempWavFile(PathBuf);

impl TempWavFile {
    fn create(wav_bytes: &[u8]) -> Result<Self, VoiceError> {
        let seq = TEMP_WAV_SEQ.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("arun_voice_{}_{seq}.wav", std::process::id()));
        std::fs::write(&path, wav_bytes).map_err(|e| {
            VoiceError::Transcription(format!("failed to write temporary WAV file: {e}"))
        })?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempWavFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// RAII guard for `--output-txt --output-file <prefix>` files written by `whisper-cli`.
struct TempOutputTxt {
    prefix: PathBuf,
    txt_path: PathBuf,
}

impl TempOutputTxt {
    fn new() -> Self {
        let seq = TEMP_WAV_SEQ.fetch_add(1, Ordering::Relaxed);
        let prefix =
            std::env::temp_dir().join(format!("arun_whisper_out_{}_{seq}", std::process::id()));
        let txt_path = PathBuf::from(format!("{}.txt", prefix.display()));
        Self { prefix, txt_path }
    }
}

impl Drop for TempOutputTxt {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.txt_path);
    }
}

fn default_models_base_dir() -> PathBuf {
    #[cfg(windows)]
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let trimmed = local_app_data.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("arun").join("models");
        }
    }

    #[cfg(not(windows))]
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("arun").join("models");
        }
    }

    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join(".arun").join("models");
        }
    }

    PathBuf::from("models")
}

fn normalize_lang_subtag(language: &str) -> &str {
    let trimmed = language.trim();
    if trimmed.is_empty() {
        return "bn";
    }
    trimmed
        .split(['-', '_'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("bn")
}

fn configure_hidden_command(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

// ---------------------------------------------------------------------------
// 1. WebSpeechBridgeProvider
// ---------------------------------------------------------------------------

/// Frontend WebView2 SpeechRecognition API bridge provider (`"web-speech"`).
///
/// Audio is captured and recognized inside the WebView2 UI bridge and forwarded back to the
/// desktop runtime via `submit_voice_transcript`.
#[derive(Debug)]
pub struct WebSpeechBridgeProvider {
    info: SttProviderInfo,
}

impl WebSpeechBridgeProvider {
    /// Creates a new [`WebSpeechBridgeProvider`].
    pub fn new() -> Self {
        Self {
            info: SttProviderInfo {
                id: "web-speech".into(),
                name: "Browser Web Speech API".into(),
                is_offline: false,
                supports_bangla: true,
                supports_english: true,
            },
        }
    }
}

impl Default for WebSpeechBridgeProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SttProvider for WebSpeechBridgeProvider {
    fn info(&self) -> &SttProviderInfo {
        &self.info
    }

    fn is_available(&self) -> bool {
        true
    }

    fn details(&self) -> SttProviderDetails {
        SttProviderDetails {
            license: "Browser / WebView2 built-in".into(),
            privacy_note: "Uses the WebView2 SpeechRecognition API; spoken audio is processed by the browser/OS cloud speech service.".into(),
            limitations: "In Windows WebView2, SpeechRecognition may fail with a 'network' error or be unavailable depending on region and OS speech policies.".into(),
            requires_audio_capture: false,
            requires_api_key: false,
            model_ready: true,
        }
    }

    fn transcribe_pcm_16khz(
        &self,
        _pcm_16khz: &[f32],
        _language: &str,
        _api_key: Option<&str>,
    ) -> Result<String, VoiceError> {
        Err(VoiceError::InvalidProvider(
            "web-speech uses the WebView2 SpeechRecognition bridge rather than native PCM capture"
                .into(),
        ))
    }
}

// ---------------------------------------------------------------------------
// 2. LocalWhisperProvider
// ---------------------------------------------------------------------------

/// Offline `whisper.cpp` CLI transcription provider (`"local-whisper"`).
#[derive(Debug)]
pub struct LocalWhisperProvider {
    info: SttProviderInfo,
    models_dir: PathBuf,
    selected_model: RwLock<Option<String>>,
}

impl LocalWhisperProvider {
    /// Creates a [`LocalWhisperProvider`] searching `models_dir` for binary + `ggml-*.bin`.
    pub fn new(models_dir: PathBuf) -> Self {
        Self {
            info: SttProviderInfo {
                id: "local-whisper".into(),
                name: "Local Whisper (whisper.cpp)".into(),
                is_offline: true,
                supports_bangla: true,
                supports_english: true,
            },
            models_dir,
            selected_model: RwLock::new(None),
        }
    }

    /// Updates the preferred GGML model filename (`None` or empty = auto-select installed model).
    pub fn set_selected_model(&self, model_filename: Option<&str>) {
        let cleaned = model_filename
            .map(str::trim)
            .filter(|s| {
                !s.is_empty()
                    && !s.contains(['/', '\\', ':', '\0'])
                    && !s.contains("..")
                    && s.to_ascii_lowercase().ends_with(".bin")
            })
            .map(str::to_owned);
        let mut guard = self
            .selected_model
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = cleaned;
    }

    /// Returns the currently preferred model filename override, if any.
    pub fn selected_model(&self) -> Option<String> {
        self.selected_model
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Returns the configured directory searched for `whisper-cli` and `ggml-*.bin` models.
    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    /// Searches `models_dir` (and `models_dir/bin`) for `whisper-cli.exe` / `main.exe`.
    pub fn find_binary(&self) -> Option<PathBuf> {
        #[cfg(windows)]
        let candidates = ["whisper-cli.exe", "main.exe"];
        #[cfg(not(windows))]
        let candidates = ["whisper-cli", "main"];

        find_binary_in_dir(&self.models_dir, &candidates)
    }

    /// Searches `models_dir` for the selected (or highest-accuracy installed) `ggml-*.bin` model.
    pub fn find_model(&self) -> Option<PathBuf> {
        if let Some(preferred) = self.selected_model() {
            let preferred_path = self.models_dir.join(&preferred);
            if preferred_path.is_file() {
                return Some(preferred_path);
            }
        }

        let entries = std::fs::read_dir(&self.models_dir).ok()?;
        let mut matches: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.file_name().and_then(OsStr::to_str).is_some_and(|name| {
                        let lower = name.to_ascii_lowercase();
                        lower.starts_with("ggml-") && lower.ends_with(".bin")
                    })
            })
            .collect();
        matches.sort_by(|a, b| {
            let na = a.file_name().and_then(OsStr::to_str).unwrap_or("");
            let nb = b.file_name().and_then(OsStr::to_str).unwrap_or("");
            whisper_model_priority(na)
                .cmp(&whisper_model_priority(nb))
                .then_with(|| na.cmp(nb))
        });
        matches.into_iter().next()
    }
}

impl Default for LocalWhisperProvider {
    fn default() -> Self {
        Self::new(default_models_base_dir().join("whisper"))
    }
}

impl SttProvider for LocalWhisperProvider {
    fn info(&self) -> &SttProviderInfo {
        &self.info
    }

    fn is_available(&self) -> bool {
        self.find_binary().is_some() && self.find_model().is_some()
    }

    fn details(&self) -> SttProviderDetails {
        let has_bin = self.find_binary().is_some();
        let has_model = self.find_model().is_some();
        let ready = has_bin && has_model;
        let dir_display = self.models_dir.display();

        let limitations = match (has_bin, has_model) {
            (true, true) => {
                "Runs whisper.cpp locally via CLI subprocess; larger models improve Bangla accuracy at higher CPU cost.".into()
            }
            (false, false) => format!(
                "Missing whisper-cli executable and ggml-*.bin model in '{dir_display}'."
            ),
            (false, true) => format!("Missing whisper-cli executable in '{dir_display}'."),
            (true, false) => format!("Missing ggml-*.bin model file in '{dir_display}'."),
        };

        SttProviderDetails {
            license: "MIT (whisper.cpp)".into(),
            privacy_note: "100% offline on-device transcription; no audio leaves your PC.".into(),
            limitations,
            requires_audio_capture: true,
            requires_api_key: false,
            model_ready: ready,
        }
    }

    fn transcribe_pcm_16khz(
        &self,
        pcm_16khz: &[f32],
        language: &str,
        _api_key: Option<&str>,
    ) -> Result<String, VoiceError> {
        if pcm_16khz.is_empty() {
            return Ok(String::new());
        }

        let bin = self.find_binary().ok_or_else(|| {
            VoiceError::ProviderUnavailable(format!(
                "local-whisper binary not found in '{}'",
                self.models_dir.display()
            ))
        })?;
        let model = self.find_model().ok_or_else(|| {
            VoiceError::ProviderUnavailable(format!(
                "local-whisper ggml-*.bin model not found in '{}'",
                self.models_dir.display()
            ))
        })?;

        let mut prepared_pcm = prepare_whisper_pcm(pcm_16khz);
        if prepared_pcm.is_empty() {
            return Ok(String::new());
        }
        // Pad short utterances to at least 1.10 s so whisper.cpp encoder framing stays stable.
        if prepared_pcm.len() < 17_600 {
            prepared_pcm.resize(17_600, 0.0);
        }

        let wav_bytes = encode_wav_pcm16_16khz(&prepared_pcm);
        let temp_wav = TempWavFile::create(&wav_bytes)?;
        let temp_out = TempOutputTxt::new();
        let lang = normalize_lang_subtag(language);
        let threads = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).clamp(4, 8).min(n.get()))
            .unwrap_or(4)
            .to_string();
        let duration_secs = (prepared_pcm.len() as f64) / 16_000.0;
        let raw_ctx = ((duration_secs * 50.0).ceil() as usize).saturating_add(96);
        let audio_ctx = raw_ctx.div_ceil(64).saturating_mul(64).clamp(320, 1500);
        let audio_ctx_arg = audio_ctx.to_string();

        let mut cmd = Command::new(&bin);
        configure_hidden_command(&mut cmd);
        cmd.arg("-m")
            .arg(&model)
            .arg("-f")
            .arg(temp_wav.path())
            .arg("-l")
            .arg(lang)
            .arg("-t")
            .arg(&threads)
            .arg("-ac")
            .arg(&audio_ctx_arg)
            .arg("-mc")
            .arg("0")
            .arg("-sns")
            .arg("-nth")
            .arg("0.65")
            .arg("-lpt")
            .arg("-0.85")
            .arg("-et")
            .arg("2.30")
            .arg("-nt")
            .arg("-np")
            .arg("-otxt")
            .arg("-of")
            .arg(&temp_out.prefix);
        if lang.eq_ignore_ascii_case("bn") {
            cmd.arg("--prompt").arg("বাংলা ভাষা।");
        }

        let output = cmd.output().map_err(|e| {
            VoiceError::Transcription(format!("failed to execute whisper-cli: {e}"))
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(VoiceError::Transcription(if stderr.is_empty() {
                format!("whisper-cli exited with status {}", output.status)
            } else {
                format!("whisper-cli failed: {stderr}")
            }));
        }

        // Read UTF-8 text emitted by `-otxt` (immune to Windows console codepage mangling).
        if let Ok(txt) = std::fs::read_to_string(&temp_out.txt_path) {
            return Ok(clean_whisper_transcript(&txt, lang));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(clean_whisper_transcript(&stdout, lang))
    }
}

// ---------------------------------------------------------------------------
// 3. SherpaOnnxProvider
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum SherpaModelLayout {
    Whisper {
        tokens: PathBuf,
        encoder: PathBuf,
        decoder: PathBuf,
    },
    Transducer {
        tokens: PathBuf,
        encoder: PathBuf,
        decoder: PathBuf,
        joiner: PathBuf,
    },
    Single {
        tokens: PathBuf,
        model: PathBuf,
        is_ctc: bool,
    },
}

/// Offline Sherpa-ONNX CLI transcription provider (`"sherpa-onnx"`).
#[derive(Debug)]
pub struct SherpaOnnxProvider {
    info: SttProviderInfo,
    models_dir: PathBuf,
}

impl SherpaOnnxProvider {
    /// Creates a [`SherpaOnnxProvider`] searching `models_dir` for `sherpa-onnx-offline` + model files.
    pub fn new(models_dir: PathBuf) -> Self {
        Self {
            info: SttProviderInfo {
                id: "sherpa-onnx".into(),
                name: "Sherpa-ONNX (Offline)".into(),
                is_offline: true,
                supports_bangla: true,
                supports_english: true,
            },
            models_dir,
        }
    }

    /// Returns the configured directory searched for Sherpa-ONNX binary and model files.
    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    /// Searches `models_dir` (and `models_dir/bin`) for `sherpa-onnx-offline(.exe)`.
    pub fn find_binary(&self) -> Option<PathBuf> {
        #[cfg(windows)]
        let candidates = ["sherpa-onnx-offline.exe"];
        #[cfg(not(windows))]
        let candidates = ["sherpa-onnx-offline"];

        find_binary_in_dir(&self.models_dir, &candidates)
    }

    fn find_model_bundle(&self) -> Option<SherpaModelLayout> {
        if let Some(layout) = inspect_sherpa_bundle_dir(&self.models_dir) {
            return Some(layout);
        }

        let entries = std::fs::read_dir(&self.models_dir).ok()?;
        let mut subdirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort();

        for dir in subdirs {
            if let Some(layout) = inspect_sherpa_bundle_dir(&dir) {
                return Some(layout);
            }
        }
        None
    }
}

impl Default for SherpaOnnxProvider {
    fn default() -> Self {
        Self::new(default_models_base_dir().join("sherpa-onnx"))
    }
}

impl SttProvider for SherpaOnnxProvider {
    fn info(&self) -> &SttProviderInfo {
        &self.info
    }

    fn is_available(&self) -> bool {
        self.find_binary().is_some() && self.find_model_bundle().is_some()
    }

    fn details(&self) -> SttProviderDetails {
        let has_bin = self.find_binary().is_some();
        let has_model = self.find_model_bundle().is_some();
        let ready = has_bin && has_model;
        let dir_display = self.models_dir.display();

        let limitations = match (has_bin, has_model) {
            (true, true) => {
                "Runs Sherpa-ONNX offline via CLI subprocess; model bundle determines supported languages.".into()
            }
            (false, false) => format!(
                "Missing sherpa-onnx-offline executable and ONNX model + tokens.txt in '{dir_display}'."
            ),
            (false, true) => format!("Missing sherpa-onnx-offline executable in '{dir_display}'."),
            (true, false) => format!("Missing *.onnx model and tokens.txt in '{dir_display}'."),
        };

        SttProviderDetails {
            license: "Apache-2.0 (Sherpa-ONNX)".into(),
            privacy_note: "100% offline on-device transcription; no audio leaves your PC.".into(),
            limitations,
            requires_audio_capture: true,
            requires_api_key: false,
            model_ready: ready,
        }
    }

    fn transcribe_pcm_16khz(
        &self,
        pcm_16khz: &[f32],
        language: &str,
        _api_key: Option<&str>,
    ) -> Result<String, VoiceError> {
        if pcm_16khz.is_empty() {
            return Ok(String::new());
        }

        let bin = self.find_binary().ok_or_else(|| {
            VoiceError::ProviderUnavailable(format!(
                "sherpa-onnx-offline binary not found in '{}'",
                self.models_dir.display()
            ))
        })?;
        let bundle = self.find_model_bundle().ok_or_else(|| {
            VoiceError::ProviderUnavailable(format!(
                "sherpa-onnx model (*.onnx + tokens.txt) not found in '{}'",
                self.models_dir.display()
            ))
        })?;

        let wav_bytes = encode_wav_pcm16_16khz(pcm_16khz);
        let temp_wav = TempWavFile::create(&wav_bytes)?;
        let lang = normalize_lang_subtag(language);

        let mut cmd = Command::new(&bin);
        configure_hidden_command(&mut cmd);

        match bundle {
            SherpaModelLayout::Whisper {
                tokens,
                encoder,
                decoder,
            } => {
                cmd.arg(format!("--tokens={}", tokens.display()))
                    .arg(format!("--whisper-encoder={}", encoder.display()))
                    .arg(format!("--whisper-decoder={}", decoder.display()))
                    .arg(format!("--whisper-language={lang}"));
            }
            SherpaModelLayout::Transducer {
                tokens,
                encoder,
                decoder,
                joiner,
            } => {
                cmd.arg(format!("--tokens={}", tokens.display()))
                    .arg(format!("--encoder={}", encoder.display()))
                    .arg(format!("--decoder={}", decoder.display()))
                    .arg(format!("--joiner={}", joiner.display()));
            }
            SherpaModelLayout::Single {
                tokens,
                model,
                is_ctc,
            } => {
                cmd.arg(format!("--tokens={}", tokens.display()));
                if is_ctc {
                    cmd.arg(format!("--nemo-ctc={}", model.display()));
                } else {
                    cmd.arg(format!("--paraformer={}", model.display()));
                }
            }
        }
        cmd.arg(temp_wav.path());

        let output = cmd.output().map_err(|e| {
            VoiceError::Transcription(format!("failed to execute sherpa-onnx-offline: {e}"))
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(VoiceError::Transcription(if stderr.is_empty() {
                format!("sherpa-onnx-offline exited with status {}", output.status)
            } else {
                format!("sherpa-onnx-offline failed: {stderr}")
            }));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(parse_sherpa_output(&stdout))
    }
}

// ---------------------------------------------------------------------------
// 4. CloudWhisperProvider
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct CloudWhisperSettings {
    endpoint: String,
    model: String,
}

/// Validates a Cloud Whisper API endpoint URL.
///
/// Enforces `https://` for all remote hosts while allowing `http://localhost`,
/// `http://127.0.0.1`, and `http://[::1]` for local OpenAI-compatible servers.
pub fn validate_cloud_endpoint(url: &str) -> Result<String, VoiceError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(VoiceError::InvalidConfig(
            "cloud transcription endpoint URL must not be empty".into(),
        ));
    }

    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("https://") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        if host.is_empty() {
            return Err(VoiceError::InvalidConfig(
                "cloud transcription HTTPS URL is missing a host".into(),
            ));
        }
        return Ok(trimmed.to_owned());
    }

    if is_loopback_http_url(&lower) {
        return Ok(trimmed.to_owned());
    }

    if lower.starts_with("http://") {
        return Err(VoiceError::InvalidConfig(
            "cloud transcription requires HTTPS for non-loopback URLs (only http://localhost or http://127.0.0.1 is allowed over plain HTTP)".into(),
        ));
    }

    Err(VoiceError::InvalidConfig(
        "cloud transcription endpoint must start with https:// (or http://localhost / http://127.0.0.1)".into(),
    ))
}

/// Returns `true` if `url` is a plain-HTTP loopback URL (`localhost`, `127.0.0.1`, `[::1]`).
pub fn is_loopback_http_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("http://") else {
        return false;
    };

    for prefix in ["localhost", "127.0.0.1", "[::1]"] {
        if let Some(after) = rest.strip_prefix(prefix) {
            if after.is_empty() || after.starts_with([':', '/', '?', '#']) {
                return true;
            }
        }
    }
    false
}

/// OpenAI-compatible `/audio/transcriptions` multipart upload provider (`"cloud-whisper"`).
#[derive(Debug)]
pub struct CloudWhisperProvider {
    info: SttProviderInfo,
    settings: RwLock<CloudWhisperSettings>,
}

impl CloudWhisperProvider {
    /// Creates a [`CloudWhisperProvider`] with the specified `endpoint` and `model`.
    pub fn new(endpoint: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            info: SttProviderInfo {
                id: "cloud-whisper".into(),
                name: "Cloud Whisper API (BYOK)".into(),
                is_offline: false,
                supports_bangla: true,
                supports_english: true,
            },
            settings: RwLock::new(CloudWhisperSettings {
                endpoint: endpoint.into(),
                model: model.into(),
            }),
        }
    }

    /// Updates the runtime endpoint and model name (never touches any API key).
    pub fn update_settings(&self, endpoint: impl Into<String>, model: impl Into<String>) {
        let mut guard = self
            .settings
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.endpoint = endpoint.into();
        guard.model = model.into();
    }

    /// Returns `(endpoint, model)`.
    pub fn settings(&self) -> (String, String) {
        let guard = self
            .settings
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (guard.endpoint.clone(), guard.model.clone())
    }
}

impl Default for CloudWhisperProvider {
    fn default() -> Self {
        Self::new(String::new(), "whisper-large-v3-turbo")
    }
}

impl SttProvider for CloudWhisperProvider {
    fn info(&self) -> &SttProviderInfo {
        &self.info
    }

    fn is_available(&self) -> bool {
        let (endpoint, _) = self.settings();
        validate_cloud_endpoint(&endpoint).is_ok()
    }

    fn details(&self) -> SttProviderDetails {
        let (endpoint, _) = self.settings();
        let valid_url = validate_cloud_endpoint(&endpoint);
        let is_local = is_loopback_http_url(&endpoint);
        let ready = valid_url.is_ok();

        let limitations = match valid_url {
            Ok(_) if is_local => {
                "Configured for a local OpenAI-compatible HTTP server on loopback.".into()
            }
            Ok(_) => {
                "Requires an active internet connection and a runtime API key (held in memory only, never saved to disk).".into()
            }
            Err(err) => err.to_string(),
        };

        SttProviderDetails {
            license: "BYOK / External API".into(),
            privacy_note: if is_local {
                "Sends audio only to your local loopback transcription server.".into()
            } else {
                "Uploads recorded speech segments over HTTPS to your configured OpenAI-compatible endpoint. API keys are kept strictly in RAM.".into()
            },
            limitations,
            requires_audio_capture: true,
            requires_api_key: !is_local,
            model_ready: ready,
        }
    }

    fn transcribe_pcm_16khz(
        &self,
        pcm_16khz: &[f32],
        language: &str,
        api_key: Option<&str>,
    ) -> Result<String, VoiceError> {
        if pcm_16khz.is_empty() {
            return Ok(String::new());
        }

        let (raw_endpoint, raw_model) = self.settings();
        let endpoint = validate_cloud_endpoint(&raw_endpoint)?;
        let clean_key = api_key.map(str::trim).filter(|k| !k.is_empty());

        if !is_loopback_http_url(&endpoint) && clean_key.is_none() {
            return Err(VoiceError::ProviderUnavailable(
                "API key is required for remote HTTPS cloud-whisper transcription".into(),
            ));
        }

        let model = if raw_model.trim().is_empty() {
            "whisper-large-v3-turbo"
        } else {
            raw_model.trim()
        };
        let lang = normalize_lang_subtag(language);
        let wav_bytes = encode_wav_pcm16_16khz(pcm_16khz);

        let boundary = format!(
            "----ArunVoiceBoundary{}{}",
            std::process::id(),
            TEMP_WAV_SEQ.fetch_add(1, Ordering::Relaxed)
        );
        let body = build_multipart_wav_body(&boundary, &wav_bytes, model, lang);
        let content_type = format!("multipart/form-data; boundary={boundary}");

        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build();

        let mut req = agent.post(&endpoint).set("Content-Type", &content_type);
        if let Some(key) = clean_key {
            req = req.set("Authorization", &format!("Bearer {key}"));
        }

        let response = match req.send_bytes(&body) {
            Ok(resp) => resp,
            Err(ureq::Error::Status(code, resp)) => {
                let msg = resp.into_string().unwrap_or_default();
                let snippet: String = msg.chars().take(240).collect();
                return Err(VoiceError::Network(format!(
                    "cloud transcription HTTP {code}: {}",
                    snippet.trim()
                )));
            }
            Err(ureq::Error::Transport(transport)) => {
                let detail = transport.to_string();
                if detail.to_ascii_lowercase().contains("timed out") {
                    return Err(VoiceError::Timeout(detail));
                }
                return Err(VoiceError::Network(detail));
            }
        };

        let mut resp_text = String::new();
        response
            .into_reader()
            .take(1_048_576)
            .read_to_string(&mut resp_text)
            .map_err(|e| VoiceError::Network(format!("failed to read cloud response: {e}")))?;

        parse_openai_transcription_response(&resp_text)
    }
}

fn build_multipart_wav_body(
    boundary: &str,
    wav_bytes: &[u8],
    model: &str,
    language: &str,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav_bytes.len() + 512);

    // file part
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\n",
    );
    body.extend_from_slice(b"Content-Type: audio/wav\r\n\r\n");
    body.extend_from_slice(wav_bytes);
    body.extend_from_slice(b"\r\n");

    for (name, value) in [
        ("model", model),
        ("language", language),
        ("response_format", "json"),
    ] {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .as_bytes(),
        );
    }

    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

fn parse_openai_transcription_response(resp_text: &str) -> Result<String, VoiceError> {
    let trimmed = resp_text.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }

    if let Ok(json) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(text) = json.get("text").and_then(|v| v.as_str()) {
            return Ok(text.trim().to_owned());
        }
        if let Some(err_msg) = json
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|v| v.as_str())
        {
            return Err(VoiceError::Transcription(err_msg.to_owned()));
        }
        return Err(VoiceError::Transcription(
            "cloud response JSON did not contain a 'text' field".into(),
        ));
    }

    // Some OpenAI-compatible servers return plain text when response_format=text is forced.
    Ok(trimmed.to_owned())
}

// ---------------------------------------------------------------------------
// Shared filesystem & output helpers
// ---------------------------------------------------------------------------

fn find_binary_in_dir(dir: &Path, names: &[&str]) -> Option<PathBuf> {
    for base in [dir.to_path_buf(), dir.join("bin")] {
        for name in names {
            let candidate = base.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn inspect_sherpa_bundle_dir(dir: &Path) -> Option<SherpaModelLayout> {
    let tokens = dir.join("tokens.txt");
    if !tokens.is_file() {
        return None;
    }

    let entries = std::fs::read_dir(dir).ok()?;
    let mut onnx_files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(OsStr::to_str)
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("onnx"))
        })
        .collect();
    onnx_files.sort();
    if onnx_files.is_empty() {
        return None;
    }

    let mut encoder = None;
    let mut decoder = None;
    let mut joiner = None;

    for path in &onnx_files {
        let lower = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if lower.contains("encoder") && encoder.is_none() {
            encoder = Some(path.clone());
        } else if lower.contains("decoder") && decoder.is_none() {
            decoder = Some(path.clone());
        } else if lower.contains("joiner") && joiner.is_none() {
            joiner = Some(path.clone());
        }
    }

    if let (Some(enc), Some(dec), Some(joi)) = (encoder.clone(), decoder.clone(), joiner) {
        return Some(SherpaModelLayout::Transducer {
            tokens,
            encoder: enc,
            decoder: dec,
            joiner: joi,
        });
    }

    if let (Some(enc), Some(dec)) = (encoder, decoder) {
        return Some(SherpaModelLayout::Whisper {
            tokens,
            encoder: enc,
            decoder: dec,
        });
    }

    let single = onnx_files.into_iter().next()?;
    let is_ctc = single
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|n| n.to_ascii_lowercase().contains("ctc"));
    Some(SherpaModelLayout::Single {
        tokens,
        model: single,
        is_ctc,
    })
}

fn whisper_model_priority(filename: &str) -> u8 {
    let lower = filename.to_ascii_lowercase();
    if lower.contains("large-v3-turbo") {
        0
    } else if lower.contains("large") {
        1
    } else if lower.contains("medium") {
        2
    } else if lower.contains("small") {
        3
    } else if lower.contains("base") {
        4
    } else if lower.contains("tiny") {
        5
    } else {
        6
    }
}

/// Removes DC offset, applies a 65 Hz high-pass rumble filter, trims trailing silence,
/// normalizes quiet speech by 20 ms window RMS with soft limiting, and pads 250 ms of silence
/// around 16 kHz mono PCM so `whisper.cpp` does not clip initial or final syllables.
fn prepare_whisper_pcm(pcm_16khz: &[f32]) -> Vec<f32> {
    if pcm_16khz.is_empty() {
        return Vec::new();
    }

    let mut sum = 0.0f64;
    let mut count = 0usize;
    for &s in pcm_16khz {
        if s.is_finite() {
            sum += f64::from(s.clamp(-1.0, 1.0));
            count += 1;
        }
    }
    if count == 0 {
        return Vec::new();
    }
    let mean = (sum / (count as f64)) as f32;

    let mut ac_peak = 0.0f32;
    for &s in pcm_16khz {
        if s.is_finite() {
            let centered = (s.clamp(-1.0, 1.0) - mean).abs();
            if centered > ac_peak {
                ac_peak = centered;
            }
        }
    }

    const PAD_SAMPLES: usize = 4_000; // 250 ms at 16 kHz
    if ac_peak < 1e-4 {
        let mut out = Vec::with_capacity(pcm_16khz.len() + PAD_SAMPLES * 2);
        out.resize(PAD_SAMPLES, 0.0);
        for &s in pcm_16khz {
            out.push(if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            });
        }
        out.resize(out.len() + PAD_SAMPLES, 0.0);
        return out;
    }

    let mut centered: Vec<f32> = pcm_16khz
        .iter()
        .map(|&s| {
            if s.is_finite() {
                s.clamp(-1.0, 1.0) - mean
            } else {
                0.0
            }
        })
        .collect();

    if centered.len() >= 6_400 {
        let mut filtered = Vec::with_capacity(centered.len());
        let mut prev_x = centered[0];
        let mut prev_y = 0.0f32;
        filtered.push(0.0);
        for &x in &centered[1..] {
            let y = 0.975 * (prev_y + x - prev_x);
            filtered.push(y);
            prev_x = x;
            prev_y = y;
        }
        centered = filtered;
    }

    let mut win_rms = compute_window_rms(&centered, 320);
    let mut sorted_rms = win_rms.clone();
    sorted_rms.sort_by(|a, b| a.total_cmp(b));
    let mut p10_rms = sorted_rms
        .get(sorted_rms.len() / 10)
        .copied()
        .unwrap_or(0.0);
    let mut p90_rms = sorted_rms
        .get((sorted_rms.len().saturating_sub(1) * 9) / 10)
        .copied()
        .unwrap_or(0.0);

    if centered.len() >= 6_400 {
        let tail_thresh = (p90_rms * 0.18).max(p10_rms * 1.8).max(0.0015);
        if let Some(last_active_win) = win_rms.iter().rposition(|&r| r >= tail_thresh) {
            let keep_len = ((last_active_win + 1) * 320 + 3_200).min(centered.len());
            if keep_len < centered.len() {
                centered.truncate(keep_len);
                win_rms = compute_window_rms(&centered, 320);
                let mut trimmed_sorted = win_rms.clone();
                trimmed_sorted.sort_by(|a, b| a.total_cmp(b));
                p10_rms = trimmed_sorted
                    .get(trimmed_sorted.len() / 10)
                    .copied()
                    .unwrap_or(p10_rms);
                p90_rms = trimmed_sorted
                    .get((trimmed_sorted.len().saturating_sub(1) * 9) / 10)
                    .copied()
                    .unwrap_or(p90_rms);
            }
        }
    }
    let _ = p10_rms;

    if centered.len() >= 3_200 && p90_rms < 0.0008 && ac_peak < 0.003 {
        return Vec::new();
    }

    let gain = if (0.0008..0.16).contains(&p90_rms) {
        (0.16 / p90_rms).min(16.0)
    } else {
        1.0
    };

    let mut out = Vec::with_capacity(centered.len() + PAD_SAMPLES * 2);
    out.resize(PAD_SAMPLES, 0.0);
    for &s in &centered {
        let amplified = s * gain;
        let abs_v = amplified.abs();
        let limited = if abs_v > 0.85 {
            let excess = (abs_v - 0.85) / 0.13;
            amplified.signum() * (0.85 + 0.13 * excess.tanh())
        } else {
            amplified
        };
        out.push(limited.clamp(-1.0, 1.0));
    }
    out.resize(out.len() + PAD_SAMPLES, 0.0);
    out
}

fn compute_window_rms(samples: &[f32], win_len: usize) -> Vec<f32> {
    if samples.is_empty() {
        return vec![0.0];
    }
    let chunk_size = if samples.len() < win_len {
        samples.len()
    } else {
        win_len
    };
    samples
        .chunks(chunk_size)
        .map(|chunk| {
            let sum_sq: f64 = chunk.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
            (sum_sq / (chunk.len() as f64)).sqrt() as f32
        })
        .collect()
}

fn clean_cli_transcript(stdout: &str) -> String {
    stdout
        .lines()
        .map(str::trim)
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            let bracketed = (line.starts_with('[') && line.ends_with(']'))
                || (line.starts_with('(') && line.ends_with(')'))
                || (line.starts_with('*') && line.ends_with('*') && line.len() >= 2);
            !line.is_empty()
                && !bracketed
                && !lower.starts_with("read_audio_data:")
                && line.trim_matches('♪').trim() != ""
                && lower != "[blank_audio]"
                && lower != "[inaudible]"
                && lower != "(silence)"
                && lower != "[silence]"
                && lower != "(music)"
                && lower != "[music]"
                && lower != "(applause)"
                && lower != "[applause]"
                && lower != "(no audio)"
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn clean_whisper_transcript(raw: &str, lang: &str) -> String {
    let cleaned = clean_cli_transcript(raw);
    if cleaned.is_empty() {
        return String::new();
    }

    if cleaned.chars().any(char::is_alphabetic) {
        if lang.eq_ignore_ascii_case("bn") {
            let has_bangla_or_ascii = cleaned
                .chars()
                .any(|c| ('\u{0980}'..='\u{09FF}').contains(&c) || c.is_ascii_alphanumeric());
            if !has_bangla_or_ascii {
                return String::new();
            }
        } else if lang.eq_ignore_ascii_case("en")
            && !cleaned.chars().any(|c| c.is_ascii_alphanumeric())
        {
            return String::new();
        }
    }

    let tokens: Vec<String> = cleaned
        .split_whitespace()
        .map(|t| t.to_lowercase())
        .collect();
    if tokens.len() >= 4 {
        let mut max_run = 1usize;
        let mut cur_run = 1usize;
        for idx in 1..tokens.len() {
            if tokens[idx] == tokens[idx - 1] {
                cur_run += 1;
                if cur_run > max_run {
                    max_run = cur_run;
                }
            } else {
                cur_run = 1;
            }
        }
        if max_run >= 4 && max_run.saturating_mul(4) >= tokens.len().saturating_mul(3) {
            return String::new();
        }
    }

    cleaned
}

fn parse_sherpa_output(stdout: &str) -> String {
    // sherpa-onnx-offline prints JSON lines like `{"text": "..."}` after `----`
    for line in stdout.lines().rev() {
        let trimmed = line.trim();
        if trimmed.starts_with('{') {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
                if let Some(text) = val.get("text").and_then(|v| v.as_str()) {
                    return text.trim().to_owned();
                }
            }
        }
    }
    clean_cli_transcript(stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static PROV_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn local_whisper_provider_honors_selected_model_and_filters_blank_audio() {
        let seq = PROV_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("arun_prov_model_test_{}_{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        std::fs::write(dir.join("ggml-base.bin"), b"base").unwrap();
        std::fs::write(dir.join("ggml-small.bin"), b"small").unwrap();

        let provider = LocalWhisperProvider::new(dir.clone());
        // Automatic priority prefers higher-accuracy small over base when unselected
        assert_eq!(
            provider.find_model().unwrap().file_name().unwrap(),
            "ggml-small.bin"
        );

        // Selecting ggml-base.bin explicitly switches target model back to base
        provider.set_selected_model(Some("ggml-base.bin"));
        assert_eq!(
            provider.find_model().unwrap().file_name().unwrap(),
            "ggml-base.bin"
        );

        // Path traversal is rejected and falls back cleanly
        provider.set_selected_model(Some("../evil.bin"));
        assert!(provider.selected_model().is_none());

        assert_eq!(
            clean_cli_transcript("[BLANK_AUDIO]\nআমি বাংলায় লিখি\n(silence)"),
            "আমি বাংলায় লিখি"
        );

        // prepare_whisper_pcm removes DC offset, boosts quiet speech, and pads 250ms silence
        assert!(prepare_whisper_pcm(&[]).is_empty());
        let flat = prepare_whisper_pcm(&[0.25; 1600]);
        assert_eq!(flat.len(), 1600 + 8_000);
        assert_eq!(flat[4000], 0.25);
        let mut quiet_wave = vec![0.10f32; 3200]; // constant DC + quiet speech oscillation
        for (i, sample) in quiet_wave.iter_mut().enumerate() {
            *sample += if i % 2 == 0 { 0.04 } else { -0.04 };
        }
        let prepared = prepare_whisper_pcm(&quiet_wave);
        assert_eq!(prepared.len(), 3200 + 8_000);
        assert_eq!(prepared[0], 0.0);
        assert_eq!(prepared[prepared.len() - 1], 0.0);
        assert!(prepared[4000].abs() > 0.15);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_whisper_pcm_resists_click_spikes_and_rejects_silence() {
        // Quiet 500 ms sine-like speech (RMS ~0.008) with a single 0.75 click spike
        let mut speech_with_spike = vec![0.0f32; 8_000];
        for (i, sample) in speech_with_spike.iter_mut().enumerate() {
            let phase = (i as f32) * 0.12;
            *sample = phase.sin() * 0.011;
        }
        speech_with_spike[500] = 0.75;
        let boosted = prepare_whisper_pcm(&speech_with_spike);
        assert!(!boosted.is_empty());
        // Interior speech after 250 ms pad + initial settle must be boosted well above 0.011
        let interior_peak = boosted[4_600..11_000]
            .iter()
            .fold(0.0f32, |acc, &s| acc.max(s.abs()));
        assert!(
            interior_peak > 0.10,
            "expected boosted interior peak > 0.10, got {interior_peak}"
        );

        // Near-silent microphone hiss is rejected instead of triggering Whisper hallucinations
        let mut silence = vec![0.0f32; 8_000];
        for (i, sample) in silence.iter_mut().enumerate() {
            *sample = if i % 2 == 0 { 0.0002 } else { -0.0002 };
        }
        assert!(prepare_whisper_pcm(&silence).is_empty());
    }

    #[test]
    fn clean_whisper_transcript_filters_hallucinations_and_preserves_valid_text() {
        // Rejects Hindi Devanagari noise hallucination when targeting Bangla
        assert_eq!(clean_whisper_transcript("आप आप आप", "bn"), "");
        // Rejects degenerate 4x repetition loops in Bangla
        assert_eq!(clean_whisper_transcript("আপ আপ আপ আপ", "bn"), "");
        // Strips diagnostic lines and non-speech markers while preserving real Bangla + English
        let raw = "read_audio_data: trying to decode with miniaudio\n[BLANK_AUDIO]\nআমি ARUN দিয়ে লিখছি\n(music)";
        assert_eq!(clean_whisper_transcript(raw, "bn"), "আমি ARUN দিয়ে লিখছি");
        // Preserves normal English and rejects non-ASCII-alphanumeric noise for English
        assert_eq!(
            clean_whisper_transcript("Hello world testing", "en"),
            "Hello world testing"
        );
        assert_eq!(clean_whisper_transcript("आप आप", "en"), "");
    }
}
