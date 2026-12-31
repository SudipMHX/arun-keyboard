//! Theme category, color mode, and GPUI `Hsla` color palette definitions.

use gpui::Hsla;

use super::color::{
    accent_readable, accent_vivid, hex_rgb_to_hsla, hsla_hsl, hsla_mix, pick_on_accent,
    rgb_u32_to_hsla, rgba_to_hsla,
};
use crate::platform::ContrastColors;

/// Grouping categories for the 13 built-in ARUN design languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeCategory {
    /// Translucent glass, frosted, and luminous gradient themes.
    GlassAndModern,
    /// Platform-native Windows 11, Fluent/Mica, and macOS vibrancy themes.
    OsNative,
    /// Editorial, tonal Material 3, Swiss grid, and extruded clay themes.
    EditorialAndExpressive,
    /// High-contrast cyberpunk, brutalist, and retro pixel themes.
    RetroAndAvantGarde,
}

impl ThemeCategory {
    /// All theme categories in display order.
    pub const ALL: [ThemeCategory; 4] = [
        ThemeCategory::GlassAndModern,
        ThemeCategory::OsNative,
        ThemeCategory::EditorialAndExpressive,
        ThemeCategory::RetroAndAvantGarde,
    ];

    /// Human-readable category label matching Appearance Studio.
    pub const fn label(self) -> &'static str {
        match self {
            ThemeCategory::GlassAndModern => "Glass & Modern",
            ThemeCategory::OsNative => "OS Native",
            ThemeCategory::EditorialAndExpressive => "Editorial & Expressive",
            ThemeCategory::RetroAndAvantGarde => "Retro & Avant-Garde",
        }
    }
}

/// Configured color scheme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColorMode {
    /// Follow OS dark/light mode (or theme-native mode for locked themes).
    #[default]
    System,
    /// Force light color palette.
    Light,
    /// Force dark color palette.
    Dark,
}

impl ColorMode {
    /// Parses `"system"`, `"light"`, or `"dark"` (case-insensitive), defaulting to [`ColorMode::System`].
    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" => ColorMode::Light,
            "dark" => ColorMode::Dark,
            _ => ColorMode::System,
        }
    }

    /// Canonical lowercase identifier (`"system"`, `"light"`, or `"dark"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            ColorMode::System => "system",
            ColorMode::Light => "light",
            ColorMode::Dark => "dark",
        }
    }
}

/// Glass window backdrop strategy matching Smooth (`Live`, `Wallpaper`, `Solid`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BackdropMode {
    /// Live DWM / Acrylic blur sampling whatever windows are behind.
    #[default]
    Live,
    /// Cached & blurred Windows desktop wallpaper with tinted glass veil.
    Wallpaper,
    /// Flat opaque surface fill with no backdrop blur cost.
    Solid,
}

impl BackdropMode {
    /// Parses `"live"`, `"wallpaper"`, or `"solid"`, defaulting to [`BackdropMode::Live`].
    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "wallpaper" => Self::Wallpaper,
            "solid" => Self::Solid,
            _ => Self::Live,
        }
    }

    /// Canonical lowercase identifier (`"live"`, `"wallpaper"`, or `"solid"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Wallpaper => "wallpaper",
            Self::Solid => "solid",
        }
    }
}

/// Specular rim border visibility mode matching Smooth (`Normal`, `Clear`, `Off`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BorderStyle {
    /// Balanced subtle top/bottom glass rim highlight.
    #[default]
    Normal,
    /// Crisp pronounced specular rim highlight.
    Clear,
    /// Minimal/no decorative outer rim highlight.
    Off,
}

impl BorderStyle {
    /// Parses `"normal"`, `"clear"`, or `"off"`, defaulting to [`BorderStyle::Normal`].
    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "clear" => Self::Clear,
            "off" => Self::Off,
            _ => Self::Normal,
        }
    }

    /// Canonical lowercase identifier (`"normal"`, `"clear"`, or `"off"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Clear => "clear",
            Self::Off => "off",
        }
    }

    /// Alpha multiplier applied to `rim_top` and `rim_bottom`.
    pub const fn rim_scale(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Clear => 1.75,
            Self::Off => 0.0,
        }
    }
}

/// Source used to resolve the active accent color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AccentSource {
    /// Automatic dominant hue extracted from desktop wallpaper.
    Auto,
    /// Windows system personalization accent color.
    Windows,
    /// Explicit `#RRGGBB` / `#RRGGBBAA` hex value or theme default.
    #[default]
    FixedHex,
}

/// Smooth-derived dynamic HSL glass palette for borderless capsule surfaces, pills, and rims.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothPalette {
    /// Whether this glass palette uses dark surface polarity.
    pub dark: bool,
    /// Top gradient stop of the translucent glass veil over Live/Wallpaper backdrops.
    pub tint_top: Hsla,
    /// Bottom gradient stop of the translucent glass veil over Live/Wallpaper backdrops.
    pub tint_bottom: Hsla,
    /// Solid opaque surface background when backdrop is Solid or opaque-forced.
    pub solid: Hsla,
    /// Primary foreground ink (`#F6F6F8` dark / `#16161A` light).
    pub text: Hsla,
    /// Secondary label ink (~66% contrast).
    pub dim: Hsla,
    /// Muted description ink (~48-56% contrast).
    pub faint: Hsla,
    /// High-contrast ink rendered over solid accent fills.
    pub on_accent: Hsla,
    /// WCAG-AA readable accent ink for glyphs, outlines, and focus rings.
    pub accent: Hsla,
    /// Saturated vivid accent used for toggles, slider fill bars, and primary buttons.
    pub accent_fill: Hsla,
    /// Soft translucent accent wash for highlighted states.
    pub accent_glow: Hsla,
    /// Default flat borderless row capsule fill.
    pub card: Hsla,
    /// Brightened row capsule fill on pointer hover.
    pub card_hover: Hsla,
    /// Slider / toggle track trough background.
    pub track: Hsla,
    /// Recessed control container fill (segmented outer well, text input well).
    pub well: Hsla,
    /// Active segment pill or lifted control surface.
    pub raised: Hsla,
    /// Sidebar item hover wash.
    pub glow: Hsla,
    /// Subtle inset `1px` vertical/horizontal divider hairline.
    pub line: Hsla,
    /// Top outer glass rim highlight.
    pub rim_top: Hsla,
    /// Bottom outer glass rim fade.
    pub rim_bottom: Hsla,
    /// Backdrop scrim for modal overlays and menus.
    pub scrim: Hsla,
    /// Forced border color used in Windows High Contrast or Brutalist/sharp themes.
    pub edge: Option<Hsla>,
    /// Ambient drop shadow color.
    pub shadow: Hsla,
}

impl SmoothPalette {
    /// Generates Smooth's HSL glass palette from polarity, raw accent, tint strength `[0, 1]`,
    /// and border clarity.
    pub fn new(dark: bool, accent: Hsla, strength: f32, border_style: BorderStyle) -> Self {
        let hue_deg = accent.h * 360.0;
        let vivid = accent_vivid(accent, dark);
        let raw_strength = strength.clamp(0.16, 0.96);
        let rim_scale = border_style.rim_scale();

        let (
            tint_top,
            tint_bottom,
            solid,
            text,
            dim,
            faint,
            card,
            card_hover,
            track,
            well,
            raised,
            glow,
            line,
            rim_top,
            rim_bottom,
            scrim,
            shadow,
        ) = if dark {
            let base = hsla_hsl(hue_deg, 0.16, 0.075);
            let deep = hsla_hsl(hue_deg, 0.20, 0.055);
            (
                base.alpha(raw_strength),
                deep.alpha((raw_strength + 0.08).min(0.97)),
                hsla_hsl(hue_deg, 0.10, 0.09),
                hex_rgb_to_hsla(0xF6F6F8),
                rgba_to_hsla(255, 255, 255, 0.66),
                rgba_to_hsla(255, 255, 255, 0.48),
                rgba_to_hsla(255, 255, 255, 0.065),
                rgba_to_hsla(255, 255, 255, 0.095),
                rgba_to_hsla(255, 255, 255, 0.12),
                rgba_to_hsla(255, 255, 255, 0.065),
                rgba_to_hsla(255, 255, 255, 0.17),
                rgba_to_hsla(255, 255, 255, 0.065),
                rgba_to_hsla(255, 255, 255, 0.09),
                rgba_to_hsla(255, 255, 255, (0.16 * rim_scale).min(0.92)),
                rgba_to_hsla(255, 255, 255, (0.048 * rim_scale).min(0.75)),
                rgba_to_hsla(0, 0, 0, 0.48),
                rgba_to_hsla(0, 0, 0, 0.36),
            )
        } else {
            let s = (1.0 - (1.0 - raw_strength) * 0.62).clamp(0.28, 0.96);
            let base = hsla_hsl(hue_deg, 0.30, 0.97);
            let deep = hsla_hsl(hue_deg, 0.35, 0.90);
            (
                base.alpha(s),
                hsla_mix(base, deep, 0.6).alpha((s + 0.06).min(0.97)),
                hsla_hsl(hue_deg, 0.16, 0.95),
                hex_rgb_to_hsla(0x16161A),
                rgba_to_hsla(0, 0, 0, 0.68),
                rgba_to_hsla(0, 0, 0, 0.56),
                rgba_to_hsla(255, 255, 255, 0.46),
                rgba_to_hsla(255, 255, 255, 0.66),
                rgba_to_hsla(0, 0, 0, 0.08),
                rgba_to_hsla(0, 0, 0, 0.055),
                rgba_to_hsla(255, 255, 255, 0.88),
                rgba_to_hsla(0, 0, 0, 0.045),
                rgba_to_hsla(0, 0, 0, 0.08),
                rgba_to_hsla(255, 255, 255, (0.70 * rim_scale).min(0.98)),
                rgba_to_hsla(255, 255, 255, (0.21 * rim_scale).min(0.80)),
                rgba_to_hsla(0, 0, 0, 0.24),
                rgba_to_hsla(0, 0, 0, 0.14),
            )
        };

        let readable_accent = accent_readable(vivid, dark, solid);
        let on_accent = pick_on_accent(vivid);
        let accent_glow = vivid.alpha(if dark { 0.18 } else { 0.14 });

        Self {
            dark,
            tint_top,
            tint_bottom,
            solid,
            text,
            dim,
            faint,
            on_accent,
            accent: readable_accent,
            accent_fill: vivid,
            accent_glow,
            card,
            card_hover,
            track,
            well,
            raised,
            glow,
            line,
            rim_top,
            rim_bottom,
            scrim,
            edge: None,
            shadow,
        }
    }

    /// Generates an accessibility palette adhering strictly to Windows High Contrast system colors.
    pub fn contrast(colors: ContrastColors) -> Self {
        let bg = rgb_u32_to_hsla(colors.background);
        let text = rgb_u32_to_hsla(colors.text);
        let accent = rgb_u32_to_hsla(colors.accent);
        let on_accent = rgb_u32_to_hsla(colors.on_accent);
        let disabled = rgb_u32_to_hsla(colors.disabled);
        let dark = bg.l < 0.5;

        Self {
            dark,
            tint_top: bg,
            tint_bottom: bg,
            solid: bg,
            text,
            dim: disabled,
            faint: disabled,
            on_accent,
            accent,
            accent_fill: accent,
            accent_glow: accent.alpha(0.22),
            card: bg,
            card_hover: accent.alpha(0.18),
            track: bg,
            well: bg,
            raised: accent,
            glow: accent.alpha(0.22),
            line: text.alpha(0.45),
            rim_top: text,
            rim_bottom: text,
            scrim: rgba_to_hsla(0, 0, 0, 0.75),
            edge: Some(text),
            shadow: text.alpha(0.25),
        }
    }
}

/// Complete resolved or theme-defined color palette in [`gpui::Hsla`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemePalette {
    /// Primary application canvas background (`--arun-bg-canvas`).
    pub canvas: Hsla,
    /// Elevated container / sidebar / panel background (`--arun-bg-elevated`).
    pub elevated: Hsla,
    /// Primary card / glass surface background (`--arun-bg-surface`).
    pub surface: Hsla,
    /// Default surface opacity `[0.0, 1.0]` (`--arun-surface-opacity`).
    pub surface_opacity: f32,
    /// Fully opaque solid surface fallback (`--arun-bg-solid`).
    pub solid: Hsla,
    /// Floating popup / candidate / overlay background (`--arun-popup-bg`).
    pub popup: Hsla,
    /// Interactive hover state fill (`--arun-bg-hover`).
    pub hover: Hsla,
    /// Primary body & heading text color (`--arun-text-primary`).
    pub text_primary: Hsla,
    /// Secondary descriptive text color (`--arun-text-secondary`).
    pub text_secondary: Hsla,
    /// Muted caption & hint text color (`--arun-text-muted`).
    pub text_muted: Hsla,
    /// Standard hairline / frame border color (`--arun-border`).
    pub border: Hsla,
    /// Emphasized / focused / active border color (`--arun-border-strong`).
    pub border_strong: Hsla,
    /// Primary brand / selection accent (`--arun-accent`).
    pub accent: Hsla,
    /// Secondary gradient / highlight accent (`--arun-accent-2`).
    pub accent_secondary: Hsla,
    /// Soft translucent accent tint (`--arun-accent-soft`).
    pub accent_soft: Hsla,
    /// Text color rendered on top of solid accent pills (`--arun-pill-text`).
    pub pill_text: Hsla,
    /// Top-edge specular highlight color (`--arun-highlight`).
    pub highlight: Hsla,
    /// Error / destructive status color (`--arun-status-err`).
    pub danger: Hsla,
    /// Error / destructive status badge background (`--arun-status-err-bg`).
    pub danger_bg: Hsla,
    /// Success / healthy status color (`--arun-status-ok`).
    pub success: Hsla,
    /// Success status badge background (`--arun-status-ok-bg`).
    pub success_bg: Hsla,
    /// Warning / caution status color (`--arun-status-warn`).
    pub warning: Hsla,
    /// Warning status badge background (`--arun-status-warn-bg`).
    pub warning_bg: Hsla,
    /// Primary drop-shadow base color.
    pub shadow_color: Hsla,
}

pub(crate) struct PaletteInput {
    pub is_dark: bool,
    pub canvas: Hsla,
    pub elevated: Hsla,
    pub surface: Hsla,
    pub surface_opacity: f32,
    pub solid: Hsla,
    pub popup: Hsla,
    pub hover: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub accent: Hsla,
    pub accent_secondary: Hsla,
    pub pill_text: Hsla,
    pub highlight: Hsla,
    pub shadow_color: Hsla,
}

pub(crate) fn build_palette(input: PaletteInput) -> ThemePalette {
    let (success, success_bg, warning, warning_bg, danger, danger_bg) = if input.is_dark {
        (
            hex_rgb_to_hsla(0x4ade80),
            rgba_to_hsla(74, 222, 128, 0.14),
            hex_rgb_to_hsla(0xfbbf24),
            rgba_to_hsla(251, 191, 36, 0.14),
            hex_rgb_to_hsla(0xf87171),
            rgba_to_hsla(248, 113, 113, 0.14),
        )
    } else {
        (
            hex_rgb_to_hsla(0x15803d),
            rgba_to_hsla(21, 128, 61, 0.11),
            hex_rgb_to_hsla(0xb45309),
            rgba_to_hsla(245, 158, 11, 0.15),
            hex_rgb_to_hsla(0xb91c1c),
            rgba_to_hsla(185, 28, 28, 0.12),
        )
    };

    ThemePalette {
        canvas: input.canvas,
        elevated: input.elevated,
        surface: input.surface,
        surface_opacity: input.surface_opacity,
        solid: input.solid,
        popup: input.popup,
        hover: input.hover,
        text_primary: input.text_primary,
        text_secondary: input.text_secondary,
        text_muted: input.text_muted,
        border: input.border,
        border_strong: input.border_strong,
        accent: input.accent,
        accent_secondary: input.accent_secondary,
        accent_soft: input.accent.alpha(0.14),
        pill_text: input.pill_text,
        highlight: input.highlight,
        danger,
        danger_bg,
        success,
        success_bg,
        warning,
        warning_bg,
        shadow_color: input.shadow_color,
    }
}
