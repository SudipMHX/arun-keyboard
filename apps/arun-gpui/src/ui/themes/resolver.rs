//! Per-window appearance resolver porting `apps/arun-desktop/src/lib/appearance.ts`.

use arun_core::{AppearanceConfig, WindowKind};
use gpui::Hsla;

use super::color::{is_safe_font_name, is_valid_hex_color, parse_hex_hsla, rgba_to_hsla};
use super::palette::{ColorMode, ThemePalette};
use super::registry::{find_theme, ThemeDefinition};

/// Validated custom canvas background mode for [`WindowKind::Main`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CustomBackground {
    /// Use the active theme's built-in ambient glow / canvas.
    ThemeDefault,
    /// Flat canvas with no ambient gradients.
    None,
    /// Warm coral & golden amber dawn mesh.
    SunriseMesh,
    /// Subtle editorial ivory paper tint.
    WarmPaper,
    /// Deep emerald-to-violet northern sky gradient.
    MidnightAurora,
    /// Architectural 24px technical grid.
    SlateGrid,
    /// Validated `#RRGGBB` / `#RRGGBBAA` solid canvas override.
    SolidColor(Hsla),
}

impl CustomBackground {
    /// Parses `config.custom_background` safely, rejecting arbitrary strings or URLs.
    pub fn from_config_str(value: &str) -> Self {
        let trimmed = value.trim();
        match trimmed {
            "" => Self::ThemeDefault,
            "none" => Self::None,
            "sunrise-mesh" => Self::SunriseMesh,
            "warm-paper" => Self::WarmPaper,
            "midnight-aurora" => Self::MidnightAurora,
            "slate-grid" => Self::SlateGrid,
            other if is_valid_hex_color(other) => {
                parse_hex_hsla(other).map_or(Self::ThemeDefault, Self::SolidColor)
            }
            _ => Self::ThemeDefault,
        }
    }
}

/// Fully resolved per-window visual tokens ready for GPUI rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedAppearance {
    /// Target window kind this resolution applies to.
    pub window_kind: WindowKind,
    /// Resolved built-in theme definition.
    pub theme: &'static ThemeDefinition,
    /// Canonical theme identifier (`"liquid-glass"`, `"cyberpunk"`, etc.).
    pub theme_id: &'static str,
    /// Configured color mode (`System`, `Light`, or `Dark`).
    pub color_mode: ColorMode,
    /// Effective dark-mode flag after applying `color_mode`, theme rules, and `system_is_dark`.
    pub is_dark: bool,
    /// Effective GPUI [`ThemePalette`] with accent, opacity, and solid-mode adjustments applied.
    pub palette: ThemePalette,
    /// Resolved primary accent hex string.
    pub accent_hex: String,
    /// Validated custom canvas background mode.
    pub custom_background: CustomBackground,
    /// Clamped surface opacity byte (`120..=255`).
    pub transparency: u8,
    /// Effective normalized surface opacity (`[0.0, 1.0]`, forced to `1.0` when opaque).
    pub surface_opacity: f32,
    /// Whether backdrop blur is active (always `false` on floating overlays or low-perf/opaque modes).
    pub blur_enabled: bool,
    /// Effective blur strength in logical pixels (`0` when blur is disabled).
    pub blur_px: u8,
    /// Surface corner radius in logical pixels (`0..=32`).
    pub border_radius_px: u8,
    /// Border thickness in logical pixels from the resolved theme.
    pub border_width_px: u8,
    /// Drop-shadow intensity (`0..=100`).
    pub shadow_intensity: u8,
    /// Animation intensity (`0..=100`).
    pub animation_intensity: u8,
    /// Fast micro-interaction duration in milliseconds (`0` when `reduced_motion` is true).
    pub motion_fast_ms: u16,
    /// Normal transition duration in milliseconds (`0` when `reduced_motion` is true).
    pub motion_normal_ms: u16,
    /// Sanitized Bangla font family name.
    pub bangla_font: String,
    /// Theme primary UI font family.
    pub font_ui: &'static str,
    /// Theme monospace font family.
    pub font_mono: &'static str,
    /// Low-performance mode flag (disables blur, transparency, and ambient glow).
    pub low_performance_mode: bool,
    /// No-transparency mode flag (forces opaque surfaces and disables blur).
    pub no_transparency_mode: bool,
    /// Reduced-motion accessibility flag (true when `reduced_motion` or `animation_intensity == 0`).
    pub reduced_motion: bool,
    /// Whether `window_kind` is a lightweight floating overlay (`Candidate`, `Voice`, `TopBar`, `OnScreenKeyboard`).
    pub is_overlay: bool,
    /// Whether native OS backdrop blur + translucent glass washes are active for this window.
    pub is_glass_backdrop: bool,
    /// Window-level translucent canvas wash rendered over native DWM Acrylic/Mica (`palette.canvas` when opaque).
    pub window_wash: Hsla,
    /// Frosted glass container fill for [`crate::ui::components::glass_panel`].
    pub glass_panel_bg: Hsla,
    /// Frosted glass sidebar rail fill for [`crate::ui::components::glass_sidebar`].
    pub glass_sidebar_bg: Hsla,
    /// Frosted glass titlebar/toolbar fill for [`crate::ui::components::glass_toolbar`].
    pub glass_toolbar_bg: Hsla,
    /// Translucent layered glass card fill for [`crate::ui::components::glass_card`].
    pub glass_card_bg: Hsla,
    /// Soft frosted hairline border color.
    pub glass_border: Hsla,
    /// Top-edge inner specular reflection highlight color.
    pub glass_specular: Hsla,
}

impl ResolvedAppearance {
    /// Small corner radius in logical pixels (`0` for sharp themes, otherwise `max(2, radius - 4)`).
    pub fn radius_sm_px(&self) -> f32 {
        if self.border_radius_px == 0 {
            0.0
        } else {
            f32::from(self.border_radius_px.saturating_sub(4).max(2))
        }
    }

    /// Standard corner radius in logical pixels.
    pub fn radius_md_px(&self) -> f32 {
        f32::from(self.border_radius_px)
    }

    /// Large corner radius in logical pixels (`0` for sharp themes, otherwise `radius + 4`).
    pub fn radius_lg_px(&self) -> f32 {
        if self.border_radius_px == 0 {
            0.0
        } else {
            f32::from(self.border_radius_px.saturating_add(4))
        }
    }
}

/// Resolves effective visual tokens for `window_kind` by merging `config` with any
/// per-window override in `config.window_overrides`, enforcing performance, transparency,
/// reduced-motion, custom background, and floating-overlay rules.
pub fn resolve_window_appearance(
    config: &AppearanceConfig,
    window_kind: WindowKind,
    system_is_dark: bool,
) -> ResolvedAppearance {
    let override_cfg = config.window_overrides.get(&window_kind);

    let override_theme_id = override_cfg
        .and_then(|o| o.theme_id.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let global_theme_id = {
        let trimmed = config.active_theme.trim();
        if trimmed.is_empty() {
            "liquid-glass"
        } else {
            trimmed
        }
    };

    let has_theme_override =
        override_theme_id.is_some_and(|id| !id.eq_ignore_ascii_case(global_theme_id));

    let theme = find_theme(override_theme_id.unwrap_or(global_theme_id));

    let color_mode = override_cfg
        .and_then(|o| o.color_mode.as_deref())
        .map(ColorMode::from_str_lossy)
        .unwrap_or_else(|| ColorMode::from_str_lossy(&config.color_mode));

    let is_dark = theme.resolve_is_dark(color_mode, system_is_dark);

    let override_accent = override_cfg
        .and_then(|o| o.accent_color.as_deref())
        .map(str::trim)
        .filter(|s| is_valid_hex_color(s));

    let global_accent = Some(config.accent_color.trim()).filter(|s| is_valid_hex_color(s));

    let accent_hex = if let Some(accent) = override_accent {
        accent.to_string()
    } else if has_theme_override {
        theme.default_accent_hex.to_string()
    } else if let Some(accent) = global_accent {
        accent.to_string()
    } else {
        theme.default_accent_hex.to_string()
    };

    let raw_transparency = override_cfg
        .and_then(|o| o.transparency)
        .unwrap_or(config.transparency);
    let transparency = raw_transparency.clamp(120, 255);

    let low_performance_mode = config.low_performance_mode;
    let no_transparency_mode = config.no_transparency_mode;
    let opaque_forced = low_performance_mode || no_transparency_mode;

    let surface_opacity = if opaque_forced {
        1.0
    } else {
        f32::from(transparency) / 255.0
    };

    let is_overlay = !matches!(window_kind, WindowKind::Main);
    let config_blur_enabled = override_cfg
        .and_then(|o| o.blur_enabled)
        .unwrap_or(config.blur_enabled);
    let clamped_blur = config.blur_intensity.min(32);

    // Floating overlays avoid expensive backdrop blur for crisp, zero-lag Win32 rendering.
    let blur_enabled = !is_overlay && config_blur_enabled && !opaque_forced && clamped_blur > 0;
    let blur_px = if blur_enabled { clamped_blur } else { 0 };

    let border_radius_px = override_cfg
        .and_then(|o| o.border_radius)
        .unwrap_or(if has_theme_override {
            theme.default_radius_px
        } else {
            config.border_radius
        })
        .min(32);

    let shadow_intensity = override_cfg
        .and_then(|o| o.shadow_intensity)
        .unwrap_or(if has_theme_override {
            theme.default_shadow_intensity
        } else {
            config.shadow_intensity
        })
        .min(100);

    let animation_intensity = config.animation_intensity.min(100);
    let reduced_motion = config.reduced_motion || animation_intensity == 0;

    let (motion_fast_ms, motion_normal_ms) = if reduced_motion {
        (0, 0)
    } else {
        let scale = f32::from(animation_intensity) / 100.0;
        (
            (140.0 * scale).round().max(20.0) as u16,
            (220.0 * scale).round().max(40.0) as u16,
        )
    };

    let parsed_background = CustomBackground::from_config_str(&config.custom_background);
    let custom_background = if is_overlay {
        CustomBackground::None
    } else if opaque_forced {
        match parsed_background {
            CustomBackground::SolidColor(color) => CustomBackground::SolidColor(color),
            _ => CustomBackground::None,
        }
    } else {
        parsed_background
    };

    let bangla_font = if is_safe_font_name(&config.bangla_font) {
        config.bangla_font.trim().to_string()
    } else {
        "Kalpurush".to_string()
    };

    let mut palette = *theme.palette(is_dark);

    if let Some(accent_hsla) = parse_hex_hsla(&accent_hex) {
        palette.accent = accent_hsla;
        palette.accent_soft = accent_hsla.alpha(0.14);
        if !accent_hex.eq_ignore_ascii_case(theme.default_accent_hex) {
            palette.border_strong = accent_hsla.alpha(0.38);
        }
    }

    palette.surface_opacity = surface_opacity;
    if opaque_forced {
        palette.surface = palette.solid;
        palette.popup = palette.solid;
        palette.elevated = palette.elevated.alpha(1.0);
    } else if override_cfg.and_then(|o| o.transparency).is_some() {
        palette.surface = palette.surface.alpha(surface_opacity);
    }

    if !is_overlay {
        if let CustomBackground::SolidColor(bg) = custom_background {
            palette.canvas = bg;
        }
    }

    let is_acrylic_theme = matches!(
        theme.id,
        "liquid-glass" | "glassmorphism" | "macos-inspired" | "aurora-gradient"
    );
    let is_mica_theme = matches!(
        theme.id,
        "windows-fluent" | "windows-11-light" | "windows-11-dark"
    );
    let has_solid_bg_override = matches!(custom_background, CustomBackground::SolidColor(_));
    let is_glass_backdrop = !is_overlay
        && blur_enabled
        && !has_solid_bg_override
        && (is_acrylic_theme || is_mica_theme);

    let (
        window_wash,
        glass_panel_bg,
        glass_sidebar_bg,
        glass_toolbar_bg,
        glass_card_bg,
        glass_border,
        glass_specular,
    ) = if is_glass_backdrop {
        let t = ((f32::from(transparency) - 120.0) / 135.0).clamp(0.0, 1.0);
        if is_dark {
            // Dark Glass & Dark Mica: deep obsidian/slate veil over live DWM blur with crisp white rims.
            let wash_a = if is_acrylic_theme {
                0.18 + 0.24 * t
            } else {
                0.28 + 0.26 * t
            };
            (
                palette.canvas.alpha(wash_a),
                palette.elevated.alpha(0.32 + 0.24 * t),
                palette.elevated.alpha(0.26 + 0.22 * t),
                palette.elevated.alpha(0.30 + 0.24 * t),
                palette.surface.alpha(0.46 + 0.26 * t),
                rgba_to_hsla(255, 255, 255, 0.14),
                rgba_to_hsla(255, 255, 255, 0.20),
            )
        } else {
            // Light Glass & Light Mica: airy frosted crystal veil with luminous top specular glint.
            let wash_a = if is_acrylic_theme {
                0.24 + 0.26 * t
            } else {
                0.34 + 0.28 * t
            };
            (
                palette.canvas.alpha(wash_a),
                rgba_to_hsla(255, 255, 255, 0.44 + 0.22 * t),
                rgba_to_hsla(255, 255, 255, 0.36 + 0.20 * t),
                rgba_to_hsla(255, 255, 255, 0.42 + 0.22 * t),
                palette.surface.alpha(0.56 + 0.24 * t),
                rgba_to_hsla(255, 255, 255, 0.72),
                rgba_to_hsla(255, 255, 255, 0.94),
            )
        }
    } else if !opaque_forced && (is_acrylic_theme || is_mica_theme) {
        // Floating overlays & blur-disabled translucent mode keep crisp legibility + subtle rim glint.
        let specular = if is_dark {
            rgba_to_hsla(255, 255, 255, 0.15)
        } else {
            rgba_to_hsla(255, 255, 255, 0.86)
        };
        (
            palette.canvas,
            palette.elevated,
            palette.elevated,
            palette.elevated,
            palette.surface,
            palette.border,
            specular,
        )
    } else {
        (
            palette.canvas,
            palette.elevated,
            palette.elevated,
            palette.elevated,
            palette.surface,
            palette.border,
            if opaque_forced {
                Hsla::transparent_black()
            } else {
                palette.highlight
            },
        )
    };

    ResolvedAppearance {
        window_kind,
        theme,
        theme_id: theme.id,
        color_mode,
        is_dark,
        palette,
        accent_hex,
        custom_background,
        transparency,
        surface_opacity,
        blur_enabled,
        blur_px,
        border_radius_px,
        border_width_px: theme.default_border_width_px,
        shadow_intensity,
        animation_intensity,
        motion_fast_ms,
        motion_normal_ms,
        bangla_font,
        font_ui: theme.font_ui,
        font_mono: theme.font_mono,
        low_performance_mode,
        no_transparency_mode,
        reduced_motion,
        is_overlay,
        is_glass_backdrop,
        window_wash,
        glass_panel_bg,
        glass_sidebar_bg,
        glass_toolbar_bg,
        glass_card_bg,
        glass_border,
        glass_specular,
    }
}
