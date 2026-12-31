//! Minimal, compact, non-activating Floating Bar overlay with logo dropdown menu.

use std::sync::atomic::Ordering;

use arun_core::{InputMethodMode, TypingLanguage, VoiceState, WindowKind};
use arun_runtime::services::{list_layouts, LayoutSummary};
use arun_runtime::voice_runtime::list_voice_providers;
use arun_runtime::VoiceProviderSummary;
use gpui::{
    div, prelude::*, px, AnimationExt, Context, CursorStyle, Entity, FontWeight, Hsla,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, Role,
    SharedString, Window,
};

use crate::app_bridge::{ArunStore, StudioTab};
use crate::platform::{
    capture_window_mouse, extract_hwnd, is_left_mouse_button_down, release_window_mouse_capture,
    WallpaperSnapshot,
};
use crate::ui::components::{
    arun_logo_element, bangla_font, glass_specular_sheen, layered_glass_shadow,
    overlay_backdrop_layer, overlay_backdrop_mode_switcher, overlay_surface_border_color,
    ui_font_family, vector_icon, GlassElevation, ICON_AVRO_MOUSE, ICON_CHEVRON_DOWN,
    ICON_CHEVRON_RIGHT, ICON_LAYOUT, ICON_MIC, ICON_MIC_ACTIVE, ICON_SETTINGS, ICON_TRAY,
};
use crate::ui::themes::{resolve_window_appearance_with_look, BackdropMode, ResolvedAppearance};

const COMPACT_WIDTH: i32 = 174;
const COMPACT_HEIGHT: i32 = 42;
const EXPANDED_WIDTH: i32 = 216;
const MENU_HEIGHT: i32 = 256;
const MENU_WITH_LAYOUTS_HEIGHT: i32 = 372;
const MIC_MENU_WIDTH: i32 = 248;
const MIC_MENU_HEIGHT: i32 = 296;

/// Minimal non-activating GPUI Floating Bar overlay.
pub struct TopBarWindowView {
    store: Entity<ArunStore>,
    menu_open: bool,
    layouts_expanded: bool,
    mic_menu_open: bool,
    cached_layouts: Vec<LayoutSummary>,
    cached_providers: Vec<VoiceProviderSummary>,
    dragging: bool,
    drag_moved: bool,
    drag_hwnd: isize,
    drag_start_cursor: Option<(i32, i32)>,
    drag_last_cursor: Option<(i32, i32)>,
}

impl TopBarWindowView {
    /// Creates a new [`TopBarWindowView`] observing `store` for reactive updates.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (cached_layouts, cached_providers) = {
            let s = store.read(cx);
            (list_layouts(&s.state), list_voice_providers(&s.state))
        };
        cx.observe(&store, |this, store, cx| {
            let snap = store.read(cx);
            let visible = snap.topbar_visible;
            this.cached_layouts = list_layouts(&snap.state);
            this.cached_providers = list_voice_providers(&snap.state);
            if !visible && (this.menu_open || this.mic_menu_open) {
                this.menu_open = false;
                this.layouts_expanded = false;
                this.mic_menu_open = false;
            }
            if !visible && this.dragging {
                this.finish_drag(cx);
            }
            cx.notify();
        })
        .detach();

        Self {
            store,
            menu_open: false,
            layouts_expanded: false,
            mic_menu_open: false,
            cached_layouts,
            cached_providers,
            dragging: false,
            drag_moved: false,
            drag_hwnd: 0,
            drag_start_cursor: None,
            drag_last_cursor: None,
        }
    }

    fn begin_drag(&mut self, hwnd: isize, pos: Option<(i32, i32)>) {
        self.dragging = true;
        self.drag_moved = false;
        self.drag_hwnd = hwnd;
        self.drag_start_cursor = pos;
        self.drag_last_cursor = pos;
        capture_window_mouse(hwnd);
    }

    fn finish_drag(&mut self, cx: &mut Context<Self>) {
        self.dragging = false;
        self.drag_start_cursor = None;
        self.drag_last_cursor = None;
        if self.drag_hwnd != 0 {
            release_window_mouse_capture();
            self.drag_hwnd = 0;
        }
        if self.drag_moved {
            // Defer clearing `drag_moved` so synchronous MouseUp `on_click` handlers can inspect it
            // regardless of GPUI capture/bubble callback order, while never blocking the next click.
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |v, cx| {
                    v.drag_moved = false;
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn take_drag_click_suppressed(&mut self, cx: &mut Context<Self>) -> bool {
        if self.drag_moved {
            self.drag_moved = false;
            cx.notify();
            true
        } else {
            false
        }
    }

    fn target_logical_size(&self) -> (i32, i32) {
        if self.mic_menu_open {
            (MIC_MENU_WIDTH, MIC_MENU_HEIGHT)
        } else if !self.menu_open {
            (COMPACT_WIDTH, COMPACT_HEIGHT)
        } else if self.layouts_expanded {
            (EXPANDED_WIDTH, MENU_WITH_LAYOUTS_HEIGHT)
        } else {
            (EXPANDED_WIDTH, MENU_HEIGHT)
        }
    }

    fn sync_hwnd_for_menu_state(&self, cx: &mut Context<Self>) {
        let hwnd = self.store.read(cx).handles.topbar.load(Ordering::Acquire);
        if hwnd == 0 {
            return;
        }
        let (lw, lh) = self.target_logical_size();
        // Execute outside active `App` RefCell borrow to prevent re-entrant WndProc move/resize warnings.
        cx.spawn(async move |_, _| {
            resize_topbar_hwnd_keeping_anchor(hwnd, lw, lh);
        })
        .detach();
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_open || self.layouts_expanded || self.mic_menu_open {
            self.menu_open = false;
            self.layouts_expanded = false;
            self.mic_menu_open = false;
            self.sync_hwnd_for_menu_state(cx);
            cx.notify();
        }
    }

    fn render_dropdown_menu(
        &self,
        active_layout_id: &str,
        active_layout_name: &str,
        osk_visible: bool,
        appearance: &ResolvedAppearance,
        wallpaper: Option<&WallpaperSnapshot>,
        hwnd: isize,
        dpi_scale: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let s = &appearance.smooth;
        let p = &appearance.palette;
        let hover_bg = s.card_hover;
        let border_strong = s.line;
        let icon_color = s.dim;
        let accent = s.accent_fill;
        let danger = p.danger;
        let danger_bg = p.danger_bg;
        let menu_radius = px(appearance.radius_md_px());
        let mut menu_box = div()
            .id("topbar-logo-dropdown")
            .relative()
            .w(px((EXPANDED_WIDTH - 4) as f32))
            .rounded(menu_radius)
            .border_1()
            .border_color(overlay_surface_border_color(appearance))
            .p_1()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(overlay_backdrop_layer(
                appearance,
                menu_radius,
                wallpaper,
                hwnd,
                dpi_scale,
                (2.0, COMPACT_HEIGHT as f32 + 2.0),
                0.90,
            ));

        if let Some(sheen) = glass_specular_sheen(appearance) {
            menu_box = menu_box.child(sheen);
        }
        let menu_shadows = layered_glass_shadow(appearance, GlassElevation::Toolbar);
        if !menu_shadows.is_empty() {
            menu_box = menu_box.shadow(menu_shadows);
        }

        // 1. Avro Mouse
        let avro_mouse_item = div()
            .id("topbar-menu-avro-mouse")
            .role(Role::MenuItem)
            .aria_label("Avro Mouse")
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(appearance.radius_sm_px()))
            .bg(if osk_visible {
                s.accent_glow
            } else {
                Hsla::transparent_black()
            })
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(s.text)
            .cursor(CursorStyle::PointingHand)
            .hover(move |st| st.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.update(cx, |s, cx| {
                    s.toggle_osk(cx);
                });
                this.close_menu(cx);
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(vector_icon(ICON_AVRO_MOUSE, 14.0, icon_color))
                    .child("Avro Mouse"),
            )
            .child(div().size(px(6.0)).rounded_full().bg(if osk_visible {
                accent
            } else {
                Hsla::transparent_black()
            }));

        // 2. Change Layout
        let change_layout_item = div()
            .id("topbar-menu-change-layout")
            .role(Role::MenuItem)
            .aria_label("Change Layout")
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .px_2()
            .py_1()
            .rounded(px(appearance.radius_sm_px()))
            .bg(if self.layouts_expanded {
                s.accent_glow
            } else {
                Hsla::transparent_black()
            })
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(s.text)
            .cursor(CursorStyle::PointingHand)
            .hover(move |st| st.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.cached_layouts = list_layouts(&this.store.read(cx).state);
                this.layouts_expanded = !this.layouts_expanded;
                this.sync_hwnd_for_menu_state(cx);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(vector_icon(ICON_LAYOUT, 14.0, icon_color))
                    .child("Change Layout"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(s.faint)
                            .max_w(px(62.0))
                            .truncate()
                            .child(SharedString::from(active_layout_name.to_string())),
                    )
                    .child(vector_icon(
                        if self.layouts_expanded {
                            ICON_CHEVRON_DOWN
                        } else {
                            ICON_CHEVRON_RIGHT
                        },
                        11.0,
                        s.faint,
                    )),
            );

        menu_box = menu_box.child(avro_mouse_item).child(change_layout_item);

        if self.layouts_expanded {
            let mut layout_list = div()
                .id("topbar-menu-layout-list")
                .flex()
                .flex_col()
                .gap_0p5()
                .max_h(px(110.0))
                .overflow_y_scroll()
                .px_1()
                .py_1()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(border_strong)
                .bg(s.well);

            for (idx, layout) in self.cached_layouts.iter().enumerate() {
                let selected = layout.id.eq_ignore_ascii_case(active_layout_id);
                let layout_id = layout.id.clone();
                let layout_name = layout.name.clone();
                layout_list = layout_list.child(
                    div()
                        .id(("topbar-menu-layout-opt", idx))
                        .role(Role::RadioButton)
                        .aria_selected(selected)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded(px(appearance.radius_sm_px()))
                        .bg(if selected {
                            s.accent_fill
                        } else {
                            Hsla::transparent_black()
                        })
                        .text_size(px(11.0))
                        .font_weight(if selected {
                            FontWeight::BOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if selected { s.on_accent } else { s.text })
                        .cursor(CursorStyle::PointingHand)
                        .when(!selected, |row| row.hover(move |st| st.bg(hover_bg)))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mode = input_mode_from_layout_id(&layout_id);
                            this.store.update(cx, |s, cx| {
                                s.set_input_mode(mode, cx);
                            });
                            this.close_menu(cx);
                        }))
                        .child(SharedString::from(layout_name)),
                );
            }

            menu_box = menu_box.child(layout_list);
        }

        // 3. Theme & Glass switcher (`Live | Wallpaper | Solid`)
        let backdrop_divider = div().h(px(1.0)).w_full().bg(s.line).my_0p5();
        let backdrop_header = div()
            .px_1()
            .text_size(px(9.5))
            .font_weight(FontWeight::BOLD)
            .text_color(s.faint)
            .child("THEME & GLASS");
        let store_for_backdrop = self.store.clone();
        let backdrop_switcher = overlay_backdrop_mode_switcher(
            "topbar-backdrop",
            appearance.backdrop_mode,
            appearance,
            move |mode, _window, cx| {
                store_for_backdrop.update(cx, |s, cx| {
                    s.set_window_backdrop_mode(WindowKind::TopBar, mode, cx);
                });
            },
        );
        let settings_divider = div().h(px(1.0)).w_full().bg(s.line).my_0p5();

        // 4. Settings
        let settings_item = div()
            .id("topbar-menu-settings")
            .role(Role::MenuItem)
            .aria_label("Settings")
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(appearance.radius_sm_px()))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(s.text)
            .cursor(CursorStyle::PointingHand)
            .hover(move |st| st.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.read(cx).show_main_window();
                this.close_menu(cx);
            }))
            .child(vector_icon(ICON_SETTINGS, 14.0, icon_color))
            .child("Settings");

        // Divider + 5. Jump to Tray
        let divider = div().h(px(1.0)).w_full().bg(s.line).my_0p5();

        let jump_to_tray_item = div()
            .id("topbar-menu-jump-to-tray")
            .role(Role::MenuItem)
            .aria_label("Jump to Tray")
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(appearance.radius_sm_px()))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(s.dim)
            .cursor(CursorStyle::PointingHand)
            .hover(move |st| st.bg(danger_bg).text_color(danger))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_menu(cx);
                this.store.update(cx, |s, cx| {
                    s.hide_topbar(cx);
                });
            }))
            .child(vector_icon(ICON_TRAY, 14.0, icon_color))
            .child("Jump to Tray");

        menu_box
            .child(backdrop_divider)
            .child(backdrop_header)
            .child(backdrop_switcher)
            .child(settings_divider)
            .child(settings_item)
            .child(divider)
            .child(jump_to_tray_item)
    }

    fn render_mic_menu(
        &self,
        is_bangla: bool,
        active_provider_id: &str,
        appearance: &ResolvedAppearance,
        wallpaper: Option<&WallpaperSnapshot>,
        hwnd: isize,
        dpi_scale: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let s = &appearance.smooth;
        let p = &appearance.palette;
        let hover_bg = s.card_hover;
        let icon_color = s.dim;
        let menu_radius = px(appearance.radius_md_px());

        let mut menu_box = div()
            .id("topbar-mic-dropdown")
            .relative()
            .w(px((MIC_MENU_WIDTH - 4) as f32))
            .rounded(menu_radius)
            .border_1()
            .border_color(overlay_surface_border_color(appearance))
            .p_1p5()
            .flex()
            .flex_col()
            .gap_1()
            .child(overlay_backdrop_layer(
                appearance,
                menu_radius,
                wallpaper,
                hwnd,
                dpi_scale,
                (2.0, COMPACT_HEIGHT as f32 + 2.0),
                0.90,
            ));

        if let Some(sheen) = glass_specular_sheen(appearance) {
            menu_box = menu_box.child(sheen);
        }
        let shadows = layered_glass_shadow(appearance, GlassElevation::Toolbar);
        if !shadows.is_empty() {
            menu_box = menu_box.shadow(shadows);
        }

        // 1. Auto-Synced Voice / Arun Language Header & Toggle Pills
        let lang_header = div()
            .flex()
            .items_center()
            .justify_between()
            .px_1()
            .child(
                div()
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(s.faint)
                    .child("VOICE LANGUAGE"),
            )
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(s.accent)
                    .child("Auto-Synced"),
            );

        let bangla_btn = div()
            .id("topbar-mic-lang-bn")
            .role(Role::RadioButton)
            .aria_selected(is_bangla)
            .flex()
            .items_center()
            .justify_center()
            .flex_1()
            .py_1()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if is_bangla { s.accent_fill } else { s.line })
            .bg(if is_bangla { s.accent_fill } else { s.well })
            .text_color(if is_bangla { s.on_accent } else { s.text })
            .text_xs()
            .font(bangla_font(appearance, FontWeight::SEMIBOLD))
            .cursor(CursorStyle::PointingHand)
            .when(!is_bangla, |d| d.hover(move |st| st.bg(hover_bg)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.update(cx, |s, cx| {
                    s.set_language(TypingLanguage::Bangla, cx);
                });
                this.close_menu(cx);
            }))
            .child("বাংলা");

        let english_btn = div()
            .id("topbar-mic-lang-en")
            .role(Role::RadioButton)
            .aria_selected(!is_bangla)
            .flex()
            .items_center()
            .justify_center()
            .flex_1()
            .py_1()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if !is_bangla { s.accent_fill } else { s.line })
            .bg(if !is_bangla { s.accent_fill } else { s.well })
            .text_color(if !is_bangla { s.on_accent } else { s.text })
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor(CursorStyle::PointingHand)
            .when(is_bangla, |d| d.hover(move |st| st.bg(hover_bg)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.update(cx, |s, cx| {
                    s.set_language(TypingLanguage::English, cx);
                });
                this.close_menu(cx);
            }))
            .child("English");

        let lang_row = div()
            .flex()
            .items_center()
            .gap_1()
            .child(bangla_btn)
            .child(english_btn);

        // 2. Speech-to-Text Providers
        let divider_1 = div().h(px(1.0)).w_full().bg(s.line).my_0p5();
        let prov_header = div()
            .px_1()
            .text_size(px(10.0))
            .font_weight(FontWeight::BOLD)
            .text_color(s.faint)
            .child("SPEECH-TO-TEXT PROVIDER");

        let mut prov_list = div().flex().flex_col().gap_0p5();
        for (idx, prov) in self.cached_providers.iter().enumerate() {
            let selected = prov.id == active_provider_id;
            let prov_id = prov.id.clone();
            let prov_name = prov.name.clone();
            let short_label = match prov.id.as_str() {
                "web-speech" => "Browser Web Speech API".to_string(),
                "local-whisper" => "Local Whisper (Offline)".to_string(),
                "sherpa-onnx" => "Sherpa-ONNX (Offline)".to_string(),
                "cloud-whisper" => "Cloud Whisper (BYOK)".to_string(),
                _ => prov.name.clone(),
            };
            let status_text = if prov.available { "Ready" } else { "Setup" };
            let status_color = if prov.available { p.success } else { p.warning };

            let row = div()
                .id(("topbar-mic-provider", idx))
                .role(Role::RadioButton)
                .aria_selected(selected)
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .py_1()
                .rounded(px(appearance.radius_sm_px()))
                .bg(if selected {
                    s.accent_glow
                } else {
                    Hsla::transparent_black()
                })
                .text_xs()
                .font_weight(if selected {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(s.text)
                .cursor(CursorStyle::PointingHand)
                .when(!selected, |d| d.hover(move |st| st.bg(hover_bg)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.update(cx, |s, cx| {
                        s.set_voice_provider(&prov_id, &prov_name, cx);
                    });
                    this.close_menu(cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .min_w_0()
                        .child(div().size(px(6.0)).flex_shrink_0().rounded_full().bg(
                            if selected {
                                s.accent_fill
                            } else {
                                Hsla::transparent_black()
                            },
                        ))
                        .child(div().truncate().child(short_label)),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(status_color)
                        .child(status_text),
                );
            prov_list = prov_list.child(row);
        }

        // 3. Open Voice Settings
        let divider_2 = div().h(px(1.0)).w_full().bg(s.line).my_0p5();
        let voice_settings_item = div()
            .id("topbar-mic-voice-settings")
            .role(Role::MenuItem)
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(appearance.radius_sm_px()))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(s.text)
            .cursor(CursorStyle::PointingHand)
            .hover(move |st| st.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.update(cx, |s, cx| {
                    s.set_active_tab(StudioTab::Voice, cx);
                    s.show_main_window();
                });
                this.close_menu(cx);
            }))
            .child(vector_icon(ICON_SETTINGS, 13.0, icon_color))
            .child("Voice & Model Settings...");

        menu_box
            .child(lang_header)
            .child(lang_row)
            .child(divider_1)
            .child(prov_header)
            .child(prov_list)
            .child(divider_2)
            .child(voice_settings_item)
    }
}

impl Render for TopBarWindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (appearance, typing_status, osk_visible, active_provider_id, wallpaper) = {
            let st = self.store.read(cx);
            let appearance = resolve_window_appearance_with_look(
                &st.config.appearance,
                WindowKind::TopBar,
                &st.system_look,
                st.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
            );
            (
                appearance,
                st.typing_status.clone(),
                st.osk_visible,
                st.config.voice.provider.clone(),
                st.wallpaper.clone(),
            )
        };

        let hwnd = extract_hwnd(window);
        let dpi_scale = window.scale_factor();
        let s = &appearance.smooth;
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

        let hover_bg = s.card_hover;
        let border_strong = s.line;

        // Compact drag grip handle on left edge (click-and-drag anywhere on pill also moves bar)
        let dot_color = s.faint.alpha(0.70);
        let grip = div()
            .id("topbar-drag-grip")
            .aria_label("Drag floating bar")
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.0))
            .pl_0p5()
            .pr_0p5()
            .flex_shrink_0()
            .cursor(if self.dragging {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .children((0..3).map(|_| {
                div()
                    .flex()
                    .gap(px(2.0))
                    .child(div().size(px(2.0)).rounded_full().bg(dot_color))
                    .child(div().size(px(2.0)).rounded_full().bg(dot_color))
            }));

        // Clickable Arun Logo with dropdown indicator
        let logo_btn = div()
            .id("topbar-logo-menu")
            .role(Role::Button)
            .aria_label("Open Arun menu")
            .flex()
            .items_center()
            .gap_0p5()
            .h(px(26.0))
            .px_1()
            .rounded(px(appearance.radius_sm_px()))
            .bg(if self.menu_open {
                s.accent_glow
            } else {
                Hsla::transparent_black()
            })
            .cursor(if self.drag_moved {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::PointingHand
            })
            .hover(move |st| st.bg(hover_bg))
            .on_click(cx.listener(|this, _, _, cx| {
                if this.take_drag_click_suppressed(cx) {
                    return;
                }
                this.cached_layouts = list_layouts(&this.store.read(cx).state);
                this.mic_menu_open = false;
                this.menu_open = !this.menu_open;
                if !this.menu_open {
                    this.layouts_expanded = false;
                }
                this.sync_hwnd_for_menu_state(cx);
                cx.notify();
            }))
            .child(arun_logo_element(18.0))
            .child(vector_icon(ICON_CHEVRON_DOWN, 10.0, s.faint));

        // Compact Language Toggle ("বাংলা" or "English")
        let lang_bg = if is_bangla { s.accent_fill } else { s.well };
        let lang_fg = if is_bangla { s.on_accent } else { s.text };
        let lang_border = if is_bangla {
            Hsla::transparent_black()
        } else {
            s.line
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
            .justify_center()
            .flex_1()
            .h(px(26.0))
            .px_1p5()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(lang_border)
            .bg(lang_bg)
            .text_color(lang_fg)
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor(if self.drag_moved {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::PointingHand
            })
            .on_click(cx.listener(|this, _, _, cx| {
                if this.take_drag_click_suppressed(cx) {
                    return;
                }
                this.store.update(cx, |s, cx| {
                    s.toggle_language(cx);
                });
            }));

        if is_bangla {
            let accent_hover = s.accent_fill.alpha(0.90);
            lang_btn = lang_btn.hover(move |st| st.bg(accent_hover)).child(
                div()
                    .font(bangla_font(&appearance, FontWeight::SEMIBOLD))
                    .child("বাংলা"),
            );
        } else {
            lang_btn = lang_btn
                .hover(move |st| st.bg(hover_bg).border_color(border_strong))
                .child("English");
        }

        // Recognizable compact vector Microphone icon button (Left-click toggle voice, Right-click quick Voice/Language/Provider menu)
        let mic_btn = div()
            .id("topbar-voice-toggle")
            .role(Role::Button)
            .aria_label(if is_voice_active {
                "Stop Voice Typing (Right-click for language & provider)"
            } else {
                "Start Voice Typing (Right-click for language & provider)"
            })
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(26.0))
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if self.mic_menu_open {
                s.accent_fill
            } else if is_voice_active {
                Hsla::transparent_black()
            } else {
                s.line
            })
            .bg(if self.mic_menu_open {
                s.accent_glow
            } else if is_voice_active {
                p.success
            } else {
                s.well
            })
            .cursor(if self.drag_moved {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::PointingHand
            })
            .when(!is_voice_active && !self.mic_menu_open, |btn| {
                btn.hover(move |st| st.bg(hover_bg).border_color(border_strong))
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.cached_providers = list_voice_providers(&this.store.read(cx).state);
                    this.menu_open = false;
                    this.layouts_expanded = false;
                    this.mic_menu_open = !this.mic_menu_open;
                    this.sync_hwnd_for_menu_state(cx);
                    cx.notify();
                }),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if this.take_drag_click_suppressed(cx) {
                    return;
                }
                this.close_menu(cx);
                this.store.update(cx, |s, cx| {
                    let _ = s.toggle_voice(cx);
                });
            }))
            .child(vector_icon(
                if is_voice_active {
                    ICON_MIC_ACTIVE
                } else {
                    ICON_MIC
                },
                14.0,
                if is_voice_active {
                    p.pill_text
                } else {
                    s.dim
                },
            ));

        let border_w = f32::from(appearance.border_width_px.max(1));
        let pill_radius = px(appearance.radius_capsule_px());
        let mut pill = div()
            .id("floating-topbar-pill")
            .relative()
            .w(px((COMPACT_WIDTH - 4) as f32))
            .h(px((COMPACT_HEIGHT - 4) as f32))
            .flex()
            .items_center()
            .justify_between()
            .gap_1()
            .px_1p5()
            .rounded(pill_radius)
            .border(px(border_w))
            .border_color(overlay_surface_border_color(&appearance))
            .text_color(s.text)
            .font_family(ui_font_family(&appearance))
            .cursor(if self.dragging {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .child(overlay_backdrop_layer(
                &appearance,
                pill_radius,
                wallpaper.as_ref(),
                hwnd,
                dpi_scale,
                (2.0, 2.0),
                0.84,
            ));

        if let Some(sheen) = glass_specular_sheen(&appearance) {
            pill = pill.child(sheen);
        }
        let pill_shadows = layered_glass_shadow(&appearance, GlassElevation::Toolbar);
        if !pill_shadows.is_empty() {
            pill = pill.shadow(pill_shadows);
        }

        let pill = pill
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, _cx| {
                    this.begin_drag(hwnd, current_cursor_screen_pos(event.position, window));
                }),
            )
            .child(grip)
            .child(logo_btn)
            .child(lang_btn)
            .child(mic_btn);

        let is_wallpaper_mode = appearance.backdrop_mode == BackdropMode::Wallpaper;
        let mut container = div()
            .id("floating-topbar")
            .size_full()
            .p(px(2.0))
            .flex()
            .flex_col()
            .items_start()
            .gap_1()
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                if !this.dragging {
                    return;
                }
                if event.pressed_button != Some(MouseButton::Left) || !is_left_mouse_button_down() {
                    this.finish_drag(cx);
                    return;
                }
                let current = current_cursor_screen_pos(event.position, window);
                if let Some(cur) = current {
                    if !this.drag_moved {
                        if let Some(start) = this.drag_start_cursor {
                            if (cur.0 - start.0).abs() < 3 && (cur.1 - start.1).abs() < 3 {
                                return;
                            }
                        }
                        this.drag_moved = true;
                        cx.notify();
                    }
                    if let Some(prev) = this.drag_last_cursor {
                        let dx = cur.0.saturating_sub(prev.0);
                        let dy = cur.1.saturating_sub(prev.1);
                        this.drag_last_cursor = Some(cur);
                        if dx != 0 || dy != 0 {
                            this.store.update(cx, |s, cx| s.move_topbar_by(dx, dy, cx));
                            if is_wallpaper_mode {
                                cx.notify();
                            }
                        }
                    } else {
                        this.drag_last_cursor = Some(cur);
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _event: &MouseUpEvent, _window, cx| {
                    this.finish_drag(cx);
                }),
            )
            .child(pill);

        if self.mic_menu_open {
            container = container.child(
                self.render_mic_menu(
                    is_bangla,
                    &active_provider_id,
                    &appearance,
                    wallpaper.as_ref(),
                    hwnd,
                    dpi_scale,
                    cx,
                )
                .with_animation(
                    "topbar-mic-pop",
                    appearance.motion.popover_animation(),
                    |el, t| el.opacity(0.25 + 0.75 * t).mt(px((1.0 - t) * 4.0)),
                ),
            );
        } else if self.menu_open {
            container = container.child(
                self.render_dropdown_menu(
                    active_layout_id,
                    active_layout_name,
                    osk_visible,
                    &appearance,
                    wallpaper.as_ref(),
                    hwnd,
                    dpi_scale,
                    cx,
                )
                .with_animation(
                    "topbar-menu-pop",
                    appearance.motion.popover_animation(),
                    |el, t| el.opacity(0.25 + 0.75 * t).mt(px((1.0 - t) * 4.0)),
                ),
            );
        }

        container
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
fn resize_topbar_hwnd_keeping_anchor(hwnd: isize, logical_width: i32, logical_height: i32) {
    let Some((left, top, _, _)) = arun_hook::window::get_window_rect(hwnd) else {
        return;
    };
    let dpi = arun_hook::caret::window_dpi(hwnd);
    let (pw, ph) =
        arun_hook::CaretPosition::logical_size_to_physical(logical_width, logical_height, dpi);
    let (clamped_x, clamped_y) =
        if let Some(work_area) = arun_hook::monitor_work_area_for_point(left, top) {
            arun_hook::window::clamp_overlay_to_work_area(left, top, pw, ph, work_area)
        } else {
            (left, top)
        };
    arun_hook::window::set_overlay_bounds_no_activate(hwnd, clamped_x, clamped_y, pw, ph, true);
}

#[cfg(not(windows))]
fn resize_topbar_hwnd_keeping_anchor(_hwnd: isize, _logical_width: i32, _logical_height: i32) {}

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
