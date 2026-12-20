//! Phase 2 Release-Mode Performance Benchmark Harness for অরুণ : ARUN.
//!
//! Run with:
//! `cargo run --manifest-path benchmarks/Cargo.toml --release`

use std::hint::black_box;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use arun_core::{bijoy_to_unicode, unicode_to_bijoy};
use arun_layouts::{load_builtin, BuiltInLayout, KeyCode, LayoutEngine, LayoutStyle, Modifiers};
use arun_phonetic::{PhoneticOptions, PhoneticParser};
use arun_predict::{PhoneticSearchEngine, SpellChecker, WordDictionary};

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
}
