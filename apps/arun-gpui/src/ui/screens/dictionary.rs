//! AutoCorrect & Personal Bangla Dictionary management screen.

use arun_runtime::services::{
    add_personal_word, list_personal_words, remove_autocorrect_entry, remove_personal_word,
    search_autocorrect, upsert_autocorrect_entry,
};
use arun_runtime::AutoCorrectEntryDto;
use gpui::{
    div, prelude::*, px, Context, Div, Entity, FontWeight, Render, SharedString, Subscription,
    Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, badge, bangla_font, feedback_banner, section_label, smooth_row, tabular_numerals,
    ui_font_family, ArunTextInput, BadgeTone, ButtonVariant, ICON_SEARCH,
};
use crate::ui::screens::main_window_appearance;
use crate::ui::themes::ResolvedAppearance;

/// Dictionary screen managing AutoCorrect mappings and the Personal Bangla Dictionary.
pub struct DictionaryScreen {
    store: Entity<ArunStore>,
    query_input: Entity<ArunTextInput>,
    ac_key_input: Entity<ArunTextInput>,
    ac_replacement_input: Entity<ArunTextInput>,
    new_word_input: Entity<ArunTextInput>,
    autocorrect_entries: Vec<AutoCorrectEntryDto>,
    ac_error: Option<String>,
    personal_words: Vec<String>,
    personal_error: Option<String>,
    _store_subscription: Subscription,
}

impl DictionaryScreen {
    /// Creates a new [`DictionaryScreen`] subscribed to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (state, resolved) = {
            let s = store.read(cx);
            (s.state.clone(), main_window_appearance(s))
        };

        let initial_entries = search_autocorrect(&state, "", 50);
        let initial_words = list_personal_words(&state);

        let weak_self_search = cx.weak_entity();
        let query_input = cx.new(|cx| {
            ArunTextInput::new("Search key or Bangla replacement…", resolved.clone(), cx)
                .with_leading_icon(ICON_SEARCH)
                .with_on_change(move |query, _window, cx| {
                    let q = query.to_string();
                    let _ = weak_self_search.update(cx, |this, cx| {
                        this.refresh_autocorrect(&q, cx);
                        cx.notify();
                    });
                })
        });

        let weak_self_key = cx.weak_entity();
        let ac_key_input = cx.new(|cx| {
            ArunTextInput::new("Key (e.g. bristy)", resolved.clone(), cx)
                .with_monospace(true)
                .with_on_change(move |_val, _window, cx| {
                    let _ = weak_self_key.update(cx, |this, cx| {
                        if this.ac_error.take().is_some() {
                            cx.notify();
                        }
                    });
                })
        });

        let weak_self_rep = cx.weak_entity();
        let ac_replacement_input = cx.new(|cx| {
            ArunTextInput::new("Bangla (e.g. বৃষ্টি)", resolved.clone(), cx).with_on_change(
                move |_val, _window, cx| {
                    let _ = weak_self_rep.update(cx, |this, cx| {
                        if this.ac_error.take().is_some() {
                            cx.notify();
                        }
                    });
                },
            )
        });

        let weak_self_word = cx.weak_entity();
        let new_word_input = cx.new(|cx| {
            ArunTextInput::new("Add Bangla word (e.g. রবীন্দ্রনাথ)…", resolved.clone(), cx)
                .with_on_change(move |_val, _window, cx| {
                    let _ = weak_self_word.update(cx, |this, cx| {
                        if this.personal_error.take().is_some() {
                            cx.notify();
                        }
                    });
                })
        });

        let subscription = cx.observe(&store, |this, store, cx| {
            this.sync_from_store(&store, cx);
            cx.notify();
        });

        Self {
            store,
            query_input,
            ac_key_input,
            ac_replacement_input,
            new_word_input,
            autocorrect_entries: initial_entries,
            ac_error: None,
            personal_words: initial_words,
            personal_error: None,
            _store_subscription: subscription,
        }
    }

    fn resolved_appearance(&self, cx: &Context<Self>) -> ResolvedAppearance {
        main_window_appearance(self.store.read(cx))
    }

    fn sync_from_store(&mut self, store: &Entity<ArunStore>, cx: &mut Context<Self>) {
        let (state, resolved) = {
            let s = store.read(cx);
            (s.state.clone(), main_window_appearance(s))
        };

        self.query_input
            .update(cx, |i, cx| i.set_appearance(resolved.clone(), cx));
        self.ac_key_input
            .update(cx, |i, cx| i.set_appearance(resolved.clone(), cx));
        self.ac_replacement_input
            .update(cx, |i, cx| i.set_appearance(resolved.clone(), cx));
        self.new_word_input
            .update(cx, |i, cx| i.set_appearance(resolved, cx));

        let query = self.query_input.read(cx).text().to_string();
        self.autocorrect_entries = search_autocorrect(&state, &query, 50);
        self.personal_words = list_personal_words(&state);
    }

    fn refresh_autocorrect(&mut self, query: &str, cx: &Context<Self>) {
        let state = self.store.read(cx).state.clone();
        self.autocorrect_entries = search_autocorrect(&state, query, 50);
    }

    fn refresh_personal_words(&mut self, cx: &Context<Self>) {
        let state = self.store.read(cx).state.clone();
        self.personal_words = list_personal_words(&state);
    }

    fn handle_save_autocorrect(&mut self, cx: &mut Context<Self>) {
        self.ac_error = None;
        let key = self.ac_key_input.read(cx).text().to_string();
        let replacement = self.ac_replacement_input.read(cx).text().to_string();
        let query = self.query_input.read(cx).text().to_string();
        let state = self.store.read(cx).state.clone();

        match upsert_autocorrect_entry(&state, &key, &replacement) {
            Ok(()) => {
                self.ac_key_input
                    .update(cx, |i, cx| i.set_text(String::new(), cx));
                self.ac_replacement_input
                    .update(cx, |i, cx| i.set_text(String::new(), cx));
                self.refresh_autocorrect(&query, cx);
                self.store.update(cx, |s, cx| {
                    s.set_feedback(
                        true,
                        format!("Saved AutoCorrect rule \"{}\".", key.trim()),
                        cx,
                    );
                });
            }
            Err(err) => {
                self.ac_error = Some(err);
            }
        }
        cx.notify();
    }

    fn handle_remove_autocorrect(&mut self, key: &str, cx: &mut Context<Self>) {
        self.ac_error = None;
        let query = self.query_input.read(cx).text().to_string();
        let state = self.store.read(cx).state.clone();

        match remove_autocorrect_entry(&state, key) {
            Ok(_) => {
                self.refresh_autocorrect(&query, cx);
                self.store.update(cx, |s, cx| {
                    s.set_feedback(true, format!("Removed AutoCorrect rule \"{key}\"."), cx);
                });
            }
            Err(err) => {
                self.ac_error = Some(err);
            }
        }
        cx.notify();
    }

    fn handle_add_personal_word(&mut self, cx: &mut Context<Self>) {
        self.personal_error = None;
        let word = self.new_word_input.read(cx).text().to_string();
        let state = self.store.read(cx).state.clone();

        match add_personal_word(&state, &word) {
            Ok(inserted) => {
                let clean = word.trim().to_string();
                self.new_word_input
                    .update(cx, |i, cx| i.set_text(String::new(), cx));
                self.refresh_personal_words(cx);
                let msg = if inserted {
                    format!("Added \"{clean}\" to Personal Bangla Dictionary.")
                } else {
                    format!("\"{clean}\" is already in your Personal Bangla Dictionary.")
                };
                self.store.update(cx, |s, cx| s.set_feedback(true, msg, cx));
            }
            Err(err) => {
                self.personal_error = Some(err);
            }
        }
        cx.notify();
    }

    fn handle_remove_personal_word(&mut self, word: &str, cx: &mut Context<Self>) {
        self.personal_error = None;
        let state = self.store.read(cx).state.clone();

        match remove_personal_word(&state, word) {
            Ok(_) => {
                self.refresh_personal_words(cx);
                self.store.update(cx, |s, cx| {
                    s.set_feedback(
                        true,
                        format!("Removed \"{word}\" from Personal Bangla Dictionary."),
                        cx,
                    );
                });
            }
            Err(err) => {
                self.personal_error = Some(err);
            }
        }
        cx.notify();
    }

    fn render_autocorrect_section(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let smooth = &appearance.smooth;

        let search_row = smooth_row(
            "Filter AutoCorrect rules",
            format!("{} entries matched", self.autocorrect_entries.len()),
            div().w(px(250.0)).child(self.query_input.clone()),
            appearance,
        );

        let form_capsule = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .w_full()
            .rounded(px(appearance.radius_capsule_px()))
            .bg(smooth.card)
            .p_3()
            .child(div().min_w(px(140.0)).flex_1().child(self.ac_key_input.clone()))
            .child(
                div()
                    .min_w(px(150.0))
                    .flex_1()
                    .child(self.ac_replacement_input.clone()),
            )
            .child(arun_button(
                "autocorrect-save",
                "Save Rule",
                ButtonVariant::Primary,
                false,
                appearance,
                cx.listener(|this, _, _window, cx| this.handle_save_autocorrect(cx)),
            ));

        let mut list = div()
            .id("autocorrect-list-scroll")
            .flex()
            .flex_col()
            .gap_1p5()
            .max_h(px(240.0))
            .overflow_y_scroll()
            .rounded(px(appearance.radius_capsule_px()))
            .bg(smooth.card)
            .p_2p5();

        if self.autocorrect_entries.is_empty() {
            list = list.child(
                div()
                    .p_3()
                    .text_xs()
                    .text_color(smooth.dim)
                    .child("No matching AutoCorrect entries."),
            );
        } else {
            for (idx, entry) in self.autocorrect_entries.iter().enumerate() {
                let key_for_edit = entry.key.clone();
                let rep_for_edit = entry.replacement.clone();
                let key_for_delete = entry.key.clone();

                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded(px(10.0))
                        .bg(smooth.well)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .font_family(appearance.font_mono)
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(smooth.accent)
                                        .child(SharedString::from(entry.key.clone())),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(smooth.faint)
                                        .child("->"),
                                )
                                .child(
                                    div()
                                        .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                                        .text_sm()
                                        .text_color(smooth.text)
                                        .child(SharedString::from(entry.replacement.clone())),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .flex_shrink_0()
                                .child(arun_button(
                                    ("ac-edit", idx),
                                    "Edit",
                                    ButtonVariant::Secondary,
                                    false,
                                    appearance,
                                    cx.listener(move |this, _, _window, cx| {
                                        let k = key_for_edit.clone();
                                        let r = rep_for_edit.clone();
                                        this.ac_key_input.update(cx, |i, cx| i.set_text(k, cx));
                                        this.ac_replacement_input
                                            .update(cx, |i, cx| i.set_text(r, cx));
                                        cx.notify();
                                    }),
                                ))
                                .child(arun_button(
                                    ("ac-delete", idx),
                                    "Delete",
                                    ButtonVariant::Danger,
                                    false,
                                    appearance,
                                    cx.listener(move |this, _, _window, cx| {
                                        this.handle_remove_autocorrect(&key_for_delete, cx);
                                    }),
                                )),
                        ),
                );
            }
        }

        let mut sec = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("AutoCorrect Dictionary", appearance))
            .child(search_row)
            .child(form_capsule);

        if let Some(err) = &self.ac_error {
            sec = sec.child(feedback_banner(true, err, appearance, cx.listener(
                |this, _, _window, cx| {
                    this.ac_error = None;
                    cx.notify();
                },
            )));
        }

        sec.child(list)
    }

    fn render_personal_dict_section(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let smooth = &appearance.smooth;

        let add_row = smooth_row(
            "Personal Bangla words",
            "Shared across phonetic suggestions, prediction, and spelling",
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .font_features(tabular_numerals())
                        .child(badge(
                            format!("{} words", self.personal_words.len()),
                            BadgeTone::Accent,
                            appearance,
                        )),
                ),
            appearance,
        );

        let add_form = div()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(appearance.radius_capsule_px()))
            .bg(smooth.card)
            .p_3()
            .child(div().flex_1().min_w_0().child(self.new_word_input.clone()))
            .child(arun_button(
                "personal-add-word",
                "Add Word",
                ButtonVariant::Primary,
                false,
                appearance,
                cx.listener(|this, _, _window, cx| this.handle_add_personal_word(cx)),
            ));

        let mut chips = div()
            .id("personal-words-scroll")
            .flex()
            .flex_wrap()
            .items_start()
            .gap_2()
            .max_h(px(220.0))
            .overflow_y_scroll()
            .p_3()
            .rounded(px(appearance.radius_capsule_px()))
            .bg(smooth.card)
            .font_family(ui_font_family(appearance));

        if self.personal_words.is_empty() {
            chips = chips.child(
                div()
                    .text_xs()
                    .text_color(smooth.dim)
                    .child("Your personal Bangla dictionary is empty."),
            );
        } else {
            for (idx, word) in self.personal_words.iter().enumerate() {
                let word_for_remove = word.clone();
                chips = chips.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .pl_3()
                        .pr_1p5()
                        .py_1()
                        .rounded_full()
                        .bg(smooth.well)
                        .child(
                            div()
                                .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                                .text_sm()
                                .text_color(smooth.text)
                                .child(SharedString::from(word.clone())),
                        )
                        .child(
                            arun_button(
                                ("personal-remove", idx),
                                "×",
                                ButtonVariant::Ghost,
                                false,
                                appearance,
                                cx.listener(move |this, _, _window, cx| {
                                    this.handle_remove_personal_word(&word_for_remove, cx);
                                }),
                            )
                            .px_1p5()
                            .py_0p5(),
                        ),
                );
            }
        }

        let mut sec = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Personal Bangla Dictionary", appearance))
            .child(add_row)
            .child(add_form);

        if let Some(err) = &self.personal_error {
            sec = sec.child(feedback_banner(true, err, appearance, cx.listener(
                |this, _, _window, cx| {
                    this.personal_error = None;
                    cx.notify();
                },
            )));
        }

        sec.child(chips)
    }
}

impl Render for DictionaryScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = self.resolved_appearance(cx);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(self.render_autocorrect_section(&appearance, cx))
            .child(self.render_personal_dict_section(&appearance, cx))
    }
}
