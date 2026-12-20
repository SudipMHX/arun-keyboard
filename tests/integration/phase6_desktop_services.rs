//! Cross-crate Phase 6 integration tests for Desktop Services, Layout Import,
//! Phonetic Preview, Hotkey Validation, AutoCorrect/Personal Dictionaries,
//! Unicode<->Bijoy & Spell Check Tools, OSK Injection, Dock Positioning, and Tray Labels.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_core::{unicode_to_bijoy, InputMethodMode};
use arun_desktop_lib::desktop_services::{
    add_personal_word, check_spelling, compute_dock_position, convert_bijoy_to_unicode,
    convert_unicode_to_bijoy, get_diagnostic_info, get_layout_definition, import_avrolayout_xml,
    list_layouts, list_personal_words, preview_phonetic, process_osk_inject_text,
    process_osk_send_key, remove_autocorrect_entry, remove_personal_word, search_autocorrect,
    upsert_autocorrect_entry, validate_hotkey,
};
use arun_desktop_lib::ime_worker::ImeOutputAction;
use arun_desktop_lib::state::AppState;
use arun_desktop_lib::tray::{format_tray_status_label, format_tray_tooltip};
use arun_hook::{build_delta_plan, InjectedEvent, KeyEvent, ARUN_INJECTED_TAG};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arun_phase6_it_{label}_{}_{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn layouts_builtins_import_persistence_and_typing_pipeline() {
    let dir = temp_dir("layouts");
    let config_path = dir.join("config.json");
    let state = AppState::initialize(config_path.clone(), None).expect("init AppState");

    let layouts = list_layouts(&state);
    let ids: Vec<&str> = layouts.iter().map(|l| l.id.as_str()).collect();
    assert!(ids.contains(&"avrophonetic"));
    for builtin in [
        "probhat",
        "national",
        "bornona",
        "avro_easy",
        "munir_optima",
    ] {
        assert!(ids.contains(&builtin), "missing built-in layout {builtin}");
        let def = get_layout_definition(&state, builtin).expect("load built-in definition");
        assert!(!def.keys.is_empty());
        assert!(!def.metadata.name.is_empty());
    }

    let phonetic_def = get_layout_definition(&state, "avrophonetic").expect("phonetic definition");
    assert_eq!(phonetic_def.id, "avrophonetic");
    assert_eq!(phonetic_def.metadata.name, "Avro Phonetic");

    // Import a custom Avro v5 layout XML
    let custom_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<Layout>
  <AvroKeyboardVersion>5</AvroKeyboardVersion>
  <LayoutName>Arun Custom Test</LayoutName>
  <LayoutVersion>1.2</LayoutVersion>
  <DeveloperName>ARUN QA</DeveloperName>
  <LayoutComment>Integration test custom layout</LayoutComment>
  <KeyData>
    <Key_K_Normal><![CDATA[ক]]></Key_K_Normal>
    <Key_K_Shift><![CDATA[খ]]></Key_K_Shift>
    <Key_A_Normal><![CDATA[া]]></Key_A_Normal>
  </KeyData>
</Layout>"#;

    let summary =
        import_avrolayout_xml(&state, "Custom Qa.avrolayout", custom_xml).expect("import layout");
    assert_eq!(summary.id, "custom_qa");
    assert_eq!(summary.name, "Arun Custom Test");
    assert!(!summary.is_builtin);
    assert!(!summary.is_phonetic);
    assert!(state.layouts_dir.join("custom_qa.avrolayout").is_file());

    // Verify list_layouts and get_layout_definition expose the imported layout
    let updated = list_layouts(&state);
    assert!(updated.iter().any(|l| l.id == "custom_qa" && !l.is_builtin));
    let fetched = get_layout_definition(&state, "custom_qa").expect("fetch custom layout");
    assert_eq!(fetched.metadata.developer, "ARUN QA");

    // Activate custom layout via set_input_mode and drive ImeCompositionState + build_delta_plan
    let status = state.set_input_mode(InputMethodMode::FixedLayout {
        id: "custom_qa".into(),
    });
    assert_eq!(
        status.input_mode,
        InputMethodMode::FixedLayout {
            id: "custom_qa".into()
        }
    );

    let mut cfg = state.get_config();
    cfg.layouts.active_layout_id = "custom_qa".into();
    state.update_config(cfg.clone()).expect("persist layout id");

    // Reload AppState from disk to verify custom layout survives restart and builds into LayoutEngine
    drop(state);
    let reloaded = AppState::initialize(config_path, None).expect("reload AppState");
    let reloaded_status = reloaded.get_typing_status();
    assert_eq!(
        reloaded_status.input_mode,
        InputMethodMode::FixedLayout {
            id: "custom_qa".into()
        }
    );

    let mut ime = reloaded.ime_composition.lock().expect("lock ime");
    let mut phonetic = reloaded.phonetic.lock().expect("lock phonetic");
    let mut layout = reloaded.layout_engine.lock().expect("lock layout");
    let learning = reloaded.learning_store.lock().expect("lock learning");
    let mut predictor = reloaded.predictor.lock().expect("lock predictor");
    let reloaded_cfg = reloaded.get_config();

    let key_k = KeyEvent {
        vk_code: 0x4B,
        key_down: true,
        ..Default::default()
    };
    let actions_k = ime.process_key(
        &key_k,
        &mut phonetic,
        &mut layout,
        &learning,
        &reloaded_status,
        &reloaded_cfg,
        &mut predictor,
    );
    assert!(actions_k.iter().any(|a| matches!(
        a,
        ImeOutputAction::ApplyDelta(d) if d.backspaces == 0 && d.insert == "ক"
    )));
    if let Some(ImeOutputAction::ApplyDelta(delta)) = actions_k
        .iter()
        .find(|a| matches!(a, ImeOutputAction::ApplyDelta(_)))
    {
        let plan = build_delta_plan(delta);
        assert!(!plan.is_empty());
        assert!(plan.iter().all(|ev| match ev {
            InjectedEvent::UnicodeUnit { extra_info, .. } => *extra_info == ARUN_INJECTED_TAG,
            InjectedEvent::VirtualKey { extra_info, .. } => *extra_info == ARUN_INJECTED_TAG,
        }));
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn preview_phonetic_is_non_mutating_and_validate_hotkey_canonicalizes() {
    let dir = temp_dir("preview_hotkey");
    let state = AppState::initialize(dir.join("config.json"), None).expect("init AppState");

    {
        let mut phonetic = state.phonetic.lock().expect("lock phonetic");
        phonetic.push_char('b').expect("push 'b'");
        assert_eq!(phonetic.raw_buffer(), "b");
    }

    let candidates = preview_phonetic(&state, "ami");
    assert!(candidates.iter().any(|c| c.text == "আমি"));
    assert!(preview_phonetic(&state, "").is_empty());

    // Live phonetic session buffer was not mutated by preview_phonetic
    assert_eq!(
        state.phonetic.lock().expect("lock phonetic").raw_buffer(),
        "b"
    );

    assert_eq!(
        validate_hotkey(" ctrl + shift + k ").expect("canonicalize ctrl+shift+k"),
        "Ctrl+Shift+K"
    );
    assert_eq!(validate_hotkey("f12").expect("canonicalize f12"), "F12");
    assert_eq!(
        validate_hotkey("alt+win+space").expect("canonicalize alt+win+space"),
        "Alt+Win+Space"
    );
    assert!(validate_hotkey("").is_err());
    assert!(validate_hotkey("Ctrl+").is_err());
    assert!(validate_hotkey("Ctrl+NotAKey").is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn autocorrect_and_personal_dictionary_persist_and_sync_across_subsystems() {
    let dir = temp_dir("dicts");
    let config_path = dir.join("config.json");
    let db_path = dir.join("data").join("learning.db");
    let state = AppState::initialize(config_path.clone(), Some(&db_path)).expect("init AppState");

    // AutoCorrect upsert -> search -> persistent file
    upsert_autocorrect_entry(&state, "arunqa", "অরুণকিউএ").expect("upsert autocorrect");
    let hits = search_autocorrect(&state, "arunqa", 10);
    assert!(hits
        .iter()
        .any(|e| e.key == "arunqa" && e.replacement == "অরুণকিউএ"));
    assert!(state.autocorrect_custom_path.is_file());

    // Personal dictionary add -> sync to NextWordPredictor & CustomDictionary -> disk persistence
    let added = add_personal_word(&state, "অরুণপরীক্ষা").expect("add personal word");
    assert!(added);
    assert!(!add_personal_word(&state, "অরুণপরীক্ষা").expect("duplicate returns false"));
    assert_eq!(list_personal_words(&state), vec!["অরুণপরীক্ষা".to_string()]);
    assert!(state
        .predictor
        .lock()
        .expect("lock predictor")
        .contains_word("অরুণপরীক্ষা"));
    assert!(state
        .custom_spell_dict
        .lock()
        .expect("lock spell custom")
        .contains("অরুণপরীক্ষা"));
    assert!(dir.join("data").join("personal_dict.txt").is_file());

    // Reload AppState from disk and verify both custom dictionaries survived & re-synced
    drop(state);
    let reloaded = AppState::initialize(config_path, Some(&db_path)).expect("reload AppState");
    assert!(search_autocorrect(&reloaded, "arunqa", 10)
        .iter()
        .any(|e| e.key == "arunqa" && e.replacement == "অরুণকিউএ"));
    assert_eq!(list_personal_words(&reloaded), vec!["অরুণপরীক্ষা".to_string()]);
    assert!(reloaded
        .predictor
        .lock()
        .expect("lock predictor")
        .contains_word("অরুণপরীক্ষা"));
    assert!(reloaded
        .custom_spell_dict
        .lock()
        .expect("lock spell custom")
        .contains("অরুণপরীক্ষা"));

    // Clean removal updates memory and disk
    assert!(remove_autocorrect_entry(&reloaded, "arunqa").expect("remove autocorrect"));
    assert!(!remove_autocorrect_entry(&reloaded, "arunqa").expect("second remove returns false"));
    assert!(remove_personal_word(&reloaded, "অরুণপরীক্ষা").expect("remove personal word"));
    assert!(list_personal_words(&reloaded).is_empty());
    assert!(!reloaded
        .custom_spell_dict
        .lock()
        .expect("lock spell custom")
        .contains("অরুণপরীক্ষা"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tools_bijoy_conversion_and_real_database_spell_check() {
    let dir = temp_dir("tools");
    let db_path = dir.join("data").join("learning.db");
    let state =
        AppState::initialize(dir.join("config.json"), Some(&db_path)).expect("init AppState");

    let sample = "আমি বাংলা\u{09DF} গান গাই";
    let bijoy = convert_unicode_to_bijoy(sample);
    assert!(!bijoy.is_empty());
    assert_ne!(bijoy, sample);
    assert_eq!(convert_bijoy_to_unicode(&bijoy), sample);

    // Load the real shipped Database.db3 dictionary when present in workspace assets
    let real_db = workspace_root()
        .join("assets")
        .join("dictionaries")
        .join("Database.db3");
    assert!(
        real_db.is_file(),
        "Database.db3 missing at {}",
        real_db.display()
    );
    let dict = std::sync::Arc::new(
        arun_predict::WordDictionary::load_from_sqlite(&real_db).expect("load Database.db3"),
    );
    let total_words = dict.stats().total_words;
    assert!(total_words > 100_000);
    state.set_word_dictionary(dict);

    // Add a custom word and verify spell checker detects only actual misspelling + suggests "বাংলাদেশ"
    add_personal_word(&state, "অরুণকি").expect("add custom word");
    let report = check_spelling(&state, "আমি বাংলদেশ ভালোবাসি অরুণকি।").expect("run check_spelling");
    assert_eq!(report.total_tokens, 4);
    assert_eq!(report.misspelled.len(), 1);
    assert_eq!(report.misspelled[0].word, "বাংলদেশ");
    assert!(
        report.misspelled[0]
            .suggestions
            .iter()
            .any(|s| s == "বাংলাদেশ"),
        "expected 'বাংলাদেশ' in suggestions: {:?}",
        report.misspelled[0].suggestions
    );

    let diag = get_diagnostic_info(&state);
    assert_eq!(diag.dictionary_word_count, total_words);
    assert_eq!(diag.platform, std::env::consts::OS);
    assert!(diag.config_path.ends_with("config.json"));
    assert!(diag
        .learning_db_path
        .as_deref()
        .unwrap_or("")
        .ends_with("learning.db"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn osk_injection_dock_positioning_and_tray_labels_work_end_to_end() {
    let dir = temp_dir("osk_tray");
    let state = AppState::initialize(dir.join("config.json"), None).expect("init AppState");

    // Tray labels follow language toggles
    let bn = state.get_typing_status();
    assert_eq!(format_tray_tooltip(&bn), "অরুণ : ARUN — বাংলা Mode");
    assert_eq!(format_tray_status_label(&bn), "● বাংলা Active");
    let en = state.toggle_typing_language();
    assert_eq!(format_tray_tooltip(&en), "অরুণ : ARUN — English Mode");
    assert_eq!(format_tray_status_label(&en), "● English Active");
    let _ = state.toggle_typing_language();

    // Seed an active phonetic buffer, then verify OSK commits it before injecting Unicode text
    {
        let mut ime = state.ime_composition.lock().expect("lock ime");
        let mut phonetic = state.phonetic.lock().expect("lock phonetic");
        let mut layout = state.layout_engine.lock().expect("lock layout");
        let learning = state.learning_store.lock().expect("lock learning");
        let mut predictor = state.predictor.lock().expect("lock predictor");
        let status = state.get_typing_status();
        let cfg = state.get_config();
        let ev = KeyEvent {
            vk_code: 0x4B,
            key_down: true,
            ..Default::default()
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
        assert!(!phonetic.raw_buffer().is_empty());
    }

    let delta_unicode =
        process_osk_inject_text(&state, None, "বাংলা").expect("inject Unicode via OSK");
    assert_eq!(delta_unicode.insert, "বাংলা");
    assert!(state
        .phonetic
        .lock()
        .expect("lock phonetic")
        .raw_buffer()
        .is_empty());
    let plan_unicode = build_delta_plan(&delta_unicode);
    assert_eq!(plan_unicode.len(), "বাংলা".encode_utf16().count() * 2);

    // Switch to BijoyAnsi and verify OSK encodes injected text to Bijoy ANSI
    let _ = state.toggle_output_encoding();
    let delta_bijoy = process_osk_inject_text(&state, None, "বাংলা").expect("inject Bijoy via OSK");
    assert_eq!(delta_bijoy.insert, unicode_to_bijoy("বাংলা"));

    // OSK virtual-key mapping
    assert_eq!(
        process_osk_send_key(&state, None, "backspace").expect("backspace"),
        0x08
    );
    assert_eq!(
        process_osk_send_key(&state, None, "space").expect("space"),
        0x20
    );
    assert_eq!(
        process_osk_send_key(&state, None, "enter").expect("enter"),
        0x0D
    );
    assert_eq!(
        process_osk_send_key(&state, None, "tab").expect("tab"),
        0x09
    );

    // Multi-monitor & negative-origin work-area clamping for dock positions
    let secondary_monitor = (-1920, 0, 0, 1040);
    assert_eq!(
        compute_dock_position("top-left", 560, 56, secondary_monitor, 12),
        (-1908, 12)
    );
    assert_eq!(
        compute_dock_position("top-center", 560, 56, secondary_monitor, 12),
        (-1240, 12)
    );
    assert_eq!(
        compute_dock_position("top-right", 560, 56, secondary_monitor, 12),
        (-572, 12)
    );
    assert_eq!(
        compute_dock_position("bottom-center", 560, 56, secondary_monitor, 12),
        (-1240, 972)
    );
    // Oversized overlay clamps safely to monitor origin
    assert_eq!(
        compute_dock_position("top-right", 1000, 800, (100, 100, 900, 700), 12),
        (100, 100)
    );

    let _ = std::fs::remove_dir_all(&dir);
}
