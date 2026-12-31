//! Voice Typing runtime orchestration, non-activating Voice Pill positioning,
//! and safe text injection bridge for অরুণ : ARUN.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};

use arun_core::{ArunConfig, TextEditDelta, TypingLanguage, VoiceEvent, VoiceState};
use arun_voice::{
    apply_spoken_punctuation, delete_whisper_model, detect_installed_browsers,
    download_and_install_whisper_runtime, download_whisper_model, find_catalog_model,
    inspect_whisper_inventory, is_loopback_http_url, launch_browser_for_web_speech_managed,
    list_audio_input_devices, resolve_browser_choice, validate_cloud_endpoint, AudioDeviceInfo,
    CloudWhisperProvider, DetectedBrowser, LaunchedWebSpeechBrowser, LocalWhisperProvider,
    SherpaOnnxProvider, SttProvider, VoiceCaptureSession, VoiceController, WebSpeechBridgeProvider,
    WhisperDownloadProgress, WhisperInventory,
};
use serde::{Deserialize, Serialize};

use crate::events::{OverlayCommand, RuntimeEvent};
use crate::ime_worker::encode_output;
use crate::state::{AppState, CandidatePopupState};
use crate::web_speech_bridge::WebSpeechBridgeHandle;

/// Event emitted for raw [`VoiceEvent`] stream updates (state, level, interim/final transcript, error).
pub const EVENT_VOICE_EVENT: &str = "arun://voice-event";

/// Event emitted whenever [`VoicePillState`] changes.
pub const EVENT_VOICE_STATUS_CHANGED: &str = "arun://voice-status-changed";

const VOICE_LOGICAL_WIDTH: i32 = 360;
const VOICE_LOGICAL_HEIGHT: i32 = 112;
const VOICE_BOTTOM_MARGIN: i32 = 24;

/// Serializable summary of an [`SttProvider`] combining capability & readiness metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceProviderSummary {
    pub id: String,
    pub name: String,
    pub is_offline: bool,
    pub supports_bangla: bool,
    pub supports_english: bool,
    pub available: bool,
    pub license: String,
    pub privacy_note: String,
    pub limitations: String,
    pub requires_audio_capture: bool,
    pub requires_api_key: bool,
    pub model_ready: bool,
}

/// Live UI snapshot for the floating Voice Pill overlay and Voice settings panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoicePillState {
    pub state: VoiceState,
    pub visible: bool,
    pub provider_id: String,
    pub provider_name: String,
    pub language: String,
    pub push_to_talk: bool,
    pub spoken_punctuation: bool,
    pub level: f32,
    pub speech_active: bool,
    pub interim_text: String,
    pub final_text: String,
    pub error_message: Option<String>,
    pub has_api_key: bool,
}

impl VoicePillState {
    fn from_config(config: &ArunConfig, provider_name: String, has_api_key: bool) -> Self {
        Self {
            state: VoiceState::Idle,
            visible: false,
            provider_id: config.voice.provider.clone(),
            provider_name,
            language: config.voice.language.clone(),
            push_to_talk: config.voice.push_to_talk,
            spoken_punctuation: config.voice.spoken_punctuation,
            level: 0.0,
            speech_active: false,
            interim_text: String::new(),
            final_text: String::new(),
            error_message: None,
            has_api_key,
        }
    }
}

/// Decision produced by [`decide_voice_hotkey`] for `Ctrl+Shift+V` key-down / key-up events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceHotkeyDecision {
    Start,
    StopAndFlush,
    NoOp,
}

/// Pure Push-to-Talk vs Toggle state machine for `HotkeyAction::VoiceTyping`.
pub fn decide_voice_hotkey(
    push_to_talk: bool,
    key_down: bool,
    current_state: VoiceState,
) -> VoiceHotkeyDecision {
    if push_to_talk {
        if key_down {
            match current_state {
                VoiceState::Idle | VoiceState::Error => VoiceHotkeyDecision::Start,
                VoiceState::Listening | VoiceState::Processing => VoiceHotkeyDecision::NoOp,
            }
        } else {
            match current_state {
                VoiceState::Listening | VoiceState::Processing => VoiceHotkeyDecision::StopAndFlush,
                VoiceState::Idle | VoiceState::Error => VoiceHotkeyDecision::NoOp,
            }
        }
    } else if key_down {
        match current_state {
            VoiceState::Idle | VoiceState::Error => VoiceHotkeyDecision::Start,
            VoiceState::Listening | VoiceState::Processing => VoiceHotkeyDecision::StopAndFlush,
        }
    } else {
        VoiceHotkeyDecision::NoOp
    }
}

/// Result of processing a finalized voice transcript before Win32 `SendInput` injection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceInjectionOutcome {
    pub punctuated_unicode: String,
    pub encoded_output: String,
    pub delta: TextEditDelta,
    pub committed_popup: Option<CandidatePopupState>,
}

/// Runtime state for ARUN Voice Typing.
pub struct VoiceRuntime {
    local_whisper: Arc<LocalWhisperProvider>,
    cloud_provider: Arc<CloudWhisperProvider>,
    /// Runtime-only API key stored strictly in RAM; never written to config.json or logs.
    api_key: Mutex<Option<String>>,
    pill_state: RwLock<VoicePillState>,
    active_session: Mutex<Option<VoiceCaptureSession>>,
    relay_join: Mutex<Option<JoinHandle<()>>>,
    web_speech_server: Mutex<Option<WebSpeechBridgeHandle>>,
    web_speech_browser: Mutex<Option<LaunchedWebSpeechBrowser>>,
    web_speech_prev_fg_hwnd: AtomicIsize,
    voice_hwnd: AtomicIsize,
    /// Defaults to `true` for unit tests / WebView2 hosts; GPUI sets `false` when no embedded
    /// WebView2 host is present and enables `browser_bridge_enabled` instead.
    webview_available: AtomicBool,
    /// When `true`, `"web-speech"` launches a loopback browser bridge (`Edge`/`Chrome`/`Brave`/`default`).
    browser_bridge_enabled: AtomicBool,
    download_progress: RwLock<WhisperDownloadProgress>,
    download_cancel: Mutex<Option<Arc<AtomicBool>>>,
    download_busy: AtomicBool,
}

impl VoiceRuntime {
    /// Initializes [`VoiceRuntime`] and registers all 4 STT providers on `controller`.
    ///
    /// Safe for unit tests: never opens microphone hardware or starts threads during initialization.
    pub fn initialize(
        controller: &mut VoiceController,
        config: &ArunConfig,
    ) -> Result<Self, String> {
        let web_speech = Arc::new(WebSpeechBridgeProvider::new());
        let local_whisper = Arc::new(LocalWhisperProvider::default());
        if !config.voice.whisper_model.trim().is_empty() {
            local_whisper.set_selected_model(Some(&config.voice.whisper_model));
        }
        let sherpa_onnx = Arc::new(SherpaOnnxProvider::default());
        let cloud_provider = Arc::new(CloudWhisperProvider::new(
            config.voice.cloud_endpoint.clone(),
            config.voice.cloud_model.clone(),
        ));

        controller
            .register_provider(web_speech)
            .map_err(|e| e.to_string())?;
        controller
            .register_provider(Arc::clone(&local_whisper) as Arc<dyn SttProvider>)
            .map_err(|e| e.to_string())?;
        controller
            .register_provider(sherpa_onnx)
            .map_err(|e| e.to_string())?;
        controller
            .register_provider(Arc::clone(&cloud_provider) as Arc<dyn SttProvider>)
            .map_err(|e| e.to_string())?;

        let provider_name = controller
            .active_provider_info()
            .map(|info| info.name.clone())
            .unwrap_or_else(|| config.voice.provider.clone());

        Ok(Self {
            local_whisper,
            cloud_provider,
            api_key: Mutex::new(None),
            pill_state: RwLock::new(VoicePillState::from_config(config, provider_name, false)),
            active_session: Mutex::new(None),
            relay_join: Mutex::new(None),
            web_speech_server: Mutex::new(None),
            web_speech_browser: Mutex::new(None),
            web_speech_prev_fg_hwnd: AtomicIsize::new(0),
            voice_hwnd: AtomicIsize::new(0),
            webview_available: AtomicBool::new(true),
            browser_bridge_enabled: AtomicBool::new(false),
            download_progress: RwLock::new(WhisperDownloadProgress::default()),
            download_cancel: Mutex::new(None),
            download_busy: AtomicBool::new(false),
        })
    }

    /// Configures whether an embedded WebView2 `SpeechRecognition` bridge is available.
    pub fn set_webview_available(&self, available: bool) {
        self.webview_available.store(available, Ordering::Release);
    }

    /// Returns `true` when an embedded WebView2 bridge is enabled (or test harness).
    pub fn is_webview_available(&self) -> bool {
        self.webview_available.load(Ordering::Acquire)
    }

    /// Configures whether external desktop browsers may run the loopback Web Speech API bridge.
    pub fn set_browser_bridge_enabled(&self, enabled: bool) {
        self.browser_bridge_enabled
            .store(enabled, Ordering::Release);
    }

    /// Returns `true` when desktop browser Web Speech bridge launching is enabled.
    pub fn is_browser_bridge_enabled(&self) -> bool {
        self.browser_bridge_enabled.load(Ordering::Acquire)
    }

    /// Registers the `"voice"` overlay HWND for non-activating show/hide/positioning.
    pub fn set_voice_hwnd(&self, hwnd: isize) {
        self.voice_hwnd.store(hwnd, Ordering::Release);
    }

    /// Returns the registered `"voice"` overlay HWND (`0` if headless/unset).
    pub fn voice_hwnd(&self) -> isize {
        self.voice_hwnd.load(Ordering::Acquire)
    }

    /// Updates cloud endpoint/model, selected local Whisper model, active capture language,
    /// and pill metadata after `ArunConfig` changes.
    pub fn sync_config(&self, controller: &VoiceController, config: &ArunConfig) {
        self.local_whisper
            .set_selected_model(Some(&config.voice.whisper_model));
        self.cloud_provider.update_settings(
            config.voice.cloud_endpoint.clone(),
            config.voice.cloud_model.clone(),
        );
        if let Some(session) = self
            .active_session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            session.set_language(&config.voice.language);
        }
        let provider_name = controller
            .active_provider_info()
            .map(|info| info.name.clone())
            .unwrap_or_else(|| config.voice.provider.clone());

        let mut pill = self
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.provider_id = config.voice.provider.clone();
        pill.provider_name = provider_name;
        pill.language = config.voice.language.clone();
        pill.push_to_talk = config.voice.push_to_talk;
        pill.spoken_punctuation = config.voice.spoken_punctuation;
        if !config.voice.enabled {
            pill.state = VoiceState::Idle;
            pill.visible = false;
            pill.speech_active = false;
            pill.level = 0.0;
            pill.interim_text.clear();
            pill.final_text.clear();
            pill.error_message = None;
        }
    }

    /// Stores or clears the runtime-only Cloud Whisper API key in RAM.
    pub fn set_api_key(&self, key: Option<String>) -> VoicePillState {
        let normalized = key.map(|k| k.trim().to_owned()).filter(|k| !k.is_empty());
        let has_key = normalized.is_some();
        {
            let mut guard = self
                .api_key
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = normalized;
        }
        let mut pill = self
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.has_api_key = has_key;
        pill.clone()
    }

    /// Reads a clone of the in-memory API key (never persisted or logged).
    pub fn api_key(&self) -> Option<String> {
        self.api_key
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Returns a snapshot of [`VoicePillState`].
    pub fn get_status(&self) -> VoicePillState {
        self.pill_state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Hides the isolated Web Speech mini-browser silently once microphone capture is active
    /// and restores focus back to the user's target typing window.
    pub fn on_web_speech_listening(&self) {
        if let Some(browser) = self
            .web_speech_browser
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            browser.hide_window();
        }
        #[cfg(windows)]
        {
            let prev = self.web_speech_prev_fg_hwnd.swap(0, Ordering::AcqRel);
            if prev != 0 {
                use windows::Win32::Foundation::HWND;
                use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
                // SAFETY: `prev` was captured from `foreground_window_hwnd()` immediately before
                // launching the Web Speech bridge browser; `SetForegroundWindow` tolerates stale HWNDs.
                let _ = unsafe { SetForegroundWindow(HWND(prev as *mut core::ffi::c_void)) };
            }
        }
    }

    /// Ensures the compact Web Speech mini-browser window is visible if mic permission is required.
    pub fn on_web_speech_permission_needed(&self) {
        if let Some(browser) = self
            .web_speech_browser
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            browser.show_window();
        }
    }

    fn stop_active_capture(&self, flush: bool) {
        self.web_speech_prev_fg_hwnd.store(0, Ordering::Release);
        let server = self
            .web_speech_server
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(mut srv) = server {
            srv.stop();
        }
        let browser = self
            .web_speech_browser
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(mut browser) = browser {
            browser.close_gracefully();
        }
        let session = self
            .active_session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(mut session) = session {
            if flush {
                session.stop_and_flush();
            } else {
                session.stop();
            }
        }
        let join = self
            .relay_join
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(join) = join {
            let _ = join.join();
        }
    }
}

impl Drop for VoiceRuntime {
    fn drop(&mut self) {
        self.stop_active_capture(false);
    }
}

/// Enumerates connected audio input devices via `arun_voice`.
pub fn list_voice_microphones() -> Result<Vec<AudioDeviceInfo>, String> {
    list_audio_input_devices().map_err(|e| e.to_string())
}

/// Lists installed desktop browsers supporting Web Speech API plus `"default"`.
pub fn list_web_speech_browsers() -> Vec<DetectedBrowser> {
    detect_installed_browsers()
}

/// Returns current local Whisper runtime & downloaded GGML model inventory.
pub fn get_whisper_inventory(state: &AppState) -> WhisperInventory {
    let cfg = state.get_config();
    inspect_whisper_inventory(&state.voice_runtime.local_whisper, &cfg.voice.whisper_model)
}

/// Returns current background download progress for local Whisper setup/models.
pub fn get_whisper_download_progress(state: &AppState) -> WhisperDownloadProgress {
    state
        .voice_runtime
        .download_progress
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// Cancels any active local Whisper download cleanly.
pub fn cancel_whisper_download(state: &AppState) {
    if let Some(flag) = state
        .voice_runtime
        .download_cancel
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
    {
        flag.store(true, Ordering::Release);
    }
}

/// Deletes a downloaded local GGML model safely and clears selection if it was active.
pub fn remove_whisper_model(state: &AppState, filename: &str) -> Result<(), String> {
    delete_whisper_model(state.voice_runtime.local_whisper.models_dir(), filename)
        .map_err(|e| e.to_string())?;
    let mut cfg = state.get_config();
    if cfg
        .voice
        .whisper_model
        .eq_ignore_ascii_case(filename.trim())
    {
        cfg.voice.whisper_model.clear();
        state.update_config(cfg)?;
    }
    state.event_sink().emit(RuntimeEvent::VoiceStatusChanged(
        state.voice_runtime.get_status(),
    ));
    Ok(())
}

/// Opens the local Whisper models folder (`%LOCALAPPDATA%\arun\models\whisper`) in File Explorer.
pub fn open_whisper_models_folder(state: &AppState) -> Result<(), String> {
    let dir = state.voice_runtime.local_whisper.models_dir();
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("failed to open models directory '{}': {e}", dir.display()))?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("failed to launch File Explorer: {e}"))?;
    }
    Ok(())
}

/// Starts background download & installation of `whisper-cli.exe` runtime (if missing)
/// and/or a curated GGML Whisper model (`model_id` = e.g. `"base"`, `"tiny"`, `"small"`, or `None` for runtime only).
pub fn start_whisper_download(
    state: &Arc<AppState>,
    model_id: Option<String>,
    include_runtime: bool,
) -> Result<(), String> {
    if state
        .voice_runtime
        .download_busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("A Whisper model or runtime download is already in progress.".into());
    }

    let model_spec = match model_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => Some(find_catalog_model(id).ok_or_else(|| {
            state
                .voice_runtime
                .download_busy
                .store(false, Ordering::Release);
            format!("Unknown Whisper model '{id}'.")
        })?),
        None => None,
    };

    let cancel = Arc::new(AtomicBool::new(false));
    *state
        .voice_runtime
        .download_cancel
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::clone(&cancel));

    let state_bg = Arc::clone(state);
    thread::Builder::new()
        .name("arun-whisper-download".into())
        .spawn(move || {
            let emit_progress = |progress: WhisperDownloadProgress| {
                *state_bg
                    .voice_runtime
                    .download_progress
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = progress.clone();
                state_bg
                    .event_sink()
                    .emit(RuntimeEvent::WhisperDownloadUpdated(progress));
            };

            let models_dir = state_bg
                .voice_runtime
                .local_whisper
                .models_dir()
                .to_path_buf();
            let mut result: Result<(), String> = Ok(());

            if include_runtime && state_bg.voice_runtime.local_whisper.find_binary().is_none() {
                if let Err(err) = download_and_install_whisper_runtime(
                    &models_dir,
                    Arc::clone(&cancel),
                    &emit_progress,
                ) {
                    result = Err(err.to_string());
                }
            }

            if result.is_ok() {
                if let Some(spec) = model_spec {
                    match download_whisper_model(
                        spec,
                        &models_dir,
                        Arc::clone(&cancel),
                        &emit_progress,
                    ) {
                        Ok(_) => {
                            let mut cfg = state_bg.get_config();
                            cfg.voice.whisper_model = spec.filename.to_owned();
                            let _ = state_bg.update_config(cfg);
                        }
                        Err(err) => {
                            result = Err(err.to_string());
                        }
                    }
                }
            }

            if let Err(err_msg) = result {
                emit_progress(WhisperDownloadProgress {
                    active: false,
                    target_id: model_spec
                        .map(|m| m.id.to_owned())
                        .unwrap_or_else(|| "runtime".into()),
                    label: model_spec
                        .map(|m| m.display_name.to_owned())
                        .unwrap_or_else(|| "whisper.cpp Windows Runtime".into()),
                    phase: "Failed".into(),
                    downloaded_bytes: 0,
                    total_bytes: None,
                    error: Some(err_msg),
                });
            } else {
                emit_progress(WhisperDownloadProgress {
                    active: false,
                    target_id: String::new(),
                    label: String::new(),
                    phase: "Completed".into(),
                    downloaded_bytes: 0,
                    total_bytes: None,
                    error: None,
                });
            }

            *state_bg
                .voice_runtime
                .download_cancel
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            state_bg
                .voice_runtime
                .download_busy
                .store(false, Ordering::Release);
            state_bg.event_sink().emit(RuntimeEvent::VoiceStatusChanged(
                state_bg.voice_runtime.get_status(),
            ));
        })
        .map_err(|e| {
            state
                .voice_runtime
                .download_busy
                .store(false, Ordering::Release);
            format!("failed to start Whisper download thread: {e}")
        })?;

    Ok(())
}

/// Lists all registered STT providers with availability, licensing, and privacy metadata.
pub fn list_voice_providers(state: &AppState) -> Vec<VoiceProviderSummary> {
    let webview_ok = state.voice_runtime.is_webview_available();
    let bridge_ok = state.voice_runtime.is_browser_bridge_enabled();
    let browser_selection = state.get_config().voice.web_speech_browser;
    let browsers = if !webview_ok && bridge_ok {
        detect_installed_browsers()
    } else {
        Vec::new()
    };
    let voice = state
        .voice
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    voice
        .provider_summaries()
        .into_iter()
        .map(|(info, available, details)| VoiceProviderSummary {
            id: info.id.clone(),
            name: info.name.clone(),
            is_offline: info.is_offline,
            supports_bangla: info.supports_bangla,
            supports_english: info.supports_english,
            available: if info.id == "web-speech" {
                available
                    && (webview_ok
                        || (bridge_ok
                            && resolve_browser_choice(&browser_selection, &browsers).is_some()))
            } else {
                available
            },
            license: details.license,
            privacy_note: details.privacy_note,
            limitations: if info.id == "web-speech" && !webview_ok && bridge_ok {
                match resolve_browser_choice(&browser_selection, &browsers) {
                    Some(b) => format!(
                        "Launches {} on a private 127.0.0.1 loopback bridge to capture SpeechRecognition.",
                        b.name
                    ),
                    None => format!(
                        "Selected browser '{}' was not found. Pick an installed browser or 'Auto' below.",
                        browser_selection
                    ),
                }
            } else {
                details.limitations
            },
            requires_audio_capture: details.requires_audio_capture,
            requires_api_key: details.requires_api_key,
            model_ready: if info.id == "web-speech" && !webview_ok && bridge_ok {
                resolve_browser_choice(&browser_selection, &browsers).is_some()
            } else {
                details.model_ready
            },
        })
        .collect()
}

/// Stores or clears the runtime-only Cloud Whisper API key and emits [`RuntimeEvent::VoiceStatusChanged`].
pub fn set_voice_api_key(state: &AppState, api_key: Option<String>) -> VoicePillState {
    let pill = state.voice_runtime.set_api_key(api_key);
    state
        .event_sink()
        .emit(RuntimeEvent::VoiceStatusChanged(pill.clone()));
    pill
}

/// Starts voice typing using the configured STT provider.
///
/// For `"web-speech"`, transitions to `Listening` when WebView2 is available (or in unit tests),
/// and reports a clear actionable error when `webview_available` is `false` (native GPUI).
/// For native audio providers, opens `VoiceCaptureSession` (`cpal` + VAD + STT).
pub fn start_voice_typing(state: &Arc<AppState>) -> Result<VoicePillState, String> {
    let config = state.get_config();
    let api_key = state.voice_runtime.api_key();

    let webview_ok = state.voice_runtime.is_webview_available();
    let bridge_ok = state.voice_runtime.is_browser_bridge_enabled();

    if config.voice.enabled && config.voice.provider == "web-speech" && !webview_ok && !bridge_ok {
        let msg = "Web Speech API is unavailable in native GPUI mode (requires WebView2). Please select Local Whisper, Sherpa-ONNX, or Cloud Whisper in Voice Settings.".to_owned();
        return Err(record_voice_error_state(state, msg));
    }

    // Pre-validate Cloud Whisper credentials before opening microphone hardware.
    if config.voice.enabled && config.voice.provider == "cloud-whisper" {
        let endpoint =
            validate_cloud_endpoint(&config.voice.cloud_endpoint).map_err(|e| e.to_string())?;
        if !is_loopback_http_url(&endpoint) && api_key.is_none() {
            let msg = "API key is required for remote Cloud Whisper transcription".to_owned();
            return Err(record_voice_error_state(state, msg));
        }
    }

    let provider = {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if voice.state() == VoiceState::Error {
            voice.reset();
        }
        if let Err(err) = voice.start_listening() {
            let msg = match &err {
                arun_voice::VoiceError::ProviderUnavailable(id) if id == "local-whisper" => {
                    let details = state.voice_runtime.local_whisper.details().limitations;
                    format!(
                        "Local Whisper is not ready ({details}). Download the Whisper runtime & model in Voice Settings."
                    )
                }
                _ => err.to_string(),
            };
            drop(voice);
            return Err(record_voice_error_state(state, msg));
        }
        voice
            .active_provider()
            .ok_or_else(|| format!("STT provider '{}' is not registered", config.voice.provider))?
    };

    let requires_capture = provider.details().requires_audio_capture;
    if requires_capture {
        let (event_tx, event_rx) = mpsc::channel::<VoiceEvent>();
        let session =
            match VoiceCaptureSession::start(config.voice.clone(), provider, api_key, event_tx) {
                Ok(session) => session,
                Err(err) => {
                    let mut voice = state
                        .voice
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    voice.reset();
                    return Err(record_voice_error_state(state, err.to_string()));
                }
            };

        {
            let mut active = state
                .voice_runtime
                .active_session
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *active = Some(session);
        }

        let relay_state = Arc::clone(state);
        let join = thread::Builder::new()
            .name("arun-voice-event-relay".into())
            .spawn(move || {
                while let Ok(ev) = event_rx.recv() {
                    handle_live_voice_event(&relay_state, ev);
                }
            })
            .map_err(|e| format!("failed to spawn voice event relay: {e}"))?;
        let mut relay = state
            .voice_runtime
            .relay_join
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *relay = Some(join);
    } else if config.voice.provider == "web-speech" && !webview_ok && bridge_ok {
        #[cfg(windows)]
        {
            let prev_fg = arun_hook::caret::foreground_window_hwnd();
            state
                .voice_runtime
                .web_speech_prev_fg_hwnd
                .store(prev_fg, Ordering::Release);
        }

        let bridge = match WebSpeechBridgeHandle::start(Arc::clone(state), &config.voice.language) {
            Ok(b) => b,
            Err(err) => {
                state
                    .voice_runtime
                    .web_speech_prev_fg_hwnd
                    .store(0, Ordering::Release);
                let mut voice = state
                    .voice
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                voice.reset();
                return Err(record_voice_error_state(state, err));
            }
        };
        let bridge_url = bridge.bridge_url(&config.voice.language);
        *state
            .voice_runtime
            .web_speech_server
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(bridge);

        match launch_browser_for_web_speech_managed(&config.voice.web_speech_browser, &bridge_url) {
            Ok((_browser_name, launched)) => {
                *state
                    .voice_runtime
                    .web_speech_browser
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(launched);
            }
            Err(err) => {
                state.voice_runtime.stop_active_capture(false);
                let mut voice = state
                    .voice
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                voice.reset();
                return Err(record_voice_error_state(state, err.to_string()));
            }
        }
    }

    update_typing_voice_state(state, VoiceState::Listening);
    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.state = VoiceState::Listening;
        pill.visible = true;
        pill.provider_id = config.voice.provider.clone();
        pill.language = config.voice.language.clone();
        pill.push_to_talk = config.voice.push_to_talk;
        pill.spoken_punctuation = config.voice.spoken_punctuation;
        pill.level = 0.0;
        pill.speech_active = false;
        pill.interim_text.clear();
        pill.final_text.clear();
        pill.error_message = None;
        pill.clone()
    };

    show_voice_pill_no_activate(state);
    let sink = state.event_sink();
    sink.emit(RuntimeEvent::VoiceEvent(VoiceEvent::StateChanged {
        state: VoiceState::Listening,
    }));
    sink.emit(RuntimeEvent::VoiceStatusChanged(pill.clone()));

    Ok(pill)
}

/// Stops voice typing, immediately closing the microphone and flushing any pending Push-to-Talk audio.
pub fn stop_voice_typing(state: &AppState) -> Result<VoicePillState, String> {
    state.voice_runtime.stop_active_capture(true);

    {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        voice.reset();
    }

    update_typing_voice_state(state, VoiceState::Idle);
    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.state = VoiceState::Idle;
        pill.visible = false;
        pill.level = 0.0;
        pill.speech_active = false;
        pill.interim_text.clear();
        pill.final_text.clear();
        pill.clone()
    };

    hide_voice_pill(state);
    let sink = state.event_sink();
    sink.emit(RuntimeEvent::VoiceEvent(VoiceEvent::StateChanged {
        state: VoiceState::Idle,
    }));
    sink.emit(RuntimeEvent::VoiceStatusChanged(pill.clone()));

    Ok(pill)
}

/// Toggles voice typing between active capture and idle.
pub fn toggle_voice_typing(state: &Arc<AppState>) -> Result<VoicePillState, String> {
    let current = {
        state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .state()
    };
    match current {
        VoiceState::Listening | VoiceState::Processing => stop_voice_typing(state),
        VoiceState::Idle | VoiceState::Error => start_voice_typing(state),
    }
}

/// Submits an interim or finalized transcript from the STT bridge (or tests).
pub fn submit_voice_transcript(
    state: &AppState,
    text: String,
    is_final: bool,
) -> Result<VoicePillState, String> {
    let sink = state.event_sink();

    if !is_final {
        let pill = {
            let mut pill = state
                .voice_runtime
                .pill_state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            pill.interim_text = text.clone();
            pill.clone()
        };
        sink.emit(RuntimeEvent::VoiceEvent(VoiceEvent::TranscriptInterim {
            text,
        }));
        sink.emit(RuntimeEvent::VoiceStatusChanged(pill.clone()));
        return Ok(pill);
    }

    let outcome = match process_final_voice_transcript(state, &text) {
        Ok(outcome) => outcome,
        Err(err_msg) => {
            return Err(record_voice_error_state(state, err_msg));
        }
    };

    if let Some(popup) = &outcome.committed_popup {
        *state
            .candidate_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup.clone();
        state.sync_live_filter(&state.get_config(), &state.get_typing_status());
        if !popup.visible {
            sink.dispatch_overlay(OverlayCommand::HideCandidate);
        }
        sink.emit(RuntimeEvent::CandidatesUpdated(popup.clone()));
    }

    let is_live = state.is_live();
    if is_live && (!outcome.delta.insert.is_empty() || outcome.delta.backspaces > 0) {
        #[cfg(windows)]
        if let Err(err) = arun_hook::injector::apply_text_delta(&outcome.delta) {
            tracing::warn!(error = %err, "voice SendInput text injection failed");
        }
    }

    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.interim_text.clear();
        if is_live {
            pill.final_text.clear();
        } else {
            pill.final_text = outcome.punctuated_unicode.clone();
        }
        pill.error_message = None;
        pill.clone()
    };

    let emitted_final = if is_live {
        String::new()
    } else {
        outcome.punctuated_unicode
    };
    sink.emit(RuntimeEvent::VoiceEvent(VoiceEvent::TranscriptFinal {
        text: emitted_final,
    }));
    sink.emit(RuntimeEvent::VoiceStatusChanged(pill.clone()));

    Ok(pill)
}

/// Reports a recoverable voice recognition error.
pub fn report_voice_error(state: &AppState, message: String) -> VoicePillState {
    let _ = record_voice_error_state(state, message);
    state.voice_runtime.get_status()
}

/// Dismisses any visible voice error banner and resets the voice engine back to `Idle`.
pub fn dismiss_voice_error(state: &AppState) -> VoicePillState {
    state.voice_runtime.stop_active_capture(false);
    {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        voice.reset();
    }
    update_typing_voice_state(state, VoiceState::Idle);
    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.state = VoiceState::Idle;
        pill.visible = false;
        pill.error_message = None;
        pill.level = 0.0;
        pill.speech_active = false;
        pill.interim_text.clear();
        pill.final_text.clear();
        pill.clone()
    };
    hide_voice_pill(state);
    let sink = state.event_sink();
    sink.emit(RuntimeEvent::VoiceEvent(VoiceEvent::StateChanged {
        state: VoiceState::Idle,
    }));
    sink.emit(RuntimeEvent::VoiceStatusChanged(pill.clone()));
    pill
}

/// Processes a finalized transcript through spoken punctuation, password-field guard, active
/// composition commit, output encoding (`Unicode` or `BijoyAnsi`), and local learning.
pub fn process_final_voice_transcript(
    state: &AppState,
    raw_text: &str,
) -> Result<VoiceInjectionOutcome, String> {
    let config = state.get_config();
    let status = state.get_typing_status();

    let punctuated = apply_spoken_punctuation(raw_text, config.voice.spoken_punctuation);

    #[cfg(windows)]
    let live_password_field = {
        let fg = arun_hook::caret::foreground_window_hwnd();
        if fg != 0 {
            arun_hook::caret::foreground_app_info(fg).is_password_field
        } else {
            false
        }
    };
    #[cfg(not(windows))]
    let live_password_field = false;

    let mut ime = state
        .ime_composition
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if ime.is_password_field || live_password_field {
        return Err("Voice text injection is blocked in password fields for your privacy.".into());
    }

    let mut phonetic = state
        .phonetic
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut layout = state
        .layout_engine
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let learning = state
        .learning_store
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut predictor = state
        .predictor
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    // Commit any active keyboard composition cleanly before injecting voice text.
    let had_composition = ime.is_composing(&phonetic, &layout, &status.input_mode)
        || !ime.candidates.is_empty()
        || !ime.predictions.is_empty();
    let committed_popup = if had_composition {
        ime.process_commit_candidate(
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &config,
            &mut predictor,
        );
        ime.dismiss_predictions();
        Some(ime.snapshot_popup(&phonetic, &status))
    } else {
        None
    };

    // Record recognized Bangla words locally if learning is permitted.
    for token in punctuated.split_whitespace() {
        let trimmed = token.trim_start_matches(['"', '\'', '(', '[', '—', '-']);
        let clean = trimmed.trim_end_matches([',', ';', ':', '"', '\'', ')', ']']);
        let core_word = clean.trim_end_matches(['।', '?', '!', '.']);
        if !core_word.is_empty()
            && core_word
                .chars()
                .any(|ch| ('\u{0980}'..='\u{09FF}').contains(&ch))
        {
            ime.record_committed_word(clean, &learning, &config, &mut predictor);
        }
    }

    let encoded = encode_output(&punctuated, status.output_encoding);
    let delta = TextEditDelta {
        backspaces: 0,
        insert: encoded.clone(),
    };

    Ok(VoiceInjectionOutcome {
        punctuated_unicode: punctuated,
        encoded_output: encoded,
        delta,
        committed_popup,
    })
}

/// Handles `HotkeyAction::VoiceTyping` (`Ctrl+Shift+V`) from the live IME worker thread.
pub fn handle_voice_hotkey(state: &Arc<AppState>, key_down: bool) {
    let config = state.get_config();
    if !config.voice.enabled {
        return;
    }

    let current_state = {
        state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .state()
    };

    match decide_voice_hotkey(config.voice.push_to_talk, key_down, current_state) {
        VoiceHotkeyDecision::Start => {
            let _ = start_voice_typing(state);
        }
        VoiceHotkeyDecision::StopAndFlush => {
            let _ = stop_voice_typing(state);
        }
        VoiceHotkeyDecision::NoOp => {}
    }
}

/// Handles `"Voice Typing"` click from the system tray menu.
pub fn handle_tray_voice_typing(state: &Arc<AppState>) {
    let mut cfg = state.get_config();
    if !cfg.voice.enabled {
        cfg.voice.enabled = true;
        let _ = state.update_config(cfg);
    }
    let _ = toggle_voice_typing(state);
}

fn handle_live_voice_event(state: &Arc<AppState>, event: VoiceEvent) {
    let sink = state.event_sink();
    match event {
        VoiceEvent::StateChanged { state: next_state } => {
            {
                let mut voice = state
                    .voice
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                voice.set_state(next_state);
            }
            update_typing_voice_state(state, next_state);
            let pill = {
                let mut pill = state
                    .voice_runtime
                    .pill_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                pill.state = next_state;
                if next_state == VoiceState::Idle && pill.error_message.is_none() {
                    pill.visible = false;
                    pill.level = 0.0;
                    pill.speech_active = false;
                }
                pill.clone()
            };
            if pill.visible {
                show_voice_pill_no_activate(state);
            } else {
                hide_voice_pill(state);
            }
            sink.emit(RuntimeEvent::VoiceEvent(VoiceEvent::StateChanged {
                state: next_state,
            }));
            sink.emit(RuntimeEvent::VoiceStatusChanged(pill));
        }
        VoiceEvent::AudioLevel {
            level,
            speech_active,
        } => {
            let pill = {
                let mut pill = state
                    .voice_runtime
                    .pill_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                pill.level = level;
                pill.speech_active = speech_active;
                pill.clone()
            };
            sink.emit(RuntimeEvent::VoiceEvent(VoiceEvent::AudioLevel {
                level,
                speech_active,
            }));
            sink.emit(RuntimeEvent::VoiceStatusChanged(pill));
        }
        VoiceEvent::TranscriptInterim { text } => {
            let _ = submit_voice_transcript(state, text, false);
        }
        VoiceEvent::TranscriptFinal { text } => {
            let _ = submit_voice_transcript(state, text, true);
        }
        VoiceEvent::Error { message } => {
            let _ = record_voice_error_state(state, message);
        }
    }
}

pub(crate) fn record_voice_error_state(state: &AppState, message: String) -> String {
    state.voice_runtime.stop_active_capture(false);
    {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        voice.set_state(VoiceState::Error);
    }
    update_typing_voice_state(state, VoiceState::Error);
    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.state = VoiceState::Error;
        pill.visible = true;
        pill.level = 0.0;
        pill.speech_active = false;
        pill.interim_text.clear();
        pill.final_text.clear();
        pill.error_message = Some(message.clone());
        pill.clone()
    };

    show_voice_pill_no_activate(state);
    let sink = state.event_sink();
    sink.emit(RuntimeEvent::VoiceEvent(VoiceEvent::Error {
        message: message.clone(),
    }));
    sink.emit(RuntimeEvent::VoiceStatusChanged(pill));
    message
}

fn update_typing_voice_state(state: &AppState, voice_state: VoiceState) {
    let status = {
        let mut status = state
            .typing_status
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        status.voice_state = voice_state;
        status.clone()
    };
    state
        .event_sink()
        .emit(RuntimeEvent::TypingStatusChanged(status));
}

fn show_voice_pill_no_activate(state: &AppState) {
    #[cfg(windows)]
    let (x, y, phys_w, phys_h) = {
        let hwnd = state.voice_runtime.voice_hwnd();
        let fg = arun_hook::caret::foreground_window_hwnd();
        let dpi = arun_hook::caret::window_dpi(if fg != 0 { fg } else { hwnd });
        let (phys_w, phys_h) = arun_hook::CaretPosition::logical_size_to_physical(
            VOICE_LOGICAL_WIDTH,
            VOICE_LOGICAL_HEIGHT,
            dpi,
        );
        let scale = arun_hook::CaretPosition::scale_factor_for_dpi(dpi);
        let margin = ((f64::from(VOICE_BOTTOM_MARGIN)) * scale).round() as i32;

        let work_area = arun_hook::caret::resolve_caret_and_work_area(fg)
            .fallback_rect
            .and_then(|(l, t, r, b)| {
                arun_hook::monitor_work_area_for_point((l + r) / 2, (t + b) / 2)
            })
            .or_else(|| arun_hook::monitor_work_area_for_point(0, 0))
            .unwrap_or((0, 0, 1920, 1040));

        let (wa_left, wa_top, wa_right, wa_bottom) = work_area;
        let max_x = (wa_right - phys_w).max(wa_left);
        let max_y = (wa_bottom - phys_h).max(wa_top);
        let x = (wa_left + ((wa_right - wa_left - phys_w) / 2)).clamp(wa_left, max_x);
        let y = (wa_bottom - phys_h - margin).clamp(wa_top, max_y);
        (x, y, phys_w, phys_h)
    };
    #[cfg(not(windows))]
    let (x, y, phys_w, phys_h) = (0, 0, VOICE_LOGICAL_WIDTH, VOICE_LOGICAL_HEIGHT);

    state
        .event_sink()
        .dispatch_overlay(OverlayCommand::PositionVoice {
            x,
            y,
            width: phys_w,
            height: phys_h,
            show: true,
        });
}

fn hide_voice_pill(state: &AppState) {
    state
        .event_sink()
        .dispatch_overlay(OverlayCommand::HideVoice);
}

/// Helper used when `voice.enabled` is turned off while listening.
pub fn stop_capture_if_disabled(state: &AppState) {
    if !state.get_config().voice.enabled {
        state.voice_runtime.stop_active_capture(false);
    }
}

/// Ensures `TypingLanguage` import stays active across feature checks.
#[allow(dead_code)]
fn _language_unused_check(_lang: TypingLanguage) {}
