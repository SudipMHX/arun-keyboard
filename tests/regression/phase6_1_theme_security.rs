//! Phase 6.1 — Advanced 13-Theme Engine security, CSS-injection prevention,
//! preset import/export roundtrip, backward compatibility, and static invariants.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_core::{
    AppearanceConfig, ArunConfig, ConfigStore, WindowAppearanceOverride, WindowKind,
    BUILTIN_THEME_IDS,
};
use arun_desktop_lib::desktop_services::{
    export_theme_preset, import_theme_preset, ThemePresetPackage,
};
use arun_desktop_lib::state::AppState;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arun_phase6_1_sec_{label}_{}_{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn export_and_import_theme_preset_roundtrip_all_13_themes_and_5_windows_persists_to_config_store() {
    let dir = temp_dir("preset_roundtrip");
    let config_path = dir.join("config.json");
    let state = AppState::initialize(config_path.clone(), None).expect("init AppState");

    assert_eq!(BUILTIN_THEME_IDS.len(), 13);

    for (idx, theme_id) in BUILTIN_THEME_IDS.iter().enumerate() {
        let mut cfg = state.get_config();
        cfg.appearance.active_theme = (*theme_id).to_string();
        cfg.appearance.color_mode = if idx % 2 == 0 { "light" } else { "dark" }.to_string();
        cfg.appearance.accent_color = format!("#{:02X}6B35", (idx * 17 + 16) % 255);
        cfg.appearance.custom_background = match idx % 6 {
            0 => String::new(),
            1 => "none".to_string(),
            2 => "sunrise-mesh".to_string(),
            3 => "warm-paper".to_string(),
            4 => "midnight-aurora".to_string(),
            _ => "#141824".to_string(),
        };
        cfg.appearance.transparency = 180 + (idx as u8) * 5;
        cfg.appearance.blur_enabled = idx % 2 == 0;
        cfg.appearance.blur_intensity = ((idx * 2) as u8).min(32);
        cfg.appearance.border_radius = ((idx * 2) as u8).min(32);
        cfg.appearance.shadow_intensity = ((idx * 7) as u8).min(100);
        cfg.appearance.animation_intensity = ((idx * 8) as u8).min(100);
        cfg.appearance.bangla_font = "Noto Sans Bengali".to_string();

        let mut overrides = BTreeMap::new();
        for (w_idx, kind) in [
            WindowKind::Main,
            WindowKind::TopBar,
            WindowKind::Candidate,
            WindowKind::Voice,
            WindowKind::OnScreenKeyboard,
        ]
        .iter()
        .enumerate()
        {
            overrides.insert(
                *kind,
                WindowAppearanceOverride {
                    theme_id: Some(BUILTIN_THEME_IDS[(idx + w_idx) % 13].to_string()),
                    color_mode: Some(if w_idx % 2 == 0 { "dark" } else { "light" }.to_string()),
                    accent_color: Some(format!("#{:02X}A0FF", (w_idx * 40 + 20) % 255)),
                    transparency: Some(200 + w_idx as u8 * 10),
                    blur_enabled: Some(w_idx == 0),
                    border_radius: Some((w_idx as u8 * 4).min(32)),
                    shadow_intensity: Some((w_idx as u8 * 20).min(100)),
                },
            );
        }
        cfg.appearance.window_overrides = overrides;

        state.update_config(cfg.clone()).expect("update_config");
        let exported_json = export_theme_preset(&state, Some(&format!("Preset {theme_id}")))
            .expect("export preset");

        let pkg: ThemePresetPackage =
            serde_json::from_str(&exported_json).expect("parse exported ThemePresetPackage");
        assert_eq!(pkg.schema_version, 1);
        assert_eq!(pkg.name, format!("Preset {theme_id}"));
        assert_eq!(pkg.appearance, cfg.appearance);

        // Reset config to default, then re-import the exported preset and verify persistence.
        state.reset_config().expect("reset_config");
        let imported = import_theme_preset(&state, &exported_json).expect("import preset");
        assert_eq!(imported.appearance, cfg.appearance);

        let disk_cfg = ConfigStore::load_or_default(&config_path).expect("reload config.json");
        assert_eq!(disk_cfg.appearance, cfg.appearance);

        let reloaded_state =
            AppState::initialize(config_path.clone(), None).expect("reinitialize AppState");
        assert_eq!(reloaded_state.get_config().appearance, cfg.appearance);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_theme_preset_rejects_css_injection_bounds_schema_and_oversized_without_touching_disk() {
    let dir = temp_dir("preset_injection");
    let config_path = dir.join("config.json");
    let state = AppState::initialize(config_path.clone(), None).expect("init AppState");

    let mut sentinel = state.get_config();
    sentinel.appearance.active_theme = "windows-fluent".into();
    sentinel.appearance.accent_color = "#0067C0".into();
    sentinel.appearance.custom_background = "slate-grid".into();
    sentinel.appearance.bangla_font = "Hind Siliguri".into();
    state
        .update_config(sentinel.clone())
        .expect("save sentinel config");

    let disk_before = std::fs::read_to_string(&config_path).expect("read config.json before");

    // 1. CSS injection & malformed fields inside ThemePresetPackage
    let base_appearance = || AppearanceConfig::default();

    let mut bad_bg_url = base_appearance();
    bad_bg_url.custom_background = "url(https://evil.com/x.png)".into();

    let mut bad_bg_http = base_appearance();
    bad_bg_http.custom_background = "http://evil.com/bg.png".into();

    let mut bad_bg_js = base_appearance();
    bad_bg_js.custom_background = "javascript:alert(1)".into();

    let mut bad_bg_script = base_appearance();
    bad_bg_script.custom_background = "<script>alert(1)</script>".into();

    let mut bad_accent_css = base_appearance();
    bad_accent_css.accent_color = "#ff0000; background: url(https://evil.com/x.png)".into();

    let mut bad_font_css = base_appearance();
    bad_font_css.bangla_font = "Kalpurush; } body { display: none".into();

    let mut bad_font_script = base_appearance();
    bad_font_script.bangla_font = "Kalpurush<script>".into();

    let mut bad_font_quote = base_appearance();
    bad_font_quote.bangla_font = "Kalpurush\"; background: red".into();

    let mut bad_theme_traversal = base_appearance();
    bad_theme_traversal.active_theme = "../evil".into();

    let mut bad_theme_upper = base_appearance();
    bad_theme_upper.active_theme = "LiquidGlass;color:red".into();

    let mut bad_blur_bounds = base_appearance();
    bad_blur_bounds.blur_intensity = 33;

    let mut bad_radius_bounds = base_appearance();
    bad_radius_bounds.border_radius = 33;

    let mut bad_shadow_bounds = base_appearance();
    bad_shadow_bounds.shadow_intensity = 101;

    let mut bad_anim_bounds = base_appearance();
    bad_anim_bounds.animation_intensity = 101;

    let mut bad_win_mode = base_appearance();
    bad_win_mode.window_overrides.insert(
        WindowKind::Candidate,
        WindowAppearanceOverride {
            color_mode: Some("neon".into()),
            ..Default::default()
        },
    );

    let mut bad_win_accent = base_appearance();
    bad_win_accent.window_overrides.insert(
        WindowKind::Voice,
        WindowAppearanceOverride {
            accent_color: Some("#000;background:url(x)".into()),
            ..Default::default()
        },
    );

    let mut bad_win_theme = base_appearance();
    bad_win_theme.window_overrides.insert(
        WindowKind::TopBar,
        WindowAppearanceOverride {
            theme_id: Some("bad{theme}".into()),
            ..Default::default()
        },
    );

    let mut bad_win_radius = base_appearance();
    bad_win_radius.window_overrides.insert(
        WindowKind::OnScreenKeyboard,
        WindowAppearanceOverride {
            border_radius: Some(40),
            ..Default::default()
        },
    );

    let mut bad_win_shadow = base_appearance();
    bad_win_shadow.window_overrides.insert(
        WindowKind::Main,
        WindowAppearanceOverride {
            shadow_intensity: Some(150),
            ..Default::default()
        },
    );

    for (label, bad_app) in [
        ("custom_background url()", bad_bg_url),
        ("custom_background http://", bad_bg_http),
        ("custom_background javascript:", bad_bg_js),
        ("custom_background <script>", bad_bg_script),
        ("accent_color CSS injection", bad_accent_css),
        ("bangla_font CSS brace injection", bad_font_css),
        ("bangla_font <script>", bad_font_script),
        ("bangla_font quote injection", bad_font_quote),
        ("active_theme path traversal", bad_theme_traversal),
        ("active_theme invalid chars", bad_theme_upper),
        ("blur_intensity > 32", bad_blur_bounds),
        ("border_radius > 32", bad_radius_bounds),
        ("shadow_intensity > 100", bad_shadow_bounds),
        ("animation_intensity > 100", bad_anim_bounds),
        ("window_overrides bad color_mode", bad_win_mode),
        ("window_overrides bad accent", bad_win_accent),
        ("window_overrides bad theme_id", bad_win_theme),
        ("window_overrides bad border_radius", bad_win_radius),
        ("window_overrides bad shadow_intensity", bad_win_shadow),
    ] {
        let pkg = ThemePresetPackage {
            schema_version: 1,
            name: label.into(),
            appearance: bad_app,
        };
        let json = serde_json::to_string(&pkg).expect("serialize bad pkg");
        assert!(
            import_theme_preset(&state, &json).is_err(),
            "expected import_theme_preset to reject {label}"
        );
    }

    // 2. Unsupported schema_version != 1 (with full ThemePresetPackage fields)
    let bad_schema_json = serde_json::to_string(&ThemePresetPackage {
        schema_version: 2,
        name: "Future".into(),
        appearance: AppearanceConfig::default(),
    })
    .expect("serialize bad schema pkg");
    assert!(import_theme_preset(&state, &bad_schema_json).is_err());

    // 3. Oversized payload > 128 KiB
    let pad = "a".repeat(128 * 1024 + 64);
    let oversized_json = format!(
        r#"{{"schema_version":1,"name":"{pad}","appearance":{{"active_theme":"liquid-glass"}}}}"#
    );
    assert!(import_theme_preset(&state, &oversized_json).is_err());

    // 4. Empty & invalid JSON
    assert!(import_theme_preset(&state, "").is_err());
    assert!(import_theme_preset(&state, "   ").is_err());
    assert!(import_theme_preset(&state, "{not valid json").is_err());

    // Verify sentinel state & config.json on disk remained completely untouched.
    assert_eq!(state.get_config(), sentinel);
    let disk_after = std::fs::read_to_string(&config_path).expect("read config.json after");
    assert_eq!(disk_after, disk_before);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_theme_preset_must_not_silently_fallback_on_malformed_package() {
    let dir = temp_dir("preset_fallback_bug");
    let config_path = dir.join("config.json");
    let state = AppState::initialize(config_path.clone(), None).expect("init AppState");

    let mut sentinel = state.get_config();
    sentinel.appearance.active_theme = "cyberpunk".into();
    sentinel.appearance.accent_color = "#00F0FF".into();
    state
        .update_config(sentinel.clone())
        .expect("save sentinel");

    // Malformed ThemePresetPackage with unknown WindowKind key must be rejected,
    // NOT silently fall back to AppearanceConfig::default() via #[serde(default)].
    let unknown_window_json = r##"{
        "schema_version": 1,
        "name": "UnknownWindow",
        "appearance": {
            "window_overrides": {
                "EvilWindow": { "theme_id": "cyberpunk" }
            }
        }
    }"##;
    assert!(
        import_theme_preset(&state, unknown_window_json).is_err(),
        "unknown WindowKind inside ThemePresetPackage must be rejected"
    );

    // Unsupported schema_version without "name" field must also be rejected.
    let schema_v2_no_name = r##"{
        "schema_version": 2,
        "appearance": {
            "active_theme": "brutalist"
        }
    }"##;
    assert!(
        import_theme_preset(&state, schema_v2_no_name).is_err(),
        "schema_version != 1 without name must be rejected"
    );

    assert_eq!(state.get_config(), sentinel);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn backward_compatibility_loads_phase1_to_phase6_config_without_phase6_1_fields() {
    let dir = temp_dir("compat");
    let config_path = dir.join("config.json");

    // Legacy Phase 1-6 config.json omitting blur_intensity, animation_intensity,
    // custom_background, and Phase 6.1 WindowAppearanceOverride fields (theme_id,
    // border_radius, shadow_intensity).
    let legacy_json = r##"{
      "general": {
        "start_with_windows": false,
        "default_ui_mode": "top-bar",
        "check_updates": true
      },
      "appearance": {
        "active_theme": "liquid-glass",
        "color_mode": "dark",
        "accent_color": "#FF6B35",
        "transparency": 210,
        "blur_enabled": true,
        "border_radius": 12,
        "shadow_intensity": 50,
        "bangla_font": "Kalpurush",
        "low_performance_mode": false,
        "no_transparency_mode": false,
        "reduced_motion": false,
        "window_overrides": {
          "Candidate": {
            "color_mode": "light",
            "accent_color": "#2563EB",
            "transparency": 240,
            "blur_enabled": false
          }
        }
      }
    }"##;

    std::fs::write(&config_path, legacy_json).expect("write legacy config.json");

    let loaded: ArunConfig =
        ConfigStore::load_or_default(&config_path).expect("load legacy config.json");
    assert_eq!(loaded.appearance.active_theme, "liquid-glass");
    assert_eq!(loaded.appearance.color_mode, "dark");
    assert_eq!(loaded.appearance.custom_background, "");
    assert_eq!(loaded.appearance.blur_intensity, 14);
    assert_eq!(loaded.appearance.animation_intensity, 70);

    let candidate_override = loaded
        .appearance
        .window_overrides
        .get(&WindowKind::Candidate)
        .expect("Candidate override present");
    assert_eq!(candidate_override.theme_id, None);
    assert_eq!(candidate_override.color_mode.as_deref(), Some("light"));
    assert_eq!(candidate_override.accent_color.as_deref(), Some("#2563EB"));
    assert_eq!(candidate_override.transparency, Some(240));
    assert_eq!(candidate_override.blur_enabled, Some(false));
    assert_eq!(candidate_override.border_radius, None);
    assert_eq!(candidate_override.shadow_intensity, None);

    let state = AppState::initialize(config_path, None).expect("init AppState with legacy config");
    assert_eq!(state.get_config(), loaded);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn static_check_all_13_themes_in_registry_and_css_and_overlay_perf_invariants() {
    let root = workspace_root();
    let frontend_src = root.join("apps").join("arun-desktop").join("src");

    let registry_ts = std::fs::read_to_string(frontend_src.join("themes").join("registry.ts"))
        .expect("read registry.ts");
    let tokens_css = std::fs::read_to_string(frontend_src.join("styles").join("tokens.css"))
        .expect("read tokens.css");
    let themes_css = std::fs::read_to_string(frontend_src.join("styles").join("themes.css"))
        .expect("read themes.css");
    let index_css = std::fs::read_to_string(frontend_src.join("styles").join("index.css"))
        .expect("read index.css");

    // 1. All 13 BUILTIN_THEME_IDS must be registered in registry.ts and styled in CSS
    assert!(
        tokens_css.contains("liquid-glass"),
        "tokens.css must define base liquid-glass tokens"
    );
    let mut css_theme_overrides = 0usize;
    for theme_id in BUILTIN_THEME_IDS {
        assert!(
            registry_ts.contains(&format!("\"{theme_id}\"")),
            "themes/registry.ts missing built-in theme ID {theme_id:?}"
        );
        if theme_id == "liquid-glass" {
            assert!(
                themes_css.contains("liquid-glass") || tokens_css.contains(":root {"),
                "base liquid-glass must exist in tokens.css"
            );
        } else {
            let selector = format!(":root[data-theme=\"{theme_id}\"]");
            assert!(
                themes_css.contains(&selector),
                "styles/themes.css missing selector {selector}"
            );
            css_theme_overrides += 1;
        }
    }
    assert_eq!(css_theme_overrides, 12);

    // 2. Floating overlay surfaces must NOT use backdrop-filter: blur() or continuous animations
    for overlay in [
        "CandidatePopup.tsx",
        "VoicePill.tsx",
        "FloatingTopBar.tsx",
        "OnScreenKeyboard.tsx",
    ] {
        let tsx = std::fs::read_to_string(frontend_src.join("components").join(overlay))
            .unwrap_or_else(|_| panic!("read {overlay}"));
        assert!(
            !tsx.contains("arun-glass"),
            "{overlay} must not use .arun-glass (backdrop-filter blur)"
        );
        assert!(
            !tsx.contains("backdrop-blur") && !tsx.contains("backdrop-filter"),
            "{overlay} must not apply backdrop blur"
        );
        assert!(
            !tsx.contains("animate-pulse")
                && !tsx.contains("animate-bounce")
                && !tsx.contains("animate-spin")
                && !tsx.contains("animate-ping"),
            "{overlay} must not use constantly animated background classes"
        );
    }

    // Check index.css overlay surface rule has no backdrop-filter and no @keyframes
    let overlay_block = index_css
        .split(".arun-candidate-surface")
        .nth(1)
        .expect("overlay surface block in index.css");
    let overlay_rule = overlay_block.split('}').next().unwrap_or("");
    assert!(!overlay_rule.contains("backdrop-filter"));
    assert!(!themes_css.contains("@keyframes") && !index_css.contains("@keyframes"));
}
