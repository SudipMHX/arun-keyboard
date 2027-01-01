//! About, Developer & Avro Credits, and Open-Source Licenses screen.

use gpui::{
    div, prelude::*, px, Context, CursorStyle, Div, Entity, FontWeight, Render, Role, SharedString,
    Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_logo_element, badge, section_label, smooth_action_row, smooth_row, tabular_numerals,
    ui_font_family, BadgeTone, ButtonVariant,
};
use crate::ui::screens::{main_window_appearance, update_status_summary};
use crate::ui::themes::ResolvedAppearance;

/// Contributor acknowledgements honoring the original Avro Keyboard authors.
const AVRO_CREDITS: [(&str, &str); 4] = [
    ("Mehdi Hasan Khan", "Original Developer & Maintainer"),
    ("Jayed Ahsan Saad", "Core Contributor"),
    ("Rifat Nabi", "Core Contributor"),
    ("Muhammad Mominul Huque", "Core Contributor"),
];

/// About screen displaying branding, developer info, Avro credits, and open-source licenses.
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

    fn render_info_row(
        &self,
        label: &'static str,
        value: impl Into<SharedString>,
        link_url: Option<&'static str>,
        appearance: &ResolvedAppearance,
    ) -> Div {
        let value_str: SharedString = value.into();
        if let Some(url) = link_url {
            let accent = appearance.smooth.accent;
            let glow = appearance.smooth.glow;
            let link_el = div()
                .id(SharedString::from(format!("about-link-{label}")))
                .role(Role::Link)
                .cursor(CursorStyle::PointingHand)
                .px_2p5()
                .py_1()
                .rounded(px(appearance.radius_sm_px()))
                .bg(appearance.smooth.well)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(accent)
                .hover(move |s| s.bg(glow))
                .on_click(move |_, _window, cx| {
                    cx.open_url(url);
                })
                .child(value_str);
            smooth_row(label, "", link_el, appearance)
        } else {
            let text_el = div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(appearance.smooth.dim)
                .child(value_str);
            smooth_row(label, "", text_el, appearance)
        }
    }
}

impl Render for AboutScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (appearance, app_info, update_status) = {
            let snap = self.store.read(cx);
            (
                main_window_appearance(snap),
                snap.state.app_info(),
                snap.update_status.clone(),
            )
        };
        let smooth = &appearance.smooth;
        let (update_desc, update_btn_label, update_busy, update_available) =
            update_status_summary(&update_status);
        let store_check_upd = self.store.clone();

        let mut hero_capsule = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .rounded(px(appearance.radius_capsule_px()))
            .bg(smooth.card)
            .font_family(ui_font_family(&appearance))
            .p_4()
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
                            .size(px(48.0))
                            .rounded(px(appearance.radius_md_px().max(10.0)))
                            .bg(smooth.well)
                            .child(arun_logo_element(34.0)),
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
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(smooth.text)
                                    .child(SharedString::from(app_info.name)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(smooth.faint)
                                    .child(
                                        "Offline Bangla input engine with Avro phonetic, fixed layouts, local prediction, and voice typing for Windows.",
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(smooth.well)
                    .font_family(ui_font_family(&appearance))
                    .font_features(tabular_numerals())
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(smooth.text)
                    .child(format!("v{} · {}", app_info.version, app_info.platform)),
            );

        if let Some(edge) = smooth.edge {
            hero_capsule = hero_capsule
                .border(px(f32::from(appearance.border_width_px.max(1))))
                .border_color(edge);
        }

        let mut root = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(hero_capsule)
            .child(smooth_action_row(
                "about-check-updates",
                "Software updates",
                update_desc,
                update_btn_label,
                if update_available {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                update_busy,
                &appearance,
                move |_, _, cx| {
                    store_check_upd.update(cx, |s, cx| {
                        if update_available {
                            s.open_update_prompt(cx);
                        } else {
                            s.check_for_updates_now(cx);
                        }
                    });
                },
            ))
            .child(section_label("Developer & Project", &appearance))
            .child(self.render_info_row("Developer", "Mahatab Hossen Sudip", None, &appearance))
            .child(self.render_info_row(
                "Email",
                "sudipmhx@gmail.com",
                Some("mailto:sudipmhx@gmail.com"),
                &appearance,
            ))
            .child(self.render_info_row(
                "GitHub",
                "https://github.com/SudipMHX/arun-keyboard.git",
                Some("https://github.com/SudipMHX/arun-keyboard.git"),
                &appearance,
            ))
            .child(self.render_info_row(
                "AI Development · AI Agent",
                "Gemini Hydrogen",
                None,
                &appearance,
            ))
            .child(section_label("Avro Keyboard Credits", &appearance));

        for (name, role_title) in AVRO_CREDITS {
            root = root.child(smooth_row(
                name,
                "",
                badge(role_title, BadgeTone::Neutral, &appearance),
                &appearance,
            ));
        }

        root.child(section_label("Open-Source Licenses", &appearance))
            .child(smooth_row(
                "ARUN Core & Avro Heritage",
                "Bangla IME engine, phonetic parser, and layout ecosystem",
                badge("MPL 2.0", BadgeTone::Accent, &appearance),
                &appearance,
            ))
            .child(smooth_row(
                "Bangla Typefaces",
                "Kalpurush, Noto Sans Bengali, and open font families",
                badge("OFL 1.0", BadgeTone::Neutral, &appearance),
                &appearance,
            ))
            .child(smooth_row(
                "Glass & Compositor Heritage",
                "Smooth compositor palette/springs and Win32 DWM backdrop design",
                badge("GPL 3.0 / MIT", BadgeTone::Neutral, &appearance),
                &appearance,
            ))
    }
}
