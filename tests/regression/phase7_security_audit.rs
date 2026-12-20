//! Phase 7 — Independent Comprehensive Security, Privacy, Static Invariant,
//! CSP/Capabilities, Secret Hygiene, and Supply-Chain Audit Regression Suite.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_core::{AppearanceConfig, ArunConfig, ConfigStore, InputMethodMode};
use arun_desktop_lib::desktop_services::{
    import_avrolayout_xml, import_theme_preset, load_custom_layout_by_id, process_osk_inject_text,
    sanitize_layout_id,
};
use arun_desktop_lib::state::AppState;
use arun_desktop_lib::voice_runtime::submit_voice_transcript;
use arun_predict::{LearningStore, NextWordPredictor, PredictionContext, PrivacyGuard};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arun_phase7_sec_{label}_{}_{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn collect_files(dir: PathBuf, exts: &[&str], out: &mut Vec<PathBuf>) {
    if !dir.exists() {
        return;
    }
    let mut stack = vec![dir];
    while let Some(cur) = stack.pop() {
        for entry in std::fs::read_dir(&cur).expect("read directory") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if matches!(name, "node_modules" | "dist" | "target" | ".git") {
                    continue;
                }
                stack.push(path);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| exts.contains(&ext))
            {
                out.push(path);
            }
        }
    }
}

#[test]
fn xml_and_path_traversal_protections_hold_under_adversarial_inputs() {
    let dir = temp_dir("xml_traversal");
    let state = AppState::initialize(dir.join("config.json"), None).expect("init AppState");

    let valid_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<Layout>
  <AvroKeyboardVersion>5</AvroKeyboardVersion>
  <LayoutName>Audit</LayoutName>
  <KeyData><Key_K_Normal>ক</Key_K_Normal></KeyData>
</Layout>"#;

    // Path traversal variants on import & custom load
    for bad in [
        "..",
        "../secret",
        "..\\secret",
        "a/b",
        "a\\b",
        "C:\\evil",
        "evil\0.avrolayout",
        "con/aux",
        "probhat",
        "national",
        "bornona",
        "avro_easy",
        "munir_optima",
        "avrophonetic",
    ] {
        assert!(
            import_avrolayout_xml(&state, bad, valid_xml).is_err(),
            "import_avrolayout_xml must reject {bad:?}"
        );
    }

    for bad_id in ["../x", "..\\x", "a/b", "C:x", "x\0y", ""] {
        assert!(sanitize_layout_id(bad_id).is_err());
        assert!(load_custom_layout_by_id(&state.layouts_dir, bad_id).is_err());
    }

    // XXE / lowercase doctype / entity expansion / XML bomb / unterminated CDATA / bad version
    let payloads = [
        r#"<!doctype Layout><Layout><AvroKeyboardVersion>5</AvroKeyboardVersion></Layout>"#,
        r#"<!DOCTYPE Layout [<!ENTITY a "123">]><Layout><AvroKeyboardVersion>5</AvroKeyboardVersion></Layout>"#,
        r#"<Layout><!entity x "y"><AvroKeyboardVersion>5</AvroKeyboardVersion></Layout>"#,
        r#"<Layout><AvroKeyboardVersion>5</AvroKeyboardVersion><KeyData><Key_A_Normal><![CDATA[abc</Key_A_Normal></KeyData></Layout>"#,
        r#"<Layout><AvroKeyboardVersion>99</AvroKeyboardVersion></Layout>"#,
        r#"<Layout><AvroKeyboardVersion>5</AvroKeyboardVersion><KeyData><Key_A_Normal>ক</WrongClose></KeyData></Layout>"#,
    ];
    for xml in payloads {
        assert!(
            import_avrolayout_xml(&state, "bad_xml_test", xml).is_err(),
            "expected XML rejection for payload: {xml}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn theme_preset_and_config_reject_css_injection_and_malformed_bounds() {
    let dir = temp_dir("theme_sec");
    let cfg_path = dir.join("config.json");
    let state = AppState::initialize(cfg_path.clone(), None).expect("init AppState");

    let injection_payloads = [
        r#"{"schema_version":1,"name":"x","appearance":{"accent_color":"red; background:url(https://evil.test)"}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"custom_background":"url(javascript:alert(1))"}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"custom_background":"linear-gradient(red,blue)"}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"bangla_font":"Arial'; } * { background: red } //"}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"bangla_font":"<img src=x onerror=alert(1)>"}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"active_theme":"liquid_glass"}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"blur_intensity":99}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"border_radius":99}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"shadow_intensity":101}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"animation_intensity":101}}"#,
        r#"{"schema_version":1,"name":"x","appearance":{"window_overrides":{"Unknown":{"theme_id":"liquid-glass"}}}}"#,
        r#"{"schema_version":2,"name":"x","appearance":{}}"#,
        r#"{"unrelated":"object"}"#,
        r#"[]"#,
    ];

    for payload in injection_payloads {
        assert!(
            import_theme_preset(&state, payload).is_err(),
            "expected import_theme_preset rejection for {payload}"
        );
    }

    // Config bounds checks
    let mut bad_cfg = ArunConfig::default();
    bad_cfg.voice.silence_timeout_ms = 100;
    assert!(bad_cfg.validate().is_err());

    bad_cfg = ArunConfig::default();
    bad_cfg.voice.max_utterance_ms = 999_999;
    assert!(bad_cfg.validate().is_err());

    bad_cfg = ArunConfig::default();
    bad_cfg.prediction.max_suggestions = 6;
    assert!(bad_cfg.validate().is_err());

    bad_cfg = ArunConfig::default();
    bad_cfg.appearance = AppearanceConfig {
        active_theme: "../escape".into(),
        ..AppearanceConfig::default()
    };
    assert!(bad_cfg.validate().is_err());
    assert!(ConfigStore::save_atomic(&cfg_path, &bad_cfg).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn privacy_controls_sql_injection_and_zero_persisted_secrets_verified() {
    let dir = temp_dir("privacy_sec");
    let cfg_path = dir.join("config.json");
    let db_path = dir.join("learning.db");
    let state = AppState::initialize(cfg_path.clone(), Some(&db_path)).expect("init AppState");

    // 1. SQLite parameterized queries resist SQL injection in unigrams, bigrams, trigrams, prefixes
    let store = LearningStore::open_in_memory().expect("open store");
    let sqli_payloads = [
        "'; DROP TABLE user_words; --",
        "' OR 1=1; DELETE FROM learned_trigrams; --",
        "\" UNION SELECT sql FROM sqlite_master --",
    ];
    for (i, payload) in sqli_payloads.iter().enumerate() {
        store
            .record_sequence(Some(payload), Some("আমার"), payload, 100 + i as i64)
            .unwrap();
        assert_eq!(store.word_frequency(payload).unwrap(), 1);
        let _ = store.prefix_user_words(payload, 5).unwrap();
        let _ = store.suggest_trigrams(payload, "আমার", 5).unwrap();
    }
    assert_eq!(store.table_names().unwrap().len(), 3);

    // 2. Runtime Cloud Whisper API key stays strictly in RAM and never touches config.json
    let secret = "sk-test-super-secret-key-9876543210";
    let pill = state.voice_runtime.set_api_key(Some(secret.into()));
    assert!(pill.has_api_key);

    let mut cfg = state.get_config();
    cfg.voice.enabled = true;
    cfg.voice.provider = "web-speech".into();
    cfg.prediction.excluded_apps = vec!["1Password.exe".into(), "keepassxc.exe".into()];
    state.update_config(cfg.clone()).unwrap();

    let disk_json = std::fs::read_to_string(&cfg_path).unwrap();
    assert!(
        !disk_json.contains(secret) && !disk_json.contains("api_key"),
        "API key leaked to config.json"
    );

    // 3. Password field blocks OSK, Voice injection, and Prediction/Learning
    {
        let mut ime = state.ime_composition.lock().unwrap();
        ime.is_password_field = true;
        ime.target_process = Some("notepad.exe".into());
    }
    assert!(process_osk_inject_text(&state, None, "গোপন").is_err());
    assert!(submit_voice_transcript(&state, None, "গোপন কথা".to_owned(), true).is_err());

    let guard = PrivacyGuard::new(false, cfg.prediction.excluded_apps.clone());
    let mut predictor = NextWordPredictor::new();
    let recorded_pw = predictor
        .record_committed_sequence(
            &store,
            &guard,
            true,
            Some("notepad.exe"),
            None,
            None,
            "পাসওয়ার্ড",
            500,
        )
        .unwrap();
    assert!(!recorded_pw);
    assert!(predictor
        .predict(
            &PredictionContext {
                prev2: None,
                prev1: Some("আমার"),
                prefix: ""
            },
            Some(&store),
            &guard,
            true,
            Some("notepad.exe"),
            5
        )
        .is_empty());

    // Excluded app & learning_paused suppress writes; clear_learned_history wipes all
    assert!(!predictor
        .record_committed_sequence(
            &store,
            &guard,
            false,
            Some("1password.exe"),
            None,
            None,
            "গোপন",
            501
        )
        .unwrap());
    let _ = state.set_input_mode(InputMethodMode::Phonetic);
    state.set_learning_paused(true).unwrap();
    assert!(state.get_prediction_stats().unwrap().learning_paused);
    state.clear_learned_history().unwrap();
    let stats_after = state.get_prediction_stats().unwrap();
    assert_eq!(stats_after.word_count, 0);
    assert_eq!(stats_after.bigram_count, 0);
    assert_eq!(stats_after.trigram_count, 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn static_security_csp_overlay_focus_and_supply_chain_invariants() {
    let root = workspace_root();

    // 1. tauri.conf.json strict CSP & all 4 floating overlays non-focusable
    let tauri_conf_raw =
        std::fs::read_to_string(root.join("apps/arun-desktop/src-tauri/tauri.conf.json"))
            .expect("read tauri.conf.json");
    let tauri_conf: serde_json::Value =
        serde_json::from_str(&tauri_conf_raw).expect("parse tauri.conf.json");
    let csp = tauri_conf["app"]["security"]["csp"]
        .as_str()
        .expect("CSP string");
    assert!(csp.contains("default-src 'self'"));
    assert!(!csp.contains("unsafe-eval"));
    assert!(!csp.contains('*'));

    let windows = tauri_conf["app"]["windows"]
        .as_array()
        .expect("windows array");
    for label in ["candidate", "voice", "topbar", "osk"] {
        let win = windows
            .iter()
            .find(|w| w["label"].as_str() == Some(label))
            .unwrap_or_else(|| panic!("missing overlay window {label}"));
        assert_eq!(
            win["focusable"].as_bool(),
            Some(false),
            "{label} must be focusable: false"
        );
        assert_eq!(
            win["decorations"].as_bool(),
            Some(false),
            "{label} must be decorations: false"
        );
        assert_eq!(
            win["alwaysOnTop"].as_bool(),
            Some(true),
            "{label} must be alwaysOnTop: true"
        );
        assert_eq!(
            win["skipTaskbar"].as_bool(),
            Some(true),
            "{label} must be skipTaskbar: true"
        );
    }

    // 1b. tauri.conf.json bundle.resources includes dictionaries and MPL-2.0 licenses,
    // and capabilities/ split restricts overlays to core:event:default only.
    let resources = tauri_conf["bundle"]["resources"]
        .as_object()
        .expect("bundle.resources object");
    for required_target in [
        "assets/dictionaries/Database.db3",
        "assets/dictionaries/autodict.dct",
        "assets/dictionaries/LICENSE.txt",
        "assets/layouts/LICENSE.txt",
    ] {
        assert!(
            resources
                .values()
                .any(|v| v.as_str() == Some(required_target)),
            "missing bundled resource target {required_target}"
        );
    }
    let caps_dir = root.join("apps/arun-desktop/src-tauri/capabilities");
    let default_caps: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(caps_dir.join("default.json")).expect("read default.json"),
    )
    .expect("parse default.json");
    assert_eq!(default_caps["windows"], serde_json::json!(["main"]));
    let overlay_caps: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(caps_dir.join("overlays.json")).expect("read overlays.json"),
    )
    .expect("parse overlays.json");
    assert_eq!(
        overlay_caps["permissions"],
        serde_json::json!(["core:event:default"])
    );

    // 2. Frontend code must never use eval / innerHTML / dangerouslySetInnerHTML / new Function
    let mut frontend_files = Vec::new();
    collect_files(
        root.join("apps/arun-desktop/src"),
        &["ts", "tsx", "css"],
        &mut frontend_files,
    );
    assert!(!frontend_files.is_empty());
    for file in &frontend_files {
        let content = std::fs::read_to_string(file).expect("read frontend file");
        let is_test = file.to_string_lossy().contains(".test.");
        if !is_test {
            assert!(
                !content.contains("dangerouslySetInnerHTML")
                    && !content.contains(".innerHTML")
                    && !content.contains("eval(")
                    && !content.contains("new Function("),
                "dangerous DOM/JS pattern in {}",
                file.display()
            );
        }
    }

    // 3. index.css must never apply backdrop-filter blur to floating overlay surface classes
    let index_css = std::fs::read_to_string(root.join("apps/arun-desktop/src/styles/index.css"))
        .expect("read index.css");
    if let Some(overlay_section_idx) = index_css.find(".arun-candidate-surface") {
        let overlay_css = &index_css[overlay_section_idx..];
        // Ensure no `backdrop-filter:` property rule appears in the overlay section (comment mention allowed)
        for line in overlay_css.lines() {
            let trimmed = line.trim();
            if !trimmed.starts_with("/*") && !trimmed.starts_with('*') {
                assert!(
                    !trimmed.contains("backdrop-filter:"),
                    "floating overlays must NOT use backdrop-filter: blur(): {trimmed}"
                );
            }
        }
    }

    // 4. Rust production code (outside #[cfg(test)]) must contain zero todo!/unimplemented!/panic! and zero hardcoded secrets
    let mut rust_files = Vec::new();
    collect_files(root.join("crates"), &["rs"], &mut rust_files);
    collect_files(
        root.join("apps/arun-desktop/src-tauri/src"),
        &["rs"],
        &mut rust_files,
    );
    for file in &rust_files {
        if file.to_string_lossy().contains("\\tests\\")
            || file.to_string_lossy().contains("/tests/")
        {
            continue;
        }
        let content = std::fs::read_to_string(file).expect("read rust file");
        let prod_part = content.split("#[cfg(test)]").next().unwrap_or(&content);
        assert!(
            !prod_part.contains("todo!(")
                && !prod_part.contains("unimplemented!(")
                && !prod_part.contains("panic!("),
            "forbidden macro in production code: {}",
            file.display()
        );
        assert!(
            !content.contains("sk-proj-") && !content.contains("BEGIN PRIVATE KEY"),
            "possible secret in {}",
            file.display()
        );
    }

    // 5. Cargo.lock must only reference crates.io-index (no git/unpinned dependencies)
    let cargo_lock = std::fs::read_to_string(root.join("Cargo.lock")).expect("read Cargo.lock");
    for line in cargo_lock.lines() {
        if let Some(src) = line.strip_prefix("source = ") {
            assert_eq!(
                src, "\"registry+https://github.com/rust-lang/crates.io-index\"",
                "unexpected non-crates.io source in Cargo.lock: {src}"
            );
        }
    }
}
