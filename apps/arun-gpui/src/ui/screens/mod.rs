//! Smooth-inspired two-pane glass Settings Studio (`MainStudioView`), lazy screens, and search.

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
    div, img, linear_color_stop, linear_gradient, prelude::*, px, AnimationExt, AnyElement,
    Context, CursorStyle, Entity, FontWeight, Hsla, MouseButton, ObjectFit, Role, ScrollHandle,
    SharedString, SpringAnimation, Subscription, Window, WindowControlArea,
};

use crate::app_bridge::{ArunStore, StudioTab};
use crate::ui::components::{
    arun_logo_element, bangla_font, feedback_banner, section_label, smooth_row_interactive,
    ui_font_family, vector_icon, ArunTextInput, ICON_CHEVRON_RIGHT, ICON_CLOSE, ICON_MINIMIZE,
    ICON_NAV_ABOUT, ICON_NAV_APPEARANCE, ICON_NAV_DASHBOARD, ICON_NAV_DICTIONARY,
    ICON_NAV_GENERAL, ICON_NAV_LAYOUTS, ICON_NAV_PHONETIC, ICON_NAV_PREDICTION,
    ICON_NAV_SHORTCUTS, ICON_NAV_TOOLS, ICON_NAV_VOICE, ICON_SEARCH,
};
use crate::ui::themes::{
    resolve_window_appearance_with_look, BackdropMode, BorderStyle, ResolvedAppearance,
};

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

struct SettingSearchEntry {
    tab: StudioTab,
    section: &'static str,
    title: &'static str,
    keywords: &'static str,
}

const SETTINGS_SEARCH_INDEX: &[SettingSearchEntry] = &[
    SettingSearchEntry {
        tab: StudioTab::Dashboard,
        section: "Overview",
        title: "Quick typing status, active mode & live counters",
        keywords: "dashboard status language bangla english metrics typing stats",
    },
    SettingSearchEntry {
        tab: StudioTab::General,
        section: "Basics",
        title: "Default UI mode & start with Windows",
        keywords: "general autostart topbar tray startup check updates",
    },
    SettingSearchEntry {
        tab: StudioTab::Phonetic,
        section: "Phonetic Engine",
        title: "Vowel & Kar rules, hardware remap & autocorrect",
        keywords: "avro phonetic mode automatic vowel forming old style hardware",
    },
    SettingSearchEntry {
        tab: StudioTab::Layouts,
        section: "Fixed Layouts",
        title: "Switch Probhat, National, Munir Optima & custom layouts",
        keywords: "keyboard layout probhat national jatiya bijoy avrolayout import",
    },
    SettingSearchEntry {
        tab: StudioTab::Prediction,
        section: "Next-Word Prediction",
        title: "Suggestion count, learning toggle & privacy exclusions",
        keywords: "prediction suggest learn privacy excluded apps sqlite",
    },
    SettingSearchEntry {
        tab: StudioTab::Voice,
        section: "Voice Typing",
        title: "Whisper offline models, push-to-talk & cloud endpoint",
        keywords: "voice speech microphone whisper ggml language punctuation",
    },
    SettingSearchEntry {
        tab: StudioTab::Appearance,
        section: "Glass & Colors",
        title: "Theme, Live/Wallpaper/Solid backdrop, Tint & Accent",
        keywords: "appearance glass smooth dark light wallpaper tint accent border color",
    },
    SettingSearchEntry {
        tab: StudioTab::Appearance,
        section: "Motion & Fonts",
        title: "Springy vs Calm character, speed, UI font & Bangla font",
        keywords: "motion springy calm speed relaxed snappy font kalpurush segoe ui radius blur",
    },
    SettingSearchEntry {
        tab: StudioTab::Appearance,
        section: "Theme Gallery & Overrides",
        title: "13 modular themes & per-window visual customization",
        keywords: "liquid glass fluent brutalist cyberpunk retro preset export import",
    },
    SettingSearchEntry {
        tab: StudioTab::Shortcuts,
        section: "Shortcuts",
        title: "Global language, encoding, voice & on-screen keyboard hotkeys",
        keywords: "hotkey shortcut toggle f12 f11 voice osk bindings",
    },
    SettingSearchEntry {
        tab: StudioTab::Dictionary,
        section: "Personal Dictionary",
        title: "Custom Bangla words & local spelling checker",
        keywords: "dictionary spell check personal word list add remove",
    },
    SettingSearchEntry {
        tab: StudioTab::Tools,
        section: "Converters",
        title: "Unicode <-> Bijoy ANSI instant text converter",
        keywords: "tools convert unicode bijoy ansi copy clear",
    },
    SettingSearchEntry {
        tab: StudioTab::About,
        section: "Diagnostics & Maintenance",
        title: "Version, diagnostic paths & reset all settings",
        keywords: "about version diagnostics license credits reset defaults",
    },
];

/// Resolves the [`ResolvedAppearance`] for [`WindowKind::Main`] using current store look & wallpaper.
pub(crate) fn main_window_appearance(store: &ArunStore) -> ResolvedAppearance {
    resolve_window_appearance_with_look(
        &store.config.appearance,
        WindowKind::Main,
        &store.system_look,
        store.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
    )
}

fn tab_icon(tab: StudioTab) -> &'static [u8] {
    match tab {
        StudioTab::Dashboard => ICON_NAV_DASHBOARD,
        StudioTab::General => ICON_NAV_GENERAL,
        StudioTab::Phonetic => ICON_NAV_PHONETIC,
        StudioTab::Layouts => ICON_NAV_LAYOUTS,
        StudioTab::Prediction => ICON_NAV_PREDICTION,
        StudioTab::Voice => ICON_NAV_VOICE,
        StudioTab::Appearance => ICON_NAV_APPEARANCE,
        StudioTab::Shortcuts => ICON_NAV_SHORTCUTS,
        StudioTab::Dictionary => ICON_NAV_DICTIONARY,
        StudioTab::Tools => ICON_NAV_TOOLS,
        StudioTab::About => ICON_NAV_ABOUT,
    }
}

/// Unified two-pane Smooth glass Settings Studio shell with search and spring nav rail.
pub struct MainStudioView {
    store: Entity<ArunStore>,
    _store_subscription: Subscription,
    _search_subscription: Subscription,
    search_input: Entity<ArunTextInput>,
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
        let (initial_tab, cached_layouts, initial_appearance) = {
            let snap = store.read(cx);
            (
                snap.active_tab,
                list_layouts(&snap.state),
                main_window_appearance(snap),
            )
        };

        let search_input = cx.new(|cx| {
            ArunTextInput::new("Find a setting", initial_appearance, cx)
                .with_leading_icon(ICON_SEARCH)
        });

        let search_sub = cx.observe(&search_input, |_, _, cx| {
            cx.notify();
        });

        let subscription = cx.observe(&store, |this, store, cx| {
            let (active_tab, layouts, app) = {
                let snap = store.read(cx);
                (
                    snap.active_tab,
                    list_layouts(&snap.state),
                    main_window_appearance(snap),
                )
            };
            this.cached_layouts = layouts;
            this.search_input.update(cx, |inp, cx| inp.set_appearance(app, cx));
            this.ensure_active_screen(active_tab, cx);
            cx.notify();
        });

        let mut view = Self {
            store,
            _store_subscription: subscription,
            _search_subscription: search_sub,
            search_input,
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

    fn render_sidebar(
        &self,
        active_tab: StudioTab,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let smooth = &appearance.smooth;
        let is_bangla = self.store.read(cx).typing_status.language == TypingLanguage::Bangla;
        let active_idx = StudioTab::ALL
            .iter()
            .position(|t| *t == active_tab)
            .unwrap_or(0);
        let pill_radius = if appearance.border_radius_px == 0 {
            px(0.0)
        } else {
            px(9999.0)
        };

        let brand_row = div()
            .id("studio-sidebar-drag")
            .window_control_area(WindowControlArea::Drag)
            .flex()
            .items_center()
            .gap_2p5()
            .px_4()
            .pt_4()
            .pb_2p5()
            .cursor(CursorStyle::OpenHand)
            .child(arun_logo_element(22.0))
            .child(
                div()
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(smooth.text)
                    .child("ARUN"),
            )
            .child(
                div()
                    .size(px(6.0))
                    .rounded_full()
                    .bg(if is_bangla {
                        smooth.accent_fill
                    } else {
                        smooth.dim.alpha(0.45)
                    }),
            );

        let search_box = div()
            .px_3()
            .pb_2p5()
            .child(self.search_input.clone());

        let mut nav_list = div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .w_full();

        // Gliding accent outline ring matching Smooth settings rail.
        let ring_y = active_idx as f32 * 38.0;
        let selection_ring = div()
            .absolute()
            .left_0()
            .right_0()
            .h(px(36.0))
            .rounded(pill_radius)
            .bg(smooth.card)
            .border(px(1.5))
            .border_color(smooth.accent)
            .with_spring(
                "studio-nav-ring",
                SpringAnimation::new(appearance.motion.panel.to_gpui_config()).to(ring_y),
                move |el, y| el.top(px(y)),
            );
        nav_list = nav_list.child(selection_ring);

        for (idx, tab) in StudioTab::ALL.iter().copied().enumerate() {
            let is_active = tab == active_tab;
            let store = self.store.clone();
            let search = self.search_input.clone();
            let glow_bg = smooth.glow;
            let focus_ring = smooth.accent;
            let icon_color = if is_active { smooth.accent } else { smooth.dim };
            let text_color = if is_active { smooth.text } else { smooth.dim };

            let mut item = div()
                .id(("studio-nav-tab", idx))
                .role(Role::Tab)
                .aria_selected(is_active)
                .aria_label(SharedString::from(tab.label()))
                .focusable()
                .tab_stop(true)
                .cursor(CursorStyle::PointingHand)
                .relative()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .h(px(36.0))
                .px_3()
                .rounded(pill_radius)
                .bg(Hsla::transparent_black())
                .text_size(px(13.0))
                .font_weight(if is_active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(text_color)
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, _, cx| {
                    search.update(cx, |inp, cx| inp.set_text(String::new(), cx));
                    store.update(cx, |s, cx| {
                        s.set_active_tab(tab, cx);
                    });
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .min_w_0()
                        .child(vector_icon(tab_icon(tab), 15.0, icon_color))
                        .child(SharedString::from(tab.label())),
                );

            if !is_active {
                let text_hover = smooth.text;
                item = item.hover(move |s| s.bg(glow_bg).text_color(text_hover));
            }

            if tab == StudioTab::About {
                item = item.child(
                    div()
                        .size(px(6.0))
                        .rounded_full()
                        .bg(smooth.accent_fill)
                        .flex_shrink_0(),
                );
            }

            nav_list = nav_list.child(item);
        }

        let nav_scroll = div()
            .id("studio-sidebar-nav")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px_2p5()
            .pb_3()
            .overflow_y_scroll()
            .track_scroll(&self.sidebar_scroll)
            .child(nav_list);

        div()
            .flex()
            .flex_col()
            .w(px(216.0))
            .h_full()
            .flex_shrink_0()
            .font_family(ui_font_family(appearance))
            .child(brand_row)
            .child(search_box)
            .child(nav_scroll)
    }

    fn render_right_header(
        &self,
        title: &str,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let snap = self.store.read(cx);
        let typing_status = &snap.typing_status;
        let is_bangla = typing_status.language == TypingLanguage::Bangla;
        let active_mode_label = format_input_mode_label(&typing_status.input_mode);
        let smooth = &appearance.smooth;
        let p = &appearance.palette;
        let store_lang = self.store.clone();
        let store_close = self.store.clone();
        let glow_bg = smooth.glow;
        let hover_text = smooth.text;
        let danger_bg = p.danger_bg;
        let danger_fg = p.danger;
        let pill_radius = if appearance.border_radius_px == 0 {
            px(0.0)
        } else {
            px(9999.0)
        };

        let title_drag = div()
            .id("studio-header-drag")
            .window_control_area(WindowControlArea::Drag)
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .h_full()
            .cursor(CursorStyle::OpenHand)
            .child(
                div()
                    .text_size(px(20.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(smooth.text)
                    .child(SharedString::from(title.to_string())),
            );

        let mode_pill = div()
            .id("studio-header-input-mode")
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "Cycle input mode, active {active_mode_label}"
            )))
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .px_3()
            .py_1()
            .rounded(pill_radius)
            .bg(smooth.well)
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(smooth.dim)
            .hover({
                let bg = smooth.card_hover;
                let fg = smooth.text;
                move |s| s.bg(bg).text_color(fg)
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.cycle_input_mode(cx);
            }))
            .child(SharedString::from(active_mode_label));

        let lang_pill = div()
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
            .gap_1p5()
            .px_3()
            .py_1()
            .rounded(pill_radius)
            .bg(if is_bangla {
                smooth.accent_fill
            } else {
                smooth.well
            })
            .text_color(if is_bangla {
                smooth.on_accent
            } else {
                smooth.text
            })
            .text_size(px(11.5))
            .font_weight(FontWeight::SEMIBOLD)
            .hover(|s| s.opacity(0.92))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(move |_, _, cx| {
                store_lang.update(cx, |s, cx| {
                    s.toggle_language(cx);
                });
            })
            .child(
                div()
                    .font(bangla_font(appearance, FontWeight::BOLD))
                    .child(if is_bangla { "বাংলা" } else { "EN" }),
            );

        let min_btn = div()
            .id("studio-window-minimize")
            .role(Role::Button)
            .aria_label("Minimize window")
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .rounded(pill_radius)
            .cursor(CursorStyle::PointingHand)
            .hover(move |s| s.bg(glow_bg).text_color(hover_text))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(|_, window, _cx| {
                window.minimize_window();
            })
            .child(vector_icon(ICON_MINIMIZE, 12.0, smooth.dim));

        let close_btn = div()
            .id("studio-window-close")
            .role(Role::Button)
            .aria_label("Hide window to tray")
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .rounded(pill_radius)
            .cursor(CursorStyle::PointingHand)
            .hover(move |s| s.bg(danger_bg).text_color(danger_fg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(move |_, _window, cx| {
                store_close.read(cx).hide_main_window();
            })
            .child(vector_icon(ICON_CLOSE, 12.0, smooth.dim));

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .h(px(58.0))
            .px_7()
            .child(title_drag)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(mode_pill)
                    .child(lang_pill)
                    .child(min_btn)
                    .child(close_btn),
            )
    }

    fn render_search_results(
        &self,
        query: &str,
        appearance: &ResolvedAppearance,
    ) -> AnyElement {
        let q = query.trim().to_ascii_lowercase();
        let matches: Vec<&SettingSearchEntry> = SETTINGS_SEARCH_INDEX
            .iter()
            .filter(|entry| {
                entry.title.to_ascii_lowercase().contains(&q)
                    || entry.section.to_ascii_lowercase().contains(&q)
                    || entry.tab.label().to_ascii_lowercase().contains(&q)
                    || entry.keywords.contains(&q)
            })
            .collect();

        let mut col = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .w_full()
            .child(section_label(
                format!("Matches for \"{}\"", query.trim()),
                appearance,
            ));

        if matches.is_empty() {
            return col
                .child(
                    div()
                        .rounded(px(appearance.radius_capsule_px()))
                        .bg(appearance.smooth.card)
                        .p_5()
                        .text_size(px(13.0))
                        .text_color(appearance.smooth.dim)
                        .child("No settings matched your query. Try \"glass\", \"accent\", \"voice\", or \"phonetic\"."),
                )
                .into_any_element();
        }

        for (idx, entry) in matches.into_iter().enumerate() {
            let store = self.store.clone();
            let search = self.search_input.clone();
            let tab = entry.tab;
            col = col.child(smooth_row_interactive(
                ("studio-search-result", idx),
                entry.title,
                format!("{} · {}", entry.tab.label(), entry.section),
                vector_icon(ICON_CHEVRON_RIGHT, 14.0, appearance.smooth.dim),
                false,
                appearance,
                move |_, _, cx| {
                    search.update(cx, |inp, cx| inp.set_text(String::new(), cx));
                    store.update(cx, |s, cx| s.set_active_tab(tab, cx));
                },
            ));
        }

        col.into_any_element()
    }
}

impl Render for MainStudioView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (appearance, active_tab, feedback, wallpaper) = {
            let snap = self.store.read(cx);
            (
                main_window_appearance(snap),
                snap.active_tab,
                snap.feedback.clone(),
                snap.wallpaper.clone(),
            )
        };
        let search_query = self.search_input.read(cx).text().trim().to_string();
        let searching = !search_query.is_empty();
        let smooth = &appearance.smooth;

        let header = self.render_right_header(
            if searching {
                "Find a setting"
            } else {
                active_tab.label()
            },
            &appearance,
            cx,
        );
        let sidebar = self.render_sidebar(active_tab, &appearance, cx);
        let body_el = if searching {
            self.render_search_results(&search_query, &appearance)
        } else {
            let screen = self.render_active_screen(active_tab, cx);
            div()
                .w_full()
                .child(screen)
                .with_animation(
                    ("studio-tab-fade", active_tab as usize),
                    appearance.motion.content_in_animation(),
                    |el, t| el.opacity(0.25 + 0.75 * t).pt(px((1.0 - t) * 5.0)),
                )
                .into_any_element()
        };

        let mut right_col = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(header);

        if let Some((ok, msg)) = feedback {
            let store = self.store.clone();
            right_col = right_col.child(
                div().px_7().pb_2().child(feedback_banner(
                    !ok,
                    &msg,
                    &appearance,
                    move |_, _, cx| store.update(cx, |s, cx| s.clear_feedback(cx)),
                )),
            );
        }

        let scroll_area = div()
            .id("studio-main-content")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.content_scroll)
            .px_7()
            .pb_6()
            .child(body_el);

        right_col = right_col.child(scroll_area);

        let divider = div()
            .w(px(1.0))
            .my_4()
            .bg(smooth.edge.unwrap_or(smooth.line))
            .flex_shrink_0();

        let shell_foreground = div()
            .relative()
            .flex()
            .flex_row()
            .size_full()
            .child(sidebar)
            .child(divider)
            .child(right_col);

        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .text_color(smooth.text)
            .font_family(ui_font_family(&appearance));

        // Backdrop layering: Wallpaper (blurred bitmap + gradient wash), Live (DWM glass + gradient wash), or Solid.
        if appearance.backdrop_mode == BackdropMode::Wallpaper {
            if let Some(wp) = wallpaper {
                root = root
                    .bg(smooth.solid)
                    .child(
                        img(wp.render_image)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(smooth.tint_top, 0.0),
                                linear_color_stop(smooth.tint_bottom, 1.0),
                            )),
                    );
            } else {
                root = root.bg(smooth.solid);
            }
        } else if appearance.backdrop_mode == BackdropMode::Live
            && !appearance.low_performance_mode
            && !appearance.no_transparency_mode
        {
            root = root.bg(linear_gradient(
                180.0,
                linear_color_stop(smooth.tint_top, 0.0),
                linear_color_stop(smooth.tint_bottom, 1.0),
            ));
        } else {
            root = root.bg(smooth.solid);
        }

        if let Some(edge) = smooth.edge {
            root = root.border_1().border_color(edge);
        } else if appearance.border_style != BorderStyle::Off {
            root = root
                .border_1()
                .border_color(smooth.rim_top.alpha(0.30));
        }

        root.child(shell_foreground)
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
