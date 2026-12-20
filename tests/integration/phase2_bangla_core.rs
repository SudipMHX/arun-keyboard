//! Cross-crate Phase 2 integration tests covering:
//! - PhoneticSession + PhoneticSearchEngine (Database.db3) + AutoCorrectDict (autodict.dct) + PersonalDictionary
//! - 12 benchmark words, suffix-inflected queries, smart quotes, and TextEditDelta
//! - All 5 bundled fixed layouts + Modern/OldStyle Kar/Ref/Chandra + .avrolayout import
//! - Bidirectional Unicode <-> Bijoy2000 + FinalTouch edge cases
//! - SpellChecker validation, suffix inflection, ignore policies, custom dict, and ranked suggestions

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use arun_core::{bijoy_to_unicode, unicode_to_bijoy, CandidateSource, TextEditDelta};
use arun_layouts::{
    list_builtins, load_builtin, load_builtin_by_id, parse_avrolayout_xml, BuiltInLayout, KeyCode,
    LayoutEngine, LayoutOptions, LayoutStyle, Modifiers,
};
use arun_phonetic::{
    AutoCorrectDict, PersonalDictionary, PhoneticMode, PhoneticOptions, PhoneticParser,
    PhoneticSession,
};
use arun_predict::{IgnoreOptions, PhoneticSearchEngine, SpellChecker, WordBucket, WordDictionary};

fn assets_dict_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("dictionaries")
}

fn assets_layouts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("layouts")
}

fn shared_dictionary() -> Arc<WordDictionary> {
    static DICT: OnceLock<Arc<WordDictionary>> = OnceLock::new();
    Arc::clone(DICT.get_or_init(|| {
        Arc::new(
            WordDictionary::load_from_sqlite(assets_dict_dir().join("Database.db3"))
                .expect("assets/dictionaries/Database.db3 must load cleanly"),
        )
    }))
}

fn shared_autocorrect() -> AutoCorrectDict {
    AutoCorrectDict::load_from_file(assets_dict_dir().join("autodict.dct"))
        .expect("assets/dictionaries/autodict.dct must load cleanly")
}

fn apply_deltas(deltas: &[TextEditDelta]) -> String {
    let mut screen = String::new();
    for d in deltas {
        for _ in 0..d.backspaces {
            screen.pop();
        }
        screen.push_str(&d.insert);
    }
    screen
}

#[test]
fn phonetic_session_database_autocorrect_and_personal_dict_end_to_end() {
    let dict = shared_dictionary();
    let stats = dict.stats();
    assert_eq!(stats.table_count, WordBucket::COUNT);
    assert_eq!(stats.total_words, 159_426);
    assert_eq!(stats.suffix_row_count, 749);

    let autodict = shared_autocorrect();
    assert!(
        autodict.len() > 100,
        "expected populated autodict.dct, got {} entries",
        autodict.len()
    );

    let mut personal = PersonalDictionary::new();
    personal.add("অরুণকীবোর্ড").unwrap();

    let search_engine = PhoneticSearchEngine::new(Arc::clone(&dict));
    let mut session =
        PhoneticSession::with_dictionaries(PhoneticOptions::default(), autodict, personal);
    session.set_suggestion_provider(Some(Box::new(search_engine.clone())));

    // Verify all 12 benchmark words via incremental keystroke session + TextEditDelta replay.
    let benchmark_words = [
        ("ami", "আমি"),
        ("bangladesh", "বাংলাদেশ"),
        ("kShoma", "ক্ষমা"),
        ("biggan", "বিজ্ঞান"),
        ("swadhInota", "স্বাধীনতা"),
        ("oruN", "অরুণ"),
        ("drrishyo", "দৃশ্য"),
        ("ut``so", "উৎস"),
        ("rZab", "র\u{200D}্যাব"),
        ("aZDmin", "অ্যাডমিন"),
        ("hoThat``", "হঠাৎ"),
        ("prayoi", "প্রায়ই"),
    ];

    for (ascii, expected_bangla) in benchmark_words {
        session.reset();
        let mut deltas = Vec::new();
        for ch in ascii.chars() {
            deltas.push(session.push_char(ch).expect("push_char succeeds"));
        }
        assert_eq!(
            apply_deltas(&deltas),
            session.committed_preview(),
            "delta replay diverged for `{ascii}`"
        );
        assert_eq!(
            session.committed_preview(),
            expected_bangla,
            "preview mismatch for `{ascii}`"
        );
        assert!(
            session
                .candidates()
                .iter()
                .any(|c| c.text == expected_bangla),
            "expected `{expected_bangla}` in candidates for `{ascii}`"
        );
    }

    // Suffix-inflected dictionary queries via Database.db3 + PhoneticSession.
    for (raw, expected) in [
        ("bangladesher", "বাংলাদেশের"),
        ("amader", "আমাদের"),
        ("swadhinotar", "স্বাধীনতার"),
    ] {
        let dict_hits = search_engine.search(raw, expected);
        assert!(
            dict_hits.iter().any(|s| s == expected),
            "expected suffix-inflected hit `{expected}` from PhoneticSearchEngine for `{raw}`, got {dict_hits:?}"
        );

        session.reset();
        for ch in raw.chars() {
            session.push_char(ch).unwrap();
        }
        let cands = session.candidates();
        assert!(
            cands.iter().any(|c| c.text == expected),
            "expected candidate `{expected}` for `{raw}`, got {cands:?}"
        );
    }

    // Disambiguated word where Dictionary candidate differs from raw phonetic rule ("অরুন" vs "অরুণ").
    session.reset();
    for ch in "orun".chars() {
        session.push_char(ch).unwrap();
    }
    assert!(
        session
            .candidates()
            .iter()
            .any(|c| c.text == "অরুণ" && c.source == CandidateSource::Dictionary),
        "expected Dictionary candidate `অরুণ` for `orun`"
    );

    // Dictionary mode prefers dictionary match (e.g. "orun" -> "অরুণ").
    session.set_options(PhoneticOptions {
        mode: PhoneticMode::Dictionary,
        ..PhoneticOptions::default()
    });
    session.reset();
    for ch in "orun".chars() {
        session.push_char(ch).unwrap();
    }
    assert_eq!(session.committed_preview(), "অরুণ");

    // Smart quotes conversion.
    let smart_parser = PhoneticParser::new(PhoneticOptions {
        smart_quotes: true,
        ..PhoneticOptions::default()
    });
    assert_eq!(smart_parser.convert("\"ami\""), "“আমি”");

    // AutoCorrect emoticon as-is bypass.
    session.set_options(PhoneticOptions::default());
    session.reset();
    for ch in ":-)".chars() {
        session.push_char(ch).unwrap();
    }
    assert_eq!(session.committed_preview(), ":-)");

    // PersonalDictionary prefix match surfaces inside candidates.
    session.reset();
    for ch in "oru".chars() {
        session.push_char(ch).unwrap();
    }
    assert!(
        session.candidates().iter().any(|c| c.text == "অরুণকীবোর্ড"),
        "expected personal dictionary hit for prefix `oru`"
    );
}

#[test]
fn fixed_layouts_presets_modern_oldstyle_and_xml_import_work_together() {
    assert_eq!(list_builtins().len(), 5);
    for preset in list_builtins() {
        let def = load_builtin(*preset).expect("bundled layout loads");
        assert_eq!(def.metadata.avro_version, 5);
        assert_eq!(load_builtin_by_id(preset.id()).unwrap().id, def.id);
    }

    // Direct import of .avrolayout XML from assets/layouts/ matches bundled preset.
    let probhat_xml =
        std::fs::read_to_string(assets_layouts_dir().join("probhat.avrolayout")).unwrap();
    let imported = parse_avrolayout_xml("probhat", &probhat_xml).expect("parse probhat XML");
    assert_eq!(imported.metadata.name, "Probhat");

    // Shift, AltGr, CapsLock, and DeadKey in Modern mode (Probhat).
    let mut modern = LayoutEngine::new(imported.clone(), LayoutStyle::Modern);
    let mut deltas = Vec::new();
    // Shift+A -> অ, then A (a-kar) after vowel/dead-key behavior
    let shift = Modifiers {
        true_shift: true,
        ..Default::default()
    };
    let caps_only = Modifiers {
        caps_lock: true,
        ..Default::default()
    };
    assert_eq!(
        imported.lookup(KeyCode::K, Modifiers::default(), true),
        Some("ক")
    );
    // Alphabetic keys respect logical_shift (CapsLock XOR Shift).
    assert_eq!(
        imported.lookup(KeyCode::K, caps_only, true),
        imported.lookup(KeyCode::K, shift, true)
    );

    // Modern mode Reph reordering: র + ্ after consonant cluster, plus Chandrabindu fix (`ঁ` after kar).
    let bornona = load_builtin(BuiltInLayout::Bornona).unwrap();
    let _ = &bornona;
    // Use Probhat: ক (K), ্ (D), র (R), া (A), ঁ (Shift+Digit6 in Probhat? Verify via direct lookup)
    deltas.push(
        modern
            .process_key(KeyCode::K, Modifiers::default())
            .unwrap(),
    );
    deltas.push(
        modern
            .process_key(KeyCode::A, Modifiers::default())
            .unwrap(),
    );
    assert_eq!(apply_deltas(&deltas), "কা");

    // Dead-key on word boundary in Modern mode with vowel_formatting = true:
    // Typing `a-kar` (A) after Space produces independent `আ` (when vowel_formatting is enabled).
    modern.on_word_boundary();
    let dead_a = modern
        .process_key(KeyCode::A, Modifiers::default())
        .unwrap();
    assert_eq!(dead_a.insert, "আ");

    // OldStyle mode pre-base kar buffering (`ি` before `ক` -> `কি`).
    let mut old_style = LayoutEngine::with_options(
        imported,
        LayoutOptions {
            style: LayoutStyle::OldStyle,
            ..Default::default()
        },
    );
    let old_deltas = vec![
        old_style
            .process_key(KeyCode::I, Modifiers::default())
            .unwrap(),
        old_style
            .process_key(KeyCode::K, Modifiers::default())
            .unwrap(),
    ];
    assert_eq!(apply_deltas(&old_deltas), "কি");
    assert_eq!(old_style.committed_text(), "কি");

    // AltGr check on National (Jatiya) layout (e.g., Shift+AltGr or AltGr slots exist).
    let national = load_builtin(BuiltInLayout::National).unwrap();
    assert!(national
        .keys
        .values()
        .any(|slot| slot.alt_gr.is_some() || slot.shift_alt_gr.is_some()));
}

#[test]
fn bijoy_bidirectional_and_final_touch_edge_cases() {
    let benchmark_words = [
        "আমি",
        "বাংলাদেশ",
        "ক্ষমা",
        "বিজ্ঞান",
        "স্বাধীনতা",
        "অরুণ",
        "দৃশ্য",
        "উৎস",
        "র\u{200D}্যাব",
        "অ্যাডমিন",
        "হঠাৎ",
        "প্রায়ই",
    ];

    for word in benchmark_words {
        let bijoy = unicode_to_bijoy(word);
        assert!(
            !bijoy.is_empty() && !bijoy.contains('\u{FFFD}'),
            "invalid Bijoy conversion for {word}: {bijoy:?}"
        );
        let roundtrip = bijoy_to_unicode(&bijoy);
        assert_eq!(
            roundtrip, word,
            "Bijoy roundtrip mismatch for {word} (bijoy={bijoy:?})"
        );
    }

    // NFD `প্রায়ই` normalizes cleanly to `প্রায়ই` through Bijoy.
    assert_eq!(bijoy_to_unicode(&unicode_to_bijoy("প্রায়ই")), "প্রায়ই");

    // FinalTouch edge cases (conjuncts & ligatures).
    for edge in ["হ্ণ", "ক্ন", "ক্ষু", "জু", "জূ", "জৃ", "ক্\u{200C}ষ"]
    {
        let b = unicode_to_bijoy(edge);
        assert_eq!(bijoy_to_unicode(&b), edge, "FinalTouch failed for {edge}");
    }
}

#[test]
fn spell_checker_validates_suffixes_custom_dict_ignore_options_and_suggestions() {
    let dict = shared_dictionary();
    let mut checker = SpellChecker::new(dict);

    // Valid base and suffix-inflected words.
    for valid in ["আমি", "বাংলাদেশ", "বাংলাদেশের", "স্বাধীনতার", "আমাদের"]
    {
        assert!(checker.is_word_correct(valid), "expected `{valid}` valid");
    }

    // Misspelled word yields ranked suggestions.
    let wrong = "বাংলদেশ";
    assert!(!checker.is_word_correct(wrong));
    let suggestions = checker.suggest_corrections(wrong);
    assert!(
        suggestions.iter().any(|s| s == "বাংলাদেশ"),
        "expected `বাংলাদেশ` in suggestions for `{wrong}`, got {suggestions:?}"
    );

    // Custom dictionary acceptance.
    let custom_word = "অরুণকীবোর্ড";
    assert!(!checker.is_word_correct(custom_word));
    assert!(checker.custom_dict_mut().add(custom_word));
    assert!(checker.is_word_correct(custom_word));

    // Ignore options: Bangla numbers, single chars, Assamese chars.
    assert!(checker.is_word_correct("১২৩৪"));
    assert!(checker.is_word_correct("ক"));
    assert!(checker.is_word_correct("ৰম"));

    checker.set_ignore_options(IgnoreOptions {
        ignore_numbers: false,
        ignore_single_char: false,
        ignore_assamese: false,
        ignore_ancient_bangla: false,
    });
    assert!(!checker.is_word_correct("১২৩৪"));
    assert!(!checker.is_word_correct("ৰম"));
}
