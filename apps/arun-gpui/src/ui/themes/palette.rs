//! Theme category, color mode, and GPUI `Hsla` color palette definitions.

use gpui::Hsla;

use super::color::{hex_rgb_to_hsla, rgba_to_hsla};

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
