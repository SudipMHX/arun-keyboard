//! 13-Theme Engine and per-window appearance resolver for ARUN GPUI.

pub mod color;
pub mod motion;
pub mod palette;
pub mod registry;
pub mod resolver;

pub use color::{
    accent_readable, accent_vivid, contrast_ratio, hex_rgb_to_hsla, hsla_hsl, hsla_hsla,
    hsla_mix, hsla_over, is_safe_font_name, is_valid_accent_value, is_valid_hex_color,
    is_valid_theme_slug, parse_color_to_hsla, parse_css_rgba, parse_hex_hsla, parse_hex_rgba,
    pick_on_accent, relative_luminance, rgb_u32_to_hsla, rgba_to_hsla,
};
pub use motion::{MotionProfile, MotionSpeed, MotionStyle, SpringSpec};
pub use palette::{
    AccentSource, BackdropMode, BorderStyle, ColorMode, SmoothPalette, ThemeCategory, ThemePalette,
};
pub use registry::{
    all_themes, find_theme, theme_display_name, themes_by_category, AccentSwatch,
    SafeBackgroundOption, ThemeDefinition, BANGLA_FONT_OPTIONS, DEFAULT_BANGLA_FONT_FALLBACKS,
    SAFE_BACKGROUND_OPTIONS, SMOOTH_ACCENT_SWATCHES, SUNRISE_ACCENT_SWATCHES,
};
pub use resolver::{
    resolve_window_appearance, resolve_window_appearance_with_look, CustomBackground,
    ResolvedAppearance,
};

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use arun_core::{AppearanceConfig, WindowAppearanceOverride, WindowKind, BUILTIN_THEME_IDS};
    use gpui::{Hsla, Rgba};

    use super::*;

    #[test]
    fn all_13_builtin_themes_resolve_with_distinct_palettes() {
        let themes = all_themes();
        assert_eq!(themes.len(), 13);
        assert_eq!(BUILTIN_THEME_IDS.len(), 13);

        let mut light_canvases = HashSet::new();
        for id in BUILTIN_THEME_IDS {
            let def = find_theme(id);
            assert_eq!(def.id, id);
            assert!(!def.name.is_empty());
            assert!(!def.description.is_empty());
            assert!(!def.bangla_sample.is_empty());
            assert!(is_valid_hex_color(def.default_accent_hex));
            assert!(is_valid_hex_color(def.secondary_accent_hex));
            assert_ne!(
                def.light.canvas, def.dark.canvas,
                "theme {id} should have distinct light and dark canvas colors"
            );

            let rgba = Rgba::from(def.light.canvas);
            let key = format!(
                "{:02x}{:02x}{:02x}",
                (rgba.r * 255.0).round() as u8,
                (rgba.g * 255.0).round() as u8,
                (rgba.b * 255.0).round() as u8
            );
            light_canvases.insert(key);
        }

        assert!(
            light_canvases.len() >= 12,
            "expected at least 12 distinct light canvas colors, got {}",
            light_canvases.len()
        );

        assert_eq!(theme_display_name("liquid-glass"), "ARUN Sunrise Glass");
        assert_eq!(
            theme_display_name("windows-fluent"),
            "Windows Fluent / Mica"
        );
        assert_eq!(theme_display_name("brutalist"), "Brutalist");
    }

    #[test]
    fn find_theme_normalizes_and_falls_back_to_liquid_glass() {
        assert_eq!(find_theme("  CYBERPUNK ").id, "cyberpunk");
        assert_eq!(find_theme("nonexistent-theme").id, "liquid-glass");
        assert_eq!(find_theme("").id, "liquid-glass");
    }

    #[test]
    fn themes_by_category_covers_all_13_themes() {
        let mut total = 0;
        for category in ThemeCategory::ALL {
            let items = themes_by_category(category);
            assert!(
                !items.is_empty(),
                "category {:?} must not be empty",
                category
            );
            assert!(!category.label().is_empty());
            total += items.len();
        }
        assert_eq!(total, 13);
        assert_eq!(themes_by_category(ThemeCategory::GlassAndModern).len(), 3);
        assert_eq!(themes_by_category(ThemeCategory::OsNative).len(), 4);
        assert_eq!(
            themes_by_category(ThemeCategory::EditorialAndExpressive).len(),
            3
        );
        assert_eq!(
            themes_by_category(ThemeCategory::RetroAndAvantGarde).len(),
            3
        );
    }

    #[test]
    fn color_helpers_convert_hex_and_css_rgba_accurately_via_gpui_rgba() {
        let orange = parse_hex_hsla("#FF6B35").expect("valid hex");
        let expected_orange: Hsla = Rgba {
            r: 1.0,
            g: 107.0 / 255.0,
            b: 53.0 / 255.0,
            a: 1.0,
        }
        .into();
        assert_eq!(orange, expected_orange);

        let glass = parse_css_rgba("rgba(255, 251, 247, 0.84)").expect("valid rgba");
        let expected_glass = rgba_to_hsla(255, 251, 247, 0.84);
        assert_eq!(glass, expected_glass);

        let rgb_only = parse_color_to_hsla("rgb(28, 25, 23)").expect("valid rgb");
        assert_eq!(rgb_only, hex_rgb_to_hsla(0x1c1917));

        let hex_alpha = parse_color_to_hsla("#11223380").expect("valid #rrggbbaa");
        assert!((hex_alpha.a - (128.0 / 255.0)).abs() < 1e-5);

        assert!(parse_css_rgba("rgba(255, 0, 0)").is_none());
        assert!(parse_hex_hsla("not-a-color").is_none());
    }

    #[test]
    fn light_and_dark_color_modes_switch_cleanly_across_all_themes() {
        for id in BUILTIN_THEME_IDS {
            let mut cfg = AppearanceConfig {
                active_theme: id.into(),
                color_mode: "light".into(),
                ..Default::default()
            };
            let light = resolve_window_appearance(&cfg, WindowKind::Main, true);
            assert!(!light.is_dark, "explicit light failed for {id}");
            assert_eq!(light.palette.canvas, light.theme.light.canvas);

            cfg.color_mode = "dark".into();
            let dark = resolve_window_appearance(&cfg, WindowKind::Main, false);
            assert!(dark.is_dark, "explicit dark failed for {id}");
            assert_eq!(dark.palette.canvas, dark.theme.dark.canvas);
        }

        // System mode adapts for liquid-glass, stays dark for dark-locked themes
        let sys_cfg = AppearanceConfig::default();
        assert!(!resolve_window_appearance(&sys_cfg, WindowKind::Main, false).is_dark);
        assert!(resolve_window_appearance(&sys_cfg, WindowKind::Main, true).is_dark);

        let cyber_sys = AppearanceConfig {
            active_theme: "cyberpunk".into(),
            color_mode: "system".into(),
            ..Default::default()
        };
        assert!(resolve_window_appearance(&cyber_sys, WindowKind::Main, false).is_dark);
    }

    #[test]
    fn per_window_overrides_resolve_independently_for_all_window_kinds() {
        let mut cfg = AppearanceConfig {
            active_theme: "liquid-glass".into(),
            color_mode: "light".into(),
            accent_color: "#FF6B35".into(),
            blur_enabled: true,
            blur_intensity: 18,
            animation_intensity: 50,
            custom_background: "sunrise-mesh".into(),
            ..Default::default()
        };

        cfg.window_overrides.insert(
            WindowKind::Candidate,
            WindowAppearanceOverride {
                theme_id: Some("cyberpunk".into()),
                color_mode: Some("dark".into()),
                accent_color: Some("#00F0FF".into()),
                transparency: Some(240),
                blur_enabled: Some(true),
                border_radius: Some(4),
                shadow_intensity: Some(85),
                ..Default::default()
            },
        );
        cfg.window_overrides.insert(
            WindowKind::TopBar,
            WindowAppearanceOverride {
                theme_id: Some("minimalist-swiss".into()),
                color_mode: Some("light".into()),
                border_radius: Some(0),
                ..Default::default()
            },
        );
        cfg.window_overrides.insert(
            WindowKind::Voice,
            WindowAppearanceOverride {
                theme_id: Some("aurora-gradient".into()),
                color_mode: Some("dark".into()),
                ..Default::default()
            },
        );
        cfg.window_overrides.insert(
            WindowKind::OnScreenKeyboard,
            WindowAppearanceOverride {
                theme_id: Some("retro-pixel".into()),
                border_radius: Some(0),
                shadow_intensity: Some(90),
                ..Default::default()
            },
        );

        let main = resolve_window_appearance(&cfg, WindowKind::Main, false);
        assert_eq!(main.theme_id, "liquid-glass");
        assert!(!main.is_dark);
        assert!(!main.is_overlay);
        assert!(main.blur_enabled);
        assert_eq!(main.blur_px, 18);
        assert_eq!(main.motion_normal_ms, 110);
        assert_eq!(main.custom_background, CustomBackground::SunriseMesh);

        // Candidate: cyberpunk dark, #00F0FF, radius 4, no backdrop blur on overlay
        let cand = resolve_window_appearance(&cfg, WindowKind::Candidate, false);
        assert_eq!(cand.theme_id, "cyberpunk");
        assert!(cand.is_dark);
        assert!(cand.is_overlay);
        assert!(!cand.blur_enabled);
        assert_eq!(cand.blur_px, 0);
        assert_eq!(cand.accent_hex, "#00F0FF");
        assert_eq!(cand.border_radius_px, 4);
        assert_eq!(cand.shadow_intensity, 85);
        assert_eq!(cand.custom_background, CustomBackground::None);

        // TopBar: minimalist-swiss inherits theme default accent #DC2626 and 0px sharp radii
        let topbar = resolve_window_appearance(&cfg, WindowKind::TopBar, true);
        assert_eq!(topbar.theme_id, "minimalist-swiss");
        assert!(!topbar.is_dark);
        assert_eq!(topbar.accent_hex, "#DC2626");
        assert_eq!(topbar.radius_sm_px(), 0.0);
        assert_eq!(topbar.radius_md_px(), 0.0);
        assert_eq!(topbar.radius_lg_px(), 0.0);
        assert!(!topbar.blur_enabled);

        // Voice: aurora-gradient dark + #10B981
        let voice = resolve_window_appearance(&cfg, WindowKind::Voice, false);
        assert_eq!(voice.theme_id, "aurora-gradient");
        assert!(voice.is_dark);
        assert_eq!(voice.accent_hex, "#10B981");
        assert!(!voice.blur_enabled);

        // OnScreenKeyboard: retro-pixel
        let osk = resolve_window_appearance(&cfg, WindowKind::OnScreenKeyboard, false);
        assert_eq!(osk.theme_id, "retro-pixel");
        assert_eq!(osk.border_width_px, 2);
        assert_eq!(osk.shadow_intensity, 90);
        assert!(!osk.blur_enabled);
    }

    #[test]
    fn low_performance_and_no_transparency_modes_disable_blur_and_transparency() {
        let low_perf = AppearanceConfig {
            active_theme: "glassmorphism".into(),
            blur_enabled: true,
            blur_intensity: 24,
            transparency: 160,
            custom_background: "midnight-aurora".into(),
            low_performance_mode: true,
            reduced_motion: false,
            animation_intensity: 0,
            ..Default::default()
        };

        let resolved_lp = resolve_window_appearance(&low_perf, WindowKind::Main, false);
        assert!(!resolved_lp.blur_enabled);
        assert_eq!(resolved_lp.blur_px, 0);
        assert_eq!(resolved_lp.surface_opacity, 1.0);
        assert_eq!(resolved_lp.palette.surface, resolved_lp.palette.solid);
        assert_eq!(resolved_lp.palette.popup, resolved_lp.palette.solid);
        assert_eq!(resolved_lp.custom_background, CustomBackground::None);
        assert!(resolved_lp.reduced_motion);
        assert_eq!(resolved_lp.motion_fast_ms, 0);
        assert_eq!(resolved_lp.motion_normal_ms, 0);

        let no_trans = AppearanceConfig {
            active_theme: "liquid-glass".into(),
            blur_enabled: true,
            blur_intensity: 14,
            transparency: 180,
            no_transparency_mode: true,
            ..Default::default()
        };
        let resolved_nt = resolve_window_appearance(&no_trans, WindowKind::Main, true);
        assert!(!resolved_nt.blur_enabled);
        assert_eq!(resolved_nt.blur_px, 0);
        assert_eq!(resolved_nt.surface_opacity, 1.0);
        assert_eq!(resolved_nt.palette.surface, resolved_nt.palette.solid);
        assert_eq!(resolved_nt.palette.popup, resolved_nt.palette.solid);
    }

    #[test]
    fn custom_background_sanitization_and_solid_hex_override() {
        let unsafe_cfg = AppearanceConfig {
            custom_background: "url(https://evil.example/bg.png)".into(),
            bangla_font: "Kalpurush; } body { color: red".into(),
            ..Default::default()
        };
        let resolved_unsafe = resolve_window_appearance(&unsafe_cfg, WindowKind::Main, false);
        assert_eq!(
            resolved_unsafe.custom_background,
            CustomBackground::ThemeDefault
        );
        assert_eq!(resolved_unsafe.bangla_font, "Kalpurush");

        let solid_cfg = AppearanceConfig {
            custom_background: "#18202C".into(),
            bangla_font: "Noto Sans Bengali".into(),
            ..Default::default()
        };
        let resolved_solid = resolve_window_appearance(&solid_cfg, WindowKind::Main, false);
        let expected = parse_hex_hsla("#18202C").unwrap();
        assert_eq!(
            resolved_solid.custom_background,
            CustomBackground::SolidColor(expected)
        );
        assert_eq!(resolved_solid.palette.canvas, expected);
        assert_eq!(resolved_solid.bangla_font, "Noto Sans Bengali");
    }

    #[test]
    fn smooth_palette_achieves_wcag_aa_and_respects_auto_and_windows_accents() {
        for dark in [false, true] {
            for swatch in SMOOTH_ACCENT_SWATCHES {
                let raw = parse_hex_hsla(swatch.hex).unwrap();
                let sp = SmoothPalette::new(dark, raw, 0.72, BorderStyle::Normal);
                assert!(
                    contrast_ratio(sp.text, sp.solid) >= 10.0,
                    "primary text contrast too low for {}",
                    swatch.hex
                );
                assert!(
                    contrast_ratio(sp.accent, sp.solid) >= 4.5,
                    "readable accent contrast < 4.5 for {}",
                    swatch.hex
                );
                assert!(
                    contrast_ratio(sp.on_accent, sp.accent_fill) >= 4.5,
                    "on_accent contrast < 4.5 for {}",
                    swatch.hex
                );
            }
        }

        let cfg_auto = AppearanceConfig {
            accent_color: "auto".into(),
            backdrop_mode: "wallpaper".into(),
            border_style: "clear".into(),
            motion_style: "calm".into(),
            motion_speed: "snappy".into(),
            ..Default::default()
        };
        let look = crate::platform::SystemLook {
            dark: true,
            transparency: true,
            animations: true,
            accent_rgb: Some(0x2563EB),
            contrast: None,
        };
        let res_auto = resolve_window_appearance_with_look(
            &cfg_auto,
            WindowKind::Main,
            &look,
            Some(0xFFC72C),
        );
        assert_eq!(res_auto.accent_source, AccentSource::Auto);
        assert_eq!(res_auto.accent_hex, "#FFC72C");
        assert_eq!(res_auto.backdrop_mode, BackdropMode::Wallpaper);
        assert_eq!(res_auto.border_style, BorderStyle::Clear);
        assert_eq!(res_auto.motion.style, MotionStyle::Calm);
        assert_eq!(res_auto.motion.speed, MotionSpeed::Snappy);
        assert!(!res_auto.is_glass_backdrop);

        let cfg_win = AppearanceConfig {
            accent_color: "windows".into(),
            ..Default::default()
        };
        let res_win =
            resolve_window_appearance_with_look(&cfg_win, WindowKind::Main, &look, Some(0xFFC72C));
        assert_eq!(res_win.accent_source, AccentSource::Windows);
        assert_eq!(res_win.accent_hex, "#2563EB");

        let hc_look = crate::platform::SystemLook {
            dark: true,
            transparency: true,
            animations: false,
            accent_rgb: None,
            contrast: Some(crate::platform::ContrastColors {
                background: 0x000000,
                text: 0xFFFFFF,
                accent: 0xFFFF00,
                on_accent: 0x000000,
                disabled: 0x00FF00,
            }),
        };
        let res_hc = resolve_window_appearance_with_look(
            &AppearanceConfig::default(),
            WindowKind::Main,
            &hc_look,
            None,
        );
        assert!(res_hc.high_contrast);
        assert_eq!(res_hc.backdrop_mode, BackdropMode::Solid);
        assert!(res_hc.smooth.edge.is_some());
        assert!(res_hc.reduced_motion);

        // Selecting a theme in Solid mode adopts the theme's signature solid palette;
        // switching to Live or Wallpaper uses Smooth glass regardless of previous sharp theme;
        // per-window backdrop_mode overrides control overlays independently.
        let mut solid_cyber = AppearanceConfig {
            active_theme: "cyberpunk".into(),
            backdrop_mode: "solid".into(),
            ..Default::default()
        };
        solid_cyber.window_overrides.insert(
            WindowKind::TopBar,
            WindowAppearanceOverride {
                backdrop_mode: Some("wallpaper".into()),
                ..Default::default()
            },
        );
        solid_cyber.window_overrides.insert(
            WindowKind::OnScreenKeyboard,
            WindowAppearanceOverride {
                backdrop_mode: Some("live".into()),
                ..Default::default()
            },
        );
        let res_solid =
            resolve_window_appearance_with_look(&solid_cyber, WindowKind::Main, &look, None);
        assert_eq!(res_solid.backdrop_mode, BackdropMode::Solid);
        assert!(!res_solid.is_glass_backdrop);
        assert_eq!(
            res_solid.smooth.solid,
            find_theme("cyberpunk").dark.solid
        );

        let res_bar =
            resolve_window_appearance_with_look(&solid_cyber, WindowKind::TopBar, &look, None);
        assert_eq!(res_bar.backdrop_mode, BackdropMode::Wallpaper);

        let res_osk = resolve_window_appearance_with_look(
            &solid_cyber,
            WindowKind::OnScreenKeyboard,
            &look,
            None,
        );
        assert_eq!(res_osk.backdrop_mode, BackdropMode::Live);

        let swiss_live = AppearanceConfig {
            active_theme: "minimalist-swiss".into(),
            backdrop_mode: "live".into(),
            blur_enabled: true,
            ..Default::default()
        };
        let res_live =
            resolve_window_appearance_with_look(&swiss_live, WindowKind::Main, &look, None);
        assert_eq!(res_live.backdrop_mode, BackdropMode::Live);
        assert!(res_live.is_glass_backdrop);
    }
}
