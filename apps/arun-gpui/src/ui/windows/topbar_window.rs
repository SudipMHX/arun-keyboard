//! Non-activating floating top toolbar overlay with drag-to-move, layout switcher, and dock presets.

use arun_core::{InputMethodMode, TypingLanguage, VoiceState, WindowKind};
use arun_runtime::services::{list_layouts, LayoutSummary};
use gpui::{
    div, prelude::*, px, Context, CursorStyle, Entity, FontWeight, Hsla, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, Role, SharedString,
    Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{bangla_font, card_box_shadow};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

const DOCK_PRESETS: [(&str, &str); 4] = [
    ("top-left", "Top Left"),
    ("top-center", "Top Center"),
    ("top-right", "Top Right"),
    ("bottom-center", "Bottom Center"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum TopBarStrip {
    #[default]
    Main,
    Layouts,
    Dock,
}

/// GPUI view for the non-activating floating TopBar overlay (`560x56`).
pub struct TopBarWindowView {
    store: Entity<ArunStore>,
    active_strip: TopBarStrip,
    cached_layouts: Vec<LayoutSummary>,
    dragging: bool,
    drag_last_cursor: Option<(i32, i32)>,
}

impl TopBarWindowView {
    /// Creates a new [`TopBarWindowView`] observing `store` for reactive updates.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let cached_layouts = list_layouts(&store.read(cx).state);
        cx.observe(&store, |this, store, cx| {
            this.cached_layouts = list_layouts(&store.read(cx).state);
            cx.notify();
        })
        .detach();

        Self {
            store,
            active_strip: TopBarStrip::Main,
            cached_layouts,
            dragging: false,
            drag_last_cursor: None,
        }
    }

    fn finish_drag(&mut self) {
        self.dragging = false;
        self.drag_last_cursor = None;
    }

    fn render_drag_handle(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = &appearance.palette;
        let dot_color = p.text_muted;
        let hover_bg = p.hover;

        let dot = move || div().size(px(2.5)).rounded_full().bg(dot_color);
        let col = move || {
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(dot())
                .child(dot())
                .child(dot())
        };

        div()
            .id("topbar-drag-handle")
            .role(Role::Button)
            .aria_label("Drag Floating Top Bar")
            .flex()
            .items_center()
            .justify_center()
            .gap(px(2.0))
            .flex_shrink_0()
            .w(px(20.0))
            .h(px(28.0))
            .rounded(px(appearance.radius_sm_px()))
            .cursor(if self.dragging {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .hover(move |s| s.bg(hover_bg))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, _cx| {
                    this.dragging = true;
                    this.drag_last_cursor = current_cursor_screen_pos(event.position, window);
                }),
            )
            .child(col())
            .child(col())
    }

    fn render_center_main(
        &self,
        is_bangla: bool,
        active_layout_id: &str,
        active_layout_name: &str,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = &appearance.palette;
        let hover_bg = p.hover;
        let border_strong = p.border_strong;

        let lang_bg = if is_bangla { p.accent } else { p.elevated };
        let lang_fg = if is_bangla {
            p.pill_text
        } else {
            p.text_primary
        };
        let lang_border = if is_bangla {
            Hsla::transparent_black()
        } else {
            p.border
        };

        let mut lang_btn = div()
            .id("topbar-language-toggle")
            .role(Role::Button)
            .aria_label(if is_bangla {
                "Toggle typing language, currently Bangla"
            } else {
                "Toggle typing language, currently English"
            })
            .flex()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .h(px(28.0))
            .px_2p5()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(lang_border)
            .bg(lang_bg)
            .text_color(lang_fg)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.store.update(cx, |s, cx| {
                    s.toggle_language(cx);
                });
            }))
            .child(
                div()
                    .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                    .child("বাংলা"),
            )
            .child(div().opacity(0.65).child("/"))
            .child("EN");

        if is_bangla {
            let accent_hover = p.accent.alpha(0.90);
            lang_btn = lang_btn.hover(move |s| s.bg(accent_hover));
        } else {
            lang_btn = lang_btn.hover(move |s| s.bg(hover_bg).border_color(border_strong));
        }

        let layout_btn = div()
            .id("topbar-layout-button")
            .role(Role::Button)
            .aria_label(format!("Keyboard layout: {active_layout_name}"))
            .flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .max_w(px(155.0))
            .h(px(28.0))
            .px_2p5()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .text_color(p.text_primary)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg).border_color(border_strong))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.cached_layouts = list_layouts(&this.store.read(cx).state);
                this.active_strip = if this.active_strip == TopBarStrip::Layouts {
                    TopBarStrip::Main
                } else {
                    TopBarStrip::Layouts
                };
                cx.notify();
            }))
            .child(
                div()
                    .size(px(6.0))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(p.accent),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(format!("{active_layout_name} ▾"))),
            );

        let _ = active_layout_id;

        div()
            .flex()
            .items_center()
            .justify_center()
            .gap_1p5()
            .min_w_0()
            .flex_1()
            .child(lang_btn)
            .child(layout_btn)
    }

    fn render_center_layouts(
        &self,
        active_layout_id: &str,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = &appearance.palette;
        let hover_bg = p.hover;

        let strip = div()
            .id("topbar-layout-strip")
            .flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .flex_1()
            .overflow_x_scroll()
            .children(self.cached_layouts.iter().enumerate().map(|(idx, layout)| {
                let selected = layout.id.eq_ignore_ascii_case(active_layout_id);
                let layout_id = layout.id.clone();
                let bg = if selected { p.accent } else { p.elevated };
                let fg = if selected {
                    p.pill_text
                } else {
                    p.text_primary
                };
                let border = if selected {
                    Hsla::transparent_black()
                } else {
                    p.border
                };

                let mut btn = div()
                    .id(("topbar-layout-opt", idx))
                    .role(Role::RadioButton)
                    .aria_selected(selected)
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .h(px(26.0))
                    .px_2()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .text_color(fg)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        let mode = input_mode_from_layout_id(&layout_id);
                        this.store.update(cx, |s, cx| {
                            s.set_input_mode(mode, cx);
                        });
                        this.active_strip = TopBarStrip::Main;
                        cx.notify();
                    }))
                    .child(SharedString::from(layout.name.clone()));

                if !selected {
                    btn = btn.hover(move |s| s.bg(hover_bg));
                }
                btn
            }));

        div()
            .flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .flex_1()
            .child(strip)
            .child(self.render_strip_close_button(appearance, cx))
    }

    fn render_center_dock(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = &appearance.palette;
        let hover_bg = p.hover;
        let border_strong = p.border_strong;

        div()
            .id("topbar-dock-strip")
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .min_w_0()
            .flex_1()
            .children(DOCK_PRESETS.iter().enumerate().map(|(idx, (dock, label))| {
                let dock_id = *dock;
                div()
                    .id(("topbar-dock-preset", idx))
                    .role(Role::Button)
                    .aria_label(format!("Dock Top Bar {label}"))
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .h(px(26.0))
                    .px_1p5()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.elevated)
                    .text_color(p.text_primary)
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg).border_color(border_strong))
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.store.update(cx, |s, cx| {
                            s.dock_topbar(dock_id, true, cx);
                        });
                        this.active_strip = TopBarStrip::Main;
                        cx.notify();
                    }))
                    .child(*label)
            }))
            .child(self.render_strip_close_button(appearance, cx))
    }

    fn render_strip_close_button(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = &appearance.palette;
        let hover_bg = p.hover;

        div()
            .id("topbar-strip-close")
            .role(Role::Button)
            .aria_label("Close strip")
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(24.0))
            .rounded(px(appearance.radius_sm_px()))
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(p.text_muted)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.active_strip = TopBarStrip::Main;
                cx.notify();
            }))
            .child("×")
    }
}

impl Render for TopBarWindowView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (appearance, typing_status, osk_visible) = {
            let s = self.store.read(cx);
            let appearance = resolve_window_appearance(
                &s.config.appearance,
                WindowKind::TopBar,
                s.system_is_dark,
            );
            (appearance, s.typing_status.clone(), s.osk_visible)
        };

        let p = &appearance.palette;
        let is_bangla = typing_status.language == TypingLanguage::Bangla;
        let is_voice_active = matches!(
            typing_status.voice_state,
            VoiceState::Listening | VoiceState::Processing
        );
        let active_layout_id = active_layout_key(&typing_status.input_mode);
        let active_layout_name = self
            .cached_layouts
            .iter()
            .find(|l| l.id.eq_ignore_ascii_case(active_layout_id))
            .map(|l| l.name.as_str())
            .unwrap_or_else(|| fallback_layout_name(&typing_status.input_mode));

        let center = match self.active_strip {
            TopBarStrip::Main => self
                .render_center_main(
                    is_bangla,
                    active_layout_id,
                    active_layout_name,
                    &appearance,
                    cx,
                )
                .into_any_element(),
            TopBarStrip::Layouts => self
                .render_center_layouts(active_layout_id, &appearance, cx)
                .into_any_element(),
            TopBarStrip::Dock => self.render_center_dock(&appearance, cx).into_any_element(),
        };

        let hover_bg = p.hover;
        let danger_bg = p.danger_bg;
        let danger_fg = p.danger;

        let mic_btn = div()
            .id("topbar-voice-toggle")
            .role(Role::Button)
            .aria_label(if is_voice_active {
                "Stop Voice Typing"
            } else {
                "Start Voice Typing"
            })
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .h(px(28.0))
            .px_2()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if is_voice_active {
                Hsla::transparent_black()
            } else {
                p.border
            })
            .bg(if is_voice_active {
                p.success
            } else {
                p.elevated
            })
            .text_color(if is_voice_active {
                p.pill_text
            } else {
                p.text_secondary
            })
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.store.update(cx, |s, cx| {
                    let _ = s.toggle_voice(cx);
                });
            }))
            .child(if is_voice_active { "Stop" } else { "Mic" });

        let osk_btn = div()
            .id("topbar-osk-toggle")
            .role(Role::Button)
            .aria_label("Toggle On-Screen Keyboard")
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .h(px(28.0))
            .px_2()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if osk_visible {
                Hsla::transparent_black()
            } else {
                p.border
            })
            .bg(if osk_visible { p.accent } else { p.elevated })
            .text_color(if osk_visible {
                p.pill_text
            } else {
                p.text_secondary
            })
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.store.update(cx, |s, cx| {
                    s.toggle_osk(cx);
                });
            }))
            .child("OSK");

        let dock_open = self.active_strip == TopBarStrip::Dock;
        let dock_btn = div()
            .id("topbar-dock-button")
            .role(Role::Button)
            .aria_label("Dock Position")
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .h(px(28.0))
            .px_2()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if dock_open {
                Hsla::transparent_black()
            } else {
                p.border
            })
            .bg(if dock_open { p.accent } else { p.elevated })
            .text_color(if dock_open {
                p.pill_text
            } else {
                p.text_secondary
            })
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.active_strip = if this.active_strip == TopBarStrip::Dock {
                    TopBarStrip::Main
                } else {
                    TopBarStrip::Dock
                };
                cx.notify();
            }))
            .child("Dock");

        let settings_btn = div()
            .id("topbar-settings-button")
            .role(Role::Button)
            .aria_label("Open Settings Studio")
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(28.0))
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .text_color(p.text_secondary)
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.store.read(cx).show_main_window();
            }))
            .child("⚙");

        let hide_btn = div()
            .id("topbar-hide-button")
            .role(Role::Button)
            .aria_label("Hide Floating Top Bar")
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(28.0))
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .text_color(p.text_muted)
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .hover(move |s| s.bg(danger_bg).text_color(danger_fg))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.store.update(cx, |s, cx| {
                    s.hide_topbar(cx);
                });
            }))
            .child("−");

        let arun_badge = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .h(px(28.0))
            .px_2()
            .rounded(px(appearance.radius_sm_px()))
            .bg(p.accent)
            .text_color(p.pill_text)
            .font(bangla_font(&appearance, FontWeight::BOLD))
            .text_xs()
            .child("অরুণ");

        let border_w = f32::from(appearance.border_width_px.max(1));
        let mut bar = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .size_full()
            .px_2()
            .rounded(px(appearance.radius_md_px()))
            .border(px(border_w))
            .border_color(p.border)
            .bg(p.popup)
            .text_color(p.text_primary)
            .font_family(appearance.font_ui)
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap_1()
                    .child(self.render_drag_handle(&appearance, cx))
                    .child(arun_badge),
            )
            .child(center)
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap_1()
                    .child(mic_btn)
                    .child(osk_btn)
                    .child(dock_btn)
                    .child(settings_btn)
                    .child(hide_btn),
            );

        if let Some(shadow) = card_box_shadow(&appearance) {
            bar = bar.shadow(vec![shadow]);
        }

        div()
            .id("floating-topbar")
            .size_full()
            .p(px(4.0))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if !this.dragging {
                    return;
                }
                if event.pressed_button != Some(MouseButton::Left) {
                    this.finish_drag();
                    return;
                }
                let current = current_cursor_screen_pos(event.position, window);
                if let (Some(prev), Some(cur)) = (this.drag_last_cursor, current) {
                    let dx = cur.0.saturating_sub(prev.0);
                    let dy = cur.1.saturating_sub(prev.1);
                    this.drag_last_cursor = Some(cur);
                    if dx != 0 || dy != 0 {
                        this.store.update(cx, |s, cx| s.move_topbar_by(dx, dy, cx));
                    }
                } else {
                    this.drag_last_cursor = current;
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _event: &MouseUpEvent, _window, _cx| {
                    this.finish_drag();
                }),
            )
            .child(bar)
    }
}

fn active_layout_key(mode: &InputMethodMode) -> &str {
    match mode {
        InputMethodMode::Phonetic => "avrophonetic",
        InputMethodMode::FixedLayout { id } => id.as_str(),
    }
}

fn input_mode_from_layout_id(id: &str) -> InputMethodMode {
    if id.eq_ignore_ascii_case("avrophonetic") {
        InputMethodMode::Phonetic
    } else {
        InputMethodMode::FixedLayout { id: id.to_string() }
    }
}

fn fallback_layout_name(mode: &InputMethodMode) -> &str {
    match mode {
        InputMethodMode::Phonetic => "Avro Phonetic",
        InputMethodMode::FixedLayout { id } => id.as_str(),
    }
}

#[cfg(windows)]
fn current_cursor_screen_pos(_fallback_pos: Point<Pixels>, _window: &Window) -> Option<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut pt = POINT::default();
    // SAFETY: `pt` is a valid stack-allocated `POINT`.
    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
        Some((pt.x, pt.y))
    } else {
        None
    }
}

#[cfg(not(windows))]
fn current_cursor_screen_pos(fallback_pos: Point<Pixels>, window: &Window) -> Option<(i32, i32)> {
    let origin = window.bounds().origin;
    let scale = window.scale_factor();
    let x = (f32::from(origin.x + fallback_pos.x) * scale).round() as i32;
    let y = (f32::from(origin.y + fallback_pos.y) * scale).round() as i32;
    Some((x, y))
}
