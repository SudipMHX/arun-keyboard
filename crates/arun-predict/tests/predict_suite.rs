use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use arun_phonetic::{PhoneticOptions, PhoneticSession};
use arun_predict::{
    build_phonetic_regex, levenshtein_chars, reverse_phonetic, starter_corpus_memory_bytes,
    unicode_denormalize, CustomDictionary, IgnoreOptions, LearnedStats, LearningStore,
    NextWordPredictor, PhoneticSearchEngine, PredictionContext, PrivacyGuard, RadixTrie,
    SpellChecker, WordBucket, WordDictionary, STARTER_BIGRAMS, STARTER_TRIGRAMS, STARTER_UNIGRAMS,
};

fn db_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("dictionaries")
        .join("Database.db3")
}

fn shared_db() -> Arc<WordDictionary> {
    static DB: OnceLock<Arc<WordDictionary>> = OnceLock::new();
    Arc::clone(DB.get_or_init(|| {
        Arc::new(
            WordDictionary::load_from_sqlite(db_path()).expect("Database.db3 should load cleanly"),
        )
    }))
}

#[test]
fn database_loads_all_47_tables_and_suffixes() {
    let dict = shared_db();
    let stats = dict.stats();
    assert_eq!(stats.table_count, WordBucket::COUNT);
    assert_eq!(stats.table_count, 47);
    assert_eq!(stats.total_words, 159_426);
    assert_eq!(stats.suffix_row_count, 749);
    assert_eq!(stats.unique_english_suffixes, 737);
    assert_eq!(stats.unique_bangla_suffixes, 500);

    assert!(dict.contains_word("বাংলাদেশ"));
    assert!(dict.contains_word("ক্ষমা"));
    assert!(dict.contains_word("বিজ্ঞান"));
    assert!(dict.contains_word("অরুণ"));
    assert_eq!(dict.suffix_bangla("er"), Some("ের"));
    assert!(dict.contains_bangla_suffix("ের"));
}

#[test]
fn phonetic_regex_and_levenshtein_basics() {
    let re = build_phonetic_regex("bangladesh").expect("regex should compile");
    assert!(re.is_match("বাংলাদেশ"));
    assert!(!re.is_match("কলকাতা"));

    assert_eq!(levenshtein_chars("অরুণ", "অরুন"), 1);
    assert_eq!(levenshtein_chars("বাংলাদেশ", "বাংলাদেশ"), 0);
}

#[test]
fn phonetic_search_finds_base_and_suffix_inflected_words() {
    let dict = shared_db();
    let engine = PhoneticSearchEngine::new(dict);

    let cases = [
        ("bangladesher", "বাংলাদেশের", "বাংলাদেশের"),
        ("amader", "আমাদের", "আমাদের"),
        ("swadhinotar", "স্বাধীনতার", "স্বাধীনতার"),
        ("kShoma", "ক্ষমা", "ক্ষমা"),
        ("biggan", "বিজ্ঞান", "বিজ্ঞান"),
        ("orun", "অরুন", "অরুণ"),
    ];

    for (raw, phonetic, expected) in cases {
        let start = Instant::now();
        let suggestions = engine.search(raw, phonetic);
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert!(
            suggestions.iter().any(|s| s == expected),
            "expected `{expected}` for raw `{raw}`, got {suggestions:?}"
        );
        // Partitioned linear DFA scan should remain responsive even in unoptimized debug builds.
        assert!(
            elapsed_ms < 250.0,
            "query `{raw}` unexpectedly slow: {elapsed_ms:.2}ms"
        );
    }
}

#[test]
fn phonetic_session_integrates_with_search_engine_provider() {
    let dict = shared_db();
    let provider = Box::new(PhoneticSearchEngine::new(dict));

    let mut session = PhoneticSession::new(PhoneticOptions::default());
    session.set_suggestion_provider(Some(provider));
    for ch in "orun".chars() {
        session.push_char(ch).expect("push_char should succeed");
    }

    let candidates = session.candidates();
    assert!(
        candidates.iter().any(|c| c.text == "অরুণ"),
        "expected `অরুণ` among session candidates: {candidates:?}"
    );
}

#[test]
fn spell_checker_validates_base_and_inflected_words() {
    let dict = shared_db();
    let checker = SpellChecker::new(dict);

    for valid in [
        "বাংলাদেশ",
        "ক্ষমা",
        "বিজ্ঞান",
        "অরুণ",
        "বাংলাদেশের",
        "আমাদের",
        "স্বাধীনতার",
    ] {
        assert!(checker.is_word_correct(valid), "expected `{valid}` valid");
    }

    // Decomposed nukta forms are denormalized before lookup.
    assert_eq!(unicode_denormalize("ব\u{09BC}র"), "রর");
    assert_eq!(unicode_denormalize("ড\u{09BC}গ"), "ড়গ");
    assert_eq!(unicode_denormalize("ঢ\u{09BC}"), "ঢ়");
    assert_eq!(unicode_denormalize("য\u{09BC}"), "য়");
    assert!(checker.is_word_correct("সময\u{09BC}")); // সময়
}

#[test]
fn spell_checker_handles_t_khandatta_and_ng_anusvara_stems() {
    let dict = WordDictionary::from_words_and_suffixes(
        &["উৎস", "হঠাৎ", "বাংলা", "সৎ", "সং"],
        &[("er", "ের"), ("o", "ও"), ("gulo", "গুলো")],
    );
    let checker = SpellChecker::new(Arc::new(dict));

    // সৎ + ের -> সতের, সং + ও -> সঙ্গো / সং -> সঙের
    assert!(checker.is_word_correct("সতের"));
    assert!(checker.is_word_correct("সঙের"));
}

#[test]
fn spell_checker_ignore_options_and_session_state() {
    let dict = shared_db();
    let mut checker = SpellChecker::new(dict);

    // Default IgnoreOptions ignores numbers, single-char, ancient Bangla, Assamese
    assert!(checker.is_word_correct("১২৩৪৫"));
    assert!(checker.is_word_correct("ক"));
    assert!(checker.is_word_correct("ৰাজ্য"));
    assert!(checker.is_word_correct("৳"));

    checker.set_ignore_options(IgnoreOptions {
        ignore_numbers: false,
        ignore_ancient_bangla: false,
        ignore_assamese: false,
        ignore_single_char: false,
    });
    assert!(!checker.is_word_correct("১২৩৪৫"));
    assert!(!checker.is_word_correct("ৰাজ্য"));

    assert!(!checker.is_word_correct("অরুনভুল"));
    checker.ignore_word("অরুনভুল");
    assert!(checker.is_word_correct("অরুনভুল"));
    checker.forget_session_ignores();
    assert!(!checker.is_word_correct("অরুনভুল"));

    checker.set_change_all("বাংলাদেস", "বাংলাদেশ");
    assert_eq!(checker.get_change_all("বাংলাদেস"), Some("বাংলাদেশ"));
}

#[test]
fn spell_checker_custom_dict_persistence_and_bugfix_fuzzy_suggestion() {
    let dict = shared_db();
    let mut custom = CustomDictionary::new();
    assert!(custom.add("অরুণকিউব"));
    assert!(custom.contains("অরুণকিউব"));

    let temp_dir = std::env::temp_dir().join("arun_predict_test_custom_dict");
    let file_path = temp_dir.join("CustomSpellingDictionary.dat");
    custom
        .save_atomic(&file_path)
        .expect("custom dictionary should save atomically");

    let reloaded =
        CustomDictionary::load_or_empty(&file_path).expect("custom dictionary should reload");
    assert!(reloaded.contains("অরুণকিউব"));
    let _ = std::fs::remove_dir_all(&temp_dir);

    let checker = SpellChecker::with_custom_dict(dict, reloaded);
    assert!(checker.is_word_correct("অরুণকিউব"));

    // 1-edit typo of custom word must return the custom word itself (Avro bugfix verification).
    let suggestions = checker.suggest_corrections("অরুনকিউব");
    assert!(
        suggestions.iter().any(|s| s == "অরুণকিউব"),
        "expected custom dict fuzzy match `অরুণকিউব`, got {suggestions:?}"
    );
}

#[test]
fn spell_checker_suggests_ranked_corrections_and_splits() {
    let dict = shared_db();
    let checker = SpellChecker::new(dict);

    let orun_sugg = checker.suggest_corrections("অরুন");
    assert!(
        orun_sugg.iter().any(|s| s == "অরুণ"),
        "expected `অরুণ` for `অরুন`, got {orun_sugg:?}"
    );

    let bd_sugg = checker.suggest_corrections("বাংলাদেস");
    assert_eq!(
        bd_sugg.first().map(String::as_str),
        Some("বাংলাদেশ"),
        "expected `বাংলাদেশ` ranked #1 for `বাংলাদেস`, got {bd_sugg:?}"
    );

    let split_sugg = checker.suggest_corrections("আমিবাংলা");
    assert!(
        split_sugg.iter().any(|s| s == "আমি বাংলা"),
        "expected split suggestion `আমি বাংলা`, got {split_sugg:?}"
    );

    // Check reverse_phonetic preserves ক্ষ -> kh and জ্ঞ -> gg
    assert_eq!(reverse_phonetic("ক্ষমা"), "khma");
    assert_eq!(reverse_phonetic("বিজ্ঞান"), "biggan");
}

#[test]
fn radix_trie_compression_prefix_boost_remove_and_memory() {
    let mut trie = RadixTrie::new();
    trie.insert("বাংলাদেশ", 200, false);
    assert_eq!(trie.node_count(), 2);

    trie.insert("বাংলা", 300, false);
    trie.insert("বাংলাদেশের", 100, false);
    assert_eq!(trie.node_count(), 4);

    trie.boost("বাংলাদেশের", 500, true);
    let matches = trie.prefix_matches("বাং", 5);
    assert_eq!(matches.len(), 3);
    assert_eq!(matches[0].word, "বাংলাদেশের");
    assert!(matches[0].is_user_word);
    assert_eq!(matches[0].frequency, 600);

    assert!(trie.remove("বাংলা"));
    assert!(!trie.contains("বাংলা"));
    // Single-child chain ("বাংলা" -> "দেশ") re-compresses into "বাংলাদেশ".
    assert_eq!(trie.node_count(), 3);
    assert!(trie.contains("বাংলাদেশ"));
    assert!(trie.contains("বাংলাদেশের"));

    assert!(trie.estimated_memory_bytes() > 0);
}

#[test]
fn starter_corpus_and_next_word_predictor_trigram_bigram_prefix_and_cap() {
    assert!(STARTER_UNIGRAMS.len() >= 500);
    assert!(STARTER_BIGRAMS.len() >= 300);
    assert!(STARTER_TRIGRAMS.len() >= 100);
    assert!(starter_corpus_memory_bytes() < 512 * 1024);

    let predictor = NextWordPredictor::new();
    let guard = PrivacyGuard::default();

    // Trigram context: "আমার সোনার" -> "বাংলা" #1
    let trigram_ctx = PredictionContext {
        prev2: Some("আমার"),
        prev1: Some("সোনার"),
        prefix: "",
    };
    let trigram_res = predictor.predict(&trigram_ctx, None, &guard, false, None, 5);
    assert!(!trigram_res.is_empty());
    assert_eq!(trigram_res[0].word, "বাংলা");

    // Bigram context: "কেমন" -> "আছেন" / "আছো" / "লাগছে"
    let bigram_ctx = PredictionContext {
        prev2: None,
        prev1: Some("কেমন"),
        prefix: "",
    };
    let bigram_res = predictor.predict(&bigram_ctx, None, &guard, false, None, 5);
    assert!(bigram_res.iter().any(|p| p.word == "আছেন"));

    // Prefix completion with context boost: "আমার" + "সো" -> "সোনার"
    let prefix_ctx = PredictionContext {
        prev2: None,
        prev1: Some("আমার"),
        prefix: "সো",
    };
    let prefix_res = predictor.predict(&prefix_ctx, None, &guard, false, None, 5);
    assert_eq!(prefix_res.first().map(|p| p.word.as_str()), Some("সোনার"));

    // max_suggestions cap: 0 -> empty, >5 -> capped at 5
    assert!(predictor
        .predict(&bigram_ctx, None, &guard, false, None, 0)
        .is_empty());
    let capped = predictor.predict(&bigram_ctx, None, &guard, false, None, 10);
    assert!(capped.len() <= 5);
}

#[test]
fn user_dictionary_and_sqlite_personal_learning_override_static_corpus() {
    let mut custom = CustomDictionary::new();
    custom.add("অরুণকিউব");
    let personal = vec!["প্রিয়বাংলা".to_string()];

    let mut predictor = NextWordPredictor::with_user_dictionary(&custom, &personal);
    assert!(predictor.contains_word("অরুণকিউব"));
    assert!(predictor.contains_word("প্রিয়বাংলা"));

    predictor.add_user_word("অরুণঅ্যাপ");
    predictor.sync_user_words(&[("অরুণটেস্ট".to_string(), 40)]);
    let guard = PrivacyGuard::default();

    let dict_prefix = predictor.predict(
        &PredictionContext {
            prev2: None,
            prev1: None,
            prefix: "অরুণ",
        },
        None,
        &guard,
        false,
        None,
        5,
    );
    assert!(dict_prefix.iter().any(|p| p.word == "অরুণকিউব"));
    assert!(dict_prefix.iter().any(|p| p.word == "অরুণটেস্ট"));

    predictor.remove_user_word("অরুণঅ্যাপ");
    assert!(!predictor.contains_word("অরুণঅ্যাপ"));

    // SQLite personal trigram overrides starter trigram "আমার সোনার -> বাংলা"
    let store = LearningStore::open_in_memory().unwrap();
    for ts in 100..103 {
        assert!(predictor
            .record_committed_sequence(
                &store,
                &guard,
                false,
                Some("notepad.exe"),
                Some("আমার"),
                Some("সোনার"),
                "দেশ",
                ts,
            )
            .unwrap());
    }

    let stats = store.learned_stats().unwrap();
    assert_eq!(
        stats,
        LearnedStats {
            word_count: 1,
            bigram_count: 1,
            trigram_count: 1,
        }
    );

    let trigram_res = predictor.predict(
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
    assert_eq!(trigram_res[0].word, "দেশ");
}

#[test]
fn privacy_guard_suppression_paused_read_only_and_clear_learned() {
    let mut predictor = NextWordPredictor::new();
    let store = LearningStore::open_in_memory().unwrap();
    let mut guard = PrivacyGuard::new(false, vec!["KeePass.exe".into()]);

    // Seed one personal word first
    assert!(predictor
        .record_committed_sequence(
            &store,
            &guard,
            false,
            Some("winword.exe"),
            Some("আমার"),
            Some("প্রিয়"),
            "গোপননয়",
            1,
        )
        .unwrap());

    // Password field suppresses recording AND predictions
    assert!(!predictor
        .record_committed_sequence(
            &store,
            &guard,
            true,
            Some("winword.exe"),
            Some("আমার"),
            Some("পাসওয়ার্ড"),
            "সিক্রেট",
            2,
        )
        .unwrap());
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
            Some("winword.exe"),
            5,
        )
        .is_empty());

    // Excluded app (case-insensitive) suppresses recording AND predictions
    assert!(guard.is_app_excluded(Some("KEEPASS.EXE")));
    assert!(!predictor
        .record_committed_sequence(
            &store,
            &guard,
            false,
            Some("keepass.exe"),
            Some("আমার"),
            Some("নাম"),
            "গোপন",
            3,
        )
        .unwrap());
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
            Some("KEEPASS.EXE"),
            5,
        )
        .is_empty());

    // Learning paused: recording stops, read-only prediction still works!
    guard.set_learning_paused(true);
    assert!(!predictor
        .record_committed_sequence(
            &store,
            &guard,
            false,
            Some("winword.exe"),
            Some("আমি"),
            Some("ভালো"),
            "নতুনশব্দ",
            4,
        )
        .unwrap());
    assert_eq!(store.word_frequency("নতুনশব্দ").unwrap(), 0);
    assert!(!predictor.contains_word("নতুনশব্দ"));

    let paused_preds = predictor.predict(
        &PredictionContext {
            prev2: Some("আমার"),
            prev1: Some("সোনার"),
            prefix: "",
        },
        Some(&store),
        &guard,
        false,
        Some("winword.exe"),
        5,
    );
    assert!(!paused_preds.is_empty());
    assert_eq!(paused_preds[0].word, "বাংলা");

    // Clear learned resets SQLite AND in-memory Trie back to starter baseline
    predictor.clear_learned(&store).unwrap();
    assert_eq!(store.learned_stats().unwrap(), LearnedStats::default());
    assert!(!predictor.contains_word("গোপননয়"));
    assert!(predictor.contains_word("বাংলা"));
}

#[test]
fn memory_budget_and_keystroke_latency_targets_hold() {
    let predictor = NextWordPredictor::new();
    let stats = predictor.memory_usage_bytes();
    println!(
        "starter_unigrams={}, starter_bigrams={}, starter_trigrams={}, starter_static_bytes={}, predictor_stats={stats:?}",
        STARTER_UNIGRAMS.len(),
        STARTER_BIGRAMS.len(),
        STARTER_TRIGRAMS.len(),
        starter_corpus_memory_bytes(),
    );
    assert_eq!(
        stats.total_bytes,
        stats.trie_bytes + stats.bigram_bytes + stats.trigram_bytes
    );
    assert!(
        stats.total_bytes < 4 * 1024 * 1024,
        "predictor memory exceeded 4 MB budget: {} bytes",
        stats.total_bytes
    );
    assert!(
        stats.total_bytes < 1024 * 1024,
        "predictor memory exceeded 1 MB compact target: {} bytes",
        stats.total_bytes
    );

    let store = LearningStore::open_in_memory().unwrap();
    let guard = PrivacyGuard::default();
    let ctx = PredictionContext {
        prev2: Some("আমার"),
        prev1: Some("সোনার"),
        prefix: "বাং",
    };

    let start = Instant::now();
    for _ in 0..100 {
        let res = predictor.predict(&ctx, Some(&store), &guard, false, Some("notepad.exe"), 5);
        assert!(!res.is_empty());
    }
    let avg_ms = (start.elapsed().as_secs_f64() * 1000.0) / 100.0;
    assert!(
        avg_ms < 5.0,
        "average prediction latency exceeded 5ms budget: {avg_ms:.3}ms"
    );
}
