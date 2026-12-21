//! Color conversion and validation helpers backed by `gpui::Rgba -> gpui::Hsla`.

use gpui::{Hsla, Rgba};

/// Converts 8-bit sRGB channels and normalized alpha `[0.0, 1.0]` into [`gpui::Hsla`]
/// via [`gpui::Rgba`].
#[inline]
pub fn rgba_to_hsla(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: a.clamp(0.0, 1.0),
    }
    .into()
}

/// Converts a `0xRRGGBB` literal into an opaque [`gpui::Hsla`] via [`gpui::rgb`].
#[inline]
pub fn hex_rgb_to_hsla(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}

/// Parses `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA` into [`gpui::Rgba`].
pub fn parse_hex_rgba(value: &str) -> Option<Rgba> {
    let trimmed = value.trim();
    if !trimmed.starts_with('#') {
        return None;
    }
    Rgba::try_from(trimmed).ok()
}

/// Parses `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA` into [`gpui::Hsla`] via [`gpui::Rgba`].
pub fn parse_hex_hsla(value: &str) -> Option<Hsla> {
    parse_hex_rgba(value).map(Hsla::from)
}

/// Parses a CSS `rgb(r, g, b)` or `rgba(r, g, b, a)` string into [`gpui::Hsla`]
/// via [`gpui::Rgba`].
pub fn parse_css_rgba(value: &str) -> Option<Hsla> {
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();

    let (inner, has_alpha) = if lower.starts_with("rgba(") && trimmed.ends_with(')') {
        (&trimmed[5..trimmed.len() - 1], true)
    } else if lower.starts_with("rgb(") && trimmed.ends_with(')') {
        (&trimmed[4..trimmed.len() - 1], false)
    } else {
        return None;
    };

    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    if (has_alpha && parts.len() != 4) || (!has_alpha && parts.len() != 3) {
        return None;
    }

    let r = parse_rgb_channel(parts[0])?;
    let g = parse_rgb_channel(parts[1])?;
    let b = parse_rgb_channel(parts[2])?;
    let a = if has_alpha {
        parse_alpha_channel(parts[3])?
    } else {
        1.0
    };

    Some(Rgba { r, g, b, a }.into())
}

/// Parses either a hex color (`#RRGGBB`, `#RRGGBBAA`, `#RGB`, `#RGBA`) or a CSS
/// `rgb(...)` / `rgba(...)` color into [`gpui::Hsla`] via [`gpui::Rgba`].
pub fn parse_color_to_hsla(value: &str) -> Option<Hsla> {
    parse_hex_hsla(value).or_else(|| parse_css_rgba(value))
}

fn parse_rgb_channel(part: &str) -> Option<f32> {
    let v: f32 = part.parse().ok()?;
    if !v.is_finite() {
        return None;
    }
    Some((v.clamp(0.0, 255.0)) / 255.0)
}

fn parse_alpha_channel(part: &str) -> Option<f32> {
    if let Some(pct) = part.strip_suffix('%') {
        let v: f32 = pct.trim().parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        return Some((v / 100.0).clamp(0.0, 1.0));
    }
    let v: f32 = part.parse().ok()?;
    if !v.is_finite() {
        return None;
    }
    Some(v.clamp(0.0, 1.0))
}

/// Returns `true` when `value` is a valid `#RRGGBB` or `#RRGGBBAA` hex color.
pub fn is_valid_hex_color(value: &str) -> bool {
    let trimmed = value.trim();
    let Some(hex) = trimmed.strip_prefix('#') else {
        return false;
    };
    (hex.len() == 6 || hex.len() == 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Returns `true` when `slug` is a valid lowercase theme identifier (`[a-z0-9-]+`, <= 48 chars).
pub fn is_valid_theme_slug(slug: &str) -> bool {
    let trimmed = slug.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 48
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Returns `true` when `value` is a safe font family name with no control/CSS-injection chars.
pub fn is_safe_font_name(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 64
        && !trimmed
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, ';' | '{' | '}' | '<' | '>' | '"' | '\''))
}
