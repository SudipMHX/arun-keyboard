//! Next-Word Prediction & Local Learning screen with SQLite stats and excluded apps editor.

use arun_core::WindowKind;
use arun_runtime::PredictionDbOverview;
use gpui::{
    div, prelude::*, px, Context, CursorStyle, Entity, FontWeight, PathPromptOptions, Role,
    SharedString, Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_card, arun_segmented_control, arun_switch_row, badge, bangla_font,
    section_header, ArunTextInput, BadgeTone, ButtonVariant,
};
use crate::ui::screens::{format_count, format_memory_bytes};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

const COMMON_EXCLUDED_APPS: [&str; 3] = ["keepassxc.exe", "1password.exe", "bitwarden.exe"];
const DB_PREVIEW_LIMIT: usize = 16;

/// Next-word prediction metrics, DB builder/explorer, privacy controls, and excluded-apps manager screen.
pub struct PredictionScreen {
    store: Entity<ArunStore>,
    _subscription: Subscription,
    app_input: Entity<ArunTextInput>,
    rule_ctx_input: Entity<ArunTextInput>,
    rule_next_input: Entity<ArunTextInput>,
    corpus_input: Entity<ArunTextInput>,
    db_overview: PredictionDbOverview,
}

impl PredictionScreen {
    /// Creates a new [`PredictionScreen`] bound to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (appearance, db_overview) = {
            let snap = store.read(cx);
            (
                resolve_window_appearance(
                    &snap.config.appearance,
                    WindowKind::Main,
                    snap.system_is_dark,
                ),
                snap.list_prediction_db_entries(DB_PREVIEW_LIMIT)
                    .unwrap_or_default(),
            )
        };

        let app_input = cx.new(|cx| {
            ArunTextInput::new("e.g. keepassxc.exe", appearance.clone(), cx).with_monospace(true)
        });
        let rule_ctx_input = cx.new(|cx| {
            ArunTextInput::new("Previous word(s), e.g. আমি বাংলায়", appearance.clone(), cx)
        });
        let rule_next_input =
            cx.new(|cx| ArunTextInput::new("Next word, e.g. লিখি", appearance.clone(), cx));
        let corpus_input = cx.new(|cx| {
            ArunTextInput::new(
                "Paste Bangla sentences here (e.g. আমি বাংলায় গান গাই। তুমি কেমন আছ?)...",
                appearance,
                cx,
            )
            .with_multiline(true)
        });

        let subscription = cx.observe(&store, |this, store, cx| {
            let (appearance, overview) = {
                let snap = store.read(cx);
                (
                    resolve_window_appearance(
                        &snap.config.appearance,
                        WindowKind::Main,
                        snap.system_is_dark,
                    ),
                    snap.list_prediction_db_entries(DB_PREVIEW_LIMIT)
                        .unwrap_or_default(),
                )
            };
            this.db_overview = overview;
            this.app_input
                .update(cx, |input, cx| input.set_appearance(appearance.clone(), cx));
            this.rule_ctx_input
                .update(cx, |input, cx| input.set_appearance(appearance.clone(), cx));
            this.rule_next_input
                .update(cx, |input, cx| input.set_appearance(appearance.clone(), cx));
            this.corpus_input
                .update(cx, |input, cx| input.set_appearance(appearance, cx));
            cx.notify();
        });

        Self {
            store,
            _subscription: subscription,
            app_input,
            rule_ctx_input,
            rule_next_input,
            corpus_input,
            db_overview,
        }
    }

    fn refresh_db_overview(&mut self, cx: &mut Context<Self>) {
        self.db_overview = self
            .store
            .read(cx)
            .list_prediction_db_entries(DB_PREVIEW_LIMIT)
            .unwrap_or_default();
        cx.notify();
    }

    fn handle_import_corpus_file(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import Bangla Text Corpus (.txt, .csv, .tsv) into Next-Word DB".into()),
        });

        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| {
                        let ok = this
                            .store
                            .update(cx, |s, cx| s.import_prediction_db_file(&path, cx))
                            .is_ok();
                        if ok {
                            this.refresh_db_overview(cx);
                        }
                    });
                }
            }
        })
        .detach();
    }

    fn add_excluded_app(&mut self, raw_name: &str, clear_input: bool, cx: &mut Context<Self>) {
        let trimmed = raw_name.trim();
        if trimmed.is_empty() {
            return;
        }
        let normalized = trimmed.to_ascii_lowercase();
        let next_cfg = {
            let snap = self.store.read(cx);
            if snap
                .config
                .prediction
                .excluded_apps
                .iter()
                .any(|item| item.to_ascii_lowercase() == normalized)
            {
                if clear_input {
                    self.app_input.update(cx, |input, cx| {
                        input.set_text(String::new(), cx);
                    });
                }
                return;
            }
            let mut next = snap.config.clone();
            next.prediction.excluded_apps.push(trimmed.to_string());
            next
        };

        let label = format!("Excluded {trimmed} from prediction learning.");
        self.store.update(cx, |s, cx| {
            if s.update_config(next_cfg, cx).is_ok() {
                s.set_feedback(true, label, cx);
            }
        });
        if clear_input {
            self.app_input.update(cx, |input, cx| {
                input.set_text(String::new(), cx);
            });
        }
    }

    fn remove_excluded_app(&mut self, target: &str, cx: &mut Context<Self>) {
        let mut next = self.store.read(cx).config.clone();
        next.prediction.excluded_apps.retain(|item| item != target);
        let msg = format!("Removed {target} from excluded apps.");
        self.store.update(cx, |s, cx| {
            if s.update_config(next, cx).is_ok() {
                s.set_feedback(true, msg, cx);
            }
        });
    }

    fn render_stats_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (pred_cfg, stats) = {
            let snap = self.store.read(cx);
            (
                snap.config.prediction.clone(),
                snap.state.get_prediction_stats().unwrap_or_default(),
            )
        };
        let p = &appearance.palette;

        let (status_label, status_tone) = if !pred_cfg.enabled {
            ("Disabled", BadgeTone::Warning)
        } else if pred_cfg.learning_paused || !pred_cfg.learn_locally {
            ("Learning Paused", BadgeTone::Warning)
        } else {
            ("Active (Local SQLite)", BadgeTone::Success)
        };

        let store_seed = self.store.clone();
        let seed_btn = arun_button(
            "pred-seed-starter",
            "Seed Bangla Starter DB",
            ButtonVariant::Primary,
            false,
            appearance,
            move |_, _, cx| {
                store_seed.update(cx, |s, cx| {
                    let _ = s.seed_starter_prediction_db(cx);
                });
            },
        );

        let import_btn = arun_button(
            "pred-import-file",
            "Import .txt File",
            ButtonVariant::Secondary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                this.handle_import_corpus_file(cx);
            }),
        );

        let store_open_dir = self.store.clone();
        let open_dir_btn = arun_button(
            "pred-open-db-folder",
            "Open DB Folder",
            ButtonVariant::Secondary,
            false,
            appearance,
            move |_, _, cx| {
                let err_opt = store_open_dir.read(cx).open_prediction_db_folder().err();
                if let Some(err) = err_opt {
                    store_open_dir.update(cx, |s, cx| s.set_feedback(false, err, cx));
                }
            },
        );

        let store_clear = self.store.clone();
        let clear_btn = arun_button(
            "pred-clear-history",
            "Clear Learned History",
            ButtonVariant::Danger,
            false,
            appearance,
            move |_, _, cx| {
                store_clear.update(cx, |s, cx| {
                    let _ = s.clear_learned_history(cx);
                });
            },
        );

        let metrics = [
            ("Learned Words", format_count(stats.word_count), false),
            ("Bigrams", format_count(stats.bigram_count), false),
            ("Trigrams", format_count(stats.trigram_count), false),
            (
                "Memory Footprint",
                format_memory_bytes(stats.memory_bytes),
                true,
            ),
        ];

        let mut metrics_grid = div().grid().grid_cols(4).gap_3();
        for (label, value, accent_val) in metrics {
            metrics_grid = metrics_grid.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.elevated)
                    .px_3p5()
                    .py_2p5()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text_muted)
                            .child(label),
                    )
                    .child(
                        div()
                            .font_family(appearance.font_mono)
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if accent_val { p.accent } else { p.text_primary })
                            .child(SharedString::from(value)),
                    ),
            );
        }

        arun_card(appearance)
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w(px(220.0))
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_primary)
                                            .child("Next-Word Prediction & Local Learning"),
                                    )
                                    .child(badge(status_label, status_tone, appearance)),
                            )
                            .child(div().text_xs().text_color(p.text_muted).child(
                                "100% offline N-gram engine stored locally in OS profile SQLite",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(seed_btn)
                            .child(import_btn)
                            .child(open_dir_btn)
                            .child(clear_btn),
                    ),
            )
            .child(metrics_grid)
    }

    fn render_db_builder_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = &appearance.palette;
        let db_path_label = self
            .db_overview
            .db_path
            .as_deref()
            .unwrap_or("In-memory session (portable/default uses learning.db)");

        let add_rule_btn = arun_button(
            "pred-add-rule-btn",
            "+ Add Next-Word Rule",
            ButtonVariant::Primary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                let ctx_text = this.rule_ctx_input.read(cx).text().to_string();
                let next_text = this.rule_next_input.read(cx).text().to_string();
                let ok = this
                    .store
                    .update(cx, |s, cx| {
                        s.add_custom_prediction_rule(&ctx_text, &next_text, cx)
                    })
                    .is_ok();
                if ok {
                    this.rule_next_input
                        .update(cx, |input, cx| input.set_text(String::new(), cx));
                    this.refresh_db_overview(cx);
                }
            }),
        );

        let train_btn = arun_button(
            "pred-train-text-btn",
            "Train DB from Text",
            ButtonVariant::Secondary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                let text = this.corpus_input.read(cx).text().to_string();
                let ok = this
                    .store
                    .update(cx, |s, cx| s.train_prediction_db_text(&text, cx))
                    .is_ok();
                if ok {
                    this.corpus_input
                        .update(cx, |input, cx| input.set_text(String::new(), cx));
                    this.refresh_db_overview(cx);
                }
            }),
        );

        let mut card = arun_card(appearance)
            .gap_3p5()
            .child(section_header(
                "Build & Train Next-Word Suggestion DB",
                SharedString::from(format!("SQLite file: {db_path_label}")),
                None,
                appearance,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w(px(180.0)).child(self.rule_ctx_input.clone()))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child("→"),
                    )
                    .child(div().flex_1().min_w(px(160.0)).child(self.rule_next_input.clone()))
                    .child(add_rule_btn),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.corpus_input.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child("Paste Bangla sentences or import a UTF-8 .txt file to build bigrams & trigrams."),
                            )
                            .child(train_btn),
                    ),
            );

        let entries = &self.db_overview.entries;
        if entries.top_bigrams.is_empty()
            && entries.top_trigrams.is_empty()
            && entries.top_words.is_empty()
        {
            card = card.child(
                div()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.elevated)
                    .px_3p5()
                    .py_2p5()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child("Your local Next-Word SQLite DB is currently empty. Click \"Seed Bangla Starter DB\" above or add/train sentences here."),
            );
        } else {
            let hover_bg = p.danger_bg;
            let danger_fg = p.danger;

            if !entries.top_bigrams.is_empty() {
                let mut chips = div().flex().flex_wrap().gap_1p5();
                for (idx, bg) in entries.top_bigrams.iter().enumerate() {
                    let prev = bg.prev_word.clone();
                    let next = bg.next_word.clone();
                    chips = chips.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .rounded(px(appearance.radius_sm_px()))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.elevated)
                            .px_2p5()
                            .py_1()
                            .child(
                                div()
                                    .font(bangla_font(appearance, FontWeight::MEDIUM))
                                    .text_xs()
                                    .text_color(p.text_primary)
                                    .child(SharedString::from(format!(
                                        "{} → {} ({})",
                                        bg.prev_word, bg.next_word, bg.frequency
                                    ))),
                            )
                            .child(
                                div()
                                    .id(("pred-del-bigram", idx))
                                    .role(Role::Button)
                                    .cursor(CursorStyle::PointingHand)
                                    .rounded(px(4.0))
                                    .px_1()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_muted)
                                    .hover(move |s| s.bg(hover_bg).text_color(danger_fg))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let ok = this
                                            .store
                                            .update(cx, |s, cx| {
                                                s.remove_prediction_db_entry(
                                                    "bigram", &prev, &next, "", cx,
                                                )
                                            })
                                            .is_ok();
                                        if ok {
                                            this.refresh_db_overview(cx);
                                        }
                                    }))
                                    .child("×"),
                            ),
                    );
                }
                card = card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_muted)
                                .child("Top Bigram Suggestions (Previous Word → Next Word)"),
                        )
                        .child(chips),
                );
            }

            if !entries.top_trigrams.is_empty() {
                let mut chips = div().flex().flex_wrap().gap_1p5();
                for (idx, tg) in entries.top_trigrams.iter().enumerate() {
                    let w1 = tg.w1.clone();
                    let w2 = tg.w2.clone();
                    let next = tg.next_word.clone();
                    chips = chips.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .rounded(px(appearance.radius_sm_px()))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.elevated)
                            .px_2p5()
                            .py_1()
                            .child(
                                div()
                                    .font(bangla_font(appearance, FontWeight::MEDIUM))
                                    .text_xs()
                                    .text_color(p.text_primary)
                                    .child(SharedString::from(format!(
                                        "{} {} → {} ({})",
                                        tg.w1, tg.w2, tg.next_word, tg.frequency
                                    ))),
                            )
                            .child(
                                div()
                                    .id(("pred-del-trigram", idx))
                                    .role(Role::Button)
                                    .cursor(CursorStyle::PointingHand)
                                    .rounded(px(4.0))
                                    .px_1()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_muted)
                                    .hover(move |s| s.bg(hover_bg).text_color(danger_fg))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let ok = this
                                            .store
                                            .update(cx, |s, cx| {
                                                s.remove_prediction_db_entry(
                                                    "trigram", &w1, &w2, &next, cx,
                                                )
                                            })
                                            .is_ok();
                                        if ok {
                                            this.refresh_db_overview(cx);
                                        }
                                    }))
                                    .child("×"),
                            ),
                    );
                }
                card = card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_muted)
                                .child("Top Trigram Suggestions (Two Words → Next Word)"),
                        )
                        .child(chips),
                );
            }
        }

        card
    }

    fn render_controls_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let config = self.store.read(cx).config.clone();
        let p = &appearance.palette;

        let store_enabled = self.store.clone();
        let cfg_enabled = config.clone();
        let enabled_row = arun_switch_row(
            "pred-enabled",
            "Enable Next-Word Prediction",
            "Show up to 5 Bangla word predictions after committing a word",
            config.prediction.enabled,
            false,
            appearance,
            move |checked, _, cx| {
                let mut next = cfg_enabled.clone();
                next.prediction.enabled = checked;
                store_enabled.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(
                            true,
                            if checked {
                                "Next-word prediction enabled."
                            } else {
                                "Next-word prediction disabled."
                            },
                            cx,
                        );
                    }
                });
            },
        );

        let store_learn = self.store.clone();
        let cfg_learn = config.clone();
        let learn_row = arun_switch_row(
            "pred-learn-locally",
            "Learn from My Typing Locally",
            "Improve future rankings using your on-device SQLite n-grams",
            config.prediction.learn_locally,
            false,
            appearance,
            move |checked, _, cx| {
                let mut next = cfg_learn.clone();
                next.prediction.learn_locally = checked;
                store_learn.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(
                            true,
                            if checked {
                                "Local prediction learning enabled."
                            } else {
                                "Local prediction learning turned off."
                            },
                            cx,
                        );
                    }
                });
            },
        );

        let store_pause = self.store.clone();
        let pause_row = arun_switch_row(
            "pred-pause-learning",
            "Pause Local Learning",
            "Temporarily freeze recording without losing existing learned words",
            config.prediction.learning_paused,
            false,
            appearance,
            move |checked, _, cx| {
                store_pause.update(cx, |s, cx| {
                    if s.set_learning_paused(checked, cx).is_ok() {
                        s.set_feedback(
                            true,
                            if checked {
                                "Local learning paused."
                            } else {
                                "Local learning resumed."
                            },
                            cx,
                        );
                    }
                });
            },
        );

        let store_max = self.store.clone();
        let cfg_max = config.clone();
        let current_max = config.prediction.max_suggestions.clamp(1, 5).to_string();
        let max_row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .px_4()
            .py_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_primary)
                            .child("Max Suggestions"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Maximum next-word options shown (1–5)"),
                    ),
            )
            .child(arun_segmented_control(
                "pred-max-suggestions",
                &[("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5")],
                &current_max,
                false,
                appearance,
                move |val, _, cx| {
                    if let Ok(count) = val.parse::<usize>() {
                        let mut next = cfg_max.clone();
                        next.prediction.max_suggestions = count;
                        store_max.update(cx, |s, cx| {
                            if s.update_config(next, cx).is_ok() {
                                s.set_feedback(
                                    true,
                                    format!("Max predictions set to {count}."),
                                    cx,
                                );
                            }
                        });
                    }
                },
            ));

        arun_card(appearance)
            .gap_4()
            .child(section_header(
                "Prediction & Learning Controls",
                "Tune suggestion count and local learning privacy rules",
                None,
                appearance,
            ))
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_3()
                    .child(enabled_row)
                    .child(learn_row)
                    .child(pause_row)
                    .child(max_row),
            )
    }

    fn render_excluded_apps_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let excluded_apps = self.store.read(cx).config.prediction.excluded_apps.clone();
        let p = &appearance.palette;

        let remaining_presets: Vec<&'static str> = COMMON_EXCLUDED_APPS
            .iter()
            .copied()
            .filter(|preset| {
                !excluded_apps
                    .iter()
                    .any(|item| item.eq_ignore_ascii_case(preset))
            })
            .collect();

        let add_btn = arun_button(
            "pred-add-excluded-app",
            "+ Add App",
            ButtonVariant::Primary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                let text = this.app_input.read(cx).text().to_string();
                this.add_excluded_app(&text, true, cx);
            }),
        );

        let mut card = arun_card(appearance)
            .gap_3p5()
            .child(section_header(
                "Excluded Sensitive Apps",
                "Password fields are always skipped automatically. Add process names to never record or predict inside them.",
                None,
                appearance,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w(px(200.0)).child(self.app_input.clone()))
                    .child(add_btn),
            );

        if !remaining_presets.is_empty() {
            let mut presets_row = div().flex().flex_wrap().items_center().gap_1p5().child(
                div()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text_muted)
                    .child("Quick add:"),
            );
            for preset in remaining_presets {
                presets_row = presets_row.child(arun_button(
                    SharedString::from(format!("pred-preset-{preset}")),
                    format!("+ {preset}"),
                    ButtonVariant::Secondary,
                    false,
                    appearance,
                    cx.listener(move |this, _, _, cx| {
                        this.add_excluded_app(preset, false, cx);
                    }),
                ));
            }
            card = card.child(presets_row);
        }

        if excluded_apps.is_empty() {
            card.child(
                div()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.elevated)
                    .px_4()
                    .py_3()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child("No custom applications excluded yet."),
            )
        } else {
            let mut chips = div().flex().flex_wrap().gap_2();
            for (idx, app_name) in excluded_apps.into_iter().enumerate() {
                let app_for_remove = app_name.clone();
                let hover_bg = p.danger_bg;
                let danger_fg = p.danger;
                chips = chips.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .rounded(px(appearance.radius_sm_px()))
                        .border_1()
                        .border_color(p.border)
                        .bg(p.elevated)
                        .px_3()
                        .py_1p5()
                        .child(
                            div()
                                .font_family(appearance.font_mono)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child(SharedString::from(app_name.clone())),
                        )
                        .child(
                            div()
                                .id(("pred-remove-app", idx))
                                .role(Role::Button)
                                .aria_label(SharedString::from(format!("Remove {app_name}")))
                                .focusable()
                                .tab_stop(true)
                                .cursor(CursorStyle::PointingHand)
                                .rounded(px(4.0))
                                .px_1()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .hover(move |s| s.bg(hover_bg).text_color(danger_fg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remove_excluded_app(&app_for_remove, cx);
                                }))
                                .child("×"),
                        ),
                );
            }
            card.child(chips)
        }
    }
}

impl Render for PredictionScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = {
            let snap = self.store.read(cx);
            resolve_window_appearance(
                &snap.config.appearance,
                WindowKind::Main,
                snap.system_is_dark,
            )
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(self.render_stats_card(&appearance, cx))
            .child(self.render_db_builder_card(&appearance, cx))
            .child(self.render_controls_card(&appearance, cx))
            .child(self.render_excluded_apps_card(&appearance, cx))
    }
}
