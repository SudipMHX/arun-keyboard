//! About, Developer & Avro Credits, and Open-Source Licenses screen.

use arun_core::WindowKind;
use gpui::{
    div, prelude::*, px, Context, CursorStyle, Div, Entity, FontWeight, Render, Role, SharedString,
    Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{arun_card, arun_logo_element, badge, section_header, BadgeTone};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

/// Non-numerical contributor acknowledgement entries honoring the original Avro Keyboard authors.
const AVRO_CREDITS: [(&str, &str); 4] = [
    ("Mehdi Hasan Khan", "Original Developer & Maintainer"),
    ("Jayed Ahsan Saad", "Core Contributor"),
    ("Rifat Nabi", "Core Contributor"),
    ("Muhammad Mominul Huque", "Core Contributor"),
];

/// About screen displaying branding, developer/AI/project info, Avro credits, and open-source licenses.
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
}

impl Render for AboutScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = self.resolved_appearance(cx);
        let p = &appearance.palette;
        let app_info = self.store.read(cx).state.app_info();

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
                        .child(format!("v{} · {}", app_info.version, app_info.platform)),
                ),
        );

        // Developer, AI Development & Project Card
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
                    )
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_2()
                            .child(badge("MIT", BadgeTone::Neutral, &appearance))
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child(
                                        "Liquid Glass washes, specular highlights & Windows DWM backdrop design inspired by RustyFiles (gelenmedya/rustyfiles).",
                                    ),
                            ),
                    ),
            );

        root.child(hero_card)
            .child(credits_grid)
            .child(licenses_card)
    }
}
