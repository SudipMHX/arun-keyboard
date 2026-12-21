//! About, Developer & Avro Credits, Diagnostics, Keyboard Cheat Sheet, and Licenses screen.

use arun_core::WindowKind;
use arun_runtime::services::get_diagnostic_info;
use gpui::{
    div, prelude::*, px, Context, CursorStyle, Div, Entity, FontWeight, Render, Role, SharedString,
    Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{arun_card, arun_logo_element, badge, section_header, BadgeTone};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

fn format_thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

/// Non-numerical contributor acknowledgement entries honoring the original Avro Keyboard authors.
const AVRO_CREDITS: [(&str, &str); 4] = [
    ("Mehdi Hasan Khan", "Original Developer & Maintainer"),
    ("Jayed Ahsan Saad", "Core Contributor"),
    ("Rifat Nabi", "Core Contributor"),
    ("Muhammad Mominul Huque", "Core Contributor"),
];

/// About & Diagnostics screen displaying branding, developer/AI/project info, Avro credits,
/// storage diagnostics, shortcuts, and open-source licenses.
pub struct AboutScreen {
    store: Entity<ArunStore>,
    _store_subscription: Subscription,
}

impl AboutScreen {
    /// Creates a new [`AboutScreen`] subscribed to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&store, |_, _, cx| cx.notify());
        Self {
            store,
            _store_subscription: subscription,
        }
    }

    fn resolved_appearance(&self, cx: &Context<Self>) -> ResolvedAppearance {
        let s = self.store.read(cx);
        resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark)
    }

    fn render_info_row(
        &self,
        label: &'static str,
        value: impl Into<SharedString>,
        link_url: Option<&'static str>,
        appearance: &ResolvedAppearance,
    ) -> Div {
        let p = &appearance.palette;
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .min_w_0()
            .px_3()
            .py_2()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_muted)
                    .flex_shrink_0()
                    .child(label),
            );

        let value_str: SharedString = value.into();
        if let Some(url) = link_url {
            let accent = p.accent;
            let hover_bg = p.hover;
            row.child(
                div()
                    .id(SharedString::from(format!("about-link-{label}")))
                    .role(Role::Link)
                    .cursor(CursorStyle::PointingHand)
                    .min_w_0()
                    .px_1p5()
                    .py_0p5()
                    .rounded(px(appearance.radius_sm_px()))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(accent)
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(move |_, _window, cx| {
                        cx.open_url(url);
                    })
                    .child(value_str),
            )
        } else {
            row.child(
                div()
                    .min_w_0()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text_primary)
                    .child(value_str),
            )
        }
    }

    fn render_diag_row(
        &self,
        label: &'static str,
        value: impl Into<SharedString>,
        appearance: &ResolvedAppearance,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .px_3()
            .py_2()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(appearance.palette.border)
            .bg(appearance.palette.elevated)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(appearance.palette.text_muted)
                    .child(label),
            )
            .child(
                div()
                    .font_family(appearance.font_mono)
                    .text_xs()
                    .text_color(appearance.palette.text_primary)
                    .child(value.into()),
            )
    }
}

impl Render for AboutScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = self.resolved_appearance(cx);
        let p = &appearance.palette;
        let (app_info, shortcuts, diagnostics) = {
            let s = self.store.read(cx);
            (
                s.state.app_info(),
                s.config.shortcuts.clone(),
                get_diagnostic_info(&s.state),
            )
        };

        let root = div().flex().flex_col().gap_4().w_full();

        // Hero Card
        let hero_card = arun_card(&appearance).child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3p5()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .flex_shrink_0()
                                .size(px(52.0))
                                .rounded(px(appearance.radius_lg_px()))
                                .border_1()
                                .border_color(p.border)
                                .bg(p.elevated)
                                .child(arun_logo_element(38.0)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text_primary)
                                        .child(SharedString::from(app_info.name)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_secondary)
                                        .child(
                                            "Bangla Typing, Reimagined — Privacy-first Phonetic, Fixed-Layout, Next-Word Prediction & Voice Input for Windows",
                                        ),
                                ),
                        ),
                )
                .child(
                    div()
                        .px_3()
                        .py_1p5()
                        .rounded(px(appearance.radius_sm_px()))
                        .border_1()
                        .border_color(p.border)
                        .bg(p.elevated)
                        .font_family(appearance.font_mono)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_primary)
                        .child(format!("v{} · {}", diagnostics.version, diagnostics.platform)),
                ),
        );

        // Developer, AI Development & Project Cards
        let developer_card = arun_card(&appearance)
            .gap_3()
            .child(section_header(
                "Developer & Project",
                "Authorship, AI engineering, and public source repository",
                None,
                &appearance,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.render_info_row(
                        "Developer",
                        "Mahatab Hossen Sudip",
                        None,
                        &appearance,
                    ))
                    .child(self.render_info_row(
                        "Email",
                        "sudipmhx@gmail.com",
                        Some("mailto:sudipmhx@gmail.com"),
                        &appearance,
                    ))
                    .child(self.render_info_row(
                        "GitHub",
                        "https://github.com/SudipMHX",
                        Some("https://github.com/SudipMHX"),
                        &appearance,
                    ))
                    .child(self.render_info_row(
                        "AI Development · AI Agent",
                        "Gemini Hydrogen",
                        None,
                        &appearance,
                    ))
                    .child(self.render_info_row(
                        "GitHub Repository",
                        "https://github.com/SudipMHX/arun-keyboard",
                        Some("https://github.com/SudipMHX/arun-keyboard"),
                        &appearance,
                    )),
            );

        // Avro Keyboard Credits Card (respectful, contribution-based role titles, no numeric ranks)
        let mut credits_rows = div().flex().flex_col().gap_2();
        for (name, role_title) in AVRO_CREDITS {
            credits_rows = credits_rows.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .min_w_0()
                    .px_3()
                    .py_2()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.elevated)
                    .child(
                        div()
                            .min_w_0()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text_primary)
                            .child(name),
                    )
                    .child(badge(role_title, BadgeTone::Neutral, &appearance)),
            );
        }

        let avro_credits_card = arun_card(&appearance)
            .gap_3()
            .child(section_header(
                "Avro Keyboard Credits",
                "Gratefully acknowledging the contributors behind the original OmicronLab Avro Keyboard",
                Some((SharedString::from("Open Source Heritage"), BadgeTone::Accent)),
                &appearance,
            ))
            .child(credits_rows);

        let credits_grid = div()
            .grid()
            .grid_cols(2)
            .gap_4()
            .w_full()
            .child(developer_card)
            .child(avro_credits_card);

        // Diagnostics & Local Storage Paths Card
        let learning_db = diagnostics
            .learning_db_path
            .unwrap_or_else(|| "In-memory / Not configured".to_string());
        let personal_dict = diagnostics
            .personal_dict_path
            .unwrap_or_else(|| "Not configured".to_string());

        let diagnostics_card = arun_card(&appearance)
            .gap_3()
            .min_w_0()
            .child(section_header(
                "Diagnostics & Local Storage Paths",
                "All personal learning and configuration data stay 100% local",
                Some((SharedString::from("100% Local"), BadgeTone::Success)),
                &appearance,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.render_diag_row(
                        "Config File",
                        diagnostics.config_path,
                        &appearance,
                    ))
                    .child(self.render_diag_row(
                        "Learning SQLite Database",
                        learning_db,
                        &appearance,
                    ))
                    .child(self.render_diag_row("Personal Dictionary", personal_dict, &appearance))
                    .child(self.render_diag_row(
                        "Custom Layouts Directory",
                        diagnostics.layouts_dir,
                        &appearance,
                    ))
                    .child(self.render_diag_row(
                        "Voice Models Directory",
                        diagnostics.models_dir,
                        &appearance,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .rounded(px(appearance.radius_sm_px()))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.elevated)
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_muted)
                                    .child("Loaded Bangla Dictionary Words"),
                            )
                            .child(badge(
                                format_thousands(diagnostics.dictionary_word_count),
                                BadgeTone::Accent,
                                &appearance,
                            )),
                    ),
            );

        // Keyboard Shortcuts Cheat Sheet Card
        let shortcut_items: [(&str, String); 6] = [
            ("Toggle বাংলা / English", shortcuts.toggle_language),
            (
                "Toggle Unicode / Bijoy ANSI",
                shortcuts.toggle_output_encoding,
            ),
            ("Voice Typing Pill", shortcuts.voice_typing),
            (
                "On-Screen Keyboard (Avro Mouse)",
                shortcuts.on_screen_keyboard,
            ),
            (
                "Cycle Candidates / Accept Prediction",
                "↑ / ↓ / Tab".to_string(),
            ),
            (
                "Commit / Dismiss Candidate",
                "Space / Enter / Esc".to_string(),
            ),
        ];

        let mut shortcut_list = div().flex().flex_col().gap_1p5();
        for (label, binding) in shortcut_items {
            shortcut_list = shortcut_list.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.elevated)
                    .child(div().text_xs().text_color(p.text_secondary).child(label))
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(px(appearance.radius_sm_px()))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.solid)
                            .font_family(appearance.font_mono)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child(SharedString::from(binding)),
                    ),
            );
        }

        let shortcuts_card = arun_card(&appearance)
            .gap_3()
            .child(section_header(
                "Keyboard Shortcuts Cheat Sheet",
                "Active global hotkeys and inline candidate navigation",
                None,
                &appearance,
            ))
            .child(shortcut_list);

        // Open-Source Attribution & Licenses Card
        let licenses_card = arun_card(&appearance)
            .gap_3()
            .child(section_header(
                "Open-Source Attribution & Licenses",
                "Permissive and copyleft open-source components powering Arun",
                None,
                &appearance,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_2()
                            .child(badge("MPL 2.0", BadgeTone::Accent, &appearance))
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child(
                                        "Arun core IME, Rust transliteration & Avro-compatible rules/layouts inspired by OmicronLab Avro Keyboard.",
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_2()
                            .child(badge("OFL 1.0", BadgeTone::Neutral, &appearance))
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child(
                                        "Kalpurush, Noto Sans Bengali, and open Bangla typographic font families.",
                                    ),
                            ),
                    ),
            );

        let right_col = div()
            .flex()
            .flex_col()
            .gap_4()
            .min_w_0()
            .child(shortcuts_card)
            .child(licenses_card);

        let main_grid = div()
            .grid()
            .grid_cols(2)
            .gap_4()
            .w_full()
            .child(diagnostics_card)
            .child(right_col);

        root.child(hero_card).child(credits_grid).child(main_grid)
    }
}
