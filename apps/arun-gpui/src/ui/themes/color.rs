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

/// Returns `true` when `value` is `"auto"`, `"windows"`, or a valid `#RRGGBB`/`#RRGGBBAA` color.
pub fn is_valid_accent_value(value: &str) -> bool {
    let trimmed = value.trim();
    matches!(trimmed, "auto" | "windows") || is_valid_hex_color(trimmed)
}

/// Converts a `0xRRGGBB` literal into an opaque [`gpui::Hsla`] via [`gpui::rgb`].
#[inline]
pub fn rgb_u32_to_hsla(rgb: u32) -> Hsla {
    hex_rgb_to_hsla(rgb & 0x00FF_FFFF)
}

/// Creates a [`gpui::Hsla`] from `(h_deg, s, l)` where `h_deg` is degrees `[0, 360)`.
#[inline]
pub fn hsla_hsl(h_deg: f32, s: f32, l: f32) -> Hsla {
    hsla_hsla(h_deg, s, l, 1.0)
}

/// Creates a [`gpui::Hsla`] from `(h_deg, s, l, a)` where `h_deg` is degrees `[0, 360)`.
#[inline]
pub fn hsla_hsla(h_deg: f32, s: f32, l: f32, a: f32) -> Hsla {
    Hsla {
        h: h_deg.rem_euclid(360.0) / 360.0,
        s: s.clamp(0.0, 1.0),
        l: l.clamp(0.0, 1.0),
        a: a.clamp(0.0, 1.0),
    }
}

/// Linearly interpolates two colors in RGBA space (Smooth `Color::mix`).
pub fn hsla_mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    let u = 1.0 - t;
    let ra: Rgba = a.into();
    let rb: Rgba = b.into();
    Rgba {
        r: ra.r * u + rb.r * t,
        g: ra.g * u + rb.g * t,
        b: ra.b * u + rb.b * t,
        a: ra.a * u + rb.a * t,
    }
    .into()
}

/// Alpha-composites `fg` over opaque-friendly `bg`.
pub fn hsla_over(fg: Hsla, bg: Hsla) -> Hsla {
    let rf: Rgba = fg.into();
    let rb: Rgba = bg.into();
    let inv = 1.0 - rf.a;
    Rgba {
        r: rf.r * rf.a + rb.r * inv,
        g: rf.g * rf.a + rb.g * inv,
        b: rf.b * rf.a + rb.b * inv,
        a: (rf.a + rb.a * inv).clamp(0.0, 1.0),
    }
    .into()
}

fn srgb_to_linear(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes WCAG 2.x relative luminance (`0.0..=1.0`).
pub fn relative_luminance(c: Hsla) -> f32 {
    let rgba: Rgba = c.into();
    0.2126 * srgb_to_linear(rgba.r)
        + 0.7152 * srgb_to_linear(rgba.g)
        + 0.0722 * srgb_to_linear(rgba.b)
}

/// Computes WCAG 2.x contrast ratio (`1.0..=21.0`).
pub fn contrast_ratio(a: Hsla, b: Hsla) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Pulls muted or pale accents into Smooth's saturated range (`vivid()`).
pub fn accent_vivid(c: Hsla, dark: bool) -> Hsla {
    if dark {
        Hsla {
            h: c.h,
            s: c.s.max(0.76),
            l: c.l.clamp(0.58, 0.74),
            a: c.a,
        }
    } else {
        Hsla {
            h: c.h,
            s: c.s.max(0.70),
            l: c.l.clamp(0.32, 0.46),
            a: c.a,
        }
    }
}

/// Nudges `accent` lightness so it satisfies WCAG AA (`>= 4.5:1`) against `background`.
pub fn accent_readable(accent: Hsla, dark: bool, background: Hsla) -> Hsla {
    let mut candidate = accent;
    let delta = if dark { 0.04 } else { -0.04 };
    for _ in 0..18 {
        if contrast_ratio(candidate, background) >= 4.5 {
            return candidate;
        }
        candidate.l = (candidate.l + delta).clamp(0.08, 0.94);
    }
    candidate
}

/// Selects `#FFFFFF` or `#09090D` for maximum WCAG contrast over `accent`.
pub fn pick_on_accent(accent: Hsla) -> Hsla {
    let white = hex_rgb_to_hsla(0xFFFFFF);
    let ink = hex_rgb_to_hsla(0x09090D);
    if contrast_ratio(white, accent) >= contrast_ratio(ink, accent) {
        white
    } else {
        ink
    }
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
