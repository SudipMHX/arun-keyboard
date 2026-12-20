//! Phase 4 privacy, security, SQLite injection, and memory budget regression tests.

use std::path::PathBuf;

use arun_core::{
    ArunConfig, InputMethodMode, OutputEncoding, TypingLanguage, TypingPreviewMode, VoiceState,
};
use arun_desktop_lib::ime_worker::ImeCompositionState;
use arun_desktop_lib::state::{PopupMode, TypingStatus};
use arun_hook::KeyEvent;
use arun_layouts::{load_builtin, BuiltInLayout, LayoutEngine, LayoutStyle};
use arun_phonetic::{PhoneticOptions, PhoneticSession};
use arun_predict::{
    starter_corpus_memory_bytes, LearnedStats, LearningStore, NextWordPredictor, PredictionContext,
    PrivacyGuard,
};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn collect_rs_files(dir: PathBuf, out: &mut Vec<PathBuf>) {
    let mut stack = vec![dir];
    while let Some(cur) = stack.pop() {
        for entry in std::fs::read_dir(&cur).expect("read directory") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }
}

#[test]
fn sqlite_injection_payloads_resisted_across_unigrams_bigrams_trigrams_and_prefixes() {
    let store = LearningStore::open_in_memory().expect("open learning store");
    let payloads = [
        "'; DROP TABLE user_words; --",
        "'; DROP TABLE learned_bigrams; --",
        "'; DROP TABLE learned_trigrams; --",
        "' OR '1'='1",
        "\" UNION SELECT sql FROM sqlite_master --",
        "বাংলা%'; DELETE FROM user_words; --",
    ];

    for (idx, payload) in payloads.iter().enumerate() {
        store
            .record_sequence(Some(payload), Some("আমার"), payload, 100 + idx as i64)
            .expect("parameterized record_sequence succeeds");
        assert_eq!(store.word_frequency(payload).unwrap(), 1);
    }

    // All three tables must survive intact with exact expected counts.
    let tables = store.table_names().unwrap();
    assert!(tables.contains(&"user_words".to_string()));
    assert!(tables.contains(&"learned_bigrams".to_string()));
    assert!(tables.contains(&"learned_trigrams".to_string()));

    let stats = store.learned_stats().unwrap();
    assert_eq!(stats.word_count, payloads.len() as u64);
    assert_eq!(stats.bigram_count, payloads.len() as u64);
    assert_eq!(stats.trigram_count, payloads.len() as u64);

    // Parameterized trigram and prefix queries treat SQL & LIKE metacharacters literally.
    let trigrams = store
        .suggest_trigrams("'; DROP TABLE user_words; --", "আমার", 5)
        .unwrap();
    assert_eq!(trigrams.len(), 1);
    assert_eq!(trigrams[0].word, "'; DROP TABLE user_words; --");

    let prefix_hits = store.prefix_user_words("বাংলা%';", 5).unwrap();
    assert_eq!(prefix_hits.len(), 1);
    assert_eq!(prefix_hits[0].word, "বাংলা%'; DELETE FROM user_words; --");

    // Predictor queries with injection prefix treat SQL literally (matches only the exact stored payload, never OR-bypassing).
    let predictor = NextWordPredictor::new();
    let guard = PrivacyGuard::default();
    let results = predictor.predict(
        &PredictionContext {
            prev2: Some("'; DROP TABLE learned_trigrams; --"),
            prev1: Some("আমার"),
            prefix: "' OR '1'='1",
        },
        Some(&store),
        &guard,
        false,
        Some("notepad.exe"),
        5,
    );
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].word, "' OR '1'='1");

    let unmatched = predictor.predict(
        &PredictionContext {
            prev2: Some("'; DROP TABLE learned_trigrams; --"),
            prev1: Some("আমার"),
            prefix: "' OR 1=1 --",
        },
        Some(&store),
        &guard,
        false,
        Some("notepad.exe"),
        5,
    );
    assert!(unmatched.is_empty());
}

#[test]
fn password_field_and_excluded_apps_suppress_both_recording_and_all_predictions() {
    let mut predictor = NextWordPredictor::new();
    let store = LearningStore::open_in_memory().expect("open learning store");
    let guard = PrivacyGuard::new(
        false,
        vec!["  keepassxc.exe ".into(), "1password.exe".into()],
    );

    // Seed a learned trigram from an allowed app first.
    assert!(predictor
        .record_committed_sequence(
            &store,
            &guard,
            false,
            Some("winword.exe"),
            Some("আমার"),
            Some("সোনার"),
            "বাংলা",
            10,
        )
        .unwrap());

    // 1. Password field suppresses recording AND returns empty predictions even with starter + learned entries.
    assert!(!predictor
        .record_committed_sequence(
            &store,
            &guard,
            true,
            Some("notepad.exe"),
            Some("আমার"),
            Some("পাসওয়ার্ড"),
            "গোপনপাস",
            11,
        )
        .unwrap());
    assert_eq!(store.word_frequency("গোপনপাস").unwrap(), 0);
    assert!(predictor
        .predict(
            &PredictionContext {
                prev2: Some("আমার"),
                prev1: Some("সোনার"),
                prefix: "",
            },
            Some(&store),
            &guard,
            true,
            Some("notepad.exe"),
            5,
        )
        .is_empty());

    // 2. Excluded apps (case-insensitive, trimmed) suppress both recording AND predictions.
    for app in ["keepassxc.exe", "KEEPASSXC.EXE", "  1Password.exe  "] {
        assert!(!predictor
            .record_committed_sequence(
                &store,
                &guard,
                false,
                Some(app),
                Some("আমার"),
                Some("সোনার"),
                "ভল্ট",
                12,
            )
            .unwrap());
        assert_eq!(store.word_frequency("ভল্ট").unwrap(), 0);
        assert!(predictor
            .predict(
                &PredictionContext {
                    prev2: Some("আমার"),
                    prev1: Some("সোনার"),
                    prefix: "",
                },
                Some(&store),
                &guard,
                false,
                Some(app),
                5,
            )
            .is_empty());
    }

    // 3. End-to-end IME pipeline check for password field & excluded app.
    let mut cfg = ArunConfig::default();
    cfg.prediction.excluded_apps = vec!["keepassxc.exe".into(), "1password.exe".into()];
    let status = TypingStatus {
        language: TypingLanguage::Bangla,
        input_mode: InputMethodMode::Phonetic,
        preview_mode: TypingPreviewMode::ClassicPreview,
        output_encoding: OutputEncoding::Unicode,
        voice_state: VoiceState::Idle,
    };

    let mut ime = ImeCompositionState::default();
    let mut phonetic = PhoneticSession::new(PhoneticOptions::default());
    let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let mut layout = LayoutEngine::new(probhat, LayoutStyle::Modern);

    ime.is_password_field = true;
    ime.target_process = Some("notepad.exe".into());
    for vk in [0x41u32, 0x4D, 0x41, 0x52, 0x20] {
        let _ = ime.process_key(
            &KeyEvent {
                vk_code: vk,
                key_down: true,
                ..KeyEvent::default()
            },
            &mut phonetic,
            &mut layout,
            &store,
            &status,
            &cfg,
            &mut predictor,
        );
    }
    assert_eq!(store.word_frequency("আমার").unwrap(), 0);
    assert!(ime.predictions.is_empty());
    assert_eq!(ime.popup_mode, PopupMode::Composition);

    ime.is_password_field = false;
    ime.target_process = Some("1Password.exe".into());
    for vk in [0x41u32, 0x4D, 0x41, 0x52, 0x20] {
        let _ = ime.process_key(
            &KeyEvent {
                vk_code: vk,
                key_down: true,
                ..KeyEvent::default()
            },
            &mut phonetic,
            &mut layout,
            &store,
            &status,
            &cfg,
            &mut predictor,
        );
    }
    assert_eq!(store.word_frequency("আমার").unwrap(), 0);
    assert!(ime.predictions.is_empty());
    assert_eq!(ime.popup_mode, PopupMode::Composition);
}

#[test]
fn learning_paused_stops_sqlite_writes_while_allowing_readonly_predictions_and_clear_wipes_all() {
    let mut predictor = NextWordPredictor::new();
    let store = LearningStore::open_in_memory().expect("open learning store");
    let mut guard = PrivacyGuard::new(false, vec![]);

    // Record a custom trigram override while unpaused.
    for ts in 1..=3 {
        assert!(predictor
            .record_committed_sequence(
                &store,
                &guard,
                false,
                Some("notepad.exe"),
                Some("আমার"),
                Some("সোনার"),
                "স্বপ্ন",
                ts,
            )
            .unwrap());
    }
    predictor.add_user_word("অরুণকাস্টম");
    assert!(predictor.contains_word("অরুণকাস্টম"));

    // Pause learning: writes must stop, but read-only predictions continue working.
    guard.set_learning_paused(true);
    assert!(!predictor
        .record_committed_sequence(
            &store,
            &guard,
            false,
            Some("notepad.exe"),
            Some("আমার"),
            Some("সোনার"),
            "নতুনশব্দ",
            4,
        )
        .unwrap());
    assert_eq!(store.word_frequency("নতুনশব্দ").unwrap(), 0);

    let readonly_preds = predictor.predict(
        &PredictionContext {
            prev2: Some("আমার"),
            prev1: Some("সোনার"),
            prefix: "",
        },
        Some(&store),
        &guard,
        false,
        Some("notepad.exe"),
        5,
    );
    assert_eq!(
        readonly_preds.first().map(|p| p.word.as_str()),
        Some("স্বপ্ন")
    );

    // Clear learned history wipes all 3 SQLite tables AND resets in-memory Trie boosts.
    predictor.clear_learned(&store).expect("clear_learned");
    assert_eq!(store.learned_stats().unwrap(), LearnedStats::default());
    assert!(!predictor.contains_word("অরুণকাস্টম"));

    // Starter corpus baseline resumes ("আমার সোনার" -> "বাংলা").
    let after_clear = predictor.predict(
        &PredictionContext {
            prev2: Some("আমার"),
            prev1: Some("সোনার"),
            prefix: "",
        },
        Some(&store),
        &guard,
        false,
        Some("notepad.exe"),
        5,
    );
    assert_eq!(after_clear.first().map(|p| p.word.as_str()), Some("বাংলা"));
}

#[test]
fn predictor_memory_budget_under_2mib_and_phase4_static_security_invariants() {
    let predictor = NextWordPredictor::new();
    let stats = predictor.memory_usage_bytes();
    assert!(
        stats.total_bytes < 2 * 1024 * 1024,
        "NextWordPredictor memory footprint {} exceeded 2 MiB budget",
        stats.total_bytes
    );
    assert!(starter_corpus_memory_bytes() < 512 * 1024);

    let root = workspace_root();

    // 1. Verify store.rs never uses dynamic SQL string formatting.
    let store_src = std::fs::read_to_string(
        root.join("crates")
            .join("arun-predict")
            .join("src")
            .join("store.rs"),
    )
    .expect("read store.rs");
    let store_prod = store_src
        .split("#[cfg(test)]")
        .next()
        .expect("store.rs prod section");
    assert!(!store_prod.contains("format!("));
    assert!(store_prod.contains("params!["));

    // 2. Verify predictor.rs and CandidatePopup.tsx enforce the 5-suggestion cap.
    let predictor_src = std::fs::read_to_string(
        root.join("crates")
            .join("arun-predict")
            .join("src")
            .join("predictor.rs"),
    )
    .expect("read predictor.rs");
    assert!(predictor_src.contains("max_suggestions.min(5)"));

    let popup_tsx = std::fs::read_to_string(
        root.join("apps")
            .join("arun-desktop")
            .join("src")
            .join("components")
            .join("CandidatePopup.tsx"),
    )
    .expect("read CandidatePopup.tsx");
    assert!(popup_tsx.contains("MAX_VISIBLE_PREDICTIONS = 5"));
    assert!(popup_tsx.contains("onMouseDown={(event) => event.preventDefault()}"));

    // 3. Verify no placeholder macros, OutputDebugString, or LowLevelHooksTimeout in Phase 4 crates/apps.
    let mut rs_files = Vec::new();
    collect_rs_files(
        root.join("crates").join("arun-predict").join("src"),
        &mut rs_files,
    );
    collect_rs_files(
        root.join("crates").join("arun-hook").join("src"),
        &mut rs_files,
    );
    collect_rs_files(
        root.join("apps")
            .join("arun-desktop")
            .join("src-tauri")
            .join("src"),
        &mut rs_files,
    );
    for path in &rs_files {
        let src = std::fs::read_to_string(path).expect("read rs file");
        let prod = src.split("#[cfg(test)]").next().unwrap_or(&src);
        for (idx, line) in prod.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            assert!(
                !trimmed.contains("todo!(") && !trimmed.contains("unimplemented!("),
                "placeholder macro at {}:{}",
                path.display(),
                idx + 1
            );
            assert!(!trimmed.contains("LowLevelHooksTimeout"));
            assert!(!trimmed.contains("OutputDebugString"));
        }
    }
}
