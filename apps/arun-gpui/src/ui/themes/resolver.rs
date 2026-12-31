//! Per-window appearance resolver porting `apps/arun-desktop/src/lib/appearance.ts`.

use arun_core::{AppearanceConfig, WindowKind};
use gpui::Hsla;

use super::color::{
    is_safe_font_name, is_valid_accent_value, is_valid_hex_color, parse_hex_hsla, rgb_u32_to_hsla,
};
use super::motion::{MotionProfile, MotionSpeed, MotionStyle};
use super::palette::{AccentSource, BackdropMode, BorderStyle, ColorMode, SmoothPalette, ThemePalette};
use super::registry::{find_theme, ThemeDefinition};
use crate::platform::SystemLook;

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
    /// Primary UI font family resolved from user preference or theme default.
    pub ui_font: String,
    /// Sanitized Bangla font family name.
    pub bangla_font: String,
    /// Theme primary UI font family.
    pub font_ui: &'static str,
    /// Theme monospace font family.
    pub font_mono: &'static str,
    /// Smooth spring physics profile derived from style, speed, intensity, and accessibility.
    pub motion: MotionProfile,
    /// Smooth dynamic HSL glass tokens for capsule rows, pills, tracks, and rims.
    pub smooth: SmoothPalette,
    /// Resolved backdrop strategy (`Live`, `Wallpaper`, or `Solid`).
    pub backdrop_mode: BackdropMode,
    /// Specular rim border clarity (`Normal`, `Clear`, or `Off`).
    pub border_style: BorderStyle,
    /// Source that supplied the active accent color (`Auto`, `Windows`, or `FixedHex`).
    pub accent_source: AccentSource,
    /// True when Windows High Contrast mode forced crisp accessibility borders & system colors.
    pub high_contrast: bool,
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

    /// Standard Smooth row capsule corner radius (`14px`, scaled down to `0px` for sharp themes).
    pub fn radius_capsule_px(&self) -> f32 {
        if self.border_radius_px == 0 {
            0.0
        } else {
            14.0
        }
    }
}

fn format_rgb_hex(rgb: u32) -> String {
    format!("#{:06X}", rgb & 0x00FF_FFFF)
}

fn resolve_accent_choice(
    raw_value: &str,
    theme_default_hex: &str,
    look: &SystemLook,
    wallpaper_accent_rgb: Option<u32>,
) -> (AccentSource, String) {
    let trimmed = raw_value.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        let hex = wallpaper_accent_rgb
            .map(format_rgb_hex)
            .unwrap_or_else(|| theme_default_hex.to_string());
        (AccentSource::Auto, hex)
    } else if trimmed.eq_ignore_ascii_case("windows") {
        let hex = look
            .accent_rgb
            .map(format_rgb_hex)
            .unwrap_or_else(|| theme_default_hex.to_string());
        (AccentSource::Windows, hex)
    } else if is_valid_hex_color(trimmed) {
        (AccentSource::FixedHex, trimmed.to_string())
    } else {
        (AccentSource::FixedHex, theme_default_hex.to_string())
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
    let look = SystemLook {
        dark: system_is_dark,
        ..SystemLook::default()
    };
    resolve_window_appearance_with_look(config, window_kind, &look, None)
}

/// Resolves effective visual tokens using live Windows personalization (`look`) and
/// optional dominant wallpaper hue (`wallpaper_accent_rgb`).
pub fn resolve_window_appearance_with_look(
    config: &AppearanceConfig,
    window_kind: WindowKind,
    look: &SystemLook,
    wallpaper_accent_rgb: Option<u32>,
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

    let high_contrast_colors = look.contrast;
    let high_contrast = high_contrast_colors.is_some();
    let is_dark = if let Some(hc) = high_contrast_colors {
        rgb_u32_to_hsla(hc.background).l < 0.5
    } else {
        theme.resolve_is_dark(color_mode, look.dark)
    };

    let override_accent = override_cfg
        .and_then(|o| o.accent_color.as_deref())
        .map(str::trim)
        .filter(|s| is_valid_accent_value(s));

    let global_accent = Some(config.accent_color.trim()).filter(|s| is_valid_accent_value(s));

    let (accent_source, accent_hex) = if let Some(hc) = high_contrast_colors {
        (AccentSource::Windows, format_rgb_hex(hc.accent))
    } else if let Some(accent) = override_accent {
        resolve_accent_choice(accent, theme.default_accent_hex, look, wallpaper_accent_rgb)
    } else if has_theme_override {
        (AccentSource::FixedHex, theme.default_accent_hex.to_string())
    } else if let Some(accent) = global_accent {
        resolve_accent_choice(accent, theme.default_accent_hex, look, wallpaper_accent_rgb)
    } else {
        (AccentSource::FixedHex, theme.default_accent_hex.to_string())
    };

    let raw_transparency = override_cfg
        .and_then(|o| o.transparency)
        .unwrap_or(config.transparency);
    let transparency = raw_transparency.clamp(120, 255);

    let low_performance_mode = config.low_performance_mode;
    let no_transparency_mode = config.no_transparency_mode;
    let opaque_forced = low_performance_mode || no_transparency_mode || high_contrast;

    let surface_opacity = if opaque_forced {
        1.0
    } else {
        f32::from(transparency) / 255.0
    };

    let is_sharp_legacy_theme = matches!(
        theme.id,
        "minimalist-swiss" | "brutalist" | "retro-pixel"
    );

    let parsed_background = CustomBackground::from_config_str(&config.custom_background);
    let custom_background = if !matches!(window_kind, WindowKind::Main) {
        CustomBackground::None
    } else if opaque_forced {
        match parsed_background {
            CustomBackground::SolidColor(color) => CustomBackground::SolidColor(color),
            _ => CustomBackground::None,
        }
    } else {
        parsed_background
    };

    let requested_backdrop = override_cfg
        .and_then(|o| o.backdrop_mode.as_deref())
        .map(BackdropMode::from_str_lossy)
        .unwrap_or_else(|| BackdropMode::from_str_lossy(&config.backdrop_mode));
    let has_solid_bg_override = matches!(custom_background, CustomBackground::SolidColor(_));
    let backdrop_mode = if opaque_forced || has_solid_bg_override {
        BackdropMode::Solid
    } else if requested_backdrop == BackdropMode::Live && !look.transparency {
        BackdropMode::Solid
    } else {
        requested_backdrop
    };
    let border_style = if (is_sharp_legacy_theme && backdrop_mode == BackdropMode::Solid) || high_contrast {
        BorderStyle::Clear
    } else {
        BorderStyle::from_str_lossy(&config.border_style)
    };

    let is_overlay = !matches!(window_kind, WindowKind::Main);
    let config_blur_enabled = override_cfg
        .and_then(|o| o.blur_enabled)
        .unwrap_or(config.blur_enabled);
    let clamped_blur = config.blur_intensity.min(32);

    // Floating overlays avoid expensive backdrop blur for crisp, zero-lag Win32 rendering.
    let blur_enabled = !is_overlay
        && config_blur_enabled
        && !opaque_forced
        && clamped_blur > 0
        && backdrop_mode == BackdropMode::Live;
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
    let reduced_motion = config.reduced_motion
        || animation_intensity == 0
        || low_performance_mode
        || !look.animations;
    let motion_style = MotionStyle::from_str_lossy(&config.motion_style);
    let motion_speed = MotionSpeed::from_str_lossy(&config.motion_speed);
    let motion = MotionProfile::build(motion_style, motion_speed, animation_intensity, reduced_motion);

    let (motion_fast_ms, motion_normal_ms) = if reduced_motion {
        (0, 0)
    } else {
        let scale = f32::from(animation_intensity) / 100.0;
        (
            (140.0 * scale).round().max(20.0) as u16,
            (220.0 * scale).round().max(40.0) as u16,
        )
    };

    let ui_font = {
        let trimmed = config.ui_font.trim();
        if !trimmed.is_empty() && is_safe_font_name(trimmed) {
            trimmed.to_string()
        } else {
            String::new()
        }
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

    if let Some(hc) = high_contrast_colors {
        let bg = rgb_u32_to_hsla(hc.background);
        let text = rgb_u32_to_hsla(hc.text);
        let accent = rgb_u32_to_hsla(hc.accent);
        let on_accent = rgb_u32_to_hsla(hc.on_accent);
        let disabled = rgb_u32_to_hsla(hc.disabled);
        palette.canvas = bg;
        palette.elevated = bg;
        palette.surface = bg;
        palette.solid = bg;
        palette.popup = bg;
        palette.text_primary = text;
        palette.text_secondary = disabled;
        palette.text_muted = disabled;
        palette.border = text;
        palette.border_strong = accent;
        palette.accent = accent;
        palette.pill_text = on_accent;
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

    let tint_strength = ((f32::from(transparency) - 120.0) / 135.0)
        .clamp(0.0, 1.0)
        .mul_add(0.46, 0.22)
        .clamp(0.20, 0.78);

    let mut smooth = if let Some(hc) = high_contrast_colors {
        SmoothPalette::contrast(hc)
    } else {
        SmoothPalette::new(is_dark, palette.accent, tint_strength, border_style)
    };

    if backdrop_mode == BackdropMode::Solid && !high_contrast {
        let card_solid = super::color::hsla_over(palette.surface, palette.solid);
        let hover_solid = super::color::hsla_over(palette.hover, palette.solid);
        let well_solid = super::color::hsla_over(palette.elevated, palette.solid);
        smooth.solid = palette.solid;
        smooth.tint_top = palette.canvas;
        smooth.tint_bottom = well_solid;
        smooth.card = card_solid;
        smooth.card_hover = hover_solid;
        smooth.well = well_solid;
        smooth.raised = well_solid;
        smooth.line = palette.border;
        smooth.edge = if theme.default_border_width_px > 0 || is_sharp_legacy_theme {
            Some(palette.border)
        } else {
            Some(palette.border.alpha(0.75))
        };
        smooth.rim_top = palette.highlight;
        smooth.rim_bottom = palette.border;
        smooth.text = palette.text_primary;
        smooth.dim = palette.text_secondary;
        smooth.faint = palette.text_muted;
        smooth.accent = palette.accent;
        smooth.accent_fill = palette.accent;
        smooth.on_accent = palette.pill_text;
    }

    let is_glass_backdrop = !is_overlay
        && blur_enabled
        && !has_solid_bg_override
        && backdrop_mode == BackdropMode::Live;

    let (
        window_wash,
        glass_panel_bg,
        glass_sidebar_bg,
        glass_toolbar_bg,
        glass_card_bg,
        glass_border,
        glass_specular,
    ) = if is_glass_backdrop
        || (!is_overlay && backdrop_mode == BackdropMode::Wallpaper && !opaque_forced)
    {
        (
            smooth.tint_top,
            smooth.tint_top,
            smooth.tint_bottom.alpha((smooth.tint_bottom.a * 0.92).clamp(0.18, 0.95)),
            smooth.tint_top,
            smooth.card,
            smooth.line,
            smooth.rim_top,
        )
    } else if backdrop_mode == BackdropMode::Solid {
        (
            smooth.solid,
            smooth.solid,
            smooth.well,
            smooth.raised,
            smooth.card,
            smooth.line,
            if opaque_forced {
                Hsla::transparent_black()
            } else {
                smooth.rim_top.alpha(0.22)
            },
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
        ui_font,
        bangla_font,
        font_ui: theme.font_ui,
        font_mono: theme.font_mono,
        motion,
        smooth,
        backdrop_mode,
        border_style,
        accent_source,
        high_contrast,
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
