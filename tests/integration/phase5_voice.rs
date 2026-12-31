//! Cross-crate Phase 5 integration tests for Bangla & English Voice Typing:
//! `resample_mono_16khz` -> `encode_wav_pcm16_16khz` -> `VoiceActivityDetector`
//! -> `apply_spoken_punctuation` -> `AppState` / `VoiceRuntime` -> `build_delta_plan` + `LearningStore`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_core::{unicode_to_bijoy, OutputEncoding, TypingLanguage, VoiceState};
use arun_runtime::state::AppState;
use arun_runtime::voice_runtime::{
    decide_voice_hotkey, list_voice_providers, process_final_voice_transcript, start_voice_typing,
    stop_voice_typing, submit_voice_transcript, toggle_voice_typing, VoiceHotkeyDecision,
};
use arun_hook::{
    build_delta_plan, HookFilterOutcome, HookFilterState, HotkeyAction, HotkeyBinding, HotkeySet,
    InjectedEvent, KeyEvent, ARUN_INJECTED_TAG,
};
use arun_predict::{LearningStore, NextWordPredictor, PredictionContext, PrivacyGuard};
use arun_voice::{
    apply_spoken_punctuation, encode_wav_pcm16_16khz, resample_mono_16khz, CloudWhisperProvider,
    LocalWhisperProvider, SherpaOnnxProvider, SttProvider, VadConfig, VoiceActivityDetector,
    WebSpeechBridgeProvider,
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arun_phase5_it_{label}_{}_{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn audio_resample_wav_encoding_vad_and_spoken_punctuation_pipeline() {
    // 1. Stereo 48 kHz -> Mono 16 kHz resampling (480 stereo frames = 960 samples -> 160 samples = 10 ms)
    let mut stereo_48k = Vec::with_capacity(480 * 2);
    for _ in 0..480 {
        stereo_48k.push(0.4);
        stereo_48k.push(0.0);
    }
    let mono_16k = resample_mono_16khz(&stereo_48k, 48_000, 2);
    assert_eq!(mono_16k.len(), 160);
    for &sample in &mono_16k {
        assert!((sample - 0.2).abs() < 1e-4);
    }

    // 2. Encode mono 16 kHz PCM16 RIFF/WAVE and verify header fields
    let wav = encode_wav_pcm16_16khz(&mono_16k);
    assert_eq!(wav.len(), 44 + mono_16k.len() * 2);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 1);
    assert_eq!(
        u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]),
        16_000
    );
    assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 16);

    // 3. VAD lifecycle: onset, speech activity, silence hangover, max-utterance cap, and PTT flush
    let mut vad = VoiceActivityDetector::new(VadConfig {
        sample_rate: 16_000,
        silence_timeout_ms: 200,
        max_utterance_ms: 500,
        min_speech_rms: 0.02,
        speech_multiplier: 2.5,
        noise_alpha: 0.05,
        pre_roll_ms: 50,
    });

    let quiet = vec![0.001f32; 1600]; // 100 ms
    let loud = vec![0.25f32; 1600]; // 100 ms

    let q_step = vad.push_frame(&quiet);
    assert!(!q_step.speech_active);
    assert!(q_step.completed_utterance.is_none());

    let onset = vad.push_frame(&loud);
    assert!(onset.speech_active);
    assert!(vad.in_speech());
    assert!(onset.completed_utterance.is_none());

    // 100 ms silence < 200 ms hangover: utterance stays open
    let h1 = vad.push_frame(&quiet);
    assert!(vad.in_speech());
    assert!(h1.completed_utterance.is_none());

    // 200 ms total silence: completes utterance (50 ms pre-roll + 100 ms speech + 200 ms silence = 5600 samples)
    let h2 = vad.push_frame(&quiet);
    let completed = h2
        .completed_utterance
        .expect("silence hangover finalizes utterance");
    assert_eq!(completed.len(), 5600);
    assert!(!vad.in_speech());

    // Verify completed utterance encodes cleanly to WAV
    let completed_wav = encode_wav_pcm16_16khz(&completed);
    assert_eq!(completed_wav.len(), 44 + 5600 * 2);

    // Max-utterance timeout splits continuous speech at 500 ms (8000 samples)
    for _ in 0..4 {
        assert!(vad.push_frame(&loud).completed_utterance.is_none());
    }
    let max_split = vad
        .push_frame(&loud)
        .completed_utterance
        .expect("max_utterance_ms forces split");
    assert_eq!(max_split.len(), 8000);
    assert!(!vad.in_speech());

    // Push-to-Talk flush mid-utterance
    assert!(vad.push_frame(&loud).completed_utterance.is_none());
    assert!(vad.in_speech());
    let flushed = vad.flush().expect("PTT flush returns active speech");
    assert_eq!(flushed.len(), 1600);
    assert!(!vad.in_speech());

    // 4. Spoken Bangla punctuation (standalone + inline + nukta variants)
    assert_eq!(apply_spoken_punctuation("দাঁ\u{09DC}ি", true), "।");
    assert_eq!(apply_spoken_punctuation("দাঁ\u{09A1}\u{09BC}ি", true), "।");
    assert_eq!(apply_spoken_punctuation("কমা", true), ",");
    assert_eq!(apply_spoken_punctuation("প্রশ্নবোধক", true), "?");
    assert_eq!(apply_spoken_punctuation("নতুন লাইন", true), "\n");
    assert_eq!(
        apply_spoken_punctuation(
            "আমি বাংলায় কথা বলি কমা তুমি কেমন আছ প্রশ্নবোধক নতুন লাইন ধন্যবাদ দাঁ\u{09A1}\u{09BC}ি",
            true
        ),
        "আমি বাংলা\u{09DF} কথা বলি, তুমি কেমন আছ?\nধন্যবাদ।"
    );
    assert_eq!(
        apply_spoken_punctuation("আমি বাংলায় কথা বলি দাঁড়ি", false),
        "আমি বাংলায় কথা বলি দাঁড়ি"
    );
}

#[test]
fn app_state_voice_runtime_hotkey_composition_commit_encoding_sendinput_and_learning() {
    let dir = temp_dir("runtime_pipeline");
    let config_path = dir.join("config.json");
    let db_path = dir.join("learning.db");
    let state = std::sync::Arc::new(
        AppState::initialize(config_path, Some(&db_path)).expect("init AppState"),
    );

    let mut cfg = state.get_config();
    cfg.voice.enabled = true;
    cfg.voice.provider = "web-speech".into();
    cfg.voice.spoken_punctuation = true;
    cfg.voice.push_to_talk = true;
    state.update_config(cfg.clone()).expect("update config");

    // 1. HookFilterState intercepts Ctrl+Shift+V on both key_down and key_up for Push-to-Talk
    let filter = HookFilterState::new(true, true, true);
    let voice_binding = HotkeyBinding::parse(&cfg.shortcuts.voice_typing).expect("parse hotkey");
    filter.set_hotkeys(&HotkeySet {
        voice_typing: Some(voice_binding),
        ..HotkeySet::default()
    });
    let press_v = KeyEvent {
        vk_code: voice_binding.vk_code,
        ctrl: voice_binding.ctrl,
        shift: voice_binding.shift,
        alt: voice_binding.alt,
        win: voice_binding.win,
        key_down: true,
        ..KeyEvent::default()
    };
    let release_v = KeyEvent {
        key_down: false,
        ..press_v
    };

    assert_eq!(
        filter.evaluate_key(&press_v),
        HookFilterOutcome::SwallowHotkey {
            action: HotkeyAction::VoiceTyping,
            key_down: true,
        }
    );
    assert_eq!(
        decide_voice_hotkey(true, true, state.get_typing_status().voice_state),
        VoiceHotkeyDecision::Start
    );
    let started = start_voice_typing(&state).expect("start web-speech");
    assert_eq!(started.state, VoiceState::Listening);

    // Key repeat while Listening in Push-to-Talk is a NoOp
    assert_eq!(
        decide_voice_hotkey(true, true, state.get_typing_status().voice_state),
        VoiceHotkeyDecision::NoOp
    );

    // Releasing V produces SwallowHotkey(key_down=false) -> StopAndFlush
    assert_eq!(
        filter.evaluate_key(&release_v),
        HookFilterOutcome::SwallowHotkey {
            action: HotkeyAction::VoiceTyping,
            key_down: false,
        }
    );
    assert_eq!(
        decide_voice_hotkey(true, false, state.get_typing_status().voice_state),
        VoiceHotkeyDecision::StopAndFlush
    );
    let stopped = stop_voice_typing(&state).expect("stop voice typing");
    assert_eq!(stopped.state, VoiceState::Idle);

    // Toggle mode transitions Start -> StopAndFlush on consecutive key_down events
    assert_eq!(
        decide_voice_hotkey(false, true, VoiceState::Idle),
        VoiceHotkeyDecision::Start
    );
    assert_eq!(
        decide_voice_hotkey(false, true, VoiceState::Listening),
        VoiceHotkeyDecision::StopAndFlush
    );
    assert_eq!(
        decide_voice_hotkey(false, false, VoiceState::Listening),
        VoiceHotkeyDecision::NoOp
    );

    // 2. Restart via toggle_voice_typing and submit interim + final transcript with active phonetic composition
    let active = toggle_voice_typing(&state).expect("toggle on");
    assert_eq!(active.state, VoiceState::Listening);

    let interim =
        submit_voice_transcript(&state, "আমার সোনার".into(), false).expect("submit interim");
    assert_eq!(interim.interim_text, "আমার সোনার");

    // Seed active phonetic composition ("am" -> "আম") before finalized voice transcript arrives
    {
        let mut ime = state.ime_composition.lock().expect("lock ime");
        let mut phonetic = state.phonetic.lock().expect("lock phonetic");
        let mut layout = state.layout_engine.lock().expect("lock layout");
        let learning = state.learning_store.lock().expect("lock learning");
        let mut predictor = state.predictor.lock().expect("lock predictor");
        let status = state.get_typing_status();
        ime.target_process = Some("notepad.exe".into());
        for vk in [0x41u32, 0x4D] {
            let _ = ime.process_key(
                &KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..KeyEvent::default()
                },
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
        }
        assert!(!phonetic.raw_buffer().is_empty());
    }

    // Submit finalized Bangla voice transcript with spoken punctuation
    let final_pill = submit_voice_transcript(&state, "অরুণস্বপ্ন কমা অরুণআলো দাঁড়ি".into(), true)
        .expect("submit final transcript");
    assert_eq!(final_pill.interim_text, "");
    assert_eq!(final_pill.final_text, "অরুণস্বপ্ন, অরুণআলো।");

    // Active phonetic composition must have been committed/reset before voice injection
    assert!(state
        .phonetic
        .lock()
        .expect("lock phonetic")
        .raw_buffer()
        .is_empty());

    // Process direct outcome to inspect SendInput plan + ARUN_INJECTED_TAG + LearningStore persistence
    let outcome = process_final_voice_transcript(&state, "অরুণস্বপ্ন অরুণগৌরব")
        .expect("process_final_voice_transcript");
    assert_eq!(outcome.punctuated_unicode, "অরুণস্বপ্ন অরুণগৌরব");
    assert_eq!(outcome.delta.backspaces, 0);
    assert_eq!(outcome.delta.insert, "অরুণস্বপ্ন অরুণগৌরব");

    let plan = build_delta_plan(&outcome.delta);
    let expected_units: Vec<u16> = outcome.delta.insert.encode_utf16().collect();
    assert_eq!(plan.len(), expected_units.len() * 2);
    for ev in &plan {
        match *ev {
            InjectedEvent::UnicodeUnit { extra_info, .. }
            | InjectedEvent::VirtualKey { extra_info, .. } => {
                assert_eq!(extra_info, ARUN_INJECTED_TAG);
            }
        }
    }

    // Verify LearningStore & NextWordPredictor learned the dictated Bangla sequence
    {
        let learning = state.learning_store.lock().expect("lock learning");
        let predictor = state.predictor.lock().expect("lock predictor");
        assert!(learning.word_frequency("অরুণস্বপ্ন").expect("freq") >= 2);
        assert!(learning.word_frequency("অরুণগৌরব").expect("freq") >= 1);

        let guard = PrivacyGuard::default();
        let next = predictor.predict(
            &PredictionContext {
                prev2: None,
                prev1: Some("অরুণস্বপ্ন"),
                prefix: "",
            },
            Some(&learning),
            &guard,
            false,
            Some("notepad.exe"),
            5,
        );
        assert!(
            next.iter().any(|item| item.word == "অরুণগৌরব"),
            "expected NextWordPredictor to rank learned voice bigram 'অরুণস্বপ্ন -> অরুণগৌরব', got {next:?}"
        );
    }

    // 3. Switch to BijoyAnsi output encoding and verify Bijoy conversion
    let bijoy_status = state.toggle_output_encoding();
    assert_eq!(bijoy_status.output_encoding, OutputEncoding::BijoyAnsi);
    assert_eq!(state.get_typing_status().language, TypingLanguage::Bangla);
    let bijoy_outcome = process_final_voice_transcript(&state, "বাংলা কমা অরুণ দাঁ\u{09A1}\u{09BC}ি")
        .expect("bijoy voice outcome");
    assert_eq!(bijoy_outcome.punctuated_unicode, "বাংলা, অরুণ।");
    assert_eq!(bijoy_outcome.encoded_output, unicode_to_bijoy("বাংলা, অরুণ।"));
    assert_eq!(bijoy_outcome.delta.insert, bijoy_outcome.encoded_output);

    drop(state);
    // Re-open SQLite file directly to confirm durability across AppState lifecycle
    let reopened = LearningStore::open_file(&db_path).expect("reopen learning db");
    assert!(reopened.word_frequency("অরুণস্বপ্ন").expect("freq") >= 2);
    let _ = NextWordPredictor::new();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn provider_registry_and_mock_model_availability_checks() {
    let dir = temp_dir("providers");
    let state = AppState::initialize(dir.join("config.json"), None).expect("init AppState");

    let summaries = list_voice_providers(&state);
    assert_eq!(summaries.len(), 4);

    let web = summaries
        .iter()
        .find(|p| p.id == "web-speech")
        .expect("web-speech summary");
    assert!(!web.is_offline);
    assert!(web.available);
    assert!(!web.requires_audio_capture);
    assert!(!web.requires_api_key);
    assert!(web.supports_bangla && web.supports_english);

    // WebSpeechBridgeProvider stays available standalone
    let web_provider = WebSpeechBridgeProvider::new();
    assert!(web_provider.is_available());
    assert!(!web_provider.details().requires_audio_capture);

    // LocalWhisperProvider requires both whisper-cli(.exe) and ggml-*.bin
    let whisper_dir = dir.join("whisper");
    std::fs::create_dir_all(&whisper_dir).expect("mkdir whisper");
    let whisper = LocalWhisperProvider::new(whisper_dir.clone());
    assert!(!whisper.is_available());
    assert!(!whisper.details().model_ready);

    let whisper_bin = if cfg!(windows) {
        "whisper-cli.exe"
    } else {
        "whisper-cli"
    };
    std::fs::write(whisper_dir.join(whisper_bin), b"").expect("write mock whisper bin");
    assert!(!whisper.is_available());
    std::fs::write(whisper_dir.join("ggml-small.bin"), b"").expect("write mock ggml model");
    assert!(whisper.is_available());
    assert!(whisper.details().model_ready);
    assert!(whisper.details().requires_audio_capture);
    assert!(!whisper.details().requires_api_key);

    // SherpaOnnxProvider requires sherpa-onnx-offline(.exe) + tokens.txt + *.onnx
    let sherpa_dir = dir.join("sherpa");
    std::fs::create_dir_all(&sherpa_dir).expect("mkdir sherpa");
    let sherpa = SherpaOnnxProvider::new(sherpa_dir.clone());
    assert!(!sherpa.is_available());
    assert!(!sherpa.details().model_ready);

    let sherpa_bin = if cfg!(windows) {
        "sherpa-onnx-offline.exe"
    } else {
        "sherpa-onnx-offline"
    };
    std::fs::write(sherpa_dir.join(sherpa_bin), b"").expect("write mock sherpa bin");
    assert!(!sherpa.is_available());

    let bundle_dir = sherpa_dir.join("sherpa-onnx-bn-transducer");
    std::fs::create_dir_all(&bundle_dir).expect("mkdir bundle");
    std::fs::write(bundle_dir.join("tokens.txt"), b"<blk> 0\n").expect("write tokens.txt");
    std::fs::write(bundle_dir.join("encoder.onnx"), b"").expect("write encoder.onnx");
    std::fs::write(bundle_dir.join("decoder.onnx"), b"").expect("write decoder.onnx");
    std::fs::write(bundle_dir.join("joiner.onnx"), b"").expect("write joiner.onnx");
    assert!(sherpa.is_available());
    assert!(sherpa.details().model_ready);
    assert!(sherpa.details().requires_audio_capture);

    // CloudWhisperProvider availability tracks endpoint validity
    let cloud_empty = CloudWhisperProvider::default();
    assert!(!cloud_empty.is_available());

    let cloud_https = CloudWhisperProvider::new(
        "https://api.openai.com/v1/audio/transcriptions",
        "whisper-large-v3-turbo",
    );
    assert!(cloud_https.is_available());
    assert!(cloud_https.details().requires_api_key);

    let cloud_loopback =
        CloudWhisperProvider::new("http://127.0.0.1:8080/v1/audio/transcriptions", "whisper-1");
    assert!(cloud_loopback.is_available());
    assert!(!cloud_loopback.details().requires_api_key);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn voice_reset_clears_transcripts_on_stop_start_error_and_config_changes() {
    use arun_runtime::voice_runtime::{dismiss_voice_error, report_voice_error};

    let dir = temp_dir("reset_and_config");
    let state = std::sync::Arc::new(
        AppState::initialize(dir.join("config.json"), None).expect("init AppState"),
    );

    let mut cfg = state.get_config();
    cfg.voice.enabled = true;
    cfg.voice.provider = "web-speech".into();
    state.update_config(cfg.clone()).expect("update config");

    start_voice_typing(&state).expect("start");
    let final_pill = submit_voice_transcript(&state, "বাংলা কমা অরুণ".into(), true)
        .expect("submit final");
    assert_eq!(final_pill.final_text, "বাংলা, অরুণ");

    // 1. stop_voice_typing clears interim_text and final_text
    let stopped = stop_voice_typing(&state).expect("stop");
    assert_eq!(stopped.state, VoiceState::Idle);
    assert!(stopped.final_text.is_empty());
    assert!(stopped.interim_text.is_empty());

    // 2. start_voice_typing starts with clean final_text and interim_text
    start_voice_typing(&state).expect("restart");
    submit_voice_transcript(&state, "নতুন লেখা".into(), true).expect("submit final 2");
    let err_pill = report_voice_error(&state, "simulated mic error".into());
    assert_eq!(err_pill.state, VoiceState::Error);
    assert!(err_pill.final_text.is_empty());

    let started_from_err = start_voice_typing(&state).expect("start from error");
    assert_eq!(started_from_err.state, VoiceState::Listening);
    assert!(started_from_err.final_text.is_empty());

    // 3. dismiss_voice_error clears transcripts and returns to Idle
    submit_voice_transcript(&state, "তৃতীয় লেখা".into(), true).expect("submit final 3");
    report_voice_error(&state, "another error".into());
    let dismissed = dismiss_voice_error(&state);
    assert_eq!(dismissed.state, VoiceState::Idle);
    assert!(dismissed.final_text.is_empty());
    assert!(dismissed.interim_text.is_empty());

    // 4. Changing provider via update_config while Listening stops active session cleanly
    start_voice_typing(&state).expect("start before provider switch");
    assert_eq!(state.voice_runtime.get_status().state, VoiceState::Listening);
    let mut switched_cfg = state.get_config();
    switched_cfg.voice.provider = "cloud-whisper".into();
    state
        .update_config(switched_cfg)
        .expect("switch provider while listening");
    assert_eq!(state.voice_runtime.get_status().state, VoiceState::Idle);

    // 5. Disabling voice.enabled via update_config resets transcript state
    let mut reenable = state.get_config();
    reenable.voice.provider = "web-speech".into();
    state.update_config(reenable).expect("restore web-speech");
    start_voice_typing(&state).expect("start before disable");
    submit_voice_transcript(&state, "শেষ লেখা".into(), true).expect("submit final 4");
    let mut disabled = state.get_config();
    disabled.voice.enabled = false;
    state.update_config(disabled).expect("disable voice");
    let after_disable = state.voice_runtime.get_status();
    assert_eq!(after_disable.state, VoiceState::Idle);
    assert!(after_disable.final_text.is_empty());
    assert!(after_disable.interim_text.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}
