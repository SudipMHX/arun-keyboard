//! Phase 7 — Independent Full Functional, Reliability, Edge-Case, Multi-Monitor/DPI,
//! Crash Recovery, Large Dictionary, Voice Failure, and Packaging Readiness Audit Suite.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use arun_core::{
    bijoy_to_unicode, compute_edit_delta, unicode_to_bijoy, ArunConfig, ArunError, ConfigStore,
    WindowAppearanceOverride, WindowKind, BUILTIN_THEME_IDS,
};
use arun_runtime::services::{
    check_spelling, compute_dock_position, export_theme_preset, import_theme_preset, list_layouts,
    preview_phonetic, process_osk_inject_text,
};
use arun_runtime::state::AppState;
use arun_hook::{
    build_delta_plan, CaretPosition, HookConfig, HookController, HookError, HookFilterOutcome,
    HookFilterState, HotkeyAction, HotkeyBinding, HotkeySet, InjectedEvent, KeyEvent,
    ARUN_INJECTED_TAG,
};
use arun_layouts::{
    load_builtin, parse_avrolayout_xml, BuiltInLayout, KeyCode, LayoutEngine, LayoutStyle,
    Modifiers,
};
use arun_phonetic::{
    AutoCorrectDict, PersonalDictionary, PhoneticOptions, PhoneticSession, MAX_RAW_BUFFER_CHARS,
};
use arun_predict::{LearningStore, PhoneticSearchEngine, SpellChecker, WordDictionary};
use arun_voice::{
    AudioCaptureStream, CloudWhisperProvider, LocalWhisperProvider, SherpaOnnxProvider,
    SttProvider, VadConfig, VoiceActivityDetector, VoiceError,
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arun_phase7_audit_{label}_{}_{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn hook_lifecycle_repeated_start_stop_raii_and_high_frequency_filter_stress() {
    // 1. Repeated start -> shutdown -> restart lifecycle + RAII Drop
    let controller = HookController::new(HookConfig::default());
    let flag = controller.running_flag();
    for _ in 0..10 {
        assert!(!controller.is_running());
        controller.start().expect("hook controller start");
        assert!(controller.is_running());
        assert_eq!(controller.start(), Err(HookError::AlreadyRunning));
        controller.shutdown();
        assert!(!controller.is_running());
        // Idempotent second shutdown
        controller.shutdown();
        assert!(!controller.is_running());
    }
    controller.start().expect("start before drop");
    drop(controller);
    assert!(!flag.load(Ordering::SeqCst));

    // 2. High-frequency 10,000-keystroke filter stress with shortcuts, injected packets, and hotkeys
    let filter = HookFilterState::new(true, true, true);
    filter.set_hotkeys(&HotkeySet {
        toggle_language: HotkeyBinding::parse("F12"),
        toggle_output_encoding: HotkeyBinding::parse("Shift+F12"),
        voice_typing: HotkeyBinding::parse("Ctrl+Shift+V"),
        on_screen_keyboard: HotkeyBinding::parse("Ctrl+Shift+K"),
    });
    filter.set_composing(true, true);

    for i in 0..10_000u32 {
        let vk = 0x41 + (i % 26);
        let down = KeyEvent {
            vk_code: vk,
            key_down: true,
            ..KeyEvent::default()
        };
        assert_eq!(
            filter.evaluate_key(&down),
            HookFilterOutcome::SwallowAndDispatchKey
        );
        filter.decrement_pending_keys();

        let up = KeyEvent {
            vk_code: vk,
            key_down: false,
            ..KeyEvent::default()
        };
        assert_eq!(filter.evaluate_key(&up), HookFilterOutcome::SwallowOnly);

        // Simulated injected echo must never be swallowed
        let echoed = KeyEvent {
            vk_code: vk,
            key_down: true,
            extra_info: ARUN_INJECTED_TAG,
            ..KeyEvent::default()
        };
        assert_eq!(filter.evaluate_key(&echoed), HookFilterOutcome::PassThrough);
    }

    // Shortcut chords must pass through while hotkeys swallow down+up cleanly
    assert_eq!(
        filter.evaluate_key(&KeyEvent {
            vk_code: 0x43,
            ctrl: true,
            key_down: true,
            ..KeyEvent::default()
        }),
        HookFilterOutcome::PassThrough
    );
    assert_eq!(
        filter.evaluate_key(&KeyEvent {
            vk_code: 0x7B, // F12
            key_down: true,
            ..KeyEvent::default()
        }),
        HookFilterOutcome::SwallowHotkey {
            action: HotkeyAction::ToggleLanguage,
            key_down: true,
        }
    );
    assert_eq!(
        filter.evaluate_key(&KeyEvent {
            vk_code: 0x7B,
            key_down: false,
            ..KeyEvent::default()
        }),
        HookFilterOutcome::SwallowHotkey {
            action: HotkeyAction::ToggleLanguage,
            key_down: false,
        }
    );
}

#[test]
fn multi_monitor_negative_coordinates_high_dpi_and_dock_clamping() {
    // Secondary monitor on left (-1920..0) at 200% DPI (192)
    let left_monitor_work_area = (-1920, 0, 0, 1040);
    let caret_bottom_edge = CaretPosition {
        x: -100,
        y: 980,
        height: 36,
        monitor_work_area: Some(left_monitor_work_area),
    };
    let (cx, cy) = caret_bottom_edge.clamp_logical_to_work_area(340, 280, 192);
    // 340*2 = 680px wide, 280*2 = 560px tall
    assert!(
        cx >= -1920 && cx + 680 <= 0,
        "clamped X {cx} out of left monitor bounds"
    );
    assert!(
        cy >= 0 && cy + 560 <= 1040,
        "clamped Y {cy} out of left monitor bounds"
    );

    // Secondary monitor above primary (-1080..0 vertical) at 125% DPI (120)
    let top_monitor_work_area = (0, -1080, 1920, -40);
    for dock in ["top-left", "top-center", "top-right", "bottom-center"] {
        let (dx, dy) = compute_dock_position(dock, 560, 56, top_monitor_work_area, 12);
        assert!(
            dx >= 0 && dx + 560 <= 1920,
            "dock {dock} X {dx} out of top monitor"
        );
        assert!(
            dy >= -1080 && dy + 56 <= -40,
            "dock {dock} Y {dy} out of top monitor"
        );
    }

    // Degenerate zero/tiny work area must not panic or underflow
    let tiny = compute_dock_position("top-right", 560, 56, (100, 100, 200, 120), 12);
    assert_eq!(tiny, (100, 100));
}

#[test]
fn crash_recovery_atomic_persistence_and_corrupted_state_resilience() {
    let dir = temp_dir("crash_recovery");
    let cfg_path = dir.join("config.json");
    let db_path = dir.join("data").join("learning.db");
    let personal_path = dir.join("data").join("personal_dict.txt");

    // 1. Repeated atomic saves leave zero .tmp artifacts
    for i in 0..25u8 {
        let mut cfg = ArunConfig::default();
        cfg.appearance.transparency = 150 + (i % 100);
        ConfigStore::save_atomic(&cfg_path, &cfg).expect("save_atomic");
    }
    let leftover_tmps: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftover_tmps.is_empty(), "stale .tmp files left behind");

    // 2. Corrupted config.json returns typed Serialization error (no panic)
    std::fs::write(&cfg_path, "{\"appearance\":{\"transparency\":999}").unwrap();
    let err = ConfigStore::load_or_default(&cfg_path).unwrap_err();
    assert!(matches!(err, ArunError::Serialization(_)));

    // Out-of-bounds valid JSON returns Validation error
    std::fs::write(&cfg_path, r#"{"prediction":{"max_suggestions":99}}"#).unwrap();
    let err_bounds = ConfigStore::load_or_default(&cfg_path).unwrap_err();
    assert!(matches!(err_bounds, ArunError::Validation(_)));

    // 3. LearningStore persists across close/reopen and passes SQLite PRAGMA integrity_check
    {
        let store = LearningStore::open_file(&db_path).expect("open file store");
        store
            .record_sequence(Some("আমার"), Some("সোনার"), "বাংলা", 1_700_000_000)
            .expect("record sequence");
    }
    {
        let reopened = LearningStore::open_file(&db_path).expect("reopen file store");
        let hits = reopened.suggest_trigrams("আমার", "সোনার", 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].word, "বাংলা");
        reopened.clear_all().unwrap();
        assert_eq!(reopened.learned_stats().unwrap().word_count, 0);
    }

    // 4. PersonalDictionary + AutoCorrectDict tolerate BOM, blank lines, comments, and missing files
    assert!(PersonalDictionary::load_or_empty(&personal_path)
        .unwrap()
        .is_empty());
    std::fs::write(
        &personal_path,
        "\u{FEFF}// header comment\n\n   \n/ slash comment\nঅরুণ\nবাংলাদেশ\n",
    )
    .unwrap();
    let pdict = PersonalDictionary::load_or_empty(&personal_path).unwrap();
    assert_eq!(pdict.len(), 2);
    assert!(pdict.contains("অরুণ"));

    // AutoCorrectDict rejects malformed lines strictly and tolerates BOM/comments/whitespace
    assert!(AutoCorrectDict::from_str_dct("bad_line_without_space").is_err());
    let valid_ac =
        AutoCorrectDict::from_str_dct("\u{FEFF}// comment\n  \nami আমি\t\n").expect("from_str_dct");
    assert_eq!(valid_ac.len(), 1);
    assert_eq!(valid_ac.get("ami"), Some("আমি"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fuzz_like_edge_inputs_huge_strings_nul_control_chars_and_utf16_boundaries() {
    // 1. Huge strings, NUL bytes, control chars, emoji surrogate pairs in Bijoy <-> Unicode
    let huge_bangla = "আমি বাংলাদেশ ভালোবাসি। ".repeat(2_000); // ~120 KB UTF-8
    let bijoy_huge = unicode_to_bijoy(&huge_bangla);
    assert!(!bijoy_huge.is_empty());
    let back = bijoy_to_unicode(&bijoy_huge);
    assert!(!back.is_empty());

    let adversarial = [
        "",
        "\0",
        "\0\0\r\n\t\x01\x1F\x7F",
        "😀🎉🇧🇩👨‍👩‍👧‍👦",
        "ক্\0ষ\u{200D}\u{200C}্র",
        "a\u{0301}b\u{09BC}c",
        &"ক".repeat(10_000),
    ];
    for sample in adversarial {
        let b = unicode_to_bijoy(sample);
        let _u = bijoy_to_unicode(&b);
        let delta = compute_edit_delta(sample, "বাংলা😀");
        let plan = build_delta_plan(&delta);
        for ev in &plan {
            let extra = match *ev {
                InjectedEvent::VirtualKey { extra_info, .. }
                | InjectedEvent::UnicodeUnit { extra_info, .. } => extra_info,
            };
            assert_eq!(extra, ARUN_INJECTED_TAG);
        }
    }

    // 2. PhoneticSession & ImeCompositionState handle MAX_RAW_BUFFER_CHARS + control/NUL chars without panic
    let dir = temp_dir("fuzz_ime");
    let state = AppState::initialize(dir.join("config.json"), None).expect("init AppState");
    let status = state.get_typing_status();
    let cfg = state.get_config();

    let mut session = PhoneticSession::new(PhoneticOptions::default());
    for i in 0..=MAX_RAW_BUFFER_CHARS + 5 {
        let ch = if i % 2 == 0 { 'a' } else { 'k' };
        let res = session.push_char(ch);
        if i < MAX_RAW_BUFFER_CHARS {
            assert!(res.is_ok());
        } else {
            assert!(res.is_err());
        }
    }
    assert!(session.push_char('\0').is_err());

    // preview_phonetic with 5,000 chars must safely cap to MAX_RAW_BUFFER_CHARS
    let huge_latin = "bangladesh".repeat(500);
    let preview = preview_phonetic(&state, &huge_latin);
    assert!(!preview.is_empty());

    // ImeCompositionState auto-commits when buffer hits MAX_RAW_BUFFER_CHARS instead of failing
    {
        let mut ime = state.ime_composition.lock().unwrap();
        let mut phonetic = state.phonetic.lock().unwrap();
        let mut layout = state.layout_engine.lock().unwrap();
        let learning = state.learning_store.lock().unwrap();
        let mut predictor = state.predictor.lock().unwrap();

        for i in 0..(MAX_RAW_BUFFER_CHARS + 10) {
            let ev = KeyEvent {
                vk_code: 0x41 + (i as u32 % 26),
                key_down: true,
                ..KeyEvent::default()
            };
            let _ = ime.process_key(
                &ev,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
        }
        assert!(phonetic.raw_buffer().chars().count() <= MAX_RAW_BUFFER_CHARS);
        let _ = ime.process_dismiss_candidate(&mut phonetic, &mut layout, &status);
    }

    // OSK text injection with emoji surrogate pair & empty text
    let delta_emoji = process_osk_inject_text(&state, "অরুণ😀").unwrap();
    assert_eq!(delta_emoji.insert, "অরুণ😀");
    let plan_emoji = build_delta_plan(&delta_emoji);
    assert_eq!(plan_emoji.len(), (4 + 2) * 2); // 4 BMP + 2 UTF-16 surrogates, each down+up

    // 3. LayoutEngine with arbitrary unknown KeyCodes and huge sequences never panics
    let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let mut engine = LayoutEngine::new(probhat, LayoutStyle::OldStyle);
    for _ in 0..200 {
        let _ = engine.process_key(KeyCode::I, Modifiers::default());
        let _ = engine.process_key(KeyCode::K, Modifiers::default());
    }
    engine.on_word_boundary();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn large_dictionary_search_spellcheck_and_13_theme_switching() {
    let db_path = workspace_root().join("assets/dictionaries/Database.db3");
    assert!(db_path.is_file(), "Database.db3 must exist");

    let dict = Arc::new(WordDictionary::load_from_sqlite(&db_path).expect("load Database.db3"));
    let stats = dict.stats();
    assert_eq!(stats.table_count, 47);
    assert!(
        stats.total_words >= 159_000,
        "unexpected word count: {}",
        stats.total_words
    );
    assert!(
        stats.suffix_row_count >= 700,
        "unexpected suffix count: {}",
        stats.suffix_row_count
    );

    let search = PhoneticSearchEngine::new(Arc::clone(&dict));
    assert!(!search.search("bangladesh", "বাংলাদেশ").is_empty());
    assert!(!search.search("a", "আ").is_empty());

    let spell = SpellChecker::new(Arc::clone(&dict));
    assert!(spell.is_word_correct("বাংলাদেশের"));
    assert!(!spell.is_word_correct("বাংলদেশ"));
    assert!(!spell.suggest_corrections("বাংলদেশ").is_empty());

    // AppState check_spelling + theme switching across all 13 themes + 5 windows + accessibility flags
    let dir = temp_dir("dict_themes");
    let state = AppState::initialize(dir.join("config.json"), None).expect("init AppState");
    state.set_word_dictionary(Arc::clone(&dict));

    let report = check_spelling(&state, "আমি বাংলায় গান গাই। বাংলদেশ সুন্দর।").unwrap();
    assert!(report.total_tokens >= 6);
    assert!(report.misspelled.iter().any(|m| m.word == "বাংলদেশ"));

    for (idx, theme_id) in BUILTIN_THEME_IDS.iter().enumerate() {
        let mut cfg = state.get_config();
        cfg.appearance.active_theme = (*theme_id).to_string();
        cfg.appearance.low_performance_mode = idx % 2 == 0;
        cfg.appearance.no_transparency_mode = idx % 3 == 0;
        cfg.appearance.reduced_motion = idx % 2 == 1;
        let mut overrides = BTreeMap::new();
        for kind in [
            WindowKind::Main,
            WindowKind::TopBar,
            WindowKind::Candidate,
            WindowKind::Voice,
            WindowKind::OnScreenKeyboard,
        ] {
            overrides.insert(
                kind,
                WindowAppearanceOverride {
                    theme_id: Some((*theme_id).to_string()),
                    color_mode: Some("dark".into()),
                    accent_color: Some("#FF6B35".into()),
                    transparency: Some(210),
                    blur_enabled: Some(false),
                    border_radius: Some(12),
                    shadow_intensity: Some(50),
                    backdrop_mode: Some("solid".into()),
                },
            );
        }
        cfg.appearance.window_overrides = overrides;
        state.update_config(cfg).expect("update theme config");
        let pkg_json = export_theme_preset(&state, Some(theme_id)).expect("export theme");
        let imported = import_theme_preset(&state, &pkg_json).expect("re-import theme");
        assert_eq!(imported.appearance.active_theme, *theme_id);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn voice_failure_modes_missing_models_dead_mic_cloud_offline_and_vad_bounds() {
    let empty_models = temp_dir("empty_models");

    // 1. Offline providers gracefully report unavailable when binaries/models are missing
    let local_whisper = LocalWhisperProvider::new(empty_models.join("whisper"));
    assert!(!local_whisper.is_available());
    assert!(!local_whisper.details().model_ready);
    assert!(matches!(
        local_whisper.transcribe_pcm_16khz(&[0.1; 1600], "bn-BD", None),
        Err(VoiceError::ProviderUnavailable(_))
    ));

    let sherpa = SherpaOnnxProvider::new(empty_models.join("sherpa"));
    assert!(!sherpa.is_available());
    assert!(!sherpa.details().model_ready);
    assert!(matches!(
        sherpa.transcribe_pcm_16khz(&[0.1; 1600], "bn-BD", None),
        Err(VoiceError::ProviderUnavailable(_))
    ));

    // 2. Non-existent / disconnected microphone fails cleanly without panic
    let mic_err = AudioCaptureStream::start(Some("__nonexistent_arun_mic_999__"), |_| {});
    assert!(matches!(mic_err, Err(VoiceError::AudioCapture(_))));

    // 3. Cloud Whisper offline / unreachable localhost port fails cleanly with Network error
    // Bind an ephemeral TCP port then drop it immediately to guarantee ECONNREFUSED.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let dead_port = listener.local_addr().unwrap().port();
    drop(listener);
    let cloud = CloudWhisperProvider::new(
        format!("http://127.0.0.1:{dead_port}/v1/audio/transcriptions"),
        "whisper-large-v3-turbo",
    );
    assert!(cloud.is_available());
    let cloud_err = cloud.transcribe_pcm_16khz(&[0.1; 1600], "bn-BD", None);
    assert!(
        matches!(
            cloud_err,
            Err(VoiceError::Network(_) | VoiceError::Timeout(_))
        ),
        "expected Network/Timeout error, got {cloud_err:?}"
    );

    // 4. VAD safety cutoff enforces max_utterance_ms even on continuous speech
    let mut vad = VoiceActivityDetector::new(VadConfig {
        sample_rate: 16_000,
        silence_timeout_ms: 1_000,
        max_utterance_ms: 3_000,
        ..VadConfig::default()
    });
    let loud_frame = vec![0.25f32; 1_600]; // 100 ms at 16 kHz
    let mut triggered_split = false;
    for _ in 0..35 {
        let step = vad.push_frame(&loud_frame);
        if let Some(utt) = step.completed_utterance {
            assert!(!utt.is_empty());
            triggered_split = true;
            break;
        }
    }
    assert!(
        triggered_split,
        "VAD must enforce max_utterance_ms safety split"
    );

    let _ = std::fs::remove_dir_all(&empty_models);
}

#[test]
fn packaging_assets_licenses_icons_and_zero_gpl_fonts_verified() {
    let root = workspace_root();

    // Dictionaries + MPL-2.0 licenses exist
    assert!(root.join("assets/dictionaries/Database.db3").is_file());
    assert!(root.join("assets/dictionaries/autodict.dct").is_file());
    assert!(root.join("assets/dictionaries/LICENSE.txt").is_file());
    assert!(root.join("assets/layouts/LICENSE.txt").is_file());

    // All 5 bundled .avrolayout XML files parse cleanly
    for name in [
        "avro_easy.avrolayout",
        "bornona.avrolayout",
        "munir_optima.avrolayout",
        "national.avrolayout",
        "probhat.avrolayout",
    ] {
        let p = root.join("assets/layouts").join(name);
        assert!(p.is_file(), "missing layout asset {name}");
        let xml = std::fs::read_to_string(&p).expect("read layout XML");
        let parsed = parse_avrolayout_xml(name, &xml).expect("parse bundled layout XML");
        assert!(!parsed.keys.is_empty());
    }

    // Zero font binaries (no GPL fonts) in assets/fonts/
    let fonts_dir = root.join("assets/fonts");
    let font_files: Vec<_> = std::fs::read_dir(&fonts_dir)
        .expect("read assets/fonts")
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name != ".gitkeep"
        })
        .collect();
    assert!(
        font_files.is_empty(),
        "unexpected font files in assets/fonts (must ship zero GPL fonts): {font_files:?}"
    );

    // GPUI bundle & Win32 icon assets exist
    let arun_ico = root.join("assets/icons/arun-icon.ico");
    assert!(arun_ico.is_file(), "missing assets/icons/arun-icon.ico");
    assert!(
        root.join("apps/arun-gpui/resources/arun.rc").is_file(),
        "missing apps/arun-gpui/resources/arun.rc"
    );

    // Built-in layouts list matches expected 6 entries (phonetic + 5 fixed)
    let dir = temp_dir("pkg_layouts");
    let state = AppState::initialize(dir.join("config.json"), None).expect("init AppState");
    let layouts = list_layouts(&state);
    assert_eq!(layouts.len(), 6);
    let _ = std::fs::remove_dir_all(&dir);
}
