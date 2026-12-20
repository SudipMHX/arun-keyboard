//! Cross-crate Phase 1 integration tests verifying the foundation pipeline:
//! `ConfigStore` -> `HookController` -> `PhoneticSession` -> `LayoutEngine` ->
//! `LearningStore` + `PrivacyGuard` -> `VoiceController` + `SpokenCommand`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use arun_core::{
    compute_edit_delta, init_logging, is_bangla_char, is_bangla_digit, is_kar, is_pure_consonant,
    is_vowel, ArunConfig, ArunError, CandidateSource, ConfigStore, TextEditDelta, TypingLanguage,
    VoiceConfig, VoiceState,
};
use arun_hook::{
    CaretPosition, HookConfig, HookController, HookDecision, KeyEvent, ARUN_INJECTED_TAG,
};
use arun_layouts::{
    KeyCode, KeySlot, LayoutDefinition, LayoutEngine, LayoutMetadata, LayoutStyle, Modifiers,
    HISTORY_CAPACITY,
};
use arun_phonetic::{PhoneticMode, PhoneticOptions, PhoneticSession, MAX_RAW_BUFFER_CHARS};
use arun_predict::{LearningStore, PrivacyGuard};
use arun_voice::{parse_spoken_command, SttProvider, SttProviderInfo, VoiceController, VoiceError};
use serde::Deserialize;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("arun_integ_{label}_{}_{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp integration dir");
    dir
}

#[derive(Debug, Deserialize)]
struct SmokeFixture {
    schema_version: u32,
    phonetic_smoke_cases: Vec<PhoneticSmokeCase>,
    fixed_layout_smoke_cases: Vec<FixedLayoutSmokeCase>,
    spoken_command_cases: Vec<SpokenCommandCase>,
}

#[derive(Debug, Deserialize)]
struct PhoneticSmokeCase {
    input: String,
    expected_bangla: String,
    category: String,
}

#[derive(Debug, Deserialize)]
struct FixedLayoutSmokeCase {
    layout: String,
    key: String,
    shift: bool,
    alt_gr: bool,
    expected: String,
}

#[derive(Debug, Deserialize)]
struct SpokenCommandCase {
    phrase: String,
    expected: String,
}

struct StubOfflineProvider {
    info: SttProviderInfo,
    available: bool,
}

impl SttProvider for StubOfflineProvider {
    fn info(&self) -> &SttProviderInfo {
        &self.info
    }

    fn is_available(&self) -> bool {
        self.available
    }
}

fn probhat_fixture_layout() -> LayoutDefinition {
    let mut keys = BTreeMap::new();
    keys.insert(
        KeyCode::K,
        KeySlot {
            normal: Some("ক".into()),
            shift: Some("খ".into()),
            ..Default::default()
        },
    );
    keys.insert(
        KeyCode::A,
        KeySlot {
            normal: Some("া".into()),
            shift: Some("অ".into()),
            ..Default::default()
        },
    );
    keys.insert(
        KeyCode::Num1,
        KeySlot {
            normal: Some("১".into()),
            ..Default::default()
        },
    );
    LayoutDefinition {
        id: "probhat".into(),
        metadata: LayoutMetadata {
            name: "Probhat".into(),
            version: "1.0".into(),
            developer: "Shabab Mustafa".into(),
            comment: "Smoke fixture".into(),
            avro_version: 5,
        },
        keys,
    }
}

#[test]
fn config_store_roundtrip_and_validation_across_subsystems() {
    init_logging(false).expect("logging init must succeed idempotently");

    let dir = temp_dir("config");
    let cfg_path = dir.join("nested").join("config.json");

    let default_cfg = ConfigStore::load_or_default(&cfg_path).expect("load default config");
    assert_eq!(default_cfg, ArunConfig::default());

    let mut updated = default_cfg.clone();
    updated.prediction.max_suggestions = 4;
    updated.prediction.excluded_apps = vec!["KeePass.exe".into(), "Bitwarden.exe".into()];
    updated.appearance.color_mode = "dark".into();
    updated.appearance.transparency = 210;
    updated.voice.enabled = true;

    ConfigStore::save_atomic(&cfg_path, &updated).expect("atomic save succeeds");
    let reloaded = ConfigStore::load_or_default(&cfg_path).expect("reload saved config");
    assert_eq!(reloaded, updated);

    let mut invalid = updated.clone();
    invalid.prediction.max_suggestions = 6;
    assert!(matches!(
        ConfigStore::save_atomic(&cfg_path, &invalid),
        Err(ArunError::Validation(_))
    ));

    let mut invalid_mode = updated;
    invalid_mode.appearance.color_mode = "neon".into();
    assert!(matches!(
        invalid_mode.validate(),
        Err(ArunError::Validation(_))
    ));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hook_preflight_routes_to_phonetic_session_and_respects_bangla_deltas() {
    let cfg = ArunConfig::default();
    let hook = HookController::new(HookConfig {
        typing_language: TypingLanguage::Bangla,
        intercept_enabled: true,
        ..HookConfig::default()
    });
    hook.start().expect("hook starts cleanly");

    // Injected & ARUN-tagged events must pass through to avoid hook recursion.
    let tagged = KeyEvent {
        vk_code: 0x41,
        key_down: true,
        extra_info: ARUN_INJECTED_TAG,
        ..KeyEvent::default()
    };
    assert_eq!(hook.preflight_key(&tagged), Some(HookDecision::PassThrough));

    // Shortcut chords (Ctrl+C, Win+R, Alt+F4) pass through; AltGr is eligible.
    let ctrl_c = KeyEvent {
        vk_code: 0x43,
        ctrl: true,
        key_down: true,
        ..KeyEvent::default()
    };
    assert_eq!(hook.preflight_key(&ctrl_c), Some(HookDecision::PassThrough));

    let normal_a = KeyEvent {
        vk_code: 0x41,
        key_down: true,
        ..KeyEvent::default()
    };
    assert_eq!(hook.preflight_key(&normal_a), None);

    // Feed through Phase 1 PhoneticSession and verify char-granular Bangla deltas.
    let mut session = PhoneticSession::new(PhoneticOptions {
        mode: PhoneticMode::CharAndDict,
        autocorrect_enabled: cfg.phonetic.autocorrect_enabled,
        enable_jo_nukta: cfg.phonetic.enable_jo_nukta,
        pipe_to_dot: cfg.phonetic.pipe_to_dot,
        smart_quotes: cfg.phonetic.smart_quotes,
        save_candidates: cfg.phonetic.save_candidates,
    });

    assert_eq!(
        session.push_char('a').unwrap(),
        TextEditDelta {
            backspaces: 0,
            insert: "আ".into()
        }
    );
    assert_eq!(
        session.push_char('m').unwrap(),
        TextEditDelta {
            backspaces: 0,
            insert: "ম".into()
        }
    );
    assert_eq!(
        session.push_char('i').unwrap(),
        TextEditDelta {
            backspaces: 0,
            insert: "ি".into()
        }
    );
    assert_eq!(session.committed_preview(), "আমি");

    let commit_delta = session.select_candidate("আমী");
    assert_eq!(
        commit_delta,
        TextEditDelta {
            backspaces: 1,
            insert: "ী".into()
        }
    );
    assert_eq!(session.candidates()[0].source, CandidateSource::Phonetic);

    // Multi-byte UTF-8 Bangla edit delta must count Unicode scalar `char`s, not bytes.
    let delta = compute_edit_delta("বাংলা", "বাংলাদেশ");
    assert_eq!(
        delta,
        TextEditDelta {
            backspaces: 0,
            insert: "দেশ".into()
        }
    );

    // Caret popup clamping stays inside monitor work area.
    let caret = CaretPosition {
        x: 1900,
        y: 1060,
        height: 18,
        monitor_work_area: Some((0, 0, 1920, 1040)),
    };
    let (cx, cy) = caret.clamp_to_work_area(240, 160);
    assert!(cx <= 1920 - 240);
    assert!(cy <= 1040 - 160);

    // Max raw buffer boundary check.
    session.reset();
    for _ in 0..MAX_RAW_BUFFER_CHARS {
        session.push_char('k').unwrap();
    }
    assert!(session.push_char('k').is_err());

    hook.shutdown();
    assert!(!hook.is_running());
}

#[test]
fn fixed_layout_engine_and_smoke_fixtures_validate_cleanly() {
    let raw_json = include_str!("../fixtures/phase1_smoke_words.json");
    let fixture: SmokeFixture = serde_json::from_str(raw_json).expect("valid smoke fixture JSON");
    assert_eq!(fixture.schema_version, 1);
    assert!(fixture.phonetic_smoke_cases.len() >= 20);

    for case in &fixture.phonetic_smoke_cases {
        assert!(!case.input.is_empty());
        assert!(!case.category.is_empty());
        assert!(
            case.expected_bangla
                .chars()
                .all(|c| is_bangla_char(c) || is_bangla_digit(c) || c == ' '),
            "expected Bangla characters in fixture case {}: {:?}",
            case.input,
            case.expected_bangla
        );
    }

    // Verify Bangla Unicode predicates used across engines.
    assert!(is_vowel('অ'));
    assert!(is_pure_consonant('ক'));
    assert!(is_kar('া'));
    assert!(is_bangla_digit('৫'));

    // Verify fixed layout engine lookup against fixture cases.
    let mut engine = LayoutEngine::new(probhat_fixture_layout(), LayoutStyle::Modern);
    for case in &fixture.fixed_layout_smoke_cases {
        assert_eq!(case.layout, "probhat");
        let key = match case.key.as_str() {
            "K" => KeyCode::K,
            "A" => KeyCode::A,
            other => panic!("unexpected fixture key: {other}"),
        };
        let mods = Modifiers {
            true_shift: case.shift,
            caps_lock: false,
            alt_gr: case.alt_gr,
        };
        let delta = engine
            .process_key(key, mods)
            .expect("mapped key in probhat fixture");
        assert_eq!(delta.insert, case.expected);
    }

    // Verify numpad toggle and rolling history capacity.
    engine.set_numpad_bangla(false);
    assert_eq!(
        engine.process_key(KeyCode::Num1, Modifiers::default()),
        None
    );
    engine.set_numpad_bangla(true);
    assert_eq!(
        engine
            .process_key(KeyCode::Num1, Modifiers::default())
            .unwrap()
            .insert,
        "১"
    );

    engine.reset();
    for _ in 0..(HISTORY_CAPACITY + 15) {
        engine.process_key(KeyCode::K, Modifiers::default());
    }
    assert_eq!(engine.history().len(), HISTORY_CAPACITY);

    // Verify spoken command cases from fixture.
    for cmd in &fixture.spoken_command_cases {
        assert_eq!(
            parse_spoken_command(&cmd.phrase),
            Some(cmd.expected.as_str())
        );
    }
}

#[test]
fn prediction_privacy_guard_and_voice_controller_pipeline() {
    let dir = temp_dir("predict");
    let db_path = dir.join("learning.db");
    let store = LearningStore::open_file(&db_path).expect("open SQLite learning store");

    let mut guard = PrivacyGuard::new(false, vec!["KeePass.exe".into(), "1Password.exe".into()]);

    // Never learn in password fields or excluded apps.
    assert!(!store
        .record_word_guarded(&guard, true, Some("notepad.exe"), "গোপনপাস", 1000)
        .unwrap());
    assert!(!store
        .record_bigram_guarded(&guard, false, Some("KEEPASS.EXE"), "আমার", "পাসওয়ার্ড", 1001)
        .unwrap());
    assert_eq!(store.word_frequency("গোপনপাস").unwrap(), 0);

    // Global pause suppresses even regular editors.
    guard.set_learning_paused(true);
    assert!(!store
        .record_word_guarded(&guard, false, Some("winword.exe"), "বাংলা", 1002)
        .unwrap());

    // Resume learning and verify SQLite parameterized ranking.
    guard.set_learning_paused(false);
    assert!(store
        .record_word_guarded(&guard, false, Some("winword.exe"), "বাংলা", 1003)
        .unwrap());
    assert!(store
        .record_bigram_guarded(&guard, false, Some("winword.exe"), "আমার", "বাংলা", 1004)
        .unwrap());
    assert!(store
        .record_bigram_guarded(&guard, false, Some("winword.exe"), "আমার", "বাংলা", 1005)
        .unwrap());
    assert!(store
        .record_bigram_guarded(&guard, false, Some("winword.exe"), "আমার", "দেশ", 1006)
        .unwrap());

    let suggestions = store.suggest_next_words("আমার", 5).unwrap();
    assert_eq!(suggestions.len(), 2);
    assert_eq!(suggestions[0].word, "বাংলা");
    assert_eq!(suggestions[0].frequency, 2);
    assert_eq!(suggestions[1].word, "দেশ");

    // Voice controller lifecycle with registered offline provider.
    let mut voice = VoiceController::new(VoiceConfig {
        enabled: true,
        provider: "local-whisper".into(),
        ..VoiceConfig::default()
    });
    assert_eq!(
        voice.start_listening(),
        Err(VoiceError::ProviderUnavailable("local-whisper".into()))
    );

    voice
        .register_provider(Arc::new(StubOfflineProvider {
            info: SttProviderInfo {
                id: "local-whisper".into(),
                name: "Local Whisper".into(),
                is_offline: true,
                supports_bangla: true,
                supports_english: true,
            },
            available: true,
        }))
        .expect("register provider");

    assert_eq!(voice.start_listening(), Ok(VoiceState::Listening));
    assert_eq!(voice.stop_listening(), Ok(VoiceState::Idle));

    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}
