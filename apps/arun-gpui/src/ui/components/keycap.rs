//! Reusable visual and interactive keycap widgets for Keymap Preview and On-Screen Keyboard.

use gpui::{
    div, prelude::*, px, App, ClickEvent, Div, ElementId, FontWeight, Hsla, Role, SharedString,
    Stateful, Window,
};

use super::card::bangla_font;
use crate::ui::themes::ResolvedAppearance;

/// Visual state flags controlling [`arun_keycap`] and [`arun_keycap_button`] styling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeycapState {
    /// Highlights the keycap as pressed or actively latched (e.g. Shift / AltGr active).
    pub active: bool,
    /// Uses elevated modifier styling when not active (e.g. Shift, AltGr, Backspace, Space).
    pub modifier: bool,
    /// Uses compact dimensions suited for the 4-layer preview in `LayoutsSettingsView`.
    pub compact: bool,
}

/// Formats an optional Bangla output glyph for display, returning `"·"` when unmapped.
pub fn format_keycap_output(output: Option<&str>) -> SharedString {
    match output {
        Some(glyph) if !glyph.is_empty() => SharedString::from(glyph.to_string()),
        _ => SharedString::new_static("·"),
    }
}

/// Resolves `(background, border, legend_fg, output_fg)` colors for a keycap.
pub fn keycap_colors(
    state: KeycapState,
    appearance: &ResolvedAppearance,
) -> (Hsla, Hsla, Hsla, Hsla) {
    let p = &appearance.palette;
    let use_overlay_glass = appearance.is_overlay
        && appearance.backdrop_mode != crate::ui::themes::BackdropMode::Solid
        && !appearance.low_performance_mode
        && !appearance.no_transparency_mode
        && !appearance.high_contrast;
    if use_overlay_glass {
        let s = &appearance.smooth;
        if state.active {
            return (s.accent_fill, s.accent_fill, s.on_accent.alpha(0.84), s.on_accent);
        } else if state.modifier {
            return (s.raised, s.edge.unwrap_or(s.line), s.dim, s.text);
        } else {
            return (s.card, s.edge.unwrap_or(s.line), s.faint, s.text);
        }
    }
    if state.active {
        (p.accent, p.accent, p.pill_text.alpha(0.82), p.pill_text)
    } else if state.modifier {
        (
            p.elevated,
            p.border_strong,
            p.text_secondary,
            p.text_primary,
        )
    } else {
        (p.solid, p.border, p.text_muted, p.text_primary)
    }
}

fn build_keycap_aria_label(legend: &str, output: Option<&str>) -> SharedString {
    match output {
        Some(glyph) if !glyph.is_empty() => SharedString::from(format!("{legend} ({glyph})")),
        _ => SharedString::from(legend.to_string()),
    }
}

/// Renders a static themed keycap showing the physical key legend and Bangla output glyph.
///
/// Used in `LayoutsSettingsView` for inspecting Normal, Shift, AltGr, and Shift+AltGr layers.
pub fn arun_keycap(
    legend: impl Into<SharedString>,
    output: Option<&str>,
    state: KeycapState,
    appearance: &ResolvedAppearance,
) -> Div {
    let legend = legend.into();
    let display_output = format_keycap_output(output);
    let (bg, border, legend_fg, output_fg) = keycap_colors(state, appearance);
    let border_w = f32::from(appearance.border_width_px.max(1));
    let height = if state.compact { px(38.0) } else { px(42.0) };
    let min_w = if state.compact { px(34.0) } else { px(42.0) };

    div()
        .relative()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(height)
        .min_w(min_w)
        .px_1()
        .rounded(px(appearance.radius_sm_px()))
        .border(px(border_w))
        .border_color(border)
        .bg(bg)
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .left(px(4.0))
                .font_family(appearance.font_mono)
                .text_size(px(9.0))
                .line_height(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(legend_fg)
                .child(legend),
        )
        .child(
            div()
                .mt(px(6.0))
                .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                .text_size(if state.compact { px(13.0) } else { px(15.0) })
                .line_height(px(18.0))
                .text_color(output_fg)
                .child(display_output),
        )
}

/// Renders an interactive themed keycap button for `OnScreenKeyboard` and clickable previews.
pub fn arun_keycap_button(
    id: impl Into<ElementId>,
    legend: impl Into<SharedString>,
    output: Option<&str>,
    state: KeycapState,
    appearance: &ResolvedAppearance,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let legend = legend.into();
    let aria_label = build_keycap_aria_label(&legend, output);
    let display_output = format_keycap_output(output);
    let (bg, border, legend_fg, output_fg) = keycap_colors(state, appearance);
    let border_w = f32::from(appearance.border_width_px.max(1));
    let height = if state.compact { px(38.0) } else { px(40.0) };
    let min_w = if state.compact { px(34.0) } else { px(42.0) };
    let hover_bg = if state.active {
        appearance.palette.accent.alpha(0.90)
    } else {
        appearance.palette.hover
    };
    let hover_border = if state.active {
        appearance.palette.accent
    } else {
        appearance.palette.border_strong
    };
    let active_bg = if state.active {
        appearance.palette.accent.alpha(0.80)
    } else {
        appearance.palette.accent_soft
    };
    let focus_ring_color = appearance.palette.accent;

    div()
        .id(id)
        .role(Role::Button)
        .aria_label(aria_label)
        .relative()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(height)
        .min_w(min_w)
        .px_1()
        .rounded(px(appearance.radius_sm_px()))
        .border(px(border_w))
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).border_color(hover_border))
        .active(move |s| s.bg(active_bg))
        .focus_visible(move |s| s.border_2().border_color(focus_ring_color))
        .on_click(move |event, window, cx| on_click(event, window, cx))
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .left(px(4.0))
                .font_family(appearance.font_mono)
                .text_size(px(9.0))
                .line_height(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(legend_fg)
                .child(legend),
        )
        .child(
            div()
                .mt(px(6.0))
                .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                .text_size(if state.compact { px(13.0) } else { px(15.0) })
                .line_height(px(18.0))
                .text_color(output_fg)
                .child(display_output),
        )
}

#[cfg(test)]
mod tests {
    use arun_core::{AppearanceConfig, WindowKind};

    use super::*;
    use crate::ui::themes::resolve_window_appearance;

    #[test]
    fn format_keycap_output_uses_middle_dot_when_empty() {
        assert_eq!(format_keycap_output(None).as_ref(), "·");
        assert_eq!(format_keycap_output(Some("")).as_ref(), "·");
        assert_eq!(format_keycap_output(Some("অ")).as_ref(), "অ");
        assert_eq!(format_keycap_output(Some("ক্ষ")).as_ref(), "ক্ষ");
    }

    #[test]
    fn keycap_colors_highlight_active_and_modifier_states() {
        let app = resolve_window_appearance(&AppearanceConfig::default(), WindowKind::Main, false);

        let (base_bg, _, _, base_fg) = keycap_colors(KeycapState::default(), &app);
        let (mod_bg, mod_border, _, _) = keycap_colors(
            KeycapState {
                modifier: true,
                ..Default::default()
            },
            &app,
        );
        let (act_bg, _, _, act_fg) = keycap_colors(
            KeycapState {
                active: true,
                ..Default::default()
            },
            &app,
        );

        assert_eq!(base_bg, app.palette.solid);
        assert_eq!(base_fg, app.palette.text_primary);
        assert_eq!(mod_bg, app.palette.elevated);
        assert_eq!(mod_border, app.palette.border_strong);
        assert_eq!(act_bg, app.palette.accent);
        assert_eq!(act_fg, app.palette.pill_text);

        // In Live/Wallpaper overlay mode (OnScreenKeyboard), keycaps use translucent glass fills.
        let osk_live = resolve_window_appearance(
            &AppearanceConfig::default(),
            WindowKind::OnScreenKeyboard,
            true,
        );
        let (osk_bg, _, _, osk_fg) = keycap_colors(KeycapState::default(), &osk_live);
        assert_eq!(osk_bg, osk_live.smooth.card);
        assert_eq!(osk_fg, osk_live.smooth.text);
    }
}
