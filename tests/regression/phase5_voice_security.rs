//! Phase 5 voice typing security, privacy, TLS/HTTPS enforcement,
//! RAM-only API key isolation, and static invariant regression tests.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_core::{ConfigStore, VoiceState};
use arun_desktop_lib::state::AppState;
use arun_desktop_lib::voice_runtime::{
    process_final_voice_transcript, start_voice_typing, submit_voice_transcript,
};
use arun_voice::{
    is_loopback_http_url, validate_cloud_endpoint, CloudWhisperProvider, LocalWhisperProvider,
    SttProvider, VoiceError,
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arun_phase5_sec_{label}_{}_{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn collect_files_with_exts(dir: PathBuf, exts: &[&str], out: &mut Vec<PathBuf>) {
    if !dir.exists() {
        return;
    }
    let mut stack = vec![dir];
    while let Some(cur) = stack.pop() {
        for entry in std::fs::read_dir(&cur).expect("read directory") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if matches!(name, "node_modules" | "dist" | "target") {
                    continue;
                }
                stack.push(path);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| exts.contains(&ext))
            {
                out.push(path);
            }
        }
    }
}

#[test]
fn static_security_invariants_voice_endpoints_keys_unwraps_subprocess_and_overlay() {
    let root = workspace_root();

    // 1. Scan all Rust, TS/TSX, and config JSON sources for unofficial Google speech endpoints.
    let mut all_sources = Vec::new();
    collect_files_with_exts(root.join("crates"), &["rs"], &mut all_sources);
    collect_files_with_exts(
        root.join("apps").join("arun-desktop").join("src"),
        &["ts", "tsx"],
        &mut all_sources,
    );
    collect_files_with_exts(
        root.join("apps").join("arun-desktop").join("src-tauri"),
        &["rs", "json"],
        &mut all_sources,
    );
    assert!(!all_sources.is_empty());

    for path in &all_sources {
        let src = std::fs::read_to_string(path).expect("read source file");
        let lower = src.to_ascii_lowercase();
        assert!(
            !lower.contains("speech-api/v2") && !lower.contains("www.google.com/speech-api"),
            "forbidden unofficial Google speech endpoint found in {}",
            path.display()
        );
    }

    // 2. Verify 0 hardcoded secrets/tokens and 0 non-test `.unwrap()` across crates/ and src-tauri/src/.
    let mut rust_sources = Vec::new();
    collect_files_with_exts(root.join("crates"), &["rs"], &mut rust_sources);
    collect_files_with_exts(
        root.join("apps")
            .join("arun-desktop")
            .join("src-tauri")
            .join("src"),
        &["rs"],
        &mut rust_sources,
    );

    for path in &rust_sources {
        if path.components().any(|c| c.as_os_str() == "tests") {
            continue;
        }
        let src = std::fs::read_to_string(path).expect("read rust source");
        let prod = src.split("#[cfg(test)]").next().unwrap_or(&src);
        for (idx, line) in prod.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            assert!(
                !trimmed.contains(".unwrap("),
                "non-test .unwrap() found at {}:{}",
                path.display(),
                idx + 1
            );
            assert!(
                !trimmed.contains("todo!(") && !trimmed.contains("unimplemented!("),
                "placeholder macro found at {}:{}",
                path.display(),
                idx + 1
            );
            assert!(
                !trimmed.contains("LowLevelHooksTimeout") && !trimmed.contains("OutputDebugString"),
                "forbidden Windows API/registry string at {}:{}",
                path.display(),
                idx + 1
            );
            assert!(
                !trimmed.contains("sk-")
                    && !trimmed.contains("AIza")
                    && !trimmed.contains("ghp_")
                    && !trimmed.contains("xoxb-"),
                "hardcoded key-like token found at {}:{}",
                path.display(),
                idx + 1
            );
        }
    }

    // 3. Verify CREATE_NO_WINDOW and TempWavFile Drop cleanup in crates/arun-voice/src/providers.rs
    let providers_src = std::fs::read_to_string(
        root.join("crates")
            .join("arun-voice")
            .join("src")
            .join("providers.rs"),
    )
    .expect("read providers.rs");
    assert!(providers_src.contains("CREATE_NO_WINDOW"));
    assert!(providers_src.contains("cmd.creation_flags(CREATE_NO_WINDOW)"));
    assert!(providers_src.contains("struct TempWavFile"));
    assert!(providers_src.contains("impl Drop for TempWavFile"));
    assert!(providers_src.contains("std::fs::remove_file(&self.0)"));

    // 4. Verify non-activating overlay setup and focusable: false for "voice" window
    let tauri_conf = std::fs::read_to_string(
        root.join("apps")
            .join("arun-desktop")
            .join("src-tauri")
            .join("tauri.conf.json"),
    )
    .expect("read tauri.conf.json");
    let conf_json: serde_json::Value =
        serde_json::from_str(&tauri_conf).expect("parse tauri.conf.json");
    let voice_win = conf_json["app"]["windows"]
        .as_array()
        .expect("windows array")
        .iter()
        .find(|w| w["label"] == "voice")
        .expect("voice window config");
    assert_eq!(voice_win["focusable"], serde_json::Value::Bool(false));
    assert_eq!(voice_win["alwaysOnTop"], serde_json::Value::Bool(true));
    assert_eq!(voice_win["skipTaskbar"], serde_json::Value::Bool(true));
    assert_eq!(voice_win["visible"], serde_json::Value::Bool(false));

    let ime_worker_src = std::fs::read_to_string(
        root.join("apps")
            .join("arun-desktop")
            .join("src-tauri")
            .join("src")
            .join("ime_worker.rs"),
    )
    .expect("read ime_worker.rs");
    assert!(ime_worker_src.contains("configure_non_activating_overlay(voice_hwnd)"));

    let voice_pill_tsx = std::fs::read_to_string(
        root.join("apps")
            .join("arun-desktop")
            .join("src")
            .join("components")
            .join("VoicePill.tsx"),
    )
    .expect("read VoicePill.tsx");
    assert!(voice_pill_tsx.contains("onMouseDown={(event) => event.preventDefault()}"));
}

#[test]
fn temp_wav_file_is_cleaned_up_on_subprocess_error() {
    let dir = temp_dir("temp_wav_cleanup");
    let bin_name = if cfg!(windows) {
        "whisper-cli.exe"
    } else {
        "whisper-cli"
    };
    // Invalid executable triggers Command::output error after TempWavFile::create; Drop must clean up.
    std::fs::write(dir.join(bin_name), b"not-an-executable").expect("write dummy bin");
    std::fs::write(dir.join("ggml-small.bin"), b"dummy-model").expect("write dummy model");

    let prefix = format!("arun_voice_{}_", std::process::id());
    let before_count = std::fs::read_dir(std::env::temp_dir())
        .expect("read temp dir")
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
        .count();

    let whisper = LocalWhisperProvider::new(dir.clone());
    assert!(whisper.is_available());
    let err = whisper
        .transcribe_pcm_16khz(&[0.25f32; 1600], "bn-BD", None)
        .expect_err("invalid dummy executable should return transcription error");
    assert!(matches!(err, VoiceError::Transcription(_)));

    let after_count = std::fs::read_dir(std::env::temp_dir())
        .expect("read temp dir")
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
        .count();
    assert_eq!(
        after_count, before_count,
        "TempWavFile::drop must remove temporary WAV files on error"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cloud_whisper_rejects_plaintext_remote_http_and_allows_https_and_loopback() {
    // Reject plaintext HTTP on remote or spoofed hosts and non-HTTP schemes
    for bad in [
        "",
        "   ",
        "http://api.example.com/v1/audio/transcriptions",
        "http://api.openai.com/v1/audio/transcriptions",
        "http://localhost.evil.com/v1/audio/transcriptions",
        "http://127.0.0.1.evil.com/v1/audio/transcriptions",
        "ftp://api.example.com/audio",
        "https://",
    ] {
        assert!(
            validate_cloud_endpoint(bad).is_err(),
            "expected endpoint '{bad}' to be rejected"
        );
        assert!(!is_loopback_http_url(bad));
        let provider = CloudWhisperProvider::new(bad, "whisper-1");
        assert!(!provider.is_available());
        let err = provider
            .transcribe_pcm_16khz(&[0.1; 1600], "bn-BD", Some("sk-dummy"))
            .expect_err("plaintext remote or invalid endpoint must fail transcription");
        assert!(matches!(err, VoiceError::InvalidConfig(_)));
    }

    // Allow HTTPS remote endpoints and require API key
    let https_url = "https://api.example.com/v1/audio/transcriptions";
    assert!(validate_cloud_endpoint(https_url).is_ok());
    assert!(!is_loopback_http_url(https_url));
    let remote = CloudWhisperProvider::new(https_url, "whisper-large-v3-turbo");
    assert!(remote.is_available());
    assert!(remote.details().requires_api_key);
    let missing_key_err = remote
        .transcribe_pcm_16khz(&[0.1; 1600], "bn-BD", None)
        .expect_err("remote HTTPS endpoint without API key must fail");
    assert!(matches!(
        missing_key_err,
        VoiceError::ProviderUnavailable(_)
    ));

    // Allow plain HTTP strictly on loopback hosts
    for loopback in [
        "http://127.0.0.1:8080/v1/audio/transcriptions",
        "http://localhost:8080/v1/audio/transcriptions",
        "http://[::1]:8000/v1/audio/transcriptions",
    ] {
        assert!(validate_cloud_endpoint(loopback).is_ok());
        assert!(is_loopback_http_url(loopback));
        let local = CloudWhisperProvider::new(loopback, "whisper-1");
        assert!(local.is_available());
        assert!(!local.details().requires_api_key);
    }
}

#[test]
fn password_field_blocks_voice_injection_and_excluded_apps_and_paused_suppress_learning() {
    let dir = temp_dir("privacy_guards");
    let config_path = dir.join("config.json");
    let db_path = dir.join("learning.db");
    let state = AppState::initialize(config_path, Some(&db_path)).expect("init AppState");

    let mut cfg = state.get_config();
    cfg.voice.enabled = true;
    cfg.voice.provider = "web-speech".into();
    cfg.prediction.excluded_apps = vec!["keepassxc.exe".into(), "1password.exe".into()];
    state.update_config(cfg.clone()).expect("update config");

    start_voice_typing(&state, None).expect("start web-speech");

    // 1. Password field blocks process_final_voice_transcript & submit_voice_transcript completely
    {
        let mut ime = state.ime_composition.lock().expect("lock ime");
        ime.is_password_field = true;
        ime.target_process = Some("notepad.exe".into());
    }
    let blocked_proc = process_final_voice_transcript(&state, "গোপনপাসওয়ার্ড");
    assert!(blocked_proc.is_err());

    let blocked_submit = submit_voice_transcript(&state, None, "গোপনপাসওয়ার্ড".into(), true);
    assert!(blocked_submit.is_err());
    assert_eq!(state.voice_runtime.get_status().state, VoiceState::Error);
    assert_eq!(
        state
            .learning_store
            .lock()
            .expect("lock store")
            .word_frequency("গোপনপাসওয়ার্ড")
            .expect("freq"),
        0
    );

    // 2. Excluded app allows voice text injection delta, but suppresses SQLite learning
    {
        let mut ime = state.ime_composition.lock().expect("lock ime");
        ime.is_password_field = false;
        ime.target_process = Some("  KeePassXC.EXE ".into());
    }
    let excluded_outcome =
        process_final_voice_transcript(&state, "ভল্টশব্দ দাঁড়ি").expect("injects in excluded app");
    assert_eq!(excluded_outcome.punctuated_unicode, "ভল্টশব্দ।");
    assert_eq!(excluded_outcome.delta.insert, "ভল্টশব্দ।");
    assert_eq!(
        state
            .learning_store
            .lock()
            .expect("lock store")
            .word_frequency("ভল্টশব্দ")
            .expect("freq"),
        0
    );

    // 3. learning_paused allows voice text injection delta, but suppresses SQLite learning
    {
        let mut ime = state.ime_composition.lock().expect("lock ime");
        ime.target_process = Some("notepad.exe".into());
    }
    state
        .set_learning_paused(true)
        .expect("pause local learning");
    let paused_outcome =
        process_final_voice_transcript(&state, "বিরতিশব্দ দাঁড়ি").expect("injects when paused");
    assert_eq!(paused_outcome.punctuated_unicode, "বিরতিশব্দ।");
    assert_eq!(
        state
            .learning_store
            .lock()
            .expect("lock store")
            .word_frequency("বিরতিশব্দ")
            .expect("freq"),
        0
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runtime_api_key_is_ram_only_and_never_written_to_config_json() {
    let dir = temp_dir("ram_only_key");
    let config_path = dir.join("config.json");
    let state = AppState::initialize(config_path.clone(), None).expect("init AppState");

    let secret = "sk-arun-phase5-ram-only-99887766";
    let pill_with_key = state.voice_runtime.set_api_key(Some(secret.into()));
    assert!(pill_with_key.has_api_key);
    assert_eq!(state.voice_runtime.api_key().as_deref(), Some(secret));

    // Persist voice config with cloud-whisper enabled and remote HTTPS endpoint
    let mut cfg = state.get_config();
    cfg.voice.enabled = true;
    cfg.voice.provider = "cloud-whisper".into();
    cfg.voice.cloud_endpoint = "https://api.example.com/v1/audio/transcriptions".into();
    cfg.voice.cloud_model = "whisper-large-v3-turbo".into();
    state.update_config(cfg).expect("persist config");

    // Verify config.json on disk never contains the secret or any api_key field
    let raw_disk = std::fs::read_to_string(&config_path).expect("read config.json");
    assert!(!raw_disk.contains(secret));
    assert!(!raw_disk.contains("api_key"));

    // Reloading config from disk also never restores any API key
    let reloaded = ConfigStore::load_or_default(&config_path).expect("reload config");
    let reloaded_json = serde_json::to_string(&reloaded).expect("serialize reloaded config");
    assert!(!reloaded_json.contains(secret));
    assert!(!reloaded_json.contains("api_key"));

    // Also verify remote Cloud Whisper refuses to start if API key is cleared
    let cleared = state.voice_runtime.set_api_key(None);
    assert!(!cleared.has_api_key);
    let err = start_voice_typing(&state, None).expect_err("missing API key must fail pre-check");
    assert!(err.contains("API key"));

    let _ = std::fs::remove_dir_all(&dir);
}
