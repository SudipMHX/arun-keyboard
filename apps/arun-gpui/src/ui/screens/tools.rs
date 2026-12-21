//! Unicode <-> Bijoy 2000 Converter & Offline Bangla Spell Checker screen.

use arun_core::WindowKind;
use arun_runtime::services::{
    add_personal_word, check_spelling, convert_bijoy_to_unicode, convert_unicode_to_bijoy,
};
use arun_runtime::SpellCheckReport;
use gpui::{
    div, prelude::*, px, ClipboardItem, Context, Div, Entity, FontWeight, Render, SharedString,
    Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_card, badge, bangla_font, section_header, ArunTextInput, BadgeTone,
    ButtonVariant,
};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConversionDirection {
    UnicodeToBijoy,
    BijoyToUnicode,
}

/// Bangla Tools screen with bidirectional Unicode <-> Bijoy converter and offline spell checker.
pub struct ToolsScreen {
    store: Entity<ArunStore>,
    direction: ConversionDirection,
    converter_input: Entity<ArunTextInput>,
    converter_output: String,
    copied: bool,
    spell_input: Entity<ArunTextInput>,
    spell_report: Option<SpellCheckReport>,
    spell_error: Option<String>,
    spell_status_note: Option<String>,
    _store_subscription: Subscription,
}

impl ToolsScreen {
    /// Creates a new [`ToolsScreen`] subscribed to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let resolved = {
            let s = store.read(cx);
            resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark)
        };

        let weak_for_conv = cx.weak_entity();
        let converter_input = cx.new(|cx| {
            ArunTextInput::new("Enter Unicode or Bijoy text…", resolved.clone(), cx)
                .with_multiline(true)
                .with_text("আমি বাংলায় গান গাই")
                .with_on_change(move |_val, _window, cx| {
                    let _ = weak_for_conv.update(cx, |this, cx| {
                        this.copied = false;
                        cx.notify();
                    });
                })
        });

        let weak_for_spell = cx.weak_entity();
        let spell_input = cx.new(|cx| {
            ArunTextInput::new("Enter Bangla text to spell check…", resolved.clone(), cx)
                .with_multiline(true)
                .with_text("আমি বাংলদেশ ভালোবাসি")
                .with_on_change(move |_val, _window, cx| {
                    let _ = weak_for_spell.update(cx, |this, cx| {
                        this.spell_error = None;
                        this.spell_status_note = None;
                        cx.notify();
                    });
                })
        });

        let subscription = cx.observe(&store, |this, store, cx| {
            this.sync_appearance(&store, cx);
            cx.notify();
        });

        Self {
            store,
            direction: ConversionDirection::UnicodeToBijoy,
            converter_input,
            converter_output: String::new(),
            copied: false,
            spell_input,
            spell_report: None,
            spell_error: None,
            spell_status_note: None,
            _store_subscription: subscription,
        }
    }

    fn resolved_appearance(&self, cx: &Context<Self>) -> ResolvedAppearance {
        let s = self.store.read(cx);
        resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark)
    }

    fn sync_appearance(&mut self, store: &Entity<ArunStore>, cx: &mut Context<Self>) {
        let resolved = {
            let s = store.read(cx);
            resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark)
        };
        self.converter_input
            .update(cx, |i, cx| i.set_appearance(resolved.clone(), cx));
        self.spell_input
            .update(cx, |i, cx| i.set_appearance(resolved, cx));
    }

    fn run_conversion(&mut self, text: &str, dir: ConversionDirection) {
        self.copied = false;
        self.converter_output = match dir {
            ConversionDirection::UnicodeToBijoy => convert_unicode_to_bijoy(text),
            ConversionDirection::BijoyToUnicode => convert_bijoy_to_unicode(text),
        };
    }

    fn handle_convert_now(&mut self, cx: &mut Context<Self>) {
        let input_text = self.converter_input.read(cx).text().to_string();
        let dir = self.direction;
        self.run_conversion(&input_text, dir);
        cx.notify();
    }

    fn handle_swap_direction(&mut self, cx: &mut Context<Self>) {
        let next_dir = match self.direction {
            ConversionDirection::UnicodeToBijoy => ConversionDirection::BijoyToUnicode,
            ConversionDirection::BijoyToUnicode => ConversionDirection::UnicodeToBijoy,
        };
        let next_input = if self.converter_output.is_empty() {
            self.converter_input.read(cx).text().to_string()
        } else {
            self.converter_output.clone()
        };

        self.direction = next_dir;
        self.converter_input
            .update(cx, |i, cx| i.set_text(next_input.clone(), cx));
        self.run_conversion(&next_input, next_dir);
        cx.notify();
    }

    fn handle_copy_output(&mut self, cx: &mut Context<Self>) {
        if self.converter_output.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(self.converter_output.clone()));
        self.copied = true;
        cx.notify();
    }

    fn run_spell_check(&mut self, text: &str, cx: &mut Context<Self>) {
        self.spell_error = None;
        let state = self.store.read(cx).state.clone();
        match check_spelling(&state, text) {
            Ok(report) => {
                self.spell_report = Some(report);
            }
            Err(err) => {
                self.spell_error = Some(err);
            }
        }
    }

    fn handle_check_spelling(&mut self, cx: &mut Context<Self>) {
        self.spell_status_note = None;
        let text = self.spell_input.read(cx).text().to_string();
        self.run_spell_check(&text, cx);
        cx.notify();
    }

    fn handle_apply_suggestion(
        &mut self,
        word: &str,
        start_char: usize,
        end_char: usize,
        suggestion: &str,
        cx: &mut Context<Self>,
    ) {
        let current = self.spell_input.read(cx).text().to_string();
        let chars: Vec<char> = current.chars().collect();
        if start_char > end_char || end_char > chars.len() {
            self.spell_error =
                Some("Text changed since last spell check; running a fresh check.".to_string());
            self.run_spell_check(&current, cx);
            cx.notify();
            return;
        }

        let mut updated = String::with_capacity(current.len() + suggestion.len());
        for &ch in &chars[..start_char] {
            updated.push(ch);
        }
        updated.push_str(suggestion);
        for &ch in &chars[end_char..] {
            updated.push(ch);
        }

        self.spell_input
            .update(cx, |i, cx| i.set_text(updated.clone(), cx));
        self.spell_status_note = Some(format!("Replaced \"{word}\" with \"{suggestion}\"."));
        self.run_spell_check(&updated, cx);
        cx.notify();
    }

    fn handle_add_to_personal_dict(&mut self, word: &str, cx: &mut Context<Self>) {
        let state = self.store.read(cx).state.clone();
        match add_personal_word(&state, word) {
            Ok(_) => {
                self.spell_status_note = Some(format!("Added \"{word}\" to Personal Dictionary."));
                let current = self.spell_input.read(cx).text().to_string();
                self.run_spell_check(&current, cx);
                self.store.update(cx, |s, cx| {
                    s.set_feedback(
                        true,
                        format!("Added \"{word}\" to Personal Dictionary."),
                        cx,
                    );
                });
            }
            Err(err) => {
                self.spell_error = Some(err);
            }
        }
        cx.notify();
    }

    fn render_converter_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_uni_to_bijoy = self.direction == ConversionDirection::UnicodeToBijoy;
        let dir_label = if is_uni_to_bijoy {
            "Unicode → Bijoy ANSI"
        } else {
            "Bijoy ANSI → Unicode"
        };
        let input_label = if is_uni_to_bijoy {
            "Unicode Bangla Input"
        } else {
            "Bijoy ANSI Input"
        };
        let output_label = if is_uni_to_bijoy {
            "Bijoy ANSI Output"
        } else {
            "Unicode Bangla Output"
        };

        let header_row = div()
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap_3()
            .child(section_header(
                "Unicode ↔ Bijoy 2000 Converter",
                "Convert between modern Unicode Bangla and legacy Bijoy ANSI encoding",
                None,
                appearance,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(badge(dir_label, BadgeTone::Accent, appearance))
                    .child(arun_button(
                        "converter-swap",
                        "Swap",
                        ButtonVariant::Secondary,
                        false,
                        appearance,
                        cx.listener(|this, _, _window, cx| this.handle_swap_direction(cx)),
                    )),
            );

        let output_display = if self.converter_output.is_empty() {
            div()
                .text_xs()
                .text_color(appearance.palette.text_muted)
                .child("Converted output will appear here…")
        } else {
            div()
                .font(bangla_font(appearance, FontWeight::NORMAL))
                .text_sm()
                .text_color(appearance.palette.text_primary)
                .child(SharedString::from(self.converter_output.clone()))
        };

        let io_grid = div()
            .grid()
            .grid_cols(2)
            .gap_3()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .min_w_0()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(appearance.palette.text_secondary)
                            .child(input_label),
                    )
                    .child(self.converter_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(appearance.palette.text_secondary)
                                    .child(output_label),
                            )
                            .child(arun_button(
                                "converter-copy-output",
                                if self.copied { "Copied" } else { "Copy" },
                                ButtonVariant::Secondary,
                                self.converter_output.is_empty(),
                                appearance,
                                cx.listener(|this, _, _window, cx| this.handle_copy_output(cx)),
                            )),
                    )
                    .child(
                        div()
                            .id("converter-output-box")
                            .min_h(px(96.0))
                            .max_h(px(220.0))
                            .overflow_y_scroll()
                            .p_3()
                            .rounded(px(appearance.radius_sm_px()))
                            .border_1()
                            .border_color(appearance.palette.border)
                            .bg(appearance.palette.elevated)
                            .child(output_display),
                    ),
            );

        let footer = div().flex().justify_end().child(arun_button(
            "converter-run",
            "Convert Now",
            ButtonVariant::Primary,
            false,
            appearance,
            cx.listener(|this, _, _window, cx| this.handle_convert_now(cx)),
        ));

        arun_card(appearance)
            .gap_3p5()
            .child(header_row)
            .child(io_grid)
            .child(footer)
    }

    fn render_spell_checker_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let header_row = div()
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap_3()
            .child(section_header(
                "Bangla Spell Checker",
                "Detect misspelled Bangla words with ranked correction suggestions",
                None,
                appearance,
            ))
            .child(arun_button(
                "spell-check-run",
                "Check Spelling",
                ButtonVariant::Primary,
                false,
                appearance,
                cx.listener(|this, _, _window, cx| this.handle_check_spelling(cx)),
            ));

        let mut card = arun_card(appearance)
            .gap_3()
            .child(header_row)
            .child(self.spell_input.clone());

        if let Some(err) = &self.spell_error {
            card = card.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(appearance.radius_sm_px()))
                    .bg(appearance.palette.danger_bg)
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(appearance.palette.danger)
                    .child(SharedString::from(err.clone())),
            );
        }

        if let Some(note) = &self.spell_status_note {
            card = card.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(appearance.radius_sm_px()))
                    .bg(appearance.palette.success_bg)
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(appearance.palette.success)
                    .child(SharedString::from(note.clone())),
            );
        }

        if let Some(report) = &self.spell_report {
            let status_badge = if report.misspelled.is_empty() {
                badge("No spelling issues found", BadgeTone::Success, appearance)
            } else {
                badge(
                    format!("{} misspelled", report.misspelled.len()),
                    BadgeTone::Warning,
                    appearance,
                )
            };

            let mut report_box = div()
                .flex()
                .flex_col()
                .gap_2p5()
                .p_3p5()
                .rounded(px(appearance.radius_md_px()))
                .border_1()
                .border_color(appearance.palette.border)
                .bg(appearance.palette.elevated)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(appearance.palette.text_secondary)
                                .child(format!("Checked {} Bangla words", report.total_tokens)),
                        )
                        .child(status_badge),
                );

            for (token_idx, token) in report.misspelled.iter().enumerate() {
                let word_for_dict = token.word.clone();
                let mut token_card = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(appearance.palette.border)
                    .bg(appearance.palette.solid)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(appearance.radius_sm_px()))
                                    .bg(appearance.palette.danger_bg)
                                    .font(bangla_font(appearance, FontWeight::BOLD))
                                    .text_sm()
                                    .text_color(appearance.palette.danger)
                                    .child(SharedString::from(token.word.clone())),
                            )
                            .child(arun_button(
                                ("spell-add-dict", token_idx),
                                "Add to Personal Dictionary",
                                ButtonVariant::Secondary,
                                false,
                                appearance,
                                cx.listener(move |this, _, _window, cx| {
                                    this.handle_add_to_personal_dict(&word_for_dict, cx);
                                }),
                            )),
                    );

                if !token.suggestions.is_empty() {
                    let mut sugg_row = div().flex().flex_wrap().items_center().gap_1p5().child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(appearance.palette.text_muted)
                            .child("Suggestions:"),
                    );

                    for (s_idx, suggestion) in token.suggestions.iter().enumerate() {
                        let w = token.word.clone();
                        let s = suggestion.clone();
                        let start_char = token.start_char;
                        let end_char = token.end_char;
                        let btn_id = SharedString::from(format!("spell-sugg-{token_idx}-{s_idx}"));

                        sugg_row = sugg_row.child(
                            arun_button(
                                btn_id,
                                suggestion.clone(),
                                ButtonVariant::Secondary,
                                false,
                                appearance,
                                cx.listener(move |this, _, _window, cx| {
                                    this.handle_apply_suggestion(&w, start_char, end_char, &s, cx);
                                }),
                            )
                            .font(bangla_font(appearance, FontWeight::SEMIBOLD)),
                        );
                    }

                    token_card = token_card.child(sugg_row);
                }

                report_box = report_box.child(token_card);
            }

            card = card.child(report_box);
        }

        card
    }
}

impl Render for ToolsScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = self.resolved_appearance(cx);

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(self.render_converter_card(&appearance, cx))
            .child(self.render_spell_checker_card(&appearance, cx))
    }
}
