//! Shared themed card, section header, and status badge widgets.

use std::sync::{Arc, LazyLock};

use gpui::{
    div, point, prelude::*, px, BoxShadow, Div, Font, FontFallbacks, FontFeatures, FontStyle,
    FontWeight, Hsla, SharedString,
};

use crate::ui::components::glass::{glass_card, layered_glass_shadow, GlassElevation};
use crate::ui::themes::{ResolvedAppearance, DEFAULT_BANGLA_FONT_FALLBACKS};

static TABULAR_NUMERALS: LazyLock<FontFeatures> =
    LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".to_string(), 1)])));

/// Returns shared OpenType `tnum` (tabular numerals) features for jitter-free numbers.
pub fn tabular_numerals() -> FontFeatures {
    TABULAR_NUMERALS.clone()
}

/// Resolves the active Latin UI font family (`appearance.ui_font` or theme default `"Segoe UI Variable"`).
pub fn ui_font_family(appearance: &ResolvedAppearance) -> SharedString {
    if !appearance.ui_font.is_empty() {
        SharedString::from(appearance.ui_font.clone())
    } else {
        SharedString::from(appearance.font_ui)
    }
}

/// Semantic visual tone for [`badge`] pills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BadgeTone {
    /// Neutral elevated surface badge.
    Neutral,
    /// Primary brand accent badge.
    Accent,
    /// Healthy / active / succeeded badge.
    Success,
    /// Caution / preview / pending badge.
    Warning,
    /// Error / destructive / blocked badge.
    Danger,
}

/// Builds a [`Font`] configured with the resolved Bangla font family and fallbacks.
pub fn bangla_font(appearance: &ResolvedAppearance, weight: FontWeight) -> Font {
    let mut fallbacks: Vec<String> = Vec::with_capacity(DEFAULT_BANGLA_FONT_FALLBACKS.len() + 2);
    for fallback in DEFAULT_BANGLA_FONT_FALLBACKS {
        if !fallback.eq_ignore_ascii_case(&appearance.bangla_font) {
            fallbacks.push(fallback.to_string());
        }
    }
    let ui_font = ui_font_family(appearance);
    if !ui_font.eq_ignore_ascii_case(&appearance.bangla_font) {
        fallbacks.push(ui_font.to_string());
    }

    Font {
        family: SharedString::from(appearance.bangla_font.clone()),
        features: Default::default(),
        fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
        weight,
        style: FontStyle::Normal,
    }
}

/// Computes an optional elevation [`BoxShadow`] scaled by `appearance.shadow_intensity`.
///
/// Returns `None` when `shadow_intensity == 0` so flat and low-performance themes incur
/// zero shadow rendering overhead.
pub fn card_box_shadow(appearance: &ResolvedAppearance) -> Option<BoxShadow> {
    if appearance.shadow_intensity == 0 {
        return None;
    }

    let factor = f32::from(appearance.shadow_intensity.min(100)) / 100.0;
    let alpha = (appearance.palette.shadow_color.a * (0.35 + 0.65 * factor)).clamp(0.03, 0.48);

    Some(BoxShadow {
        color: appearance.palette.shadow_color.alpha(alpha),
        offset: point(px(0.0), px((4.0 * factor).max(1.0))),
        blur_radius: px((16.0 * factor).max(2.0)),
        spread_radius: px(0.0),
        inset: false,
    })
}

/// Resolves `(background, text, border)` colors for a [`BadgeTone`].
pub fn badge_colors(tone: BadgeTone, appearance: &ResolvedAppearance) -> (Hsla, Hsla, Hsla) {
    let p = &appearance.palette;
    match tone {
        BadgeTone::Neutral => (p.elevated, p.text_secondary, p.border),
        BadgeTone::Accent => (p.accent_soft, p.accent, p.accent.alpha(0.32)),
        BadgeTone::Success => (p.success_bg, p.success, p.success.alpha(0.32)),
        BadgeTone::Warning => (p.warning_bg, p.warning, p.warning.alpha(0.32)),
        BadgeTone::Danger => (p.danger_bg, p.danger, p.danger.alpha(0.32)),
    }
}

/// Returns a themed surface card container respecting Smooth borderless glass capsules
/// as well as high-contrast / sharp legacy themes.
pub fn arun_card(appearance: &ResolvedAppearance) -> Div {
    let ui_font = ui_font_family(appearance);
    if let Some(edge) = appearance.smooth.edge {
        let mut card = div()
            .flex()
            .flex_col()
            .p_5()
            .bg(appearance.smooth.card)
            .text_color(appearance.smooth.text)
            .font_family(ui_font)
            .rounded(px(appearance.radius_md_px()))
            .border_color(edge);
        if appearance.border_width_px == 0 {
            card = card.border_0();
        } else {
            card = card.border(px(f32::from(appearance.border_width_px)));
        }
        return card;
    }

    if appearance.is_glass_backdrop {
        return glass_card(appearance).into_element();
    }

    let mut card = div()
        .flex()
        .flex_col()
        .p_5()
        .bg(appearance.smooth.card)
        .text_color(appearance.smooth.text)
        .font_family(ui_font)
        .rounded(px(appearance.radius_capsule_px()))
        .border_0();

    let shadows = layered_glass_shadow(appearance, GlassElevation::Card);
    if !shadows.is_empty() {
        card = card.shadow(shadows);
    }

    card
}

/// Renders a Smooth-style quiet section label (`12px` semibold `dim` above grouped capsule rows).
pub fn section_label(title: impl Into<SharedString>, appearance: &ResolvedAppearance) -> Div {
    div()
        .w_full()
        .pt_2()
        .pb_0p5()
        .px_0p5()
        .font_family(ui_font_family(appearance))
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(appearance.smooth.dim)
        .child(title.into())
}

/// Renders a compact themed status pill badge for card headers and status indicators.
pub fn badge(
    text: impl Into<SharedString>,
    tone: BadgeTone,
    appearance: &ResolvedAppearance,
) -> Div {
    let (bg, fg, border) = badge_colors(tone, appearance);
    let mut pill = div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .px_2p5()
        .py_0p5()
        .bg(bg)
        .text_color(fg)
        .border_1()
        .border_color(border)
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(text.into());

    if appearance.border_radius_px == 0 {
        pill = pill.rounded(px(0.0));
    } else {
        pill = pill.rounded_full();
    }

    pill
}

/// Renders a consistent card header with title, muted description, and an optional right badge.
pub fn section_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    badge_opt: Option<(SharedString, BadgeTone)>,
    appearance: &ResolvedAppearance,
) -> Div {
    let title = title.into();
    let subtitle = subtitle.into();

    let mut left = div().flex().flex_col().gap_0p5().min_w_0().flex_1().child(
        div()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(appearance.palette.text_primary)
            .child(title),
    );

    if !subtitle.is_empty() {
        left = left.child(
            div()
                .text_xs()
                .text_color(appearance.palette.text_muted)
                .child(subtitle),
        );
    }

    let mut row = div()
        .flex()
        .items_start()
        .justify_between()
        .gap_3()
        .w_full()
        .child(left);

    if let Some((badge_text, tone)) = badge_opt {
        row = row.child(badge(badge_text, tone, appearance));
    }

    row
}

#[cfg(test)]
mod tests {
    use arun_core::{AppearanceConfig, WindowKind};

    use super::*;
    use crate::ui::themes::resolve_window_appearance;

    #[test]
    fn card_shadow_respects_zero_and_nonzero_intensity() {
        let flat_cfg = AppearanceConfig {
            shadow_intensity: 0,
            ..Default::default()
        };
        let flat = resolve_window_appearance(&flat_cfg, WindowKind::Main, false);
        assert!(card_box_shadow(&flat).is_none());

        let elevated_cfg = AppearanceConfig {
            shadow_intensity: 60,
            ..Default::default()
        };
        let elevated = resolve_window_appearance(&elevated_cfg, WindowKind::Main, false);
        let shadow = card_box_shadow(&elevated).expect("shadow should exist when intensity > 0");
        assert!(shadow.blur_radius > px(0.0));
        assert!(!shadow.inset);
    }

    #[test]
    fn badge_colors_return_distinct_semantic_hues() {
        let app = resolve_window_appearance(&AppearanceConfig::default(), WindowKind::Main, false);
        let (neutral_bg, neutral_fg, _) = badge_colors(BadgeTone::Neutral, &app);
        let (accent_bg, accent_fg, _) = badge_colors(BadgeTone::Accent, &app);
        let (ok_bg, ok_fg, _) = badge_colors(BadgeTone::Success, &app);
        let (warn_bg, warn_fg, _) = badge_colors(BadgeTone::Warning, &app);
        let (err_bg, err_fg, _) = badge_colors(BadgeTone::Danger, &app);

        assert_ne!(neutral_fg, accent_fg);
        assert_ne!(ok_fg, warn_fg);
        assert_ne!(warn_fg, err_fg);
        assert_ne!(ok_bg, err_bg);
        assert_ne!(warn_bg, err_bg);
        assert_ne!(neutral_bg, accent_bg);
    }
}
