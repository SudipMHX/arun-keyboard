//! Shared interactive controls: buttons, switches, segmented controls, sliders, and banners.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    div, prelude::*, px, relative, white, App, Bounds, ClickEvent, CursorStyle, Div, ElementId,
    FontWeight, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Role, SharedString,
    Stateful, Toggled, Window,
};

use crate::ui::components::glass::glass_button;
use crate::ui::themes::ResolvedAppearance;

/// Visual emphasis variant for [`arun_button`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    /// Solid brand accent button for primary actions.
    Primary,
    /// Bordered elevated button for secondary actions.
    Secondary,
    /// Borderless subtle button for toolbar or inline actions.
    Ghost,
    /// Destructive action button using danger status tokens.
    Danger,
}

/// Clamps a slider integer `value` cleanly into the inclusive `[min, max]` range.
///
/// If `min > max`, the bounds are normalized automatically so callers never panic.
pub fn clamp_slider_value(value: i32, min: i32, max: i32) -> i32 {
    let (lo, hi) = (min.min(max), min.max(max));
    value.clamp(lo, hi)
}

/// Computes the normalized `[0.0, 1.0]` fill ratio for a slider value in `[min, max]`.
pub fn slider_ratio(value: i32, min: i32, max: i32) -> f32 {
    let (lo, hi) = (min.min(max), min.max(max));
    if lo == hi {
        return 0.0;
    }
    let clamped = value.clamp(lo, hi);
    ((clamped - lo) as f32 / (hi - lo) as f32).clamp(0.0, 1.0)
}

/// Maps a normalized ratio `[0.0, 1.0]` back to the nearest integer in `[min, max]`.
pub fn slider_value_from_ratio(ratio: f32, min: i32, max: i32) -> i32 {
    let (lo, hi) = (min.min(max), min.max(max));
    if lo == hi {
        return lo;
    }
    let safe_ratio = if ratio.is_nan() {
        0.0
    } else {
        ratio.clamp(0.0, 1.0)
    };
    let span = (hi - lo) as f32;
    (lo as f32 + safe_ratio * span)
        .round()
        .clamp(lo as f32, hi as f32) as i32
}

/// Calculates the snapped slider value from a horizontal pointer coordinate inside track bounds.
pub fn slider_value_from_x(
    pointer_x: Pixels,
    track_left: Pixels,
    track_width: Pixels,
    min: i32,
    max: i32,
) -> i32 {
    let (lo, hi) = (min.min(max), min.max(max));
    if lo == hi || track_width <= px(0.0) {
        return lo;
    }
    let ratio = (pointer_x - track_left) / track_width;
    slider_value_from_ratio(ratio, lo, hi)
}

/// Resolves `(bg, fg, border, hover_bg, active_bg)` colors for [`ButtonVariant`].
pub fn button_colors(
    variant: ButtonVariant,
    appearance: &ResolvedAppearance,
) -> (Hsla, Hsla, Hsla, Hsla, Hsla) {
    let p = &appearance.palette;
    match variant {
        ButtonVariant::Primary => (
            p.accent,
            p.pill_text,
            Hsla::transparent_black(),
            p.accent.alpha(0.90),
            p.accent.alpha(0.80),
        ),
        ButtonVariant::Secondary => (p.solid, p.text_primary, p.border, p.hover, p.elevated),
        ButtonVariant::Ghost => (
            Hsla::transparent_black(),
            p.text_secondary,
            Hsla::transparent_black(),
            p.hover,
            p.elevated,
        ),
        ButtonVariant::Danger => (
            p.danger_bg,
            p.danger,
            p.danger.alpha(0.35),
            p.danger.alpha(0.22),
            p.danger.alpha(0.30),
        ),
    }
}

/// Renders a themed, accessible push button supporting Primary, Secondary, Ghost, and Danger variants.
pub fn arun_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: ButtonVariant,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    if appearance.is_glass_backdrop {
        return glass_button(id, label, variant, disabled, appearance, on_click);
    }

    let label = label.into();
    let (bg, fg, border, hover_bg, active_bg) = button_colors(variant, appearance);
    let border_w = f32::from(appearance.border_width_px.max(1));
    let focus_ring_color = appearance.palette.accent;
    let strong_border = appearance.palette.border_strong;

    let mut btn = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_3p5()
        .py_1p5()
        .rounded(px(appearance.radius_sm_px()))
        .border(px(border_w))
        .border_color(border)
        .bg(bg)
        .text_color(fg)
        .font_family(appearance.font_ui)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(label);

    if disabled {
        btn = btn.opacity(0.55).cursor(CursorStyle::OperationNotAllowed);
    } else {
        btn = btn
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .hover(move |s| {
                let s = s.bg(hover_bg);
                if matches!(variant, ButtonVariant::Secondary) {
                    s.border_color(strong_border)
                } else {
                    s
                }
            })
            .active(move |s| s.bg(active_bg))
            .focus_visible(move |s| s.border_2().border_color(focus_ring_color))
            .on_click(move |event, window, cx| on_click(event, window, cx));
    }

    btn
}

/// Renders a settings toggle row with label, description, and accessible pill switch.
///
/// Mirrors `SettingsSwitchRow.tsx`: swaps thumb position instantaneously without idle
/// animations, ensuring crisp responsiveness and full `reduced_motion` compliance.
pub fn arun_switch_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> Div {
    let label = label.into();
    let description = description.into();
    let border_w = f32::from(appearance.border_width_px.max(1));
    let focus_ring_color = appearance.palette.accent;
    let track_bg = if checked {
        appearance.palette.accent
    } else {
        appearance.palette.solid
    };
    let track_border = if checked {
        Hsla::transparent_black()
    } else {
        appearance.palette.border
    };
    let track_radius = if appearance.border_radius_px == 0 {
        px(0.0)
    } else {
        px(9999.0)
    };

    let mut thumb = div().size(px(16.0)).rounded(track_radius).bg(white());

    if appearance.shadow_intensity > 0 {
        thumb = thumb.shadow_xs();
    }

    let mut switch_btn = div()
        .id(id)
        .role(Role::Switch)
        .aria_label(label.clone())
        .aria_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .items_center()
        .flex_shrink_0()
        .w(px(44.0))
        .h(px(24.0))
        .px(px(3.0))
        .rounded(track_radius)
        .border_1()
        .border_color(track_border)
        .bg(track_bg)
        .child(thumb);

    if checked {
        switch_btn = switch_btn.justify_end();
    } else {
        switch_btn = switch_btn.justify_start();
    }

    if disabled {
        switch_btn = switch_btn
            .opacity(0.55)
            .cursor(CursorStyle::OperationNotAllowed);
    } else {
        switch_btn = switch_btn
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .focus_visible(move |s| s.border_2().border_color(focus_ring_color))
            .on_click(move |_, window, cx| on_toggle(!checked, window, cx));
    }

    let mut text_col = div().flex().flex_col().gap_0p5().min_w_0().flex_1().child(
        div()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(appearance.palette.text_primary)
            .child(label),
    );

    if !description.is_empty() {
        text_col = text_col.child(
            div()
                .text_xs()
                .text_color(appearance.palette.text_muted)
                .child(description),
        );
    }

    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .w_full()
        .rounded(px(appearance.radius_md_px()))
        .border(px(border_w))
        .border_color(appearance.palette.border)
        .bg(appearance.palette.elevated)
        .font_family(appearance.font_ui)
        .px_4()
        .py_3()
        .child(text_col)
        .child(switch_btn)
}

/// Renders an accessible radiogroup-style segmented pill control.
pub fn arun_segmented_control(
    id_prefix: &str,
    options: &[(&str, &str)],
    selected_value: &str,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
) -> Div {
    let on_select = Rc::new(on_select);
    let border_w = f32::from(appearance.border_width_px.max(1));
    let focus_ring_color = appearance.palette.accent;
    let hover_bg = appearance.palette.hover;
    let text_primary = appearance.palette.text_primary;

    let mut group = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .rounded(px(appearance.radius_md_px()))
        .border(px(border_w))
        .border_color(appearance.palette.border)
        .bg(appearance.palette.solid)
        .font_family(appearance.font_ui)
        .p(px(3.0));

    for (value, label) in options {
        let is_selected = *value == selected_value;
        let value_owned = (*value).to_string();
        let label_shared = SharedString::from((*label).to_string());
        let item_id = SharedString::from(format!("{id_prefix}-{value}"));
        let on_select_cb = Rc::clone(&on_select);

        let mut pill = div()
            .id(item_id)
            .role(Role::RadioButton)
            .aria_label(label_shared.clone())
            .aria_selected(is_selected)
            .flex()
            .items_center()
            .justify_center()
            .px_3()
            .py_1()
            .rounded(px(appearance.radius_sm_px()))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .child(label_shared);

        if is_selected {
            pill = pill
                .bg(appearance.palette.accent)
                .text_color(appearance.palette.pill_text);
        } else {
            pill = pill
                .bg(Hsla::transparent_black())
                .text_color(appearance.palette.text_secondary);
        }

        if disabled {
            pill = pill.opacity(0.55).cursor(CursorStyle::OperationNotAllowed);
        } else {
            pill = pill
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .focus_visible(move |s| s.border_2().border_color(focus_ring_color));

            if !is_selected {
                pill = pill.hover(move |s| s.bg(hover_bg).text_color(text_primary));
            }

            pill = pill.on_click(move |_, window, cx| {
                on_select_cb(&value_owned, window, cx);
            });
        }

        group = group.child(pill);
    }

    group
}

/// Renders an interactive slider row with `-` / `+` fine-step buttons and click/drag track.
///
/// Uses `on_children_prepainted` to capture the track's [`Bounds<Pixels>`] for exact
/// pointer-to-percentage calculation without retaining heavyweight entity state.
#[allow(clippy::too_many_arguments)]
pub fn arun_slider_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    value: i32,
    min: i32,
    max: i32,
    unit: &str,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_change: impl Fn(i32, &mut Window, &mut App) + 'static,
) -> Div {
    let id = id.into();
    let label = label.into();
    let (lo, hi) = (min.min(max), min.max(max));
    let clamped = clamp_slider_value(value, lo, hi);
    let ratio = slider_ratio(clamped, lo, hi);
    let on_change = Rc::new(on_change);
    let track_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let border_w = f32::from(appearance.border_width_px.max(1));

    let value_text = if unit.is_empty() {
        SharedString::from(format!("{clamped}"))
    } else {
        SharedString::from(format!("{clamped}{unit}"))
    };

    let dec_disabled = disabled || clamped <= lo;
    let inc_disabled = disabled || clamped >= hi;

    let dec_cb = Rc::clone(&on_change);
    let dec_btn = arun_button(
        SharedString::from(format!("{id}-dec")),
        "−",
        ButtonVariant::Secondary,
        dec_disabled,
        appearance,
        move |_, window, cx| {
            let next = clamp_slider_value(clamped.saturating_sub(1), lo, hi);
            if next != clamped {
                dec_cb(next, window, cx);
            }
        },
    )
    .px_2p5()
    .py_0p5()
    .min_w(px(28.0));

    let inc_cb = Rc::clone(&on_change);
    let inc_btn = arun_button(
        SharedString::from(format!("{id}-inc")),
        "+",
        ButtonVariant::Secondary,
        inc_disabled,
        appearance,
        move |_, window, cx| {
            let next = clamp_slider_value(clamped.saturating_add(1), lo, hi);
            if next != clamped {
                inc_cb(next, window, cx);
            }
        },
    )
    .px_2p5()
    .py_0p5()
    .min_w(px(28.0));

    let rail_radius = if appearance.border_radius_px == 0 {
        px(0.0)
    } else {
        px(9999.0)
    };

    let fill_bar = div()
        .h_full()
        .w(relative(ratio))
        .rounded(rail_radius)
        .bg(appearance.palette.accent);

    let thumb_indicator = div()
        .absolute()
        .top(px(5.0))
        .left(relative(ratio))
        .ml(px(-7.0))
        .size(px(14.0))
        .rounded(rail_radius)
        .bg(white())
        .border_2()
        .border_color(appearance.palette.accent);

    let mut track = div()
        .id(SharedString::from(format!("{id}-track")))
        .role(Role::Slider)
        .aria_label(label.clone())
        .aria_numeric_value(f64::from(clamped))
        .aria_min_numeric_value(f64::from(lo))
        .aria_max_numeric_value(f64::from(hi))
        .aria_numeric_value_step(1.0)
        .relative()
        .flex()
        .items_center()
        .w_full()
        .h(px(24.0))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(6.0))
                .rounded(rail_radius)
                .border_1()
                .border_color(appearance.palette.border)
                .bg(appearance.palette.solid)
                .overflow_hidden()
                .child(fill_bar),
        )
        .child(thumb_indicator);

    if disabled {
        track = track.opacity(0.55).cursor(CursorStyle::OperationNotAllowed);
    } else {
        let bounds_down = Rc::clone(&track_bounds);
        let cb_down = Rc::clone(&on_change);
        let bounds_move = Rc::clone(&track_bounds);
        let cb_move = Rc::clone(&on_change);

        track = track
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    if let Some(bounds) = bounds_down.get() {
                        let next = slider_value_from_x(
                            event.position.x,
                            bounds.left(),
                            bounds.size.width,
                            lo,
                            hi,
                        );
                        if next != clamped {
                            cb_down(next, window, cx);
                        }
                    }
                },
            )
            .on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                if let Some(bounds) = bounds_move.get() {
                    let next = slider_value_from_x(
                        event.position.x,
                        bounds.left(),
                        bounds.size.width,
                        lo,
                        hi,
                    );
                    if next != clamped {
                        cb_move(next, window, cx);
                    }
                }
            });
    }

    let bounds_capture = Rc::clone(&track_bounds);
    let track_wrapper = div()
        .flex_1()
        .min_w(px(80.0))
        .on_children_prepainted(move |children_bounds, _, _| {
            if let Some(bounds) = children_bounds.first() {
                bounds_capture.set(Some(*bounds));
            }
        })
        .child(track);

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(appearance.palette.text_primary)
                .child(label),
        )
        .child(
            div()
                .px_2()
                .py_0p5()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(appearance.palette.border)
                .bg(appearance.palette.solid)
                .font_family(appearance.font_mono)
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .text_color(appearance.palette.accent)
                .child(value_text),
        );

    let controls_row = div()
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .child(dec_btn)
        .child(track_wrapper)
        .child(inc_btn);

    div()
        .flex()
        .flex_col()
        .gap_2()
        .w_full()
        .rounded(px(appearance.radius_md_px()))
        .border(px(border_w))
        .border_color(appearance.palette.border)
        .bg(appearance.palette.elevated)
        .font_family(appearance.font_ui)
        .px_3p5()
        .py_2p5()
        .child(header)
        .child(controls_row)
}

/// Renders a dismissible status or error feedback banner using semantic theme tokens.
pub fn feedback_banner(
    is_error: bool,
    message: &str,
    appearance: &ResolvedAppearance,
    on_dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let p = &appearance.palette;
    let (bg, fg, border, prefix) = if is_error {
        (p.danger_bg, p.danger, p.danger.alpha(0.35), "Error")
    } else {
        (p.success_bg, p.success, p.success.alpha(0.35), "Saved")
    };
    let focus_ring_color = p.accent;
    let dismiss_id: ElementId = ("arun-feedback-dismiss", usize::from(is_error)).into();

    let dismiss_btn = div()
        .id(dismiss_id)
        .role(Role::Button)
        .aria_label("Dismiss notification")
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .px_2()
        .py_0p5()
        .rounded(px(appearance.radius_sm_px()))
        .border_1()
        .border_color(border)
        .text_size(px(11.0))
        .font_weight(FontWeight::BOLD)
        .text_color(fg)
        .hover(move |s| s.bg(fg.alpha(0.14)))
        .focus_visible(move |s| s.border_2().border_color(focus_ring_color))
        .on_click(move |event, window, cx| on_dismiss(event, window, cx))
        .child("Dismiss");

    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .rounded(px(appearance.radius_md_px()))
        .border_1()
        .border_color(border)
        .bg(bg)
        .font_family(appearance.font_ui)
        .px_3p5()
        .py_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(fg)
                        .child(prefix),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(SharedString::from(message.to_string())),
                ),
        )
        .child(dismiss_btn)
}

#[cfg(test)]
mod tests {
    use arun_core::{AppearanceConfig, WindowKind};

    use super::*;
    use crate::ui::themes::resolve_window_appearance;

    #[test]
    fn slider_clamping_and_ratio_math_handle_boundaries_and_inverted_ranges() {
        assert_eq!(clamp_slider_value(150, 0, 100), 100);
        assert_eq!(clamp_slider_value(-10, 0, 100), 0);
        assert_eq!(clamp_slider_value(42, 0, 100), 42);
        // Inverted min/max normalizes cleanly without panicking
        assert_eq!(clamp_slider_value(15, 50, 10), 15);
        assert_eq!(clamp_slider_value(5, 50, 10), 10);

        assert_eq!(slider_ratio(120, 120, 255), 0.0);
        assert_eq!(slider_ratio(255, 120, 255), 1.0);
        assert!((slider_ratio(50, 0, 100) - 0.5).abs() < 1e-6);
        assert_eq!(slider_ratio(10, 10, 10), 0.0);

        assert_eq!(slider_value_from_ratio(0.0, 120, 255), 120);
        assert_eq!(slider_value_from_ratio(1.0, 120, 255), 255);
        assert_eq!(slider_value_from_ratio(0.5, 0, 100), 50);
        assert_eq!(slider_value_from_ratio(-0.5, 0, 100), 0);
        assert_eq!(slider_value_from_ratio(1.8, 0, 100), 100);
        assert_eq!(slider_value_from_ratio(f32::NAN, 10, 20), 10);

        assert_eq!(
            slider_value_from_x(px(150.0), px(100.0), px(200.0), 0, 100),
            25
        );
        assert_eq!(
            slider_value_from_x(px(50.0), px(100.0), px(200.0), 0, 100),
            0
        );
        assert_eq!(
            slider_value_from_x(px(400.0), px(100.0), px(200.0), 0, 100),
            100
        );
        assert_eq!(
            slider_value_from_x(px(150.0), px(100.0), px(0.0), 10, 100),
            10
        );
    }

    #[test]
    fn button_colors_provide_distinct_variant_palettes() {
        let app = resolve_window_appearance(&AppearanceConfig::default(), WindowKind::Main, false);
        let (p_bg, p_fg, _, _, _) = button_colors(ButtonVariant::Primary, &app);
        let (s_bg, s_fg, s_border, _, _) = button_colors(ButtonVariant::Secondary, &app);
        let (g_bg, _, g_border, _, _) = button_colors(ButtonVariant::Ghost, &app);
        let (d_bg, d_fg, _, _, _) = button_colors(ButtonVariant::Danger, &app);

        assert_eq!(p_bg, app.palette.accent);
        assert_eq!(p_fg, app.palette.pill_text);
        assert_eq!(s_bg, app.palette.solid);
        assert_eq!(s_fg, app.palette.text_primary);
        assert_eq!(s_border, app.palette.border);
        assert_eq!(g_bg.a, 0.0);
        assert_eq!(g_border.a, 0.0);
        assert_eq!(d_bg, app.palette.danger_bg);
        assert_eq!(d_fg, app.palette.danger);
    }
}
