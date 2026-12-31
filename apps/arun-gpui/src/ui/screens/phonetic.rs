//! Avro Phonetic configuration and live transliteration tester screen.

use arun_core::{CandidateItem, CandidateSource, PhoneticConfig};
use arun_runtime::services::preview_phonetic;
use gpui::{div, prelude::*, px, Context, Entity, FontWeight, SharedString, Subscription, Window};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_switch_row, badge, bangla_font, section_label, smooth_segment_row,
    ui_font_family, ArunTextInput, BadgeTone, ButtonVariant,
};
use crate::ui::screens::main_window_appearance;
use crate::ui::themes::ResolvedAppearance;

const PHONETIC_MODE_OPTIONS: [(&str, &str); 3] = [
    ("char-and-dict", "Char + Dictionary"),
    ("dictionary", "Dictionary Focus"),
    ("only-char", "Only Phonetic"),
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
            (
                main_window_appearance(snap),
                preview_phonetic(&snap.state, "ami"),
            )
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
                (
                    main_window_appearance(snap),
                    preview_phonetic(&snap.state, &this.tester_text),
                )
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

    fn render_engine_section(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let phonetic = self.store.read(cx).config.phonetic.clone();

        let store_mode = self.store.clone();
        let mode_row = smooth_segment_row(
            "phonetic-mode",
            "Transliteration mode",
            "Balance dictionary ranking with strict phonetic rule conversion",
            &PHONETIC_MODE_OPTIONS,
            phonetic.mode.as_str(),
            false,
            appearance,
            move |value, _, cx| {
                let owned = value.to_string();
                Self::update_phonetic(&store_mode, cx, "Phonetic ranking mode updated.", |cfg| {
                    cfg.mode = owned;
                });
            },
        );

        let switches: [(&str, &str, &str, bool, &str); 7] = [
            (
                "phonetic-show-preview",
                "Show candidate preview window",
                "Display floating candidate popup near caret while composing",
                phonetic.show_preview_window,
                "Phonetic preview window preference updated.",
            ),
            (
                "phonetic-tab-browsing",
                "Tab candidate browsing",
                "Cycle phonetic candidates using the Tab key",
                phonetic.tab_browsing,
                "Tab candidate browsing updated.",
            ),
            (
                "phonetic-save-candidates",
                "Remember selected candidates",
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
                "Enable Jo + Nukta (য়) mapping",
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
                "Smart typographic quotes",
                "Convert straight quotes into directional quotation marks",
                phonetic.smart_quotes,
                "Smart quotes preference updated.",
            ),
        ];

        let mut col = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Avro Phonetic Engine", appearance))
            .child(mode_row)
            .child(section_label("Composition & Punctuation", appearance));

        for (idx, (id, label, desc, checked, feedback_msg)) in switches.into_iter().enumerate() {
            let store = self.store.clone();
            col = col.child(arun_switch_row(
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

        col
    }
}

impl Render for PhoneticScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = main_window_appearance(self.store.read(cx));
        let smooth = &appearance.smooth;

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
                .rounded(px(appearance.radius_capsule_px()))
                .bg(smooth.well)
                .p_3()
                .text_xs()
                .text_color(smooth.dim)
                .child("Enter Romanized text above to preview candidates.")
        } else {
            let mut row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .rounded(px(appearance.radius_capsule_px()))
                .bg(smooth.well)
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
                let mut chip = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(10.0))
                    .bg(if is_top {
                        smooth.accent_glow
                    } else {
                        smooth.card
                    })
                    .px_3()
                    .py_1p5()
                    .child(
                        div()
                            .font(bangla_font(&appearance, FontWeight::BOLD))
                            .text_base()
                            .text_color(smooth.text)
                            .child(SharedString::from(item.text.clone())),
                    )
                    .child(badge(source_label, BadgeTone::Neutral, &appearance));

                if is_top {
                    chip = chip.border_1().border_color(smooth.accent);
                }
                row = row.child(chip);
            }
            row
        };

        let mut tester_capsule = div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .rounded(px(appearance.radius_capsule_px()))
            .bg(smooth.card)
            .font_family(ui_font_family(&appearance))
            .p_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(smooth.text)
                            .child("Try transliteration"),
                    )
                    .child(chips_row),
            )
            .child(self.tester_input.clone())
            .child(results_box);

        if let Some(edge) = smooth.edge {
            tester_capsule = tester_capsule
                .border(px(f32::from(appearance.border_width_px.max(1))))
                .border_color(edge);
        }

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(self.render_engine_section(&appearance, cx))
            .child(section_label("Live Phonetic Tester", &appearance))
            .child(tester_capsule)
    }
}
