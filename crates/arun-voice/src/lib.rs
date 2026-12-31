//! Voice capture, spoken commands, VAD, and pluggable speech-to-text for অরুণ : ARUN.

pub mod audio;
pub mod commands;
pub mod controller;
pub mod engine;
pub mod error;
pub mod provider;
pub mod providers;
pub mod vad;
pub mod web_speech_browser;
pub mod whisper_models;

pub use audio::{
    encode_wav_pcm16_16khz, list_audio_input_devices, resample_mono_16khz, AudioCaptureStream,
    AudioDeviceInfo, TARGET_SAMPLE_RATE_HZ,
};
pub use commands::{apply_spoken_punctuation, parse_spoken_command, SpokenCommand};
pub use controller::VoiceController;
pub use engine::VoiceCaptureSession;
pub use error::VoiceError;
pub use provider::{SttProvider, SttProviderDetails, SttProviderInfo};
pub use providers::{
    is_loopback_http_url, validate_cloud_endpoint, CloudWhisperProvider, LocalWhisperProvider,
    SherpaOnnxProvider, WebSpeechBridgeProvider,
};
pub use vad::{frame_rms, VadConfig, VadStepResult, VoiceActivityDetector};
pub use web_speech_browser::{
    detect_installed_browsers, launch_browser_for_web_speech,
    launch_browser_for_web_speech_managed, resolve_browser_choice, DetectedBrowser,
    LaunchedWebSpeechBrowser, WEB_SPEECH_BRIDGE_WINDOW_TITLE,
};
pub use whisper_models::{
    delete_whisper_model, download_and_install_whisper_runtime, download_whisper_model,
    extract_whisper_runtime_zip, find_catalog_model, inspect_whisper_inventory,
    WhisperDownloadProgress, WhisperInventory, WhisperModelSpec, WhisperModelStatus,
    WHISPER_MODEL_CATALOG,
};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-voice"
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{mpsc, Arc};

    use arun_core::{VoiceConfig, VoiceState};

    use super::*;

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "arun_voice_test_{name}_{}_{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    struct MockProvider {
        info: SttProviderInfo,
        available: bool,
    }

    impl SttProvider for MockProvider {
        fn info(&self) -> &SttProviderInfo {
            &self.info
        }

        fn is_available(&self) -> bool {
            self.available
        }
    }

    fn mock_provider(id: &str, available: bool) -> Arc<dyn SttProvider> {
        Arc::new(MockProvider {
            info: SttProviderInfo {
                id: id.into(),
                name: format!("Mock ({id})"),
                is_offline: true,
                supports_bangla: true,
                supports_english: true,
            },
            available,
        })
    }

    #[test]
    fn spoken_commands_normalize_nfc_and_nukta_variants() {
        // NFC precomposed র + ় (U+09DC)
        assert_eq!(parse_spoken_command("দাঁ\u{09DC}ি"), Some("।"));
        // NFD decomposed ড + ় (U+09A1 U+09BC)
        assert_eq!(parse_spoken_command("দাঁ\u{09A1}\u{09BC}ি"), Some("।"));
        assert_eq!(parse_spoken_command("  দাঁড়ি  "), Some("।"));

        assert_eq!(parse_spoken_command("কমা"), Some(","));
        assert_eq!(parse_spoken_command("প্রশ্নবোধক"), Some("?"));
        assert_eq!(parse_spoken_command("নতুন লাইন"), Some("\n"));
        assert_eq!(parse_spoken_command("অজানা"), None);
    }

    #[test]
    fn apply_spoken_punctuation_handles_standalone_inline_nukta_and_disabled() {
        // Standalone commands
        assert_eq!(apply_spoken_punctuation("দাঁড়ি", true), "।");
        assert_eq!(
            apply_spoken_punctuation("  দাঁ\u{09A1}\u{09BC}ি  ", true),
            "।"
        );
        assert_eq!(apply_spoken_punctuation("কমা", true), ",");
        assert_eq!(apply_spoken_punctuation("প্রশ্নবোধক", true), "?");
        assert_eq!(apply_spoken_punctuation("নতুন লাইন", true), "\n");

        // Inline and trailing commands in longer Bangla dictation
        assert_eq!(
            apply_spoken_punctuation("আমি ভাত খাই দাঁড়ি", true),
            "আমি ভাত খাই।"
        );
        assert_eq!(
            apply_spoken_punctuation("আমি ভাত খাই দাঁ\u{09A1}\u{09BC}ি তুমি কি খাবে প্রশ্নবোধক", true),
            "আমি ভাত খাই। তুমি কি খাবে?"
        );
        assert_eq!(
            apply_spoken_punctuation("এক কমা দুই কমা তিন দাঁড়ি", true),
            "এক, দুই, তিন।"
        );
        assert_eq!(
            apply_spoken_punctuation("প্রথম লাইন নতুন লাইন দ্বিতীয় লাইন", true),
            "প্রথম লাইন\nদ্বিত\u{09C0}\u{09DF} লাইন"
        );
        assert_eq!(
            apply_spoken_punctuation("প্রথম লাইন দাঁড়ি নতুন লাইন দ্বিতীয় লাইন", true),
            "প্রথম লাইন।\nদ্বিত\u{09C0}\u{09DF} লাইন"
        );
        assert_eq!(apply_spoken_punctuation("  নতুন   লাইন   শুরু ", true), "\nশুরু");

        // Disabled mode leaves text untouched
        assert_eq!(
            apply_spoken_punctuation("আমি ভাত খাই দাঁড়ি", false),
            "আমি ভাত খাই দাঁড়ি"
        );
    }

    #[test]
    fn voice_controller_enforces_config_provider_and_state_transitions() {
        let mut controller = VoiceController::default();
        assert_eq!(controller.state(), VoiceState::Idle);
        assert_eq!(controller.start_listening(), Err(VoiceError::Disabled));

        controller.update_config(VoiceConfig {
            enabled: true,
            provider: "local-whisper".into(),
            ..VoiceConfig::default()
        });
        assert_eq!(
            controller.start_listening(),
            Err(VoiceError::ProviderUnavailable("local-whisper".into()))
        );

        controller
            .register_provider(mock_provider("local-whisper", false))
            .unwrap();
        assert!(!controller.has_available_provider());
        assert_eq!(
            controller.start_listening(),
            Err(VoiceError::ProviderUnavailable("local-whisper".into()))
        );

        controller
            .register_provider(mock_provider("local-whisper", true))
            .unwrap();
        assert!(controller.has_available_provider());
        assert_eq!(
            controller.active_provider_info().unwrap().id,
            "local-whisper"
        );

        assert_eq!(controller.start_listening(), Ok(VoiceState::Listening));
        assert_eq!(
            controller.start_listening(),
            Err(VoiceError::InvalidStateTransition {
                from: VoiceState::Listening,
                to: VoiceState::Listening,
            })
        );

        assert_eq!(controller.stop_listening(), Ok(VoiceState::Idle));
        assert_eq!(
            controller.stop_listening(),
            Err(VoiceError::InvalidStateTransition {
                from: VoiceState::Idle,
                to: VoiceState::Idle,
            })
        );

        assert_eq!(controller.start_listening(), Ok(VoiceState::Listening));
        controller.reset();
        assert_eq!(controller.state(), VoiceState::Idle);
    }

    #[test]
    fn resampler_downmixes_stereo_and_resamples_to_16khz() {
        // 48 kHz stereo -> 16 kHz mono: 480 frames (960 interleaved samples) -> 160 mono samples
        let mut stereo_48k = Vec::with_capacity(480 * 2);
        for _ in 0..480 {
            stereo_48k.push(0.5);
            stereo_48k.push(-0.1);
        }
        let mono_16k = resample_mono_16khz(&stereo_48k, 48_000, 2);
        assert_eq!(mono_16k.len(), 160);
        for &s in &mono_16k {
            assert!((s - 0.2).abs() < 1e-4);
        }

        // 44.1 kHz mono -> 16 kHz mono
        let mono_44k = vec![0.25f32; 44_100];
        let resampled_16k = resample_mono_16khz(&mono_44k, 44_100, 1);
        assert_eq!(resampled_16k.len(), 16_000);

        // Passthrough at 16 kHz mono
        let passthrough = resample_mono_16khz(&[0.1, -0.2, 0.3], 16_000, 1);
        assert_eq!(passthrough, vec![0.1, -0.2, 0.3]);

        // Edge cases
        assert!(resample_mono_16khz(&[], 48_000, 1).is_empty());
        assert!(resample_mono_16khz(&[0.1], 0, 1).is_empty());
        assert!(resample_mono_16khz(&[0.1], 16_000, 0).is_empty());
    }

    #[test]
    fn wav_encoder_produces_valid_riff_wave_pcm16_16khz_header() {
        let samples = vec![0.0f32, 0.5, -0.5, 1.0, -1.0];
        let wav = encode_wav_pcm16_16khz(&samples);
        assert_eq!(wav.len(), 44 + samples.len() * 2);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 36 + 10);
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u32::from_le_bytes(wav[16..20].try_into().unwrap()), 16); // PCM
        assert_eq!(u16::from_le_bytes(wav[20..22].try_into().unwrap()), 1); // PCM format
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1); // mono
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000); // sample rate
        assert_eq!(u32::from_le_bytes(wav[28..32].try_into().unwrap()), 32_000); // byte rate
        assert_eq!(u16::from_le_bytes(wav[32..34].try_into().unwrap()), 2); // block align
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16); // bits per sample
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 10);

        let s0 = i16::from_le_bytes(wav[44..46].try_into().unwrap());
        let s3 = i16::from_le_bytes(wav[50..52].try_into().unwrap());
        let s4 = i16::from_le_bytes(wav[52..54].try_into().unwrap());
        assert_eq!(s0, 0);
        assert_eq!(s3, i16::MAX);
        assert_eq!(s4, i16::MIN);
    }

    #[test]
    fn vad_handles_onset_hangover_max_utterance_and_ptt_flush() {
        let mut vad = VoiceActivityDetector::new(VadConfig {
            sample_rate: 16_000,
            silence_timeout_ms: 200,
            max_utterance_ms: 500,
            min_speech_rms: 0.02,
            speech_multiplier: 2.5,
            noise_alpha: 0.05,
            pre_roll_ms: 50,
        });

        assert!(vad.flush().is_none());

        // 100ms silence (1600 samples): stays idle, populates 50ms pre-roll, no utterance
        let quiet = vec![0.001f32; 1600];
        let step_q = vad.push_frame(&quiet);
        assert!(!step_q.speech_active);
        assert!(step_q.completed_utterance.is_none());
        assert!(!vad.in_speech());

        // 100ms speech (RMS = 0.25): speech onset
        let loud = vec![0.25f32; 1600];
        let step_s = vad.push_frame(&loud);
        assert!(step_s.speech_active);
        assert!(step_s.level > 0.2);
        assert!(step_s.completed_utterance.is_none());
        assert!(vad.in_speech());

        // 100ms silence (< 200ms hangover): still open
        let step_h1 = vad.push_frame(&quiet);
        assert!(!step_h1.speech_active);
        assert!(step_h1.completed_utterance.is_none());
        assert!(vad.in_speech());

        // Another 100ms silence (total 200ms hangover): finalizes utterance!
        let step_h2 = vad.push_frame(&quiet);
        let completed = step_h2.completed_utterance.expect("hangover completes");
        assert!(!vad.in_speech());
        // Pre-roll (50ms = 800) + speech (1600) + silence (3200) = 5600 samples
        assert_eq!(completed.len(), 5600);

        // Push-to-Talk flush mid-speech
        let step_ptt = vad.push_frame(&loud);
        assert!(step_ptt.completed_utterance.is_none());
        assert!(vad.in_speech());
        let flushed = vad.flush().expect("flush returns buffered utterance");
        assert_eq!(flushed.len(), 1600);
        assert!(!vad.in_speech());
        assert!(vad.flush().is_none());

        // Max utterance safety split at 500ms (8000 samples)
        for _ in 0..4 {
            let s = vad.push_frame(&loud);
            assert!(s.completed_utterance.is_none());
        }
        let s5 = vad.push_frame(&loud);
        let split = s5
            .completed_utterance
            .expect("max_utterance_ms triggers split");
        assert_eq!(split.len(), 8000);
        assert!(!vad.in_speech());
    }

    #[test]
    fn cloud_whisper_validates_https_and_loopback_urls() {
        assert!(validate_cloud_endpoint("https://api.openai.com/v1/audio/transcriptions").is_ok());
        assert!(validate_cloud_endpoint("http://localhost:8080/v1/audio/transcriptions").is_ok());
        assert!(validate_cloud_endpoint("http://127.0.0.1:9000/transcribe").is_ok());
        assert!(validate_cloud_endpoint("http://[::1]:8000/v1/audio/transcriptions").is_ok());

        // Reject plain HTTP on remote or spoofed hosts
        assert!(validate_cloud_endpoint("").is_err());
        assert!(validate_cloud_endpoint("http://api.openai.com/v1/audio/transcriptions").is_err());
        assert!(validate_cloud_endpoint("http://localhost.evil.com/v1").is_err());
        assert!(validate_cloud_endpoint("ftp://example.com/audio").is_err());

        let remote = CloudWhisperProvider::new(
            "https://api.openai.com/v1/audio/transcriptions",
            "whisper-1",
        );
        assert!(remote.is_available());
        assert!(remote.details().requires_api_key);
        // Without API key, remote HTTPS transcription refuses cleanly
        let err = remote
            .transcribe_pcm_16khz(&[0.1; 1600], "bn-BD", None)
            .unwrap_err();
        assert!(matches!(err, VoiceError::ProviderUnavailable(_)));

        let local =
            CloudWhisperProvider::new("http://127.0.0.1:8080/v1/audio/transcriptions", "whisper-1");
        assert!(local.is_available());
        assert!(!local.details().requires_api_key);
    }

    #[test]
    fn local_whisper_and_sherpa_availability_checks_inspect_models_dir() {
        let dir_whisper = temp_dir("local_whisper");
        let whisper = LocalWhisperProvider::new(dir_whisper.clone());
        assert!(!whisper.is_available());
        assert!(!whisper.details().model_ready);
        assert!(whisper.details().requires_audio_capture);
        assert!(!whisper.details().requires_api_key);

        let bin_name = if cfg!(windows) {
            "whisper-cli.exe"
        } else {
            "whisper-cli"
        };
        std::fs::write(dir_whisper.join(bin_name), b"").unwrap();
        assert!(!whisper.is_available());

        std::fs::write(dir_whisper.join("ggml-small.bin"), b"").unwrap();
        assert!(whisper.is_available());
        assert!(whisper.details().model_ready);

        let dir_sherpa = temp_dir("sherpa_onnx");
        let sherpa = SherpaOnnxProvider::new(dir_sherpa.clone());
        assert!(!sherpa.is_available());
        assert!(!sherpa.details().model_ready);

        let sherpa_bin = if cfg!(windows) {
            "sherpa-onnx-offline.exe"
        } else {
            "sherpa-onnx-offline"
        };
        std::fs::write(dir_sherpa.join(sherpa_bin), b"").unwrap();
        assert!(!sherpa.is_available());

        let bundle_dir = dir_sherpa.join("sherpa-onnx-bn");
        std::fs::create_dir_all(&bundle_dir).unwrap();
        std::fs::write(bundle_dir.join("tokens.txt"), b"a 0\n").unwrap();
        std::fs::write(bundle_dir.join("model.onnx"), b"").unwrap();
        assert!(sherpa.is_available());
        assert!(sherpa.details().model_ready);

        let _ = std::fs::remove_dir_all(&dir_whisper);
        let _ = std::fs::remove_dir_all(&dir_sherpa);
    }

    #[test]
    fn voice_controller_registers_all_four_providers_and_session_guards_work() {
        let mut controller = VoiceController::new(VoiceConfig {
            enabled: true,
            provider: "web-speech".into(),
            ..VoiceConfig::default()
        });
        controller
            .register_provider(Arc::new(WebSpeechBridgeProvider::new()))
            .unwrap();
        controller
            .register_provider(Arc::new(LocalWhisperProvider::default()))
            .unwrap();
        controller
            .register_provider(Arc::new(SherpaOnnxProvider::default()))
            .unwrap();
        controller
            .register_provider(Arc::new(CloudWhisperProvider::default()))
            .unwrap();

        let summaries = controller.provider_summaries();
        assert_eq!(summaries.len(), 4);
        assert!(controller.has_available_provider());
        assert_eq!(controller.active_provider_info().unwrap().id, "web-speech");

        // WebSpeechBridgeProvider must not start native audio capture
        let (tx, _rx) = mpsc::channel();
        let web_err = VoiceCaptureSession::start(
            controller.config().clone(),
            controller.active_provider().unwrap(),
            None,
            tx.clone(),
        )
        .unwrap_err();
        assert!(matches!(web_err, VoiceError::InvalidProvider(_)));

        // Disabled config must reject capture start
        let disabled_cfg = VoiceConfig {
            enabled: false,
            provider: "local-whisper".into(),
            ..VoiceConfig::default()
        };
        let dis_err = VoiceCaptureSession::start(
            disabled_cfg,
            controller.provider("local-whisper").unwrap(),
            None,
            tx,
        )
        .unwrap_err();
        assert_eq!(dis_err, VoiceError::Disabled);

        // list_audio_input_devices never panics regardless of host audio hardware
        let _ = list_audio_input_devices();
    }

    #[test]
    fn resampler_rescues_antiphase_stereo_and_default_vad_detects_quiet_speech() {
        // Anti-phase 16 kHz stereo (L = +sin, R = -sin) would cancel under naive (L+R)/2
        let mut antiphase = Vec::with_capacity(640 * 2);
        for i in 0..640 {
            let v = ((i as f32) * 0.15).sin() * 0.25;
            antiphase.push(v);
            antiphase.push(-v);
        }
        let rescued = resample_mono_16khz(&antiphase, 16_000, 2);
        assert_eq!(rescued.len(), 640);
        let peak = rescued.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()));
        assert!(
            peak > 0.20,
            "expected anti-phase rescue peak > 0.20, got {peak}"
        );

        // Default VAD detects quiet speech (RMS = 0.005) and sustains across softer syllables (RMS = 0.003)
        let mut vad = VoiceActivityDetector::default();
        let quiet_speech = vec![0.005f32; 1_600];
        let step_onset = vad.push_frame(&quiet_speech);
        assert!(step_onset.speech_active);
        assert!(vad.in_speech());

        let soft_syllable = vec![0.003f32; 1_600];
        let step_sustain = vad.push_frame(&soft_syllable);
        assert!(step_sustain.speech_active);
        assert!(vad.in_speech());
    }
}
