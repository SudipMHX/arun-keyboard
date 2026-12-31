//! Non-activating On-Screen Keyboard (Avro Mouse) overlay with dynamic layout mapping.

use arun_core::{InputMethodMode, TypingLanguage, WindowKind};
use arun_layouts::{KeyCode, LayoutDefinition};
use arun_runtime::services::{get_layout_definition, list_layouts, LayoutSummary};
use gpui::{
    div, prelude::*, px, AnimationExt, Context, Entity, FontWeight, Hsla, Render, Role,
    SharedString, Window,
};

use crate::app_bridge::ArunStore;
use crate::platform::extract_hwnd;
use crate::ui::components::{
    arun_keycap_button, badge, bangla_font, glass_specular_sheen, layered_glass_shadow,
    overlay_backdrop_layer, overlay_backdrop_mode_switcher, overlay_surface_border_color,
    ui_font_family, BadgeTone, GlassElevation, KeycapState,
};
use crate::ui::themes::{resolve_window_appearance_with_look, BackdropMode, ResolvedAppearance};
use crate::ui::windows::should_osk_use_acrylic;

/// Physical keycap specification matching `apps/arun-desktop/src/lib/keyboardLayout.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalKeySpec {
    pub code: KeyCode,
    pub label: &'static str,
    pub shift_label: Option<&'static str>,
}

const fn k(
    code: KeyCode,
    label: &'static str,
    shift_label: Option<&'static str>,
) -> PhysicalKeySpec {
    PhysicalKeySpec {
        code,
        label,
        shift_label,
    }
}

/// Standard 47-key QWERTY visual matrix matching `arun_layouts::KeyCode`.
pub const KEYBOARD_ROWS: [&[PhysicalKeySpec]; 4] = [
    &[
        k(KeyCode::Oem3, "`", Some("~")),
        k(KeyCode::Digit1, "1", Some("!")),
        k(KeyCode::Digit2, "2", Some("@")),
        k(KeyCode::Digit3, "3", Some("#")),
        k(KeyCode::Digit4, "4", Some("$")),
        k(KeyCode::Digit5, "5", Some("%")),
        k(KeyCode::Digit6, "6", Some("^")),
        k(KeyCode::Digit7, "7", Some("&")),
        k(KeyCode::Digit8, "8", Some("*")),
        k(KeyCode::Digit9, "9", Some("(")),
        k(KeyCode::Digit0, "0", Some(")")),
        k(KeyCode::Minus, "-", Some("_")),
        k(KeyCode::Plus, "=", Some("+")),
    ],
    &[
        k(KeyCode::Q, "Q", None),
        k(KeyCode::W, "W", None),
        k(KeyCode::E, "E", None),
        k(KeyCode::R, "R", None),
        k(KeyCode::T, "T", None),
        k(KeyCode::Y, "Y", None),
        k(KeyCode::U, "U", None),
        k(KeyCode::I, "I", None),
        k(KeyCode::O, "O", None),
        k(KeyCode::P, "P", None),
        k(KeyCode::Oem4, "[", Some("{")),
        k(KeyCode::Oem6, "]", Some("}")),
        k(KeyCode::Oem5, "\\", Some("|")),
    ],
    &[
        k(KeyCode::A, "A", None),
        k(KeyCode::S, "S", None),
        k(KeyCode::D, "D", None),
        k(KeyCode::F, "F", None),
        k(KeyCode::G, "G", None),
        k(KeyCode::H, "H", None),
        k(KeyCode::J, "J", None),
        k(KeyCode::K, "K", None),
        k(KeyCode::L, "L", None),
        k(KeyCode::Oem1, ";", Some(":")),
        k(KeyCode::Oem7, "'", Some("\"")),
    ],
    &[
        k(KeyCode::Z, "Z", None),
        k(KeyCode::X, "X", None),
        k(KeyCode::C, "C", None),
        k(KeyCode::V, "V", None),
        k(KeyCode::B, "B", None),
        k(KeyCode::N, "N", None),
        k(KeyCode::M, "M", None),
        k(KeyCode::Comma, ",", Some("<")),
        k(KeyCode::Period, ".", Some(">")),
        k(KeyCode::Oem2, "/", Some("?")),
    ],
];

/// Quick-bar Bangla vowel signs (`কার`) matching `keyboardLayout.ts`.
pub const BANGLA_KARS: [(&str, &str); 10] = [
    ("া", "া (আ-কার)"),
    ("ি", "ি (ই-কার)"),
    ("ী", "ী (ঈ-কার)"),
    ("ু", "ু (উ-কার)"),
    ("ূ", "ূ (ঊ-কার)"),
    ("ৃ", "ৃ (ঋ-কার)"),
    ("ে", "ে (এ-কার)"),
    ("ৈ", "ৈ (ঐ-কার)"),
    ("ো", "ো (ও-কার)"),
    ("ৌ", "ৌ (ঔ-কার)"),
];

/// Quick-bar Bangla conjunct signs (`ফলা`) and marks matching `keyboardLayout.ts`.
pub const BANGLA_FALAS_AND_MARKS: [(&str, &str); 13] = [
    ("্য", "জ-ফলা"),
    ("্র", "র-ফলা"),
    ("্ব", "ব-ফলা"),
    ("্ম", "ম-ফলা"),
    ("্ল", "ল-ফলা"),
    ("র্", "রেফ"),
    ("্", "হসন্ত"),
    ("ং", "অনুস্বার"),
    ("ঃ", "বিসর্গ"),
    ("ঁ", "চন্দ্রবিন্দু"),
    ("ৎ", "খণ্ড ত"),
    ("৳", "টাকা"),
    ("।", "দাঁড়ি"),
];

/// GPUI view for the non-activating On-Screen Keyboard overlay (`780x320`).
pub struct OskWindowView {
    store: Entity<ArunStore>,
    shift_active: bool,
    altgr_active: bool,
    layout_menu_open: bool,
    cached_layouts: Vec<LayoutSummary>,
    cached_layout_id: String,
    cached_layout_def: Option<LayoutDefinition>,
    local_error: Option<String>,
}

impl OskWindowView {
    /// Creates a new [`OskWindowView`] observing `store` for reactive updates.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (cached_layouts, active_id, cached_layout_def) = {
            let s = store.read(cx);
            let layouts = list_layouts(&s.state);
            let id = active_layout_key(&s.typing_status.input_mode).to_string();
            let def = get_layout_definition(&s.state, &id).ok();
            (layouts, id, def)
        };

        cx.observe(&store, |this, store, cx| {
            let s = store.read(cx);
            this.cached_layouts = list_layouts(&s.state);
            let next_id = active_layout_key(&s.typing_status.input_mode);
            if this.cached_layout_id != next_id {
                this.cached_layout_id = next_id.to_string();
                this.cached_layout_def = get_layout_definition(&s.state, next_id).ok();
            }
            cx.notify();
        })
        .detach();

        Self {
            store,
            shift_active: false,
            altgr_active: false,
            layout_menu_open: false,
            cached_layouts,
            cached_layout_id: active_id,
            cached_layout_def,
            local_error: None,
        }
    }

    fn resolve_mapped_output(&self, code: KeyCode, is_phonetic: bool) -> Option<&str> {
        if is_phonetic {
            if self.altgr_active {
                None
            } else {
                avro_phonetic_reference_output(code, self.shift_active)
            }
        } else {
            self.cached_layout_def
                .as_ref()
                .and_then(|def| def.keys.get(&code))
                .and_then(|slot| slot.resolve(self.shift_active, self.altgr_active))
        }
    }

    fn render_header(
        &self,
        is_bangla: bool,
        is_phonetic: bool,
        active_layout_name: &str,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let s = &appearance.smooth;
        let p = &appearance.palette;
        let hover_bg = s.card_hover;
        let border_strong = s.line;
        let danger_bg = p.danger_bg;
        let danger_fg = p.danger;

        let mut left = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px_2()
                    .py_0p5()
                    .rounded(px(appearance.radius_sm_px()))
                    .bg(s.accent_fill)
                    .text_color(s.on_accent)
                    .font(bangla_font(appearance, FontWeight::BOLD))
                    .text_xs()
                    .child("অরুণ"),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(s.text)
                    .child("Avro Mouse"),
            );

        if is_phonetic {
            left = left.child(badge("Phonetic Map", BadgeTone::Accent, appearance));
        }

        let store_for_backdrop = self.store.clone();
        let backdrop_switcher = overlay_backdrop_mode_switcher(
            "osk-backdrop",
            appearance.backdrop_mode,
            appearance,
            move |mode, _window, cx| {
                store_for_backdrop.update(cx, |s, cx| {
                    s.set_window_backdrop_mode(WindowKind::OnScreenKeyboard, mode, cx);
                });
            },
        );

        let lang_btn = div()
            .id("osk-language-toggle")
            .role(Role::Button)
            .aria_label(if is_bangla {
                "Typing language: Bangla"
            } else {
                "Typing language: English"
            })
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .py_0p5()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if is_bangla {
                Hsla::transparent_black()
            } else {
                s.line
            })
            .bg(if is_bangla { s.accent_fill } else { s.well })
            .text_color(if is_bangla { s.on_accent } else { s.text })
            .text_size(px(11.0))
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
            .child(if is_bangla {
                "/ EN · BN"
            } else {
                "/ EN · EN"
            });

        let layout_btn = div()
            .id("osk-layout-dropdown-button")
            .role(Role::Button)
            .aria_label(format!("Layout: {active_layout_name}"))
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .py_0p5()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(s.line)
            .bg(s.well)
            .text_color(s.text)
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |st| st.bg(hover_bg).border_color(border_strong))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.cached_layouts = list_layouts(&this.store.read(cx).state);
                this.layout_menu_open = !this.layout_menu_open;
                cx.notify();
            }))
            .child(SharedString::from(format!("{active_layout_name} ▾")));

        let close_btn = div()
            .id("osk-close-button")
            .role(Role::Button)
            .aria_label("Close On-Screen Keyboard")
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(s.line)
            .bg(s.well)
            .text_color(s.dim)
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .hover(move |st| st.bg(danger_bg).text_color(danger_fg))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.layout_menu_open = false;
                this.store.update(cx, |s, cx| {
                    s.hide_osk(cx);
                });
            }))
            .child("×");

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .pb_1p5()
            .border_b_1()
            .border_color(s.line)
            .child(left)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(backdrop_switcher)
                    .child(lang_btn)
                    .child(layout_btn)
                    .child(close_btn),
            )
    }

    fn render_quick_bar(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let s = &appearance.smooth;
        let hover_bg = s.card_hover;
        let border_strong = s.line;
        let chip_bg = if appearance.backdrop_mode == BackdropMode::Solid
            || appearance.low_performance_mode
            || appearance.no_transparency_mode
        {
            s.solid
        } else {
            s.card
        };

        let kars = BANGLA_KARS.iter().enumerate().map(|(idx, (glyph, label))| {
            let text = *glyph;
            div()
                .id(("osk-kar", idx))
                .role(Role::Button)
                .aria_label(format!("Insert {label}"))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .h(px(24.0))
                .min_w(px(24.0))
                .px_1()
                .rounded(px(appearance.radius_sm_px().min(6.0)))
                .border_1()
                .border_color(s.line)
                .bg(chip_bg)
                .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                .text_sm()
                .text_color(s.accent)
                .cursor_pointer()
                .hover(move |st| st.bg(hover_bg).border_color(border_strong))
                .on_click(cx.listener(move |this, _event, _window, cx| {
                    this.inject_text(text, cx);
                }))
                .child(text)
        });

        let falas = BANGLA_FALAS_AND_MARKS
            .iter()
            .enumerate()
            .map(|(idx, (glyph, label))| {
                let text = *glyph;
                div()
                    .id(("osk-fala", idx))
                    .role(Role::Button)
                    .aria_label(format!("Insert {label}"))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .h(px(24.0))
                    .min_w(px(24.0))
                    .px_1()
                    .rounded(px(appearance.radius_sm_px().min(6.0)))
                    .border_1()
                    .border_color(s.line)
                    .bg(chip_bg)
                    .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                    .text_sm()
                    .text_color(s.text)
                    .cursor_pointer()
                    .hover(move |st| st.bg(hover_bg).border_color(border_strong))
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.inject_text(text, cx);
                    }))
                    .child(text)
            });

        div()
            .id("osk-kar-fala-bar")
            .flex()
            .items_center()
            .gap_1()
            .w_full()
            .px_1p5()
            .py_1()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(s.line)
            .bg(s.well)
            .overflow_x_scroll()
            .child(
                div()
                    .flex_shrink_0()
                    .font(bangla_font(appearance, FontWeight::BOLD))
                    .text_size(px(10.0))
                    .text_color(s.faint)
                    .child("কার"),
            )
            .children(kars)
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(1.0))
                    .h(px(16.0))
                    .mx_0p5()
                    .bg(s.line),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .font(bangla_font(appearance, FontWeight::BOLD))
                    .text_size(px(10.0))
                    .text_color(s.faint)
                    .child("ফলা"),
            )
            .children(falas)
    }

    fn render_key_matrix(
        &self,
        is_bangla: bool,
        is_phonetic: bool,
        appearance: &ResolvedAppearance,
        _cx: &mut Context<Self>,
    ) -> gpui::Div {
        let store_handle = self.store.clone();
        let shift_active = self.shift_active;

        div()
            .flex()
            .flex_col()
            .justify_center()
            .flex_1()
            .gap_1()
            .w_full()
            .children(KEYBOARD_ROWS.iter().enumerate().map(|(row_idx, row)| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .w_full()
                    .children(row.iter().enumerate().map(|(col_idx, spec)| {
                        let mapped = self.resolve_mapped_output(spec.code, is_phonetic);
                        let fallback_cap = if shift_active {
                            spec.shift_label.unwrap_or(spec.label)
                        } else {
                            spec.label
                        };
                        let display_output = if is_bangla {
                            mapped
                        } else {
                            Some(fallback_cap)
                        };
                        let inject_value = mapped.unwrap_or(fallback_cap).to_string();
                        let store_for_key = store_handle.clone();
                        let key_id: SharedString = format!("osk-key-{row_idx}-{col_idx}").into();

                        arun_keycap_button(
                            key_id,
                            spec.label,
                            display_output,
                            KeycapState::default(),
                            appearance,
                            move |_, _, cx| {
                                store_for_key.update(cx, |s, cx| {
                                    let _ = s.osk_inject_text(&inject_value, cx);
                                });
                            },
                        )
                    }))
            }))
    }

    fn render_action_row(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let s = &appearance.smooth;
        let hover_bg = s.card_hover;
        let border_strong = s.line;
        let mod_bg = if appearance.backdrop_mode == BackdropMode::Solid
            || appearance.low_performance_mode
            || appearance.no_transparency_mode
        {
            s.well
        } else {
            s.raised
        };
        let key_bg = if appearance.backdrop_mode == BackdropMode::Solid
            || appearance.low_performance_mode
            || appearance.no_transparency_mode
        {
            s.solid
        } else {
            s.card
        };

        let shift_btn = div()
            .id("osk-shift-toggle")
            .role(Role::Button)
            .aria_label("Toggle Shift")
            .flex()
            .items_center()
            .justify_center()
            .h(px(32.0))
            .px_3()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if self.shift_active {
                Hsla::transparent_black()
            } else {
                s.line
            })
            .bg(if self.shift_active {
                s.accent_fill
            } else {
                mod_bg
            })
            .text_color(if self.shift_active {
                s.on_accent
            } else {
                s.text
            })
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.shift_active = !this.shift_active;
                cx.notify();
            }))
            .child("Shift");

        let altgr_btn = div()
            .id("osk-altgr-toggle")
            .role(Role::Button)
            .aria_label("Toggle AltGr")
            .flex()
            .items_center()
            .justify_center()
            .h(px(32.0))
            .px_3()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if self.altgr_active {
                Hsla::transparent_black()
            } else {
                s.line
            })
            .bg(if self.altgr_active {
                s.accent_fill
            } else {
                mod_bg
            })
            .text_color(if self.altgr_active {
                s.on_accent
            } else {
                s.text
            })
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.altgr_active = !this.altgr_active;
                cx.notify();
            }))
            .child("AltGr");

        let tab_btn = div()
            .id("osk-key-tab")
            .role(Role::Button)
            .aria_label("Tab")
            .flex()
            .items_center()
            .justify_center()
            .h(px(32.0))
            .px_2p5()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(s.line)
            .bg(mod_bg)
            .text_color(s.dim)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |st| st.bg(hover_bg).border_color(border_strong))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.send_key("tab", cx);
            }))
            .child("Tab");

        let space_btn = div()
            .id("osk-key-space")
            .role(Role::Button)
            .aria_label("Space")
            .flex()
            .items_center()
            .justify_center()
            .flex_1()
            .h(px(32.0))
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(s.line)
            .bg(key_bg)
            .text_color(s.dim)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |st| st.bg(hover_bg).border_color(border_strong))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.send_key("space", cx);
            }))
            .child("Space");

        let backspace_btn = div()
            .id("osk-key-backspace")
            .role(Role::Button)
            .aria_label("Backspace")
            .flex()
            .items_center()
            .justify_center()
            .h(px(32.0))
            .px_3()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(s.line)
            .bg(mod_bg)
            .text_color(s.text)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |st| st.bg(hover_bg).border_color(border_strong))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.send_key("backspace", cx);
            }))
            .child("⌫ Backspace");

        let accent_hover = s.accent_fill.alpha(0.90);
        let enter_btn = div()
            .id("osk-key-enter")
            .role(Role::Button)
            .aria_label("Enter")
            .flex()
            .items_center()
            .justify_center()
            .h(px(32.0))
            .px_3()
            .rounded(px(appearance.radius_sm_px()))
            .bg(s.accent_fill)
            .text_color(s.on_accent)
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .hover(move |st| st.bg(accent_hover))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.send_key("enter", cx);
            }))
            .child("↵ Enter");

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(shift_btn)
                    .child(altgr_btn)
                    .child(tab_btn),
            )
            .child(space_btn)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(backspace_btn)
                    .child(enter_btn),
            )
    }

    fn render_layout_dropdown(
        &self,
        active_layout_id: &str,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let s = &appearance.smooth;
        let hover_bg = s.card_hover;
        let border_w = f32::from(appearance.border_width_px.max(1));
        let menu_bg = if appearance.backdrop_mode == BackdropMode::Solid
            || appearance.low_performance_mode
            || appearance.no_transparency_mode
        {
            s.solid
        } else {
            s.tint_bottom.alpha(0.94)
        };

        let mut menu = div()
            .id("osk-layout-menu")
            .occlude()
            .absolute()
            .top(px(36.0))
            .right(px(38.0))
            .flex()
            .flex_col()
            .gap_0p5()
            .min_w(px(170.0))
            .max_h(px(210.0))
            .overflow_y_scroll()
            .p_1()
            .rounded(px(appearance.radius_md_px()))
            .border(px(border_w))
            .border_color(overlay_surface_border_color(appearance))
            .bg(menu_bg)
            .children(self.cached_layouts.iter().enumerate().map(|(idx, layout)| {
                let selected = layout.id.eq_ignore_ascii_case(active_layout_id);
                let layout_id = layout.id.clone();

                let mut item = div()
                    .id(("osk-layout-opt", idx))
                    .role(Role::MenuItem)
                    .px_2p5()
                    .py_1()
                    .rounded(px(appearance.radius_sm_px()))
                    .bg(if selected {
                        s.accent_fill
                    } else {
                        Hsla::transparent_black()
                    })
                    .text_color(if selected { s.on_accent } else { s.text })
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        let mode = input_mode_from_layout_id(&layout_id);
                        this.store.update(cx, |s, cx| {
                            s.set_input_mode(mode, cx);
                        });
                        this.layout_menu_open = false;
                        cx.notify();
                    }))
                    .child(SharedString::from(layout.name.clone()));

                if !selected {
                    item = item.hover(move |st| st.bg(hover_bg));
                }
                item
            }));

        let shadows = layered_glass_shadow(appearance, GlassElevation::Overlay);
        if !shadows.is_empty() {
            menu = menu.shadow(shadows);
        }

        menu
    }

    fn inject_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.local_error = None;
        let res = self.store.update(cx, |s, cx| s.osk_inject_text(text, cx));
        if let Err(err) = res {
            self.local_error = Some(err);
            cx.notify();
        }
    }

    fn send_key(&mut self, key: &str, cx: &mut Context<Self>) {
        self.local_error = None;
        let res = self.store.update(cx, |s, cx| s.osk_send_key(key, cx));
        if let Err(err) = res {
            self.local_error = Some(err);
            cx.notify();
        }
    }
}

impl Render for OskWindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (appearance, typing_status, wallpaper, live_acrylic) = {
            let st = self.store.read(cx);
            let appearance = resolve_window_appearance_with_look(
                &st.config.appearance,
                WindowKind::OnScreenKeyboard,
                &st.system_look,
                st.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
            );
            let live_acrylic = should_osk_use_acrylic(st, &appearance);
            (
                appearance,
                st.typing_status.clone(),
                st.wallpaper.clone(),
                live_acrylic,
            )
        };

        let hwnd = extract_hwnd(window);
        let dpi_scale = window.scale_factor();
        let is_bangla = typing_status.language == TypingLanguage::Bangla;
        let active_id = active_layout_key(&typing_status.input_mode);
        let is_phonetic = active_id.eq_ignore_ascii_case("avrophonetic");
        let active_layout_name = self
            .cached_layouts
            .iter()
            .find(|l| l.id.eq_ignore_ascii_case(active_id))
            .map(|l| l.name.as_str())
            .or_else(|| {
                self.cached_layout_def
                    .as_ref()
                    .map(|d| d.metadata.name.as_str())
            })
            .unwrap_or(if is_phonetic {
                "Avro Phonetic"
            } else {
                active_id
            });

        let p = &appearance.palette;
        let border_w = f32::from(appearance.border_width_px.max(1));
        let outer_pad = if live_acrylic { 0.0 } else { 4.0 };
        let surface_radius = if live_acrylic {
            px(8.0)
        } else {
            px(appearance.radius_capsule_px())
        };

        let mut surface = div()
            .relative()
            .flex()
            .flex_col()
            .justify_between()
            .gap_1p5()
            .size_full()
            .p_2()
            .rounded(surface_radius)
            .border(px(border_w))
            .border_color(overlay_surface_border_color(&appearance))
            .text_color(appearance.smooth.text)
            .font_family(ui_font_family(&appearance))
            .child(overlay_backdrop_layer(
                &appearance,
                surface_radius,
                wallpaper.as_ref(),
                hwnd,
                dpi_scale,
                (outer_pad, outer_pad),
                0.86,
            ))
            .child(self.render_header(is_bangla, is_phonetic, active_layout_name, &appearance, cx));

        if let Some(err) = &self.local_error {
            surface = surface.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2()
                    .py_0p5()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(p.danger.alpha(0.35))
                    .bg(p.danger_bg)
                    .text_size(px(11.0))
                    .text_color(p.danger)
                    .child(SharedString::from(err.clone()))
                    .child(
                        div()
                            .id("osk-error-dismiss")
                            .cursor_pointer()
                            .font_weight(FontWeight::BOLD)
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.local_error = None;
                                cx.notify();
                            }))
                            .child("Dismiss"),
                    ),
            );
        }

        surface = surface
            .child(self.render_quick_bar(&appearance, cx))
            .child(self.render_key_matrix(is_bangla, is_phonetic, &appearance, cx))
            .child(self.render_action_row(&appearance, cx));

        if self.layout_menu_open {
            surface = surface.child(
                self.render_layout_dropdown(active_id, &appearance, cx)
                    .with_animation(
                        "osk-layout-menu-pop",
                        appearance.motion.popover_animation(),
                        |el, t| el.opacity(0.25 + 0.75 * t).pt(px((1.0 - t) * 4.0)),
                    ),
            );
        }

        if let Some(sheen) = glass_specular_sheen(&appearance) {
            surface = surface.child(sheen);
        }

        if !live_acrylic {
            let shadows = layered_glass_shadow(&appearance, GlassElevation::Overlay);
            if !shadows.is_empty() {
                surface = surface.shadow(shadows);
            }
        }

        div()
            .id("on-screen-keyboard")
            .size_full()
            .p(px(outer_pad))
            .child(surface)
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

/// Interactive Avro Phonetic reference keycap outputs matching `AVRO_PHONETIC_REFERENCE_KEYS`.
fn avro_phonetic_reference_output(code: KeyCode, shift: bool) -> Option<&'static str> {
    let (normal, shifted) = match code {
        KeyCode::Oem3 => ("`", "~"),
        KeyCode::Digit1 => ("১", "!"),
        KeyCode::Digit2 => ("২", "@"),
        KeyCode::Digit3 => ("৩", "#"),
        KeyCode::Digit4 => ("৪", "৳"),
        KeyCode::Digit5 => ("৫", "%"),
        KeyCode::Digit6 => ("৬", "^"),
        KeyCode::Digit7 => ("৭", "&"),
        KeyCode::Digit8 => ("৮", "*"),
        KeyCode::Digit9 => ("৯", "("),
        KeyCode::Digit0 => ("০", ")"),
        KeyCode::Minus => ("-", "_"),
        KeyCode::Plus => ("=", "+"),
        KeyCode::Q => ("ক", "ক"),
        KeyCode::W => ("ও", "ও"),
        KeyCode::E => ("ে", "এ"),
        KeyCode::R => ("র", "ড়"),
        KeyCode::T => ("ত", "ট"),
        KeyCode::Y => ("য়", "য"),
        KeyCode::U => ("ু", "উ"),
        KeyCode::I => ("ি", "ই"),
        KeyCode::O => ("ো", "ও"),
        KeyCode::P => ("প", "ফ"),
        KeyCode::Oem4 => ("[", "{"),
        KeyCode::Oem6 => ("]", "}"),
        KeyCode::Oem5 => ("\\", "|"),
        KeyCode::A => ("া", "আ"),
        KeyCode::S => ("স", "শ"),
        KeyCode::D => ("দ", "ড"),
        KeyCode::F => ("ফ", "ফ"),
        KeyCode::G => ("গ", "ঘ"),
        KeyCode::H => ("হ", "ঃ"),
        KeyCode::J => ("জ", "ঝ"),
        KeyCode::K => ("ক", "খ"),
        KeyCode::L => ("ল", "ল"),
        KeyCode::Oem1 => (";", ":"),
        KeyCode::Oem7 => ("'", "\""),
        KeyCode::Z => ("য", "জ"),
        KeyCode::X => ("ক্স", "ক্স"),
        KeyCode::C => ("চ", "ছ"),
        KeyCode::V => ("ভ", "ভ"),
        KeyCode::B => ("ব", "ভ"),
        KeyCode::N => ("ন", "ণ"),
        KeyCode::M => ("ম", "ম"),
        KeyCode::Comma => (",", "<"),
        KeyCode::Period => ("।", ">"),
        KeyCode::Oem2 => ("/", "?"),
        _ => return None,
    };
    Some(if shift { shifted } else { normal })
}
