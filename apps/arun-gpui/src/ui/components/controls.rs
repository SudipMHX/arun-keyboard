//! Shared interactive controls: buttons, switches, segmented controls, sliders, and banners.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    div, prelude::*, px, relative, white, AnimationExt, App, Bounds, ClickEvent, CursorStyle, Div,
    ElementId, FontWeight, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Role,
    SharedString, SpringAnimation, Stateful, Toggled, Window,
};

use crate::ui::components::card::{tabular_numerals, ui_font_family};
use crate::ui::components::glass::glass_button;
use crate::ui::components::icons::{vector_icon, ICON_CHEVRON_DOWN};
use crate::ui::themes::{
    hsla_mix, AccentSource, ResolvedAppearance, SMOOTH_ACCENT_SWATCHES,
};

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

/// Base Smooth `14px` capsule row housing a left label + optional subtitle and a right control.
pub fn smooth_row(
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    right_control: impl IntoElement,
    appearance: &ResolvedAppearance,
) -> Div {
    let label = label.into();
    let description = description.into();
    let min_h = if description.is_empty() { 50.0 } else { 58.0 };

    let mut text_col = div().flex().flex_col().gap_0p5().min_w_0().flex_1().child(
        div()
            .text_size(px(13.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(appearance.smooth.text)
            .child(label),
    );

    if !description.is_empty() {
        text_col = text_col.child(
            div()
                .text_size(px(11.5))
                .text_color(appearance.smooth.faint)
                .child(description),
        );
    }

    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .w_full()
        .min_h(px(min_h))
        .rounded(px(appearance.radius_capsule_px()))
        .bg(appearance.smooth.card)
        .font_family(ui_font_family(appearance))
        .px_4()
        .py_2p5()
        .child(text_col)
        .child(right_control);

    if let Some(edge) = appearance.smooth.edge {
        row = row
            .border(px(f32::from(appearance.border_width_px.max(1))))
            .border_color(edge);
    }
    row
}

/// Interactive Smooth `14px` capsule row with hover brightening (used for select cycles & actions).
pub fn smooth_row_interactive(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    right_control: impl IntoElement,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    let description = description.into();
    let min_h = if description.is_empty() { 50.0 } else { 58.0 };
    let focus_ring_color = appearance.smooth.accent;
    let card_hover = appearance.smooth.card_hover;

    let mut text_col = div().flex().flex_col().gap_0p5().min_w_0().flex_1().child(
        div()
            .text_size(px(13.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(appearance.smooth.text)
            .child(label.clone()),
    );

    if !description.is_empty() {
        text_col = text_col.child(
            div()
                .text_size(px(11.5))
                .text_color(appearance.smooth.faint)
                .child(description),
        );
    }

    let mut row = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .w_full()
        .min_h(px(min_h))
        .rounded(px(appearance.radius_capsule_px()))
        .bg(appearance.smooth.card)
        .font_family(ui_font_family(appearance))
        .px_4()
        .py_2p5()
        .child(text_col)
        .child(right_control);

    if let Some(edge) = appearance.smooth.edge {
        row = row
            .border(px(f32::from(appearance.border_width_px.max(1))))
            .border_color(edge);
    }

    if disabled {
        row.opacity(0.55).cursor(CursorStyle::OperationNotAllowed)
    } else {
        row.focusable()
            .tab_stop(true)
            .cursor_pointer()
            .hover(move |s| s.bg(card_hover))
            .focus_visible(move |s| s.border_2().border_color(focus_ring_color))
            .on_click(move |event, window, cx| on_click(event, window, cx))
    }
}

/// Renders a Smooth cycling/dropdown pill row (`label` + `[ CurrentValue v ]`).
pub fn smooth_select_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    current_value: impl Into<SharedString>,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let radius = if appearance.border_radius_px == 0 {
        px(0.0)
    } else {
        px(9999.0)
    };
    let pill = div()
        .flex()
        .items_center()
        .gap_1p5()
        .px_3p5()
        .py_1p5()
        .rounded(radius)
        .bg(appearance.smooth.well)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(appearance.smooth.text)
        .child(current_value.into())
        .child(vector_icon(ICON_CHEVRON_DOWN, 12.0, appearance.smooth.dim));

    smooth_row_interactive(id, label, description, pill, disabled, appearance, on_click)
}

/// Renders a Smooth capsule row holding a segmented control on the right.
pub fn smooth_segment_row(
    id_prefix: &str,
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    options: &[(&str, &str)],
    selected_value: &str,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
) -> Div {
    let seg = arun_segmented_control(
        id_prefix,
        options,
        selected_value,
        disabled,
        appearance,
        on_select,
    );
    smooth_row(label, description, seg, appearance)
}

/// Renders a Smooth capsule row holding a primary/secondary action button on the right.
pub fn smooth_action_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    button_label: impl Into<SharedString>,
    variant: ButtonVariant,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let btn = arun_button(id, button_label, variant, disabled, appearance, on_click);
    smooth_row(label, description, btn, appearance)
}

/// Renders Smooth's Accent swatch row (`[A]` wallpaper auto, `[W]` Windows accent, + 9 vivid circles).
pub fn smooth_accent_row(
    id_prefix: &str,
    selected_value: &str,
    accent_source: AccentSource,
    resolved_accent: Hsla,
    windows_accent: Option<Hsla>,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
) -> Div {
    let on_select = Rc::new(on_select);
    let description = match accent_source {
        AccentSource::Auto => "Automatic follows the wallpaper",
        AccentSource::Windows => "Follows your Windows accent color",
        AccentSource::FixedHex => "Custom glass tint accent color",
    };

    let mut strip = div().flex().flex_wrap().items_center().gap_1p5();

    let make_ring = |selected: bool, appearance: &ResolvedAppearance| -> Hsla {
        if selected {
            white()
        } else if let Some(edge) = appearance.smooth.edge {
            edge
        } else {
            Hsla::transparent_black()
        }
    };

    for (code, glyph, fill) in [
        ("auto", "A", resolved_accent),
        ("windows", "W", windows_accent.unwrap_or(appearance.smooth.well)),
    ] {
        let is_selected = selected_value.trim().eq_ignore_ascii_case(code);
        let on_cb = Rc::clone(&on_select);
        let code_owned = code.to_string();
        let focus_ring = appearance.smooth.accent;
        let text_col = if is_selected || code == "auto" {
            appearance.smooth.on_accent
        } else {
            appearance.smooth.text
        };

        let mut dot = div()
            .id(SharedString::from(format!("{id_prefix}-{code}")))
            .role(Role::RadioButton)
            .aria_label(if code == "auto" {
                "Automatic wallpaper accent"
            } else {
                "Windows accent color"
            })
            .aria_selected(is_selected)
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded_full()
            .bg(fill)
            .border_2()
            .border_color(make_ring(is_selected, appearance))
            .text_size(px(11.0))
            .font_weight(FontWeight::BOLD)
            .text_color(text_col)
            .child(glyph);

        if disabled {
            dot = dot.opacity(0.55).cursor(CursorStyle::OperationNotAllowed);
        } else {
            dot = dot
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, window, cx| on_cb(&code_owned, window, cx));
        }
        strip = strip.child(dot);
    }

    for swatch in SMOOTH_ACCENT_SWATCHES {
        let is_selected = selected_value.trim().eq_ignore_ascii_case(swatch.hex);
        let swatch_hsla = crate::ui::themes::parse_hex_hsla(swatch.hex)
            .unwrap_or(appearance.smooth.accent_fill);
        let hex_owned = swatch.hex.to_string();
        let on_cb = Rc::clone(&on_select);
        let focus_ring = appearance.smooth.accent;

        let mut circle = div()
            .id(SharedString::from(format!("{id_prefix}-{}", swatch.hex)))
            .role(Role::RadioButton)
            .aria_label(swatch.name)
            .aria_selected(is_selected)
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded_full()
            .bg(swatch_hsla)
            .border_2()
            .border_color(make_ring(is_selected, appearance));

        if is_selected {
            circle = circle.child(
                div()
                    .size(px(18.0))
                    .rounded_full()
                    .border_1()
                    .border_color(appearance.smooth.solid.alpha(0.65)),
            );
        }

        if disabled {
            circle = circle
                .opacity(0.55)
                .cursor(CursorStyle::OperationNotAllowed);
        } else {
            circle = circle
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .hover(|s| s.opacity(0.9))
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, window, cx| on_cb(&hex_owned, window, cx));
        }
        strip = strip.child(circle);
    }

    smooth_row("Accent", description, strip, appearance)
}

/// Renders a settings toggle row with label, description, and Smooth spring-animated pill switch.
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
    let id_el = id.into();
    let focus_ring_color = appearance.smooth.accent;
    let off_bg = appearance.smooth.track;
    let on_bg = appearance.smooth.accent_fill;
    let track_border = if checked {
        Hsla::transparent_black()
    } else if let Some(edge) = appearance.smooth.edge {
        edge
    } else {
        appearance.smooth.line
    };
    let track_radius = if appearance.border_radius_px == 0 {
        px(0.0)
    } else {
        px(9999.0)
    };
    let thumb_color = if checked {
        white()
    } else {
        appearance.smooth.raised
    };

    let mut thumb = div().size(px(18.0)).rounded(track_radius).bg(thumb_color);
    if appearance.shadow_intensity > 0 {
        thumb = thumb.shadow_xs();
    }

    let spring_cfg = appearance.motion.feedback.to_gpui_config();
    let target_t = if checked { 1.0f32 } else { 0.0f32 };
    let thumb_id: ElementId = SharedString::from(format!("{id_el:?}-thumb")).into();
    let animated_thumb = thumb.with_spring(
        thumb_id,
        SpringAnimation::new(spring_cfg).to(target_t),
        move |el, t| {
            let clamped = t.clamp(0.0, 1.0);
            el.ml(px(clamped * 20.0))
        },
    );

    let mut switch_btn = div()
        .id(id_el)
        .role(Role::Switch)
        .aria_label(label.clone())
        .aria_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .items_center()
        .justify_start()
        .flex_shrink_0()
        .w(px(46.0))
        .h(px(24.0))
        .px(px(3.0))
        .rounded(track_radius)
        .border_1()
        .border_color(track_border)
        .bg(hsla_mix(off_bg, on_bg, target_t))
        .child(animated_thumb);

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

    smooth_row(label, description, switch_btn, appearance)
}

/// Renders an accessible radiogroup-style Smooth segmented pill control.
pub fn arun_segmented_control(
    id_prefix: &str,
    options: &[(&str, &str)],
    selected_value: &str,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
) -> Div {
    let on_select = Rc::new(on_select);
    let focus_ring_color = appearance.smooth.accent;
    let hover_bg = appearance.smooth.glow;
    let text_primary = appearance.smooth.text;
    let outer_radius = if appearance.border_radius_px == 0 {
        0.0
    } else {
        11.0
    };
    let inner_radius = if appearance.border_radius_px == 0 {
        0.0
    } else {
        8.0
    };

    let mut group = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_0p5()
        .rounded(px(outer_radius))
        .bg(appearance.smooth.well)
        .font_family(ui_font_family(appearance))
        .p(px(3.0));

    if let Some(edge) = appearance.smooth.edge {
        group = group
            .border(px(f32::from(appearance.border_width_px.max(1))))
            .border_color(edge);
    }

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
            .px_3p5()
            .py_1()
            .rounded(px(inner_radius))
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .child(label_shared);

        if is_selected {
            let (sel_bg, sel_fg) = if appearance.smooth.edge.is_some() {
                (appearance.smooth.accent_fill, appearance.smooth.on_accent)
            } else {
                (appearance.smooth.raised, appearance.smooth.text)
            };
            pill = pill
                .bg(sel_bg)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(sel_fg);
        } else {
            pill = pill
                .bg(Hsla::transparent_black())
                .text_color(appearance.smooth.dim);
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
fn render_smooth_pill_track(
    id: SharedString,
    label: SharedString,
    clamped: i32,
    lo: i32,
    hi: i32,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_change: Rc<dyn Fn(i32, &mut Window, &mut App)>,
) -> Div {
    let ratio = slider_ratio(clamped, lo, hi);
    let track_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let rail_radius = if appearance.border_radius_px == 0 {
        px(0.0)
    } else {
        px(9999.0)
    };

    let fill_bar = div()
        .h_full()
        .w(relative(ratio))
        .rounded(rail_radius)
        .bg(appearance.smooth.accent_fill);

    let mut track = div()
        .id(id)
        .role(Role::Slider)
        .aria_label(label)
        .aria_numeric_value(f64::from(clamped))
        .aria_min_numeric_value(f64::from(lo))
        .aria_max_numeric_value(f64::from(hi))
        .aria_numeric_value_step(1.0)
        .relative()
        .flex()
        .items_center()
        .w_full()
        .h(px(28.0))
        .rounded(rail_radius)
        .bg(appearance.smooth.track)
        .overflow_hidden()
        .child(fill_bar);

    if let Some(edge) = appearance.smooth.edge {
        track = track.border_1().border_color(edge);
    }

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
    div()
        .flex_1()
        .min_w(px(120.0))
        .on_children_prepainted(move |children_bounds, _, _| {
            if let Some(bounds) = children_bounds.first() {
                bounds_capture.set(Some(*bounds));
            }
        })
        .child(track)
}

/// Renders Smooth's clean thick capsule slider row (`Tint`-style: label + subtitle on left, 28px bar on right).
#[allow(clippy::too_many_arguments)]
pub fn smooth_slider_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    value: i32,
    min: i32,
    max: i32,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_change: impl Fn(i32, &mut Window, &mut App) + 'static,
) -> Div {
    let id = id.into();
    let label = label.into();
    let (lo, hi) = (min.min(max), min.max(max));
    let clamped = clamp_slider_value(value, lo, hi);
    let track_wrapper = div()
        .w(px(230.0))
        .flex_shrink_0()
        .child(render_smooth_pill_track(
            SharedString::from(format!("{id}-track")),
            label.clone(),
            clamped,
            lo,
            hi,
            disabled,
            appearance,
            Rc::new(on_change),
        ));
    smooth_row(label, description, track_wrapper, appearance)
}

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
    let on_change: Rc<dyn Fn(i32, &mut Window, &mut App)> = Rc::new(on_change);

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

    let track_wrapper = render_smooth_pill_track(
        SharedString::from(format!("{id}-track")),
        label.clone(),
        clamped,
        lo,
        hi,
        disabled,
        appearance,
        Rc::clone(&on_change),
    );

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(appearance.smooth.text)
                .child(label),
        )
        .child(
            div()
                .px_2p5()
                .py_0p5()
                .rounded(px(appearance.radius_sm_px()))
                .bg(appearance.smooth.well)
                .font_family(ui_font_family(appearance))
                .font_features(tabular_numerals())
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(appearance.smooth.accent)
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

    let mut container = div()
        .flex()
        .flex_col()
        .gap_2p5()
        .w_full()
        .rounded(px(appearance.radius_capsule_px()))
        .bg(appearance.smooth.card)
        .font_family(ui_font_family(appearance))
        .px_4()
        .py_3()
        .child(header)
        .child(controls_row);

    if let Some(edge) = appearance.smooth.edge {
        container = container
            .border(px(f32::from(appearance.border_width_px.max(1))))
            .border_color(edge);
    }
    container
}

/// Renders a dismissible Smooth capsule feedback banner using semantic theme tokens.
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
    let focus_ring_color = appearance.smooth.accent;
    let dismiss_id: ElementId = ("arun-feedback-dismiss", usize::from(is_error)).into();

    let dismiss_btn = div()
        .id(dismiss_id)
        .role(Role::Button)
        .aria_label("Dismiss notification")
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .px_2p5()
        .py_0p5()
        .rounded(px(appearance.radius_sm_px()))
        .bg(appearance.smooth.well)
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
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
        .rounded(px(appearance.radius_capsule_px()))
        .border_1()
        .border_color(border)
        .bg(bg)
        .font_family(ui_font_family(appearance))
        .px_4()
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
                        .size(px(7.0))
                        .rounded_full()
                        .bg(fg)
                        .flex_shrink_0(),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(fg)
                        .child(prefix),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(appearance.smooth.text)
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
