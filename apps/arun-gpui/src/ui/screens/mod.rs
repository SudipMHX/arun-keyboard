//! Settings Studio root shell (`MainStudioView`) and lazy-instantiated screen entities.

pub mod about;
pub mod appearance;
pub mod dashboard;
pub mod dictionary;
pub mod general;
pub mod layouts;
pub mod phonetic;
pub mod prediction;
pub mod shortcuts;
pub mod tools;
pub mod voice;

use arun_core::{InputMethodMode, TypingLanguage, WindowKind};
use arun_runtime::services::list_layouts;
use arun_runtime::LayoutSummary;
use gpui::{
    div, prelude::*, px, AnyElement, Context, CursorStyle, Entity, FontWeight, Hsla, MouseButton,
    Role, ScrollHandle, SharedString, Subscription, Window, WindowControlArea,
};

use crate::app_bridge::{ArunStore, StudioTab};
use crate::ui::components::{
    arun_button, arun_logo_element, badge, bangla_font, feedback_banner, glass_panel,
    glass_sidebar, glass_toolbar, vector_icon, BadgeTone, ButtonVariant, GlassToolbar, ICON_CLOSE,
    ICON_MINIMIZE,
};
use crate::ui::themes::{resolve_window_appearance, theme_display_name, ResolvedAppearance};

use about::AboutScreen;
use appearance::AppearanceScreen;
use dashboard::DashboardScreen;
use dictionary::DictionaryScreen;
use general::GeneralScreen;
use layouts::LayoutsScreen;
use phonetic::PhoneticScreen;
use prediction::PredictionScreen;
use shortcuts::ShortcutsScreen;
use tools::ToolsScreen;
use voice::VoiceScreen;

/// Main Settings Studio shell with top header, 240px sidebar navigation, and lazy active screen.
pub struct MainStudioView {
    store: Entity<ArunStore>,
    _store_subscription: Subscription,
    cached_layouts: Vec<LayoutSummary>,
    content_scroll: ScrollHandle,
    sidebar_scroll: ScrollHandle,
    dashboard: Option<Entity<DashboardScreen>>,
    general: Option<Entity<GeneralScreen>>,
    phonetic: Option<Entity<PhoneticScreen>>,
    layouts: Option<Entity<LayoutsScreen>>,
    prediction: Option<Entity<PredictionScreen>>,
    voice: Option<Entity<VoiceScreen>>,
    appearance: Option<Entity<AppearanceScreen>>,
    shortcuts: Option<Entity<ShortcutsScreen>>,
    dictionary: Option<Entity<DictionaryScreen>>,
    tools: Option<Entity<ToolsScreen>>,
    about: Option<Entity<AboutScreen>>,
}

impl MainStudioView {
    /// Creates a new [`MainStudioView`] observing `store` and lazily instantiating only the active tab.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (initial_tab, cached_layouts) = {
            let snap = store.read(cx);
            (snap.active_tab, list_layouts(&snap.state))
        };

        let subscription = cx.observe(&store, |this, store, cx| {
            let snap = store.read(cx);
            let active_tab = snap.active_tab;
            this.cached_layouts = list_layouts(&snap.state);
            this.ensure_active_screen(active_tab, cx);
            cx.notify();
        });

        let mut view = Self {
            store,
            _store_subscription: subscription,
            cached_layouts,
            content_scroll: ScrollHandle::new(),
            sidebar_scroll: ScrollHandle::new(),
            dashboard: None,
            general: None,
            phonetic: None,
            layouts: None,
            prediction: None,
            voice: None,
            appearance: None,
            shortcuts: None,
            dictionary: None,
            tools: None,
            about: None,
        };
        view.ensure_active_screen(initial_tab, cx);
        view
    }

    fn ensure_active_screen(&mut self, tab: StudioTab, cx: &mut Context<Self>) {
        let store = self.store.clone();
        match tab {
            StudioTab::Dashboard => {
                self.dashboard
                    .get_or_insert_with(|| cx.new(|cx| DashboardScreen::new(store, cx)));
            }
            StudioTab::General => {
                self.general
                    .get_or_insert_with(|| cx.new(|cx| GeneralScreen::new(store, cx)));
            }
            StudioTab::Phonetic => {
                self.phonetic
                    .get_or_insert_with(|| cx.new(|cx| PhoneticScreen::new(store, cx)));
            }
            StudioTab::Layouts => {
                self.layouts
                    .get_or_insert_with(|| cx.new(|cx| LayoutsScreen::new(store, cx)));
            }
            StudioTab::Prediction => {
                self.prediction
                    .get_or_insert_with(|| cx.new(|cx| PredictionScreen::new(store, cx)));
            }
            StudioTab::Voice => {
                self.voice
                    .get_or_insert_with(|| cx.new(|cx| VoiceScreen::new(store, cx)));
            }
            StudioTab::Appearance => {
                self.appearance
                    .get_or_insert_with(|| cx.new(|cx| AppearanceScreen::new(store, cx)));
            }
            StudioTab::Shortcuts => {
                self.shortcuts
                    .get_or_insert_with(|| cx.new(|cx| ShortcutsScreen::new(store, cx)));
            }
            StudioTab::Dictionary => {
                self.dictionary
                    .get_or_insert_with(|| cx.new(|cx| DictionaryScreen::new(store, cx)));
            }
            StudioTab::Tools => {
                self.tools
                    .get_or_insert_with(|| cx.new(|cx| ToolsScreen::new(store, cx)));
            }
            StudioTab::About => {
                self.about
                    .get_or_insert_with(|| cx.new(|cx| AboutScreen::new(store, cx)));
            }
        }
    }

    fn render_active_screen(&mut self, tab: StudioTab, cx: &mut Context<Self>) -> AnyElement {
        let store = self.store.clone();
        match tab {
            StudioTab::Dashboard => self
                .dashboard
                .get_or_insert_with(|| cx.new(|cx| DashboardScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::General => self
                .general
                .get_or_insert_with(|| cx.new(|cx| GeneralScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::Phonetic => self
                .phonetic
                .get_or_insert_with(|| cx.new(|cx| PhoneticScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::Layouts => self
                .layouts
                .get_or_insert_with(|| cx.new(|cx| LayoutsScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::Prediction => self
                .prediction
                .get_or_insert_with(|| cx.new(|cx| PredictionScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::Voice => self
                .voice
                .get_or_insert_with(|| cx.new(|cx| VoiceScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::Appearance => self
                .appearance
                .get_or_insert_with(|| cx.new(|cx| AppearanceScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::Shortcuts => self
                .shortcuts
                .get_or_insert_with(|| cx.new(|cx| ShortcutsScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::Dictionary => self
                .dictionary
                .get_or_insert_with(|| cx.new(|cx| DictionaryScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::Tools => self
                .tools
                .get_or_insert_with(|| cx.new(|cx| ToolsScreen::new(store, cx)))
                .clone()
                .into_any_element(),
            StudioTab::About => self
                .about
                .get_or_insert_with(|| cx.new(|cx| AboutScreen::new(store, cx)))
                .clone()
                .into_any_element(),
        }
    }

    fn cycle_input_mode(&mut self, cx: &mut Context<Self>) {
        if self.cached_layouts.is_empty() {
            return;
        }
        let current_id = {
            let snap = self.store.read(cx);
            match &snap.typing_status.input_mode {
                InputMethodMode::Phonetic => "avrophonetic".to_string(),
                InputMethodMode::FixedLayout { id } => id.clone(),
            }
        };
        let current_idx = self
            .cached_layouts
            .iter()
            .position(|l| l.id == current_id)
            .unwrap_or(0);
        let next = &self.cached_layouts[(current_idx + 1) % self.cached_layouts.len()];
        let next_mode = if next.is_phonetic || next.id == "avrophonetic" {
            InputMethodMode::Phonetic
        } else {
            InputMethodMode::FixedLayout {
                id: next.id.clone(),
            }
        };
        let next_name = next.name.clone();
        self.store.update(cx, |s, cx| {
            s.set_input_mode(next_mode, cx);
            s.set_feedback(true, format!("Input mode switched to {next_name}."), cx);
        });
    }

    fn render_custom_titlebar(
        &self,
        active_tab: StudioTab,
        appearance: &ResolvedAppearance,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = &appearance.palette;
        let hover_bg = p.hover;
        let danger_bg = p.danger_bg;
        let danger_fg = p.danger;
        let icon_muted = p.text_secondary;
        let store_close = self.store.clone();

        let drag_region = div()
            .id("studio-titlebar-drag")
            .window_control_area(WindowControlArea::Drag)
            .flex()
            .items_center()
            .gap_2p5()
            .flex_1()
            .min_w_0()
            .h_full()
            .px_3p5()
            .child(arun_logo_element(18.0))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.text_primary)
                    .child("Arun"),
            )
            .child(div().text_xs().text_color(p.text_muted).child("·"))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text_secondary)
                    .truncate()
                    .child(SharedString::from(active_tab.label())),
            );

        let min_btn = div()
            .id("studio-window-minimize")
            .role(Role::Button)
            .aria_label("Minimize window")
            .flex()
            .items_center()
            .justify_center()
            .w(px(40.0))
            .h_full()
            .cursor(CursorStyle::PointingHand)
            .hover(move |s| s.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(|_, window, _cx| {
                window.minimize_window();
            })
            .child(vector_icon(ICON_MINIMIZE, 12.0, icon_muted));

        let close_btn = div()
            .id("studio-window-close")
            .role(Role::Button)
            .aria_label("Hide window to tray")
            .flex()
            .items_center()
            .justify_center()
            .w(px(42.0))
            .h_full()
            .cursor(CursorStyle::PointingHand)
            .hover(move |s| s.bg(danger_bg).text_color(danger_fg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(move |_, _window, cx| {
                store_close.read(cx).hide_main_window();
            })
            .child(vector_icon(ICON_CLOSE, 12.0, icon_muted));

        GlassToolbar::titlebar(appearance)
            .child(drag_region)
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .flex_shrink_0()
                    .child(min_btn)
                    .child(close_btn),
            )
    }

    fn render_header(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let snap = self.store.read(cx);
        let app_info = snap.state.app_info();
        let typing_status = &snap.typing_status;
        let is_bangla = typing_status.language == TypingLanguage::Bangla;
        let active_mode_label = format_input_mode_label(&typing_status.input_mode);
        let p = &appearance.palette;
        let store_lang = self.store.clone();

        let brand_badge = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(44.0))
            .rounded(px(appearance.radius_md_px().max(8.0)))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .child(arun_logo_element(32.0));

        let title_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2p5()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.text_primary)
                    .child(SharedString::from(app_info.name)),
            )
            .child(badge("GPUI Native", BadgeTone::Success, appearance));

        let subtitle = div()
            .text_xs()
            .text_color(p.text_muted)
            .child(SharedString::from(format!(
                "Bangla Typing, Reimagined — v{} ({})",
                app_info.version, app_info.platform
            )));

        let left = div()
            .flex()
            .items_center()
            .gap_3p5()
            .min_w_0()
            .child(brand_badge)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .min_w_0()
                    .child(title_row)
                    .child(subtitle),
            );

        let mode_cycle_btn = arun_button(
            "studio-header-input-mode",
            format!("Input Mode: {active_mode_label} ↻"),
            ButtonVariant::Secondary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                this.cycle_input_mode(cx);
            }),
        );

        let lang_variant = if is_bangla {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        };
        let lang_btn = div()
            .id("studio-header-lang-toggle")
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "Toggle typing language, currently {:?}",
                typing_status.language
            )))
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .py_2()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if is_bangla {
                Hsla::transparent_black()
            } else {
                p.border
            })
            .bg(if is_bangla { p.accent } else { p.solid })
            .text_color(if is_bangla {
                p.pill_text
            } else {
                p.text_primary
            })
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .hover({
                let hover_bg = if is_bangla {
                    p.accent.alpha(0.90)
                } else {
                    p.hover
                };
                move |s| s.bg(hover_bg)
            })
            .on_click(move |_, _, cx| {
                store_lang.update(cx, |s, cx| {
                    s.toggle_language(cx);
                });
            })
            .child(
                div()
                    .font(bangla_font(appearance, FontWeight::BOLD))
                    .child("বাংলা"),
            )
            .child(div().opacity(0.6).child("/"))
            .child("EN")
            .child(
                div()
                    .px_1p5()
                    .py_0p5()
                    .rounded(px(4.0))
                    .bg(if is_bangla {
                        p.pill_text.alpha(0.20)
                    } else {
                        p.elevated
                    })
                    .text_size(px(11.0))
                    .font_weight(FontWeight::BOLD)
                    .child(if is_bangla { "BN" } else { "EN" }),
            );

        let _ = lang_variant;

        let right = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2p5()
            .child(mode_cycle_btn)
            .child(lang_btn);

        glass_toolbar(appearance)
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .px_5()
            .py_3p5()
            .child(left)
            .child(right)
    }

    fn render_sidebar(
        &self,
        active_tab: StudioTab,
        appearance: &ResolvedAppearance,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = &appearance.palette;
        let active_theme_name = theme_display_name(appearance.theme_id);

        let mut nav = div()
            .id("studio-sidebar-nav")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_1()
            .overflow_y_scroll()
            .track_scroll(&self.sidebar_scroll);

        for (idx, tab) in StudioTab::ALL.iter().copied().enumerate() {
            let is_active = tab == active_tab;
            let store = self.store.clone();
            let hover_bg = p.hover;
            let focus_ring = p.accent;

            let mut item = div()
                .id(("studio-nav-tab", idx))
                .role(Role::Tab)
                .aria_selected(is_active)
                .aria_label(SharedString::from(tab.label()))
                .focusable()
                .tab_stop(true)
                .cursor(CursorStyle::PointingHand)
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .px_3()
                .py_2()
                .rounded(px(appearance.radius_sm_px()))
                .text_xs()
                .font_weight(if is_active {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, _, cx| {
                    store.update(cx, |s, cx| {
                        s.set_active_tab(tab, cx);
                    });
                })
                .child(SharedString::from(tab.label()));

            if is_active {
                item = item.bg(p.accent).text_color(p.pill_text);
            } else {
                item = item
                    .bg(Hsla::transparent_black())
                    .text_color(p.text_primary)
                    .hover(move |s| s.bg(hover_bg));
            }

            nav = nav.child(item);
        }

        let footer = div()
            .mt_3()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .px_3()
            .py_2p5()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_secondary)
                    .child(SharedString::from(format!("Theme: {active_theme_name}"))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child("Arun Desktop"),
            );

        glass_sidebar(appearance)
            .w(px(240.0))
            .child(
                div()
                    .px_2p5()
                    .pt_1()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.text_muted)
                    .child("SETTINGS STUDIO"),
            )
            .child(nav)
            .child(footer)
    }
}

impl Render for MainStudioView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (appearance, active_tab, feedback) = {
            let snap = self.store.read(cx);
            let appearance = resolve_window_appearance(
                &snap.config.appearance,
                WindowKind::Main,
                snap.system_is_dark,
            );
            (appearance, snap.active_tab, snap.feedback.clone())
        };

        let titlebar = self.render_custom_titlebar(active_tab, &appearance, cx);
        let header = self.render_header(&appearance, cx);
        let sidebar = self.render_sidebar(active_tab, &appearance, cx);
        let screen_el = self.render_active_screen(active_tab, cx);

        let mut content_shell = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p_4()
            .pt_3()
            .gap_3p5()
            .child(header);

        if let Some((ok, msg)) = feedback {
            let store = self.store.clone();
            content_shell =
                content_shell.child(feedback_banner(!ok, &msg, &appearance, move |_, _, cx| {
                    store.update(cx, |s, cx| s.clear_feedback(cx));
                }));
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(appearance.window_wash)
            .text_color(appearance.palette.text_primary)
            .font_family(appearance.font_ui)
            .child(titlebar)
            .child(
                content_shell.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .gap_4()
                        .child(sidebar)
                        .child(
                            glass_panel(&appearance)
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .p_3p5()
                                .child(
                                    div()
                                        .id("studio-main-content")
                                        .flex_1()
                                        .min_w_0()
                                        .h_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&self.content_scroll)
                                        .pr_1()
                                        .child(screen_el),
                                ),
                        ),
                ),
            )
    }
}

/// Formats an [`InputMethodMode`] into a concise human-readable label.
pub(crate) fn format_input_mode_label(mode: &InputMethodMode) -> String {
    match mode {
        InputMethodMode::Phonetic => "Avro Phonetic".to_string(),
        InputMethodMode::FixedLayout { id } => match id.as_str() {
            "probhat" => "Probhat".to_string(),
            "national" => "National (Jatiya)".to_string(),
            "munir_optima" => "Munir Optima".to_string(),
            "avro_easy" => "Avro Easy".to_string(),
            "bornona" => "Bornona".to_string(),
            other => other.to_string(),
        },
    }
}

/// Formats byte counts cleanly (`0 B`, `~12 KB`, `~1.4 MB`).
pub(crate) fn format_memory_bytes(bytes: usize) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    if bytes < 1024 * 1024 {
        let kb = (bytes as f64 / 1024.0).round().max(1.0) as usize;
        return format!("~{kb} KB");
    }
    format!("~{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

/// Formats an integer with ASCII thousands separators for clean metric tiles.
pub(crate) fn format_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}
