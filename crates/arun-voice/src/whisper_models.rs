//! Local Whisper (`whisper.cpp`) GGML model catalog, HTTPS downloader, and Windows CLI
//! runtime installer.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};

use crate::error::VoiceError;
use crate::providers::LocalWhisperProvider;

const PINNED_WHISPER_WIN64_ZIP_URL: &str =
    "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";

const MAX_MODEL_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB safety ceiling
const MAX_RUNTIME_ZIP_BYTES: usize = 128 * 1024 * 1024; // 128 MiB safety ceiling

/// Metadata for a curated official `ggerganov/whisper.cpp` GGML model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhisperModelSpec {
    pub id: &'static str,
    pub filename: &'static str,
    pub display_name: &'static str,
    pub approx_size_mb: u32,
    pub summary: &'static str,
    pub url: &'static str,
    pub recommended: bool,
}

/// Curated official `ggerganov/whisper.cpp` GGML models (multi-lingual with Bangla + English).
pub const WHISPER_MODEL_CATALOG: [WhisperModelSpec; 6] = [
    WhisperModelSpec {
        id: "tiny",
        filename: "ggml-tiny.bin",
        display_name: "Tiny (~75 MB)",
        approx_size_mb: 75,
        summary: "Fastest startup on 2–4 GB PCs (English only — not accurate for Bangla).",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
        recommended: false,
    },
    WhisperModelSpec {
        id: "base",
        filename: "ggml-base.bin",
        display_name: "Base (~142 MB)",
        approx_size_mb: 142,
        summary: "Fast English offline dictation (weak Bangla accuracy — use Small Q5 for Bangla).",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
        recommended: false,
    },
    WhisperModelSpec {
        id: "small-q5_1",
        filename: "ggml-small-q5_1.bin",
        display_name: "Small Q5 (~181 MB)",
        approx_size_mb: 181,
        summary: "Recommended: compact 181 MB Whisper Small — handles Bangla & English much better than Base.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin",
        recommended: true,
    },
    WhisperModelSpec {
        id: "small",
        filename: "ggml-small.bin",
        display_name: "Small (~466 MB)",
        approx_size_mb: 466,
        summary: "Full-precision Whisper Small for reliable offline Bangla + English dictation.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
        recommended: false,
    },
    WhisperModelSpec {
        id: "large-v3-turbo-q5_0",
        filename: "ggml-large-v3-turbo-q5_0.bin",
        display_name: "Large-v3 Turbo Q5 (~547 MB)",
        approx_size_mb: 547,
        summary: "Best Bangla + English accuracy with fast Turbo decoder (needs ~2 GB free RAM).",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
        recommended: false,
    },
    WhisperModelSpec {
        id: "medium",
        filename: "ggml-medium.bin",
        display_name: "Medium (~1.5 GB)",
        approx_size_mb: 1500,
        summary: "Studio multilingual recognition (requires >= 8 GB RAM).",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
        recommended: false,
    },
];

/// Installed local GGML model summary returned to UI layers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhisperModelStatus {
    pub id: String,
    pub filename: String,
    pub display_name: String,
    pub approx_size_mb: u32,
    pub summary: String,
    pub recommended: bool,
    pub installed: bool,
    pub installed_bytes: u64,
    pub selected: bool,
}

/// Live local Whisper runtime + model inventory snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhisperInventory {
    pub models_dir: String,
    pub runtime_installed: bool,
    pub runtime_path: Option<String>,
    pub active_model_filename: Option<String>,
    pub models: Vec<WhisperModelStatus>,
}

/// Progress snapshot emitted while downloading `whisper-cli.exe` or a GGML model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhisperDownloadProgress {
    pub active: bool,
    pub target_id: String,
    pub label: String,
    pub phase: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub error: Option<String>,
}

impl Default for WhisperDownloadProgress {
    fn default() -> Self {
        Self {
            active: false,
            target_id: String::new(),
            label: String::new(),
            phase: "Idle".into(),
            downloaded_bytes: 0,
            total_bytes: None,
            error: None,
        }
    }
}

/// Finds a curated [`WhisperModelSpec`] by id or filename.
pub fn find_catalog_model(id_or_filename: &str) -> Option<&'static WhisperModelSpec> {
    let key = id_or_filename.trim();
    WHISPER_MODEL_CATALOG
        .iter()
        .find(|m| m.id.eq_ignore_ascii_case(key) || m.filename.eq_ignore_ascii_case(key))
}

/// Returns current local Whisper runtime & model inventory for `models_dir`.
pub fn inspect_whisper_inventory(
    provider: &LocalWhisperProvider,
    configured_model: &str,
) -> WhisperInventory {
    let dir = provider.models_dir().to_path_buf();
    let runtime = provider.find_binary();
    let active_model = provider.find_model();
    let active_name = active_model
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(OsStr::to_str)
        .map(str::to_owned);

    let mut models = Vec::new();
    let mut seen_filenames = Vec::new();

    for spec in WHISPER_MODEL_CATALOG {
        let path = dir.join(spec.filename);
        let size = fs::metadata(&path)
            .ok()
            .filter(|m| m.is_file() && m.len() > 0)
            .map(|m| m.len())
            .unwrap_or(0);
        let installed = size > 0;
        let selected = active_name
            .as_deref()
            .is_some_and(|n| n.eq_ignore_ascii_case(spec.filename))
            || (!configured_model.is_empty()
                && configured_model.eq_ignore_ascii_case(spec.filename));

        seen_filenames.push(spec.filename.to_ascii_lowercase());
        models.push(WhisperModelStatus {
            id: spec.id.to_owned(),
            filename: spec.filename.to_owned(),
            display_name: spec.display_name.to_owned(),
            approx_size_mb: spec.approx_size_mb,
            summary: spec.summary.to_owned(),
            recommended: spec.recommended,
            installed,
            installed_bytes: size,
            selected,
        });
    }

    // Also expose any custom ggml-*.bin files placed manually in `models_dir`.
    if let Ok(entries) = fs::read_dir(&dir) {
        let mut custom: Vec<(String, u64)> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if !path.is_file() {
                    return None;
                }
                let name = path.file_name()?.to_str()?.to_owned();
                let lower = name.to_ascii_lowercase();
                if !lower.starts_with("ggml-")
                    || !lower.ends_with(".bin")
                    || seen_filenames.contains(&lower)
                {
                    return None;
                }
                let len = fs::metadata(&path).ok()?.len();
                (len > 0).then_some((name, len))
            })
            .collect();
        custom.sort_by(|a, b| a.0.cmp(&b.0));

        for (name, len) in custom {
            let mb = (len / (1024 * 1024)).max(1) as u32;
            let selected = active_name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(&name));
            models.push(WhisperModelStatus {
                id: name.clone(),
                filename: name.clone(),
                display_name: format!("Custom ({name}, ~{mb} MB)"),
                approx_size_mb: mb,
                summary: "Custom local GGML model found in your ARUN whisper models folder.".into(),
                recommended: false,
                installed: true,
                installed_bytes: len,
                selected,
            });
        }
    }

    WhisperInventory {
        models_dir: dir.display().to_string(),
        runtime_installed: runtime.is_some(),
        runtime_path: runtime.map(|p| p.display().to_string()),
        active_model_filename: active_name,
        models,
    }
}

/// Deletes an installed GGML model safely from `models_dir` (refusing path traversal).
pub fn delete_whisper_model(models_dir: &Path, filename: &str) -> Result<(), VoiceError> {
    let trimmed = filename.trim();
    if trimmed.is_empty()
        || trimmed.contains(['/', '\\', ':', '\0'])
        || trimmed.contains("..")
        || !trimmed.to_ascii_lowercase().starts_with("ggml-")
        || !trimmed.to_ascii_lowercase().ends_with(".bin")
    {
        return Err(VoiceError::InvalidConfig(format!(
            "invalid whisper model filename '{trimmed}'"
        )));
    }
    let target = models_dir.join(trimmed);
    if target.is_file() {
        fs::remove_file(&target).map_err(|e| {
            VoiceError::Transcription(format!("failed to delete model '{trimmed}': {e}"))
        })?;
    }
    Ok(())
}

/// Resolves a direct HTTPS download URL for `whisper-bin-x64.zip` from `ggml-org/whisper.cpp`
/// releases without hitting the rate-limited GitHub REST API, falling back to pinned `b5907`.
pub fn resolve_whisper_runtime_zip_url() -> String {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(8))
        .user_agent("arun-keyboard/0.1")
        .build();

    let Ok(releases_resp) = agent
        .get("https://github.com/ggml-org/whisper.cpp/releases")
        .call()
    else {
        return PINNED_WHISPER_WIN64_ZIP_URL.to_owned();
    };

    let mut html = String::new();
    if releases_resp
        .into_reader()
        .take(512 * 1024)
        .read_to_string(&mut html)
        .is_err()
    {
        return PINNED_WHISPER_WIN64_ZIP_URL.to_owned();
    }

    let marker = "/ggml-org/whisper.cpp/releases/tag/";
    let mut seen_tags = Vec::new();
    let mut rest = html.as_str();
    while let Some(idx) = rest.find(marker) {
        let after = &rest[idx + marker.len()..];
        let end = after.find(['"', '<', '?', '#']).unwrap_or(after.len());
        let tag = after[..end].trim();
        if !tag.is_empty()
            && tag.len() <= 32
            && !tag.contains('/')
            && !seen_tags.contains(&tag.to_owned())
        {
            seen_tags.push(tag.to_owned());
            if seen_tags.len() >= 8 {
                break;
            }
        }
        rest = &after[end..];
    }

    for tag in seen_tags {
        let assets_url =
            format!("https://github.com/ggml-org/whisper.cpp/releases/expanded_assets/{tag}");
        if let Ok(resp) = agent.get(&assets_url).call() {
            let mut assets_html = String::new();
            if resp
                .into_reader()
                .take(512 * 1024)
                .read_to_string(&mut assets_html)
                .is_ok()
            {
                let suffix = format!("/{tag}/whisper-bin-x64.zip");
                if assets_html.contains(&suffix) {
                    return format!(
                        "https://github.com{}/ggml-org/whisper.cpp/releases/download{suffix}",
                        ""
                    );
                }
            }
        }
    }

    PINNED_WHISPER_WIN64_ZIP_URL.to_owned()
}

/// Downloads a curated GGML Whisper model (`spec`) atomically into `models_dir/<filename>`.
pub fn download_whisper_model(
    spec: &WhisperModelSpec,
    models_dir: &Path,
    cancel: Arc<AtomicBool>,
    mut on_progress: impl FnMut(WhisperDownloadProgress),
) -> Result<PathBuf, VoiceError> {
    fs::create_dir_all(models_dir).map_err(|e| {
        VoiceError::Transcription(format!(
            "failed to create whisper models folder '{}': {e}",
            models_dir.display()
        ))
    })?;

    let dest = models_dir.join(spec.filename);
    let part = models_dir.join(format!("{}.part", spec.filename));

    on_progress(WhisperDownloadProgress {
        active: true,
        target_id: spec.id.to_owned(),
        label: spec.display_name.to_owned(),
        phase: "Connecting".into(),
        downloaded_bytes: 0,
        total_bytes: None,
        error: None,
    });

    if let Err(err) = stream_https_to_file(
        spec.url,
        &part,
        MAX_MODEL_DOWNLOAD_BYTES,
        &cancel,
        |downloaded, total| {
            on_progress(WhisperDownloadProgress {
                active: true,
                target_id: spec.id.to_owned(),
                label: spec.display_name.to_owned(),
                phase: "Downloading".into(),
                downloaded_bytes: downloaded,
                total_bytes: total,
                error: None,
            });
        },
    ) {
        let _ = fs::remove_file(&part);
        return Err(err);
    }

    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }
    fs::rename(&part, &dest).map_err(|e| {
        let _ = fs::remove_file(&part);
        VoiceError::Transcription(format!("failed to finalize downloaded model: {e}"))
    })?;

    on_progress(WhisperDownloadProgress {
        active: false,
        target_id: spec.id.to_owned(),
        label: spec.display_name.to_owned(),
        phase: "Ready".into(),
        downloaded_bytes: fs::metadata(&dest).map(|m| m.len()).unwrap_or(0),
        total_bytes: None,
        error: None,
    });

    Ok(dest)
}

/// Downloads and installs `whisper-cli.exe` + required GGML DLLs from `whisper.cpp` into `models_dir`.
pub fn download_and_install_whisper_runtime(
    models_dir: &Path,
    cancel: Arc<AtomicBool>,
    mut on_progress: impl FnMut(WhisperDownloadProgress),
) -> Result<PathBuf, VoiceError> {
    fs::create_dir_all(models_dir).map_err(|e| {
        VoiceError::Transcription(format!(
            "failed to create whisper directory '{}': {e}",
            models_dir.display()
        ))
    })?;

    on_progress(WhisperDownloadProgress {
        active: true,
        target_id: "runtime".into(),
        label: "whisper.cpp Windows Runtime".into(),
        phase: "Resolving release".into(),
        downloaded_bytes: 0,
        total_bytes: None,
        error: None,
    });

    let zip_url = resolve_whisper_runtime_zip_url();
    let zip_part = models_dir.join("whisper-bin-x64.zip.part");

    if let Err(err) = stream_https_to_file(
        &zip_url,
        &zip_part,
        MAX_RUNTIME_ZIP_BYTES as u64,
        &cancel,
        |downloaded, total| {
            on_progress(WhisperDownloadProgress {
                active: true,
                target_id: "runtime".into(),
                label: "whisper.cpp Windows Runtime".into(),
                phase: "Downloading".into(),
                downloaded_bytes: downloaded,
                total_bytes: total,
                error: None,
            });
        },
    ) {
        let _ = fs::remove_file(&zip_part);
        return Err(err);
    }

    on_progress(WhisperDownloadProgress {
        active: true,
        target_id: "runtime".into(),
        label: "whisper.cpp Windows Runtime".into(),
        phase: "Extracting".into(),
        downloaded_bytes: fs::metadata(&zip_part).map(|m| m.len()).unwrap_or(0),
        total_bytes: None,
        error: None,
    });

    let zip_bytes = fs::read(&zip_part).map_err(|e| {
        let _ = fs::remove_file(&zip_part);
        VoiceError::Transcription(format!(
            "failed to read downloaded whisper runtime archive: {e}"
        ))
    })?;
    let _ = fs::remove_file(&zip_part);

    let extracted_cli = extract_whisper_runtime_zip(&zip_bytes, models_dir)?;
    on_progress(WhisperDownloadProgress {
        active: false,
        target_id: "runtime".into(),
        label: "whisper.cpp Windows Runtime".into(),
        phase: "Ready".into(),
        downloaded_bytes: 0,
        total_bytes: None,
        error: None,
    });

    Ok(extracted_cli)
}

fn stream_https_to_file(
    url: &str,
    dest_part: &Path,
    max_bytes: u64,
    cancel: &AtomicBool,
    mut on_chunk: impl FnMut(u64, Option<u64>),
) -> Result<(), VoiceError> {
    if !url.starts_with("https://") {
        return Err(VoiceError::InvalidConfig(
            "refusing non-HTTPS download URL".into(),
        ));
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .redirects(5)
        .user_agent("arun-keyboard/0.1")
        .build();

    let response = agent.get(url).call().map_err(|err| match err {
        ureq::Error::Status(code, resp) => VoiceError::Network(format!(
            "HTTP {code} while fetching {url}: {}",
            resp.status_text()
        )),
        ureq::Error::Transport(t) => {
            VoiceError::Network(format!("network error downloading from {url}: {t}"))
        }
    })?;

    let total_bytes = response
        .header("Content-Length")
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&n| n > 0);

    if let Some(total) = total_bytes {
        if total > max_bytes {
            return Err(VoiceError::Network(format!(
                "download size ({total} bytes) exceeds allowed limit"
            )));
        }
    }

    let mut out = File::create(dest_part).map_err(|e| {
        VoiceError::Transcription(format!(
            "failed to create temporary download file '{}': {e}",
            dest_part.display()
        ))
    })?;

    let mut reader = response.into_reader();
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;

    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(VoiceError::Transcription(
                "Download cancelled by user.".into(),
            ));
        }
        let read_n = reader
            .read(&mut buf)
            .map_err(|e| VoiceError::Network(format!("download stream interrupted: {e}")))?;
        if read_n == 0 {
            break;
        }
        downloaded = downloaded.saturating_add(read_n as u64);
        if downloaded > max_bytes {
            return Err(VoiceError::Network(
                "downloaded payload exceeded maximum safety limit".into(),
            ));
        }
        out.write_all(&buf[..read_n]).map_err(|e| {
            VoiceError::Transcription(format!("failed writing downloaded bytes to disk: {e}"))
        })?;
        on_chunk(downloaded, total_bytes);
    }

    out.flush()
        .map_err(|e| VoiceError::Transcription(format!("failed flushing download file: {e}")))?;
    Ok(())
}

/// Pure-Rust ZIP central-directory extractor that safely unpacks `whisper-cli.exe` and
/// required `.dll` runtime files into `dest_dir` while rejecting Zip Slip path traversal.
pub fn extract_whisper_runtime_zip(
    zip_bytes: &[u8],
    dest_dir: &Path,
) -> Result<PathBuf, VoiceError> {
    if zip_bytes.len() > MAX_RUNTIME_ZIP_BYTES {
        return Err(VoiceError::InvalidConfig(
            "whisper runtime zip exceeds 128 MiB limit".into(),
        ));
    }
    fs::create_dir_all(dest_dir).map_err(|e| {
        VoiceError::Transcription(format!("failed to create '{}': {e}", dest_dir.display()))
    })?;

    // Find End-of-Central-Directory record (`PK\x05\x06`) near end of archive.
    let eocd_pos = find_eocd(zip_bytes).ok_or_else(|| {
        VoiceError::Transcription("invalid whisper runtime zip: missing EOCD header".into())
    })?;
    if eocd_pos + 22 > zip_bytes.len() {
        return Err(VoiceError::Transcription(
            "invalid whisper runtime zip: truncated EOCD".into(),
        ));
    }

    let cd_entries =
        u16::from_le_bytes([zip_bytes[eocd_pos + 10], zip_bytes[eocd_pos + 11]]) as usize;
    let cd_size = u32::from_le_bytes([
        zip_bytes[eocd_pos + 12],
        zip_bytes[eocd_pos + 13],
        zip_bytes[eocd_pos + 14],
        zip_bytes[eocd_pos + 15],
    ]) as usize;
    let cd_offset = u32::from_le_bytes([
        zip_bytes[eocd_pos + 16],
        zip_bytes[eocd_pos + 17],
        zip_bytes[eocd_pos + 18],
        zip_bytes[eocd_pos + 19],
    ]) as usize;

    if cd_offset.saturating_add(cd_size) > eocd_pos {
        return Err(VoiceError::Transcription(
            "invalid whisper runtime zip: central directory out of bounds".into(),
        ));
    }

    let mut pos = cd_offset;
    let mut cli_path: Option<PathBuf> = None;

    for _ in 0..cd_entries {
        if pos + 46 > cd_offset + cd_size {
            break;
        }
        if &zip_bytes[pos..pos + 4] != b"PK\x01\x02" {
            return Err(VoiceError::Transcription(
                "invalid whisper runtime zip: bad central directory entry signature".into(),
            ));
        }

        let compression = u16::from_le_bytes([zip_bytes[pos + 10], zip_bytes[pos + 11]]);
        let comp_size = u32::from_le_bytes([
            zip_bytes[pos + 20],
            zip_bytes[pos + 21],
            zip_bytes[pos + 22],
            zip_bytes[pos + 23],
        ]) as usize;
        let uncomp_size = u32::from_le_bytes([
            zip_bytes[pos + 24],
            zip_bytes[pos + 25],
            zip_bytes[pos + 26],
            zip_bytes[pos + 27],
        ]) as usize;
        let name_len = u16::from_le_bytes([zip_bytes[pos + 28], zip_bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([zip_bytes[pos + 30], zip_bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([zip_bytes[pos + 32], zip_bytes[pos + 33]]) as usize;
        let local_offset = u32::from_le_bytes([
            zip_bytes[pos + 42],
            zip_bytes[pos + 43],
            zip_bytes[pos + 44],
            zip_bytes[pos + 45],
        ]) as usize;

        let name_start = pos + 46;
        let name_end = name_start.saturating_add(name_len);
        if name_end > zip_bytes.len() {
            return Err(VoiceError::Transcription(
                "invalid whisper runtime zip: entry name out of bounds".into(),
            ));
        }
        let raw_name = String::from_utf8_lossy(&zip_bytes[name_start..name_end]).to_string();
        pos = name_end
            .saturating_add(extra_len)
            .saturating_add(comment_len);

        let Some(safe_file_name) = sanitize_whisper_archive_member(&raw_name) else {
            continue;
        };

        if !should_extract_whisper_member(&safe_file_name) {
            continue;
        }

        if local_offset + 30 > zip_bytes.len()
            || &zip_bytes[local_offset..local_offset + 4] != b"PK\x03\x04"
        {
            return Err(VoiceError::Transcription(format!(
                "invalid whisper runtime zip: bad local header for '{safe_file_name}'"
            )));
        }
        let local_name_len =
            u16::from_le_bytes([zip_bytes[local_offset + 26], zip_bytes[local_offset + 27]])
                as usize;
        let local_extra_len =
            u16::from_le_bytes([zip_bytes[local_offset + 28], zip_bytes[local_offset + 29]])
                as usize;
        let data_start = local_offset
            .saturating_add(30)
            .saturating_add(local_name_len)
            .saturating_add(local_extra_len);
        let data_end = data_start.saturating_add(comp_size);
        if data_end > zip_bytes.len() || uncomp_size > 64 * 1024 * 1024 {
            return Err(VoiceError::Transcription(format!(
                "invalid whisper runtime zip: data range invalid for '{safe_file_name}'"
            )));
        }

        let compressed_slice = &zip_bytes[data_start..data_end];
        let payload = match compression {
            0 => compressed_slice.to_vec(),
            8 => {
                let mut decoder = DeflateDecoder::new(Cursor::new(compressed_slice));
                let mut out = Vec::with_capacity(uncomp_size.min(16 * 1024 * 1024));
                decoder.read_to_end(&mut out).map_err(|e| {
                    VoiceError::Transcription(format!(
                        "failed decompressing '{safe_file_name}' from whisper archive: {e}"
                    ))
                })?;
                out
            }
            other => {
                return Err(VoiceError::Transcription(format!(
                    "unsupported zip compression method {other} for '{safe_file_name}'"
                )));
            }
        };

        let out_path = dest_dir.join(&safe_file_name);
        let tmp_path = dest_dir.join(format!("{safe_file_name}.part"));
        fs::write(&tmp_path, &payload).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            VoiceError::Transcription(format!("failed writing '{safe_file_name}': {e}"))
        })?;
        if out_path.exists() {
            let _ = fs::remove_file(&out_path);
        }
        fs::rename(&tmp_path, &out_path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            VoiceError::Transcription(format!("failed installing '{safe_file_name}': {e}"))
        })?;

        if safe_file_name.eq_ignore_ascii_case("whisper-cli.exe")
            || safe_file_name.eq_ignore_ascii_case("main.exe")
        {
            cli_path = Some(out_path);
        }
    }

    cli_path.ok_or_else(|| {
        VoiceError::Transcription("downloaded archive did not contain whisper-cli.exe".into())
    })
}

fn find_eocd(data: &[u8]) -> Option<usize> {
    if data.len() < 22 {
        return None;
    }
    let min_start = data.len().saturating_sub(22 + 65_535);
    let mut i = data.len() - 22;
    loop {
        if &data[i..i + 4] == b"PK\x05\x06" {
            let comment_len = u16::from_le_bytes([data[i + 20], data[i + 21]]) as usize;
            if i + 22 + comment_len == data.len() {
                return Some(i);
            }
        }
        if i <= min_start {
            break;
        }
        i -= 1;
    }
    None
}

fn sanitize_whisper_archive_member(raw_name: &str) -> Option<String> {
    if raw_name.ends_with('/') || raw_name.ends_with('\\') || raw_name.contains('\0') {
        return None;
    }
    let normalized = raw_name.replace('\\', "/");
    if normalized.starts_with('/')
        || normalized.contains(':')
        || normalized.split('/').any(|p| p == "..")
    {
        return None;
    }
    let file_name = normalized.rsplit('/').next()?.trim();
    if file_name.is_empty() || file_name == "." || file_name == ".." {
        return None;
    }
    Some(file_name.to_owned())
}

fn should_extract_whisper_member(filename: &str) -> bool {
    let lower = filename.to_ascii_lowercase();
    if lower == "whisper-cli.exe" || lower == "main.exe" {
        return true;
    }
    lower.ends_with(".dll")
        && (lower.starts_with("ggml") || lower.starts_with("whisper") || lower.starts_with("sdl2"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "arun_whisper_models_test_{label}_{}_{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn build_test_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();

        for (name, data) in entries {
            let local_off = out.len() as u32;
            let name_bytes = name.as_bytes();
            let crc = 0u32;
            // Local header
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes()); // version
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&0u16.to_le_bytes()); // stored (0)
            out.extend_from_slice(&0u16.to_le_bytes()); // mod time
            out.extend_from_slice(&0u16.to_le_bytes()); // mod date
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(data);

            // Central directory entry
            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&crc.to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(name_bytes);
        }

        let cd_off = out.len() as u32;
        let cd_len = cd.len() as u32;
        out.extend_from_slice(&cd);

        // EOCD
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_len.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn extract_whisper_runtime_zip_unpacks_cli_and_dlls_and_blocks_traversal() {
        let dir = temp_dir("zip_extract");
        let zip = build_test_zip(&[
            ("Release/whisper-cli.exe", b"MZ_CLI"),
            ("Release/whisper.dll", b"MZ_DLL"),
            ("Release/ggml-base.dll", b"MZ_GGML"),
            ("Release/test-vad.exe", b"SKIP_TEST"),
            ("../evil.dll", b"TRAVERSAL"),
        ]);

        let cli = extract_whisper_runtime_zip(&zip, &dir).expect("extract zip");
        assert!(cli.ends_with("whisper-cli.exe"));
        assert_eq!(fs::read(dir.join("whisper-cli.exe")).unwrap(), b"MZ_CLI");
        assert_eq!(fs::read(dir.join("whisper.dll")).unwrap(), b"MZ_DLL");
        assert_eq!(fs::read(dir.join("ggml-base.dll")).unwrap(), b"MZ_GGML");
        assert!(!dir.join("test-vad.exe").exists());
        assert!(!dir.parent().unwrap().join("evil.dll").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_whisper_model_validates_filename_strictly() {
        let dir = temp_dir("delete_model");
        fs::write(dir.join("ggml-tiny.bin"), b"1234").unwrap();
        assert!(delete_whisper_model(&dir, "../ggml-tiny.bin").is_err());
        assert!(delete_whisper_model(&dir, "whisper-cli.exe").is_err());
        delete_whisper_model(&dir, "ggml-tiny.bin").unwrap();
        assert!(!dir.join("ggml-tiny.bin").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
