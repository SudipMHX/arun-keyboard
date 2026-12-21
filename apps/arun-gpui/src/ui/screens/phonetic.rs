//! Avro Phonetic Engine screen: ranking mode, 7 behavior switches, and live phonetic tester.

use arun_core::{CandidateItem, CandidateSource, PhoneticConfig, WindowKind};
use arun_runtime::services::preview_phonetic;
use gpui::{
    div, prelude::*, px, Context, CursorStyle, Entity, FontWeight, Role, SharedString,
    Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_card, arun_switch_row, badge, bangla_font, section_header, ArunTextInput,
    BadgeTone, ButtonVariant,
};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

const PHONETIC_MODES: [(&str, &str, &str); 3] = [
    (
        "char-and-dict",
        "Char + Dictionary",
        "Hybrid transliteration with Bangla dictionary & AutoCorrect ranking",
    ),
    (
        "dictionary",
        "Dictionary Focus",
        "Prioritize matched Bangla dictionary & AutoCorrect entries",
    ),
    (
        "only-char",
        "Only Phonetic",
        "Strict rule-based character transliteration without dictionary hints",
    ),
];

const TESTER_EXAMPLES: [&str; 4] = ["ami", "arun", "bangla", "bangladesh"];

/// Avro Phonetic configuration and live transliteration tester screen.
pub struct PhoneticScreen {
    store: Entity<ArunStore>,
    _subscription: Subscription,
    tester_input: Entity<ArunTextInput>,
    tester_text: String,
    candidates: Vec<CandidateItem>,
}

impl PhoneticScreen {
    /// Creates a new [`PhoneticScreen`] bound to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (appearance, initial_candidates) = {
            let snap = store.read(cx);
            let appearance = resolve_window_appearance(
                &snap.config.appearance,
                WindowKind::Main,
                snap.system_is_dark,
            );
            let candidates = preview_phonetic(&snap.state, "ami");
            (appearance, candidates)
        };

        let weak_self = cx.weak_entity();
        let tester_input = cx.new(|cx| {
            ArunTextInput::new(
                "Type Romanized Bangla (e.g. ami, bangla, arun)...",
                appearance,
                cx,
            )
            .with_monospace(true)
            .with_text("ami")
            .with_on_change(move |text, _window, cx| {
                let owned = text.to_string();
                let _ = weak_self.update(cx, |this, cx| {
                    this.on_tester_changed(owned, cx);
                });
            })
        });

        let subscription = cx.observe(&store, |this, store, cx| {
            let (appearance, candidates) = {
                let snap = store.read(cx);
                let appearance = resolve_window_appearance(
                    &snap.config.appearance,
                    WindowKind::Main,
                    snap.system_is_dark,
                );
                let candidates = preview_phonetic(&snap.state, &this.tester_text);
                (appearance, candidates)
            };
            this.candidates = candidates;
            this.tester_input.update(cx, |input, cx| {
                input.set_appearance(appearance, cx);
            });
            cx.notify();
        });

        Self {
            store,
            _subscription: subscription,
            tester_input,
            tester_text: "ami".to_string(),
            candidates: initial_candidates,
        }
    }

    fn on_tester_changed(&mut self, text: String, cx: &mut Context<Self>) {
        self.tester_text = text;
        let state = self.store.read(cx).state.clone();
        self.candidates = preview_phonetic(&state, &self.tester_text);
        cx.notify();
    }

    fn update_phonetic(
        store: &Entity<ArunStore>,
        cx: &mut gpui::App,
        label: &'static str,
        mutate: impl FnOnce(&mut PhoneticConfig),
    ) {
        store.update(cx, |s, cx| {
            let mut next = s.config.clone();
            mutate(&mut next.phonetic);
            if s.update_config(next, cx).is_ok() {
                s.set_feedback(true, label, cx);
            }
        });
    }

    fn render_engine_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let phonetic = self.store.read(cx).config.phonetic.clone();
        let p = &appearance.palette;

        let mut mode_cards = div().grid().grid_cols(3).gap_2p5();
        for (value, label, description) in PHONETIC_MODES {
            let selected = phonetic.mode == value;
            let store = self.store.clone();
            let hover_bg = p.hover;
            let focus_ring = p.accent;

            let mut card = div()
                .id(SharedString::from(format!("phonetic-mode-{value}")))
                .role(Role::RadioButton)
                .aria_selected(selected)
                .aria_label(label)
                .focusable()
                .tab_stop(true)
                .cursor(CursorStyle::PointingHand)
                .flex()
                .flex_col()
                .gap_1()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(if selected { p.border_strong } else { p.border })
                .bg(if selected { p.accent_soft } else { p.solid })
                .p_3()
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, _, cx| {
                    Self::update_phonetic(&store, cx, "Phonetic ranking mode updated.", |cfg| {
                        cfg.mode = value.to_string();
                    });
                })
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_primary)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(description),
                );

            if !selected {
                card = card.hover(move |s| s.bg(hover_bg));
            }
            mode_cards = mode_cards.child(card);
        }

        let mode_panel = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .p_4()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_primary)
                    .child("Phonetic Ranking Mode"),
            )
            .child(mode_cards);

        let switches: [(&str, &str, &str, bool, &str); 7] = [
            (
                "phonetic-show-preview",
                "Show Candidate Preview Window",
                "Display floating candidate popup near caret while composing",
                phonetic.show_preview_window,
                "Phonetic preview window preference updated.",
            ),
            (
                "phonetic-tab-browsing",
                "Tab Candidate Browsing",
                "Cycle phonetic candidates using the Tab key",
                phonetic.tab_browsing,
                "Tab candidate browsing updated.",
            ),
            (
                "phonetic-save-candidates",
                "Remember Selected Candidates",
                "Prioritize your previously chosen Bangla spellings",
                phonetic.save_candidates,
                "Candidate memory preference updated.",
            ),
            (
                "phonetic-autocorrect",
                "Enable AutoCorrect",
                "Automatically suggest curated Bangla words from AutoCorrect",
                phonetic.autocorrect_enabled,
                "AutoCorrect preference updated.",
            ),
            (
                "phonetic-jo-nukta",
                "Enable Jo + Nukta (য়) Mapping",
                "Map phonetic y/Y to য় when enabled",
                phonetic.enable_jo_nukta,
                "Jo + Nukta rule updated.",
            ),
            (
                "phonetic-pipe-to-dari",
                "Convert Pipe (|) to Dari (।)",
                "Type Bangla Dari (।) with standard period or pipe",
                phonetic.pipe_to_dot,
                "Pipe-to-Dari preference updated.",
            ),
            (
                "phonetic-smart-quotes",
                "Smart Typographic Quotes",
                "Convert straight quotes into directional quotation marks",
                phonetic.smart_quotes,
                "Smart quotes preference updated.",
            ),
        ];

        let mut switch_grid = div().grid().grid_cols(2).gap_3();
        for (idx, (id, label, desc, checked, feedback_msg)) in switches.into_iter().enumerate() {
            let store = self.store.clone();
            switch_grid = switch_grid.child(arun_switch_row(
                id,
                label,
                desc,
                checked,
                false,
                appearance,
                move |next_val, _, cx| {
                    Self::update_phonetic(&store, cx, feedback_msg, |cfg| match idx {
                        0 => cfg.show_preview_window = next_val,
                        1 => cfg.tab_browsing = next_val,
                        2 => cfg.save_candidates = next_val,
                        3 => cfg.autocorrect_enabled = next_val,
                        4 => cfg.enable_jo_nukta = next_val,
                        5 => cfg.pipe_to_dot = next_val,
                        _ => cfg.smart_quotes = next_val,
                    });
                },
            ));
        }

        arun_card(appearance)
            .gap_4()
            .child(section_header(
                "Avro Phonetic Engine",
                "Fine-tune English-to-Bangla transliteration, candidate window, and punctuation rules",
                None,
                appearance,
            ))
            .child(mode_panel)
            .child(switch_grid)
    }
}

impl Render for PhoneticScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = {
            let snap = self.store.read(cx);
            resolve_window_appearance(
                &snap.config.appearance,
                WindowKind::Main,
                snap.system_is_dark,
            )
        };

        let p = &appearance.palette;
        let mut chips_row = div().flex().flex_wrap().items_center().gap_1p5();
        for sample in TESTER_EXAMPLES {
            let is_current = self.tester_text.trim() == sample;
            chips_row = chips_row.child(arun_button(
                SharedString::from(format!("phonetic-sample-{sample}")),
                sample,
                if is_current {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                false,
                &appearance,
                cx.listener(move |this, _, _, cx| {
                    this.tester_input.update(cx, |input, cx| {
                        input.set_text(sample.to_string(), cx);
                    });
                    this.on_tester_changed(sample.to_string(), cx);
                }),
            ));
        }

        let results_box = if self.tester_text.trim().is_empty() || self.candidates.is_empty() {
            div()
                .flex()
                .items_center()
                .rounded(px(appearance.radius_md_px()))
                .border_1()
                .border_color(p.border)
                .bg(p.elevated)
                .p_3()
                .text_xs()
                .text_color(p.text_muted)
                .child("Enter Romanized text above to preview candidates.")
        } else {
            let mut row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .rounded(px(appearance.radius_md_px()))
                .border_1()
                .border_color(p.border)
                .bg(p.elevated)
                .p_3();

            for (idx, item) in self.candidates.iter().enumerate() {
                let is_top = idx == 0;
                let source_label = match item.source {
                    CandidateSource::Phonetic => "Phonetic",
                    CandidateSource::Dictionary => "Dictionary",
                    CandidateSource::AutoCorrect => "AutoCorrect",
                    CandidateSource::Prediction => "Prediction",
                    CandidateSource::Raw => "Raw",
                };
                row = row.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(appearance.radius_sm_px()))
                        .border_1()
                        .border_color(if is_top { p.border_strong } else { p.border })
                        .bg(if is_top { p.accent_soft } else { p.solid })
                        .px_3()
                        .py_1p5()
                        .child(
                            div()
                                .font(bangla_font(&appearance, FontWeight::BOLD))
                                .text_base()
                                .text_color(p.text_primary)
                                .child(SharedString::from(item.text.clone())),
                        )
                        .child(badge(source_label, BadgeTone::Neutral, &appearance)),
                );
            }
            row
        };

        let tester_card = arun_card(&appearance)
            .gap_3p5()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        div().flex_1().min_w(px(220.0)).child(section_header(
                            "Live Phonetic Tester",
                            "Test transliteration & dictionary candidates directly against the Rust engine",
                            None,
                            &appearance,
                        )),
                    )
                    .child(chips_row),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_secondary)
                            .child("Romanized Bangla Input"),
                    )
                    .child(self.tester_input.clone()),
            )
            .child(results_box);

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(self.render_engine_card(&appearance, cx))
            .child(tester_card)
    }
}
