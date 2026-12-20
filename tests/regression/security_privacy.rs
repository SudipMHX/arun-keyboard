//! Security & privacy regression tests for Phase 1 invariants.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_core::{ArunConfig, ArunError, ConfigStore};
use arun_hook::{HookController, HookDecision, KeyEvent, ARUN_INJECTED_TAG};
use arun_predict::{LearningStore, PrivacyGuard};

static SEC_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = SEC_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("arun_sec_{label}_{}_{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn sqlite_learning_store_resists_sql_injection_payloads() {
    let store = LearningStore::open_in_memory().expect("open memory store");
    let payloads = [
        "'; DROP TABLE user_words; --",
        "' OR '1'='1",
        "admin\"); DELETE FROM learned_bigrams; --",
    ];

    for (idx, payload) in payloads.iter().enumerate() {
        store
            .record_word(payload, 100 + idx as i64)
            .expect("parameterized word insert succeeds");
        store
            .record_bigram(payload, "বাংলা", 200 + idx as i64)
            .expect("parameterized bigram insert succeeds");
        assert_eq!(store.word_frequency(payload).unwrap(), 1);
    }

    let tables = store.table_names().unwrap();
    assert!(tables.contains(&"user_words".to_string()));
    assert!(tables.contains(&"learned_bigrams".to_string()));
}

#[test]
fn config_store_handles_corrupt_json_and_leaves_no_temp_files() {
    let dir = temp_dir("config_sec");
    let cfg_path = dir.join("config.json");

    // Atomic save leaves only config.json, no stale .tmp sibling.
    ConfigStore::save_atomic(&cfg_path, &ArunConfig::default()).expect("save default");
    let entries: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["config.json".to_string()]);

    // Corrupt JSON returns typed ArunError::Serialization instead of panicking.
    std::fs::write(&cfg_path, "{ not valid json").unwrap();
    let err = ConfigStore::load_or_default(&cfg_path).unwrap_err();
    assert!(matches!(err, ArunError::Serialization(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn privacy_guard_normalizes_whitespace_and_case_on_excluded_apps() {
    let guard = PrivacyGuard::new(
        false,
        vec![
            "  KeePass.EXE ".into(),
            "bitwarden.exe".into(),
            "   ".into(),
        ],
    );
    assert_eq!(guard.excluded_apps(), &["keepass.exe", "bitwarden.exe"]);
    assert!(guard.should_suppress(false, Some("  KEEPASS.exe  ")));
    assert!(guard.should_suppress(false, Some("Bitwarden.EXE")));
    assert!(!guard.should_suppress(false, Some("notepad.exe")));
    assert!(guard.should_suppress(true, None));
}

#[test]
fn hook_controller_enforces_anti_recursion_and_shortcut_isolation() {
    let hook = HookController::default();

    // Events tagged with ARUN_INJECTED_TAG must never be re-processed.
    let tagged = KeyEvent {
        vk_code: 0x4B,
        key_down: true,
        injected: false,
        extra_info: ARUN_INJECTED_TAG,
        ..KeyEvent::default()
    };
    assert_eq!(hook.preflight_key(&tagged), Some(HookDecision::PassThrough));

    // Ctrl+Alt without AltGr is treated as shortcut chord (PassThrough).
    let ctrl_alt = KeyEvent {
        vk_code: 0x2E,
        ctrl: true,
        alt: true,
        alt_gr: false,
        key_down: true,
        ..KeyEvent::default()
    };
    assert_eq!(
        hook.preflight_key(&ctrl_alt),
        Some(HookDecision::PassThrough)
    );
}
