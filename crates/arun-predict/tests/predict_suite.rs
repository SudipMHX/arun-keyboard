use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use arun_phonetic::{PhoneticOptions, PhoneticSession};
use arun_predict::{
    build_phonetic_regex, levenshtein_chars, reverse_phonetic, unicode_denormalize,
    CustomDictionary, IgnoreOptions, PhoneticSearchEngine, SpellChecker, WordBucket,
    WordDictionary,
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
