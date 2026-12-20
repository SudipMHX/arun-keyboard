//! Phase 2 Release-Mode Performance Benchmark Harness for অরুণ : ARUN.
//!
//! Run with:
//! `cargo run --manifest-path benchmarks/Cargo.toml --release`

use std::hint::black_box;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use arun_core::{
    bijoy_to_unicode, unicode_to_bijoy, AppearanceConfig, ArunConfig, InputMethodMode,
    OutputEncoding, TypingLanguage, TypingPreviewMode, VoiceState,
};
use arun_desktop_lib::desktop_services::ThemePresetPackage;
use arun_desktop_lib::ime_worker::{ImeCompositionState, ImeOutputAction};
use arun_desktop_lib::state::TypingStatus;
use arun_hook::{build_delta_plan, HookFilterState, HotkeyBinding, HotkeySet, KeyEvent};
use arun_layouts::{
    load_builtin, parse_avrolayout_xml, BuiltInLayout, KeyCode, LayoutEngine, LayoutStyle,
    Modifiers,
};
use arun_phonetic::{AutoCorrectDict, PhoneticOptions, PhoneticParser, PhoneticSession};
use arun_predict::{
    LearningStore, NextWordPredictor, PhoneticSearchEngine, PredictionContext, PrivacyGuard,
    SpellChecker, WordDictionary,
};

const BUDGET_US: f64 = 5_000.0; // < 5 ms keystroke / candidate budget

#[derive(Debug)]
struct Stats {
    min_us: f64,
    median_us: f64,
    p95_us: f64,
    p99_us: f64,
    max_us: f64,
}

fn summarize(mut samples: Vec<Duration>) -> Stats {
    samples.sort_unstable();
    let n = samples.len();
    let to_us = |d: Duration| d.as_secs_f64() * 1_000_000.0;
    let pct = |p: f64| -> f64 {
        let idx = ((n - 1) as f64 * p).round() as usize;
        to_us(samples[idx.min(n - 1)])
    };
    Stats {
        min_us: to_us(samples[0]),
        median_us: pct(0.50),
        p95_us: pct(0.95),
        p99_us: pct(0.99),
        max_us: to_us(samples[n - 1]),
    }
}

fn bench<F: FnMut()>(warmup: usize, iters: usize, mut f: F) -> Stats {
    for _ in 0..warmup {
        f();
    }
    let mut samples = Vec::with_capacity(iters);
    for _ in 0..iters {
        let start = Instant::now();
        f();
        samples.push(start.elapsed());
    }
    summarize(samples)
}

fn print_row(label: &str, stats: &Stats, check_budget: bool) {
    let status = if !check_budget {
        "INFO"
    } else if stats.p99_us < BUDGET_US && stats.max_us < BUDGET_US {
        "PASS (<5ms)"
    } else if stats.p99_us < BUDGET_US {
        "WARN (max>=5ms)"
    } else {
        "FAIL (>=5ms)"
    };
    println!(
        "{label:<44} | min={:>8.1}us | p50={:>8.1}us | p95={:>8.1}us | p99={:>8.1}us | max={:>8.1}us | {status}",
        stats.min_us, stats.median_us, stats.p95_us, stats.p99_us, stats.max_us
    );
}

fn main() {
    let db_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("dictionaries")
        .join("Database.db3");

    println!("=== অরুণ : ARUN Phase 2 Release Benchmarks ===");
    println!("Database path: {}", db_path.display());

    // 1. Database.db3 cold load time (3 iterations)
    let db_stats = bench(0, 3, || {
        let loaded = WordDictionary::load_from_sqlite(&db_path).expect("load Database.db3");
        black_box(loaded.stats().total_words);
    });
    print_row("Database.db3 cold load (159,426+749)", &db_stats, false);

    let dict = Arc::new(WordDictionary::load_from_sqlite(&db_path).expect("load Database.db3"));
    println!(
        "Loaded {} words across {} tables + {} suffix rows.\n",
        dict.stats().total_words,
        dict.stats().table_count,
        dict.stats().suffix_row_count
    );

    // 2. PhoneticParser::convert latency (per word & per keystroke across 12 words)
    let parser = PhoneticParser::new(PhoneticOptions::default());
    let bench_inputs = [
        "ami",
        "bangladesh",
        "kShoma",
        "biggan",
        "swadhInota",
        "oruN",
        "drrishyo",
        "ut``so",
        "rZab",
        "aZDmin",
        "hoThat``",
        "prayoi",
    ];

    let parse_word_stats = bench(100, 1000, || {
        for w in bench_inputs {
            black_box(parser.convert(black_box(w)));
        }
    });
    print_row(
        "PhoneticParser::convert (batch of 12 words)",
        &parse_word_stats,
        true,
    );

    let total_chars: usize = bench_inputs.iter().map(|s| s.len()).sum();
    let parse_keystroke_stats = bench(100, 1000, || {
        let out = parser.convert(black_box("bangladesh"));
        black_box(out);
    });
    print_row(
        "PhoneticParser::convert (single word 'bangladesh')",
        &parse_keystroke_stats,
        true,
    );
    println!(
        "  (avg per-char across 12 words: ~{:.2} us/keystroke over {total_chars} chars)",
        parse_word_stats.median_us / total_chars as f64
    );

    // 3. PhoneticSearchEngine::search on real Database.db3
    let search_engine = PhoneticSearchEngine::new(Arc::clone(&dict));
    println!("\n--- PhoneticSearchEngine::search (real Database.db3) ---");
    for (raw, phonetic) in [
        ("ami", "আমি"),
        ("bangladesh", "বাংলাদেশ"),
        ("kShoma", "ক্ষমা"),
        ("swadhinota", "স্বাধীনতা"),
        ("bangladesher", "বাংলাদেশের"),
    ] {
        let s = bench(2, 20, || {
            let res = search_engine.search(black_box(raw), black_box(phonetic));
            black_box(res.len());
        });
        print_row(&format!("search('{raw}')"), &s, true);
    }

    println!("\n--- PhoneticSearchEngine::search worst-case 1-char prefixes ---");
    for (raw, phonetic) in [("a", "আ"), ("b", "ব"), ("k", "ক"), ("s", "স")] {
        let s = bench(1, 10, || {
            let res = search_engine.search(black_box(raw), black_box(phonetic));
            black_box(res.len());
        });
        print_row(&format!("search_1char('{raw}')"), &s, true);
    }

    // 4. LayoutEngine keystroke latency (Modern & OldStyle)
    println!("\n--- LayoutEngine::process_key ---");
    let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let mut modern_engine = LayoutEngine::new(probhat.clone(), LayoutStyle::Modern);
    let modern_stats = bench(200, 2000, || {
        let d = modern_engine.process_key(black_box(KeyCode::K), Modifiers::default());
        black_box(d);
        let d2 = modern_engine.process_key(black_box(KeyCode::A), Modifiers::default());
        black_box(d2);
        modern_engine.on_word_boundary();
    });
    print_row("LayoutEngine::Modern (2-key syllable)", &modern_stats, true);

    let mut old_engine = LayoutEngine::new(probhat, LayoutStyle::OldStyle);
    let old_stats = bench(200, 2000, || {
        let d = old_engine.process_key(black_box(KeyCode::I), Modifiers::default());
        black_box(d);
        let d2 = old_engine.process_key(black_box(KeyCode::K), Modifiers::default());
        black_box(d2);
        old_engine.on_word_boundary();
    });
    print_row("LayoutEngine::OldStyle (2-key syllable)", &old_stats, true);

    // 5. Bidirectional Bijoy conversion latency
    println!("\n--- Unicode <-> Bijoy2000 (12 benchmark words) ---");
    let bangla_words = [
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
    let bijoy_words: Vec<String> = bangla_words.iter().map(|w| unicode_to_bijoy(w)).collect();

    let u2b_stats = bench(100, 1000, || {
        for w in bangla_words {
            black_box(unicode_to_bijoy(black_box(w)));
        }
    });
    print_row("unicode_to_bijoy (12 words)", &u2b_stats, true);

    let b2u_stats = bench(100, 1000, || {
        for w in &bijoy_words {
            black_box(bijoy_to_unicode(black_box(w)));
        }
    });
    print_row("bijoy_to_unicode (12 words)", &b2u_stats, true);

    // 6. SpellChecker::suggest_corrections latency
    println!("\n--- SpellChecker::suggest_corrections ---");
    let spell = SpellChecker::new(Arc::clone(&dict));
    for wrong in ["বাংলদেশ", "বিগ্যান", "ক্ষাম", "স্বাধিনতা"]
    {
        let s = bench(1, 10, || {
            let res = spell.suggest_corrections(black_box(wrong));
            black_box(res.len());
        });
        print_row(&format!("suggest_corrections('{wrong}')"), &s, false);
    }

    // 7. Phase 3 Win32 Hook Callback Filter & IME Composition + SendInput Plan
    println!("\n=== Phase 3 Hook Filter & IME Worker Hot Paths ===");
    let filter = HookFilterState::new(true, true, true);
    filter.set_hotkeys(&HotkeySet {
        toggle_language: HotkeyBinding::parse("F12"),
        toggle_output_encoding: HotkeyBinding::parse("Shift+F12"),
        voice_typing: HotkeyBinding::parse("Ctrl+Shift+V"),
        on_screen_keyboard: HotkeyBinding::parse("Ctrl+Shift+K"),
    });

    let key_a_down = KeyEvent {
        vk_code: 0x41,
        key_down: true,
        ..KeyEvent::default()
    };
    let key_a_up = KeyEvent {
        vk_code: 0x41,
        key_down: false,
        ..KeyEvent::default()
    };
    let ctrl_c = KeyEvent {
        vk_code: 0x43,
        ctrl: true,
        key_down: true,
        ..KeyEvent::default()
    };

    let hook_key_stats = bench(500, 10_000, || {
        let out = filter.evaluate_key(black_box(&key_a_down));
        black_box(out);
        filter.decrement_pending_keys();
        let out_up = filter.evaluate_key(black_box(&key_a_up));
        black_box(out_up);
    });
    print_row(
        "HookFilterState::evaluate_key (down+up)",
        &hook_key_stats,
        true,
    );

    let hook_ctrl_stats = bench(500, 10_000, || {
        let out = filter.evaluate_key(black_box(&ctrl_c));
        black_box(out);
    });
    print_row(
        "HookFilterState::evaluate_key (Ctrl+C)",
        &hook_ctrl_stats,
        true,
    );

    let config = ArunConfig::default();
    let learning = LearningStore::open_in_memory().expect("open learning store");
    let mut predictor_rule = NextWordPredictor::new();
    let probhat_def = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let mut fixed_layout = LayoutEngine::new(probhat_def.clone(), LayoutStyle::Modern);

    // 7a. Full IME pipeline (Rule-only Phonetic -> Delta -> build_delta_plan)
    let mut ime_rule = ImeCompositionState::default();
    let mut phonetic_rule = PhoneticSession::new(PhoneticOptions::default());
    let phonetic_status = TypingStatus {
        language: TypingLanguage::Bangla,
        input_mode: InputMethodMode::Phonetic,
        preview_mode: TypingPreviewMode::ClassicPreview,
        output_encoding: OutputEncoding::Unicode,
        voice_state: VoiceState::Idle,
    };
    let word_vks = [0x41u32, 0x4D, 0x49, 0x20]; // "ami "
    let ime_rule_stats = bench(50, 500, || {
        for &vk in &word_vks {
            let ev = KeyEvent {
                vk_code: vk,
                key_down: true,
                ..KeyEvent::default()
            };
            let _ = filter.evaluate_key(black_box(&ev));
            let actions = ime_rule.process_key(
                &ev,
                &mut phonetic_rule,
                &mut fixed_layout,
                &learning,
                &phonetic_status,
                &config,
                &mut predictor_rule,
            );
            for act in &actions {
                if let ImeOutputAction::ApplyDelta(d) = act {
                    black_box(build_delta_plan(d));
                }
            }
            filter.decrement_pending_keys();
        }
    });
    print_row("IME pipeline (Phonetic rule 'ami ')", &ime_rule_stats, true);

    // 7b. Full IME pipeline with real Database.db3 + autodict.dct
    let autodict_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("dictionaries")
        .join("autodict.dct");
    let autodict = AutoCorrectDict::load_from_file(autodict_path).expect("load autodict.dct");
    let mut phonetic_db = PhoneticSession::with_dictionaries(
        PhoneticOptions::default(),
        autodict,
        Default::default(),
    );
    phonetic_db.set_suggestion_provider(Some(Box::new(search_engine)));
    let mut ime_db = ImeCompositionState::default();
    let mut db_layout = LayoutEngine::new(probhat_def.clone(), LayoutStyle::Modern);
    let mut predictor_db = NextWordPredictor::new();

    let bangla_vks = [0x42u32, 0x41, 0x4E, 0x47, 0x4C, 0x41, 0x20]; // "bangla "
    let ime_db_stats = bench(5, 30, || {
        for &vk in &bangla_vks {
            let ev = KeyEvent {
                vk_code: vk,
                key_down: true,
                ..KeyEvent::default()
            };
            let _ = filter.evaluate_key(black_box(&ev));
            let actions = ime_db.process_key(
                &ev,
                &mut phonetic_db,
                &mut db_layout,
                &learning,
                &phonetic_status,
                &config,
                &mut predictor_db,
            );
            for act in &actions {
                if let ImeOutputAction::ApplyDelta(d) = act {
                    black_box(build_delta_plan(d));
                }
            }
            filter.decrement_pending_keys();
        }
    });
    print_row(
        "IME pipeline (DB.db3 'bangla ' 7 keys)",
        &ime_db_stats,
        false,
    );

    // Multi-keystroke 3-key DB-backed word ('ami' + reset)
    let ime_ami_db_stats = bench(5, 40, || {
        for &vk in &[0x41u32, 0x4D, 0x49] {
            let ev = KeyEvent {
                vk_code: vk,
                key_down: true,
                ..KeyEvent::default()
            };
            let _ = filter.evaluate_key(black_box(&ev));
            let actions = ime_db.process_key(
                &ev,
                &mut phonetic_db,
                &mut db_layout,
                &learning,
                &phonetic_status,
                &config,
                &mut predictor_db,
            );
            for act in &actions {
                if let ImeOutputAction::ApplyDelta(d) = act {
                    black_box(build_delta_plan(d));
                }
            }
            filter.decrement_pending_keys();
        }
        let _ =
            ime_db.process_dismiss_candidate(&mut phonetic_db, &mut db_layout, &phonetic_status);
    });
    print_row(
        "IME pipeline (DB.db3 'ami' 3 keys+reset)",
        &ime_ami_db_stats,
        false,
    );

    // Single-keystroke DB-backed IME latency (typing 'i' onto "am" -> "আমি")
    let mut single_key_samples = Vec::with_capacity(60);
    for iter in 0..65 {
        for &vk in &[0x41u32, 0x4D] {
            let ev = KeyEvent {
                vk_code: vk,
                key_down: true,
                ..KeyEvent::default()
            };
            let _ = ime_db.process_key(
                &ev,
                &mut phonetic_db,
                &mut db_layout,
                &learning,
                &phonetic_status,
                &config,
                &mut predictor_db,
            );
        }
        let ev_i = KeyEvent {
            vk_code: 0x49,
            key_down: true,
            ..KeyEvent::default()
        };
        let start = Instant::now();
        let _ = filter.evaluate_key(black_box(&ev_i));
        let actions = ime_db.process_key(
            &ev_i,
            &mut phonetic_db,
            &mut db_layout,
            &learning,
            &phonetic_status,
            &config,
            &mut predictor_db,
        );
        for act in &actions {
            if let ImeOutputAction::ApplyDelta(d) = act {
                black_box(build_delta_plan(d));
            }
        }
        filter.decrement_pending_keys();
        let elapsed = start.elapsed();
        if iter >= 5 {
            single_key_samples.push(elapsed);
        }
        let _ =
            ime_db.process_dismiss_candidate(&mut phonetic_db, &mut db_layout, &phonetic_status);
    }
    let ime_single_db_stats = summarize(single_key_samples);
    print_row(
        "IME single-keystroke (DB.db3 'am'+'i')",
        &ime_single_db_stats,
        true,
    );

    // 8. Phase 4 Next-Word Predictor, SQLite LearningStore & Memory Budget
    println!("\n=== Phase 4 Next-Word Prediction & Memory Budget ===");
    let predictor_init_stats = bench(2, 20, || {
        let p = NextWordPredictor::new();
        black_box(p.memory_usage_bytes().total_bytes);
    });
    print_row(
        "NextWordPredictor::new (cold init)",
        &predictor_init_stats,
        false,
    );

    let mut predictor = NextWordPredictor::new();
    let mem_stats = predictor.memory_usage_bytes();
    println!(
        "PredictorMemoryStats: trie_bytes={} bigram_bytes={} trigram_bytes={} total_bytes={} ({:.2} KiB / budget < 2048 KiB)",
        mem_stats.trie_bytes,
        mem_stats.bigram_bytes,
        mem_stats.trigram_bytes,
        mem_stats.total_bytes,
        mem_stats.total_bytes as f64 / 1024.0
    );
    assert!(
        mem_stats.total_bytes < 2 * 1024 * 1024,
        "PredictorMemoryStats exceeded 2 MiB budget: {}",
        mem_stats.total_bytes
    );

    let guard = PrivacyGuard::default();
    let trigram_ctx = PredictionContext {
        prev2: Some("আমার"),
        prev1: Some("সোনার"),
        prefix: "",
    };
    let bigram_ctx = PredictionContext {
        prev2: None,
        prev1: Some("আমি"),
        prefix: "",
    };
    let prefix_ctx = PredictionContext {
        prev2: Some("আমার"),
        prev1: Some("সোনার"),
        prefix: "বাং",
    };

    let trigram_inmem_stats = bench(200, 2000, || {
        let res = predictor.predict(black_box(&trigram_ctx), None, &guard, false, None, 5);
        black_box(res.len());
    });
    print_row(
        "predict (trigram hit, in-memory)",
        &trigram_inmem_stats,
        true,
    );

    let bigram_inmem_stats = bench(200, 2000, || {
        let res = predictor.predict(black_box(&bigram_ctx), None, &guard, false, None, 5);
        black_box(res.len());
    });
    print_row("predict (bigram hit, in-memory)", &bigram_inmem_stats, true);

    let prefix_inmem_stats = bench(200, 2000, || {
        let res = predictor.predict(black_box(&prefix_ctx), None, &guard, false, None, 5);
        black_box(res.len());
    });
    print_row(
        "predict (prefix RadixTrie, in-memory)",
        &prefix_inmem_stats,
        true,
    );

    let pred_store = LearningStore::open_in_memory().expect("open phase4 bench store");
    for ts in 1..=20 {
        let _ = predictor.record_committed_sequence(
            &pred_store,
            &guard,
            false,
            Some("notepad.exe"),
            Some("আমার"),
            Some("সোনার"),
            "বাংলা",
            ts,
        );
        let _ = predictor.record_committed_sequence(
            &pred_store,
            &guard,
            false,
            Some("notepad.exe"),
            Some("আমি"),
            Some("বাংলা"),
            "ভালোবাসি",
            ts + 100,
        );
    }

    let trigram_sqlite_stats = bench(100, 1000, || {
        let res = predictor.predict(
            black_box(&trigram_ctx),
            Some(&pred_store),
            &guard,
            false,
            Some("notepad.exe"),
            5,
        );
        black_box(res.len());
    });
    print_row(
        "predict (trigram + SQLite store)",
        &trigram_sqlite_stats,
        true,
    );

    let bigram_sqlite_stats = bench(100, 1000, || {
        let res = predictor.predict(
            black_box(&bigram_ctx),
            Some(&pred_store),
            &guard,
            false,
            Some("notepad.exe"),
            5,
        );
        black_box(res.len());
    });
    print_row(
        "predict (bigram + SQLite store)",
        &bigram_sqlite_stats,
        true,
    );

    let prefix_sqlite_stats = bench(100, 1000, || {
        let res = predictor.predict(
            black_box(&prefix_ctx),
            Some(&pred_store),
            &guard,
            false,
            Some("notepad.exe"),
            5,
        );
        black_box(res.len());
    });
    print_row(
        "predict (prefix + SQLite store)",
        &prefix_sqlite_stats,
        true,
    );

    let mut seq_ts = 1000i64;
    let record_seq_stats = bench(50, 500, || {
        seq_ts += 1;
        let ok = predictor
            .record_committed_sequence(
                &pred_store,
                &guard,
                false,
                Some("notepad.exe"),
                Some("আমরা"),
                Some("সবাই"),
                "একসাথে",
                seq_ts,
            )
            .expect("record_committed_sequence");
        black_box(ok);
    });
    print_row(
        "record_committed_sequence (SQLite+Trie)",
        &record_seq_stats,
        true,
    );

    // Measure ImeCompositionState post-commit prediction refresh latency (Space commit after "amar")
    let mut ime_pred = ImeCompositionState::default();
    let mut phonetic_pred = PhoneticSession::new(PhoneticOptions::default());
    let mut layout_pred = LayoutEngine::new(probhat_def, LayoutStyle::Modern);
    let mut post_commit_samples = Vec::with_capacity(200);
    for iter in 0..220 {
        for &vk in &[0x41u32, 0x4D, 0x41, 0x52] {
            let ev = KeyEvent {
                vk_code: vk,
                key_down: true,
                ..KeyEvent::default()
            };
            let _ = ime_pred.process_key(
                &ev,
                &mut phonetic_pred,
                &mut layout_pred,
                &pred_store,
                &phonetic_status,
                &config,
                &mut predictor,
            );
        }
        let ev_space = KeyEvent {
            vk_code: 0x20,
            key_down: true,
            ..KeyEvent::default()
        };
        let start = Instant::now();
        let actions = ime_pred.process_key(
            &ev_space,
            &mut phonetic_pred,
            &mut layout_pred,
            &pred_store,
            &phonetic_status,
            &config,
            &mut predictor,
        );
        black_box(actions.len());
        let elapsed = start.elapsed();
        if iter >= 20 {
            post_commit_samples.push(elapsed);
        }
        let _ = ime_pred.process_dismiss_candidate(
            &mut phonetic_pred,
            &mut layout_pred,
            &phonetic_status,
        );
    }
    let post_commit_stats = summarize(post_commit_samples);
    print_row(
        "IME post-commit prediction refresh (Space)",
        &post_commit_stats,
        true,
    );

    // 9. Phase 5/6/6.1/7 End-to-End Critical Paths & Stress Profiling
    println!("\n=== Phase 5/6/6.1/7 Critical Paths & Stress Benchmarks ===");

    // 9a. 1,000-word Unicode <-> Bijoy document conversion
    let large_bangla_doc = [
        "আমি",
        "বাংলাদেশ",
        "ভালোবাসি",
        "অরুণ",
        "স্বাধীনতা",
        "বিজ্ঞান",
        "ক্ষমা",
        "দৃশ্য",
        "উৎস",
        "প্রভাত",
    ]
    .repeat(100)
    .join(" ");
    let large_bijoy_doc = unicode_to_bijoy(&large_bangla_doc);
    let large_u2b_stats = bench(2, 15, || {
        black_box(unicode_to_bijoy(black_box(&large_bangla_doc)).len());
    });
    print_row("unicode_to_bijoy (1,000-word doc)", &large_u2b_stats, false);

    let large_b2u_stats = bench(2, 15, || {
        black_box(bijoy_to_unicode(black_box(&large_bijoy_doc)).len());
    });
    print_row("bijoy_to_unicode (1,000-word doc)", &large_b2u_stats, false);

    // 9b. Real .avrolayout XML parse (probhat.avrolayout)
    let probhat_xml_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("layouts")
        .join("probhat.avrolayout");
    let probhat_xml = std::fs::read_to_string(&probhat_xml_path).expect("read probhat.avrolayout");
    let xml_parse_stats = bench(20, 200, || {
        let def = parse_avrolayout_xml("probhat", black_box(&probhat_xml)).expect("parse xml");
        black_box(def.keys.len());
    });
    print_row(
        "parse_avrolayout_xml (probhat.avrolayout)",
        &xml_parse_stats,
        true,
    );

    // 9c. ThemePresetPackage JSON serialize + deserialize + validate
    let theme_pkg = ThemePresetPackage {
        schema_version: 1,
        name: "Sunrise Audit".into(),
        appearance: AppearanceConfig::default(),
    };
    let theme_json = serde_json::to_string_pretty(&theme_pkg).expect("serialize theme pkg");
    let theme_validate_stats = bench(100, 1000, || {
        let parsed: ThemePresetPackage =
            serde_json::from_str(black_box(&theme_json)).expect("parse theme pkg");
        parsed.appearance.validate().expect("validate appearance");
        black_box(parsed.schema_version);
    });
    print_row(
        "ThemePresetPackage parse + validate",
        &theme_validate_stats,
        true,
    );

    // 9d. LearningStore 10,000-row SQLite integrity & query latency under load
    let stress_store = LearningStore::open_in_memory().expect("open stress store");
    let stress_start = Instant::now();
    for i in 0..10_000i64 {
        let w = format!("শব্দ{}", i % 500);
        let p1 = format!("পূর্ব{}", i % 50);
        let p2 = format!("আগে{}", i % 10);
        stress_store
            .record_sequence(Some(&p2), Some(&p1), &w, 1_700_000_000 + i)
            .expect("record stress sequence");
    }
    let stress_write_ms = stress_start.elapsed().as_secs_f64() * 1_000.0;
    let stress_stats_row = stress_store.learned_stats().expect("learned_stats");
    println!(
        "LearningStore 10k inserts: {:.2} ms (words={}, bigrams={}, trigrams={})",
        stress_write_ms,
        stress_stats_row.word_count,
        stress_stats_row.bigram_count,
        stress_stats_row.trigram_count
    );

    let stress_trigram_stats = bench(20, 200, || {
        let hits = stress_store
            .suggest_trigrams(black_box("আগে1"), black_box("পূর্ব1"), 5)
            .expect("suggest_trigrams");
        black_box(hits.len());
    });
    print_row(
        "LearningStore 10k-row suggest_trigrams",
        &stress_trigram_stats,
        true,
    );

    let stress_prefix_stats = bench(20, 200, || {
        let hits = stress_store
            .prefix_user_words(black_box("শব্দ1"), 5)
            .expect("prefix_user_words");
        black_box(hits.len());
    });
    print_row(
        "LearningStore 10k-row prefix_user_words",
        &stress_prefix_stats,
        true,
    );
}
