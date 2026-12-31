//! Overview Dashboard screen displaying live readiness diagnostics and quick controls.

use arun_core::{OutputEncoding, TypingLanguage, TypingPreviewMode, VoiceState};
use gpui::{div, prelude::*, px, Context, Entity, FontWeight, SharedString, Subscription, Window};

use crate::app_bridge::{ArunStore, StudioTab};
use crate::ui::components::{
    arun_button, arun_switch_row, badge, section_label, smooth_action_row, smooth_row,
    smooth_segment_row, tabular_numerals, ui_font_family, BadgeTone, ButtonVariant,
};
use crate::ui::screens::{
    format_count, format_input_mode_label, format_memory_bytes, main_window_appearance,
};
use crate::ui::themes::{theme_display_name, ResolvedAppearance};

/// Overview dashboard wired directly to [`ArunStore`].
pub struct DashboardScreen {
    store: Entity<ArunStore>,
    _subscription: Subscription,
}

impl DashboardScreen {
    /// Creates a new [`DashboardScreen`] bound to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&store, |_this, _store, cx| {
            cx.notify();
        });
        Self {
            store,
            _subscription: subscription,
        }
    }

    fn render_metric_pill(
        label: &'static str,
        value: impl Into<SharedString>,
        badge_opt: Option<(SharedString, BadgeTone)>,
        appearance: &ResolvedAppearance,
    ) -> gpui::Div {
        let mut tile = div()
            .flex()
            .flex_col()
            .justify_between()
            .gap_1p5()
            .rounded(px(appearance.radius_capsule_px()))
            .bg(appearance.smooth.card)
            .font_family(ui_font_family(appearance))
            .font_features(tabular_numerals())
            .p_3p5()
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(appearance.smooth.dim)
                    .child(label),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(appearance.smooth.text)
                            .child(value.into()),
                    )
                    .when_some(badge_opt, |el, (b_text, b_tone)| {
                        el.child(badge(b_text, b_tone, appearance))
                    }),
            );

        if let Some(edge) = appearance.smooth.edge {
            tile = tile
                .border(px(f32::from(appearance.border_width_px.max(1))))
                .border_color(edge);
        }
        tile
    }

    fn render_overview_grid(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let snap = self.store.read(cx);
        let app_info = snap.state.app_info();
        let typing = &snap.typing_status;
        let hook = &snap.hook_status;

        let hook_badge = if hook.hook_installed {
            badge("Hook Active", BadgeTone::Success, appearance)
        } else {
            badge("Standby", BadgeTone::Warning, appearance)
        };

        let voice_text = match typing.voice_state {
            VoiceState::Listening => "Listening",
            VoiceState::Processing => "Processing",
            VoiceState::Error => "Error",
            VoiceState::Idle => {
                if app_info.voice_ready {
                    "Ready"
                } else {
                    "Setup Needed"
                }
            }
        };
        let voice_tone = match typing.voice_state {
            VoiceState::Listening | VoiceState::Idle if app_info.voice_ready => BadgeTone::Success,
            VoiceState::Processing | VoiceState::Idle => BadgeTone::Warning,
            _ => BadgeTone::Danger,
        };

        let lang_label = match typing.language {
            TypingLanguage::Bangla => "Bangla",
            TypingLanguage::English => "English",
        };
        let encoding_label = match typing.output_encoding {
            OutputEncoding::Unicode => "Unicode (UTF-8)",
            OutputEncoding::BijoyAnsi => "Bijoy ANSI",
        };
        let target_label = hook
            .target_process
            .clone()
            .unwrap_or_else(|| "No active window".into());
        let caret_label = if hook.caret_available {
            "Native Caret"
        } else {
            "Window Fallback"
        };

        let mut grid = div().grid().grid_cols(2).gap_2p5().w_full();

        let mut hook_tile = Self::render_metric_pill(
            "Input Method & Hook",
            format!("{} ({lang_label})", format_input_mode_label(&typing.input_mode)),
            None,
            appearance,
        );
        hook_tile = hook_tile.child(div().flex().items_center().gap_2().child(hook_badge));

        grid = grid
            .child(hook_tile)
            .child(Self::render_metric_pill(
                "Voice & Output",
                encoding_label,
                Some((SharedString::from(voice_text), voice_tone)),
                appearance,
            ))
            .child(Self::render_metric_pill(
                "Focused Window",
                target_label,
                hook.target_elevated
                    .then(|| (SharedString::from("UIPI"), BadgeTone::Warning)),
                appearance,
            ))
            .child(Self::render_metric_pill(
                "Caret Tracking",
                caret_label,
                Some((
                    SharedString::from(format!("v{}", app_info.version)),
                    BadgeTone::Neutral,
                )),
                appearance,
            ));

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Live status", appearance))
            .child(grid)
    }

    fn render_quick_controls(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let snap = self.store.read(cx);
        let config = snap.config.clone();
        let typing = snap.typing_status.clone();
        let topbar_visible = snap.topbar_visible;
        let osk_visible = snap.osk_visible;
        let stats = snap.state.get_prediction_stats().unwrap_or_default();

        let current_encoding = match typing.output_encoding {
            OutputEncoding::Unicode => "Unicode",
            OutputEncoding::BijoyAnsi => "BijoyAnsi",
        };
        let current_preview_mode = match typing.preview_mode {
            TypingPreviewMode::ClassicPreview => "ClassicPreview",
            TypingPreviewMode::LiveInline => "LiveInline",
        };

        let store_enc = self.store.clone();
        let encoding_row = smooth_segment_row(
            "dash-encoding",
            "Output encoding",
            "Switch live output between Unicode UTF-8 and Bijoy ANSI",
            &[("Unicode", "Unicode"), ("BijoyAnsi", "Bijoy ANSI")],
            current_encoding,
            false,
            appearance,
            move |val, _, cx| {
                if val != current_encoding {
                    store_enc.update(cx, |s, cx| {
                        s.toggle_output_encoding(cx);
                    });
                }
            },
        );

        let store_preview_mode = self.store.clone();
        let preview_mode_row = smooth_segment_row(
            "dash-preview-mode",
            "Phonetic preview mode",
            "Floating candidate popup or direct inline transliteration",
            &[
                ("ClassicPreview", "Classic Preview"),
                ("LiveInline", "Live Inline"),
            ],
            current_preview_mode,
            false,
            appearance,
            move |val, _, cx| {
                let mode = if val == "LiveInline" {
                    TypingPreviewMode::LiveInline
                } else {
                    TypingPreviewMode::ClassicPreview
                };
                store_preview_mode.update(cx, |s, cx| {
                    s.set_preview_mode(mode, cx);
                });
            },
        );

        let store_color_mode = self.store.clone();
        let cfg_color = config.clone();
        let active_theme_name = theme_display_name(&config.appearance.active_theme);
        let color_mode_row = smooth_segment_row(
            "dash-color-mode",
            "Appearance mode",
            format!("Switch {active_theme_name} between Light, Dark, or Like Windows"),
            &[("dark", "Dark"), ("light", "Light"), ("system", "Like Windows")],
            config.appearance.color_mode.as_str(),
            false,
            appearance,
            move |val, _, cx| {
                let mut next = cfg_color.clone();
                next.appearance.color_mode = val.to_string();
                store_color_mode.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(true, format!("Color mode set to {val}."), cx);
                    }
                });
            },
        );

        let store_preview_win = self.store.clone();
        let cfg_preview = config.clone();
        let show_preview_row = arun_switch_row(
            "dash-show-preview-win",
            "Show candidate popup window",
            "Display floating candidate suggestions near text caret",
            config.phonetic.show_preview_window,
            false,
            appearance,
            move |checked, _, cx| {
                let mut next = cfg_preview.clone();
                next.phonetic.show_preview_window = checked;
                store_preview_win.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(true, "Phonetic preview mode updated.", cx);
                    }
                });
            },
        );

        let store_low_perf = self.store.clone();
        let cfg_perf = config.clone();
        let low_perf_row = arun_switch_row(
            "dash-low-perf",
            "Low-performance mode",
            "Use solid surfaces with zero backdrop blur for older hardware",
            config.appearance.low_performance_mode,
            false,
            appearance,
            move |checked, _, cx| {
                let mut next = cfg_perf.clone();
                next.appearance.low_performance_mode = checked;
                store_low_perf.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(true, "Performance mode updated.", cx);
                    }
                });
            },
        );

        let store_pause = self.store.clone();
        let pause_learning_row = arun_switch_row(
            "dash-pause-learning",
            "Pause local word learning",
            "Temporarily stop recording next-word predictions in SQLite",
            config.prediction.learning_paused,
            false,
            appearance,
            move |checked, _, cx| {
                store_pause.update(cx, |s, cx| {
                    if s.set_learning_paused(checked, cx).is_ok() {
                        s.set_feedback(
                            true,
                            if checked {
                                "Local word learning paused."
                            } else {
                                "Local word learning resumed."
                            },
                            cx,
                        );
                    }
                });
            },
        );

        let store_topbar = self.store.clone();
        let store_osk = self.store.clone();
        let overlays_row = smooth_row(
            "Desktop overlays",
            "Quick launch floating tools without taking focus from apps",
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(arun_button(
                    "dash-toggle-topbar",
                    if topbar_visible {
                        "Hide Top Bar"
                    } else {
                        "Show Top Bar"
                    },
                    if topbar_visible {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    false,
                    appearance,
                    move |_, _, cx| {
                        store_topbar.update(cx, |s, cx| {
                            let next = s.toggle_topbar(cx);
                            s.set_feedback(
                                true,
                                if next {
                                    "Floating Top Bar shown."
                                } else {
                                    "Floating Top Bar hidden."
                                },
                                cx,
                            );
                        });
                    },
                ))
                .child(arun_button(
                    "dash-toggle-osk",
                    if osk_visible {
                        "Hide Keyboard"
                    } else {
                        "On-Screen Keyboard"
                    },
                    if osk_visible {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    false,
                    appearance,
                    move |_, _, cx| {
                        store_osk.update(cx, |s, cx| {
                            let next = s.toggle_osk(cx);
                            s.set_feedback(
                                true,
                                if next {
                                    "On-Screen Keyboard shown."
                                } else {
                                    "On-Screen Keyboard hidden."
                                },
                                cx,
                            );
                        });
                    },
                )),
            appearance,
        );

        let store_jump = self.store.clone();
        let store_clear = self.store.clone();
        let memory_row = smooth_row(
            "Prediction memory & privacy",
            SharedString::from(format!(
                "{} words · {} bigrams · {} trigrams ({})",
                format_count(stats.word_count),
                format_count(stats.bigram_count),
                format_count(stats.trigram_count),
                format_memory_bytes(stats.memory_bytes),
            )),
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(arun_button(
                    "dash-open-prediction",
                    "Excluded apps",
                    ButtonVariant::Secondary,
                    false,
                    appearance,
                    move |_, _, cx| {
                        store_jump.update(cx, |s, cx| {
                            s.set_active_tab(StudioTab::Prediction, cx);
                        });
                    },
                ))
                .child(arun_button(
                    "dash-clear-history",
                    "Clear history",
                    ButtonVariant::Danger,
                    false,
                    appearance,
                    move |_, _, cx| {
                        store_clear.update(cx, |s, cx| {
                            let _ = s.clear_learned_history(cx);
                        });
                    },
                )),
            appearance,
        );

        let store_reset = self.store.clone();
        let reset_row = smooth_action_row(
            "dash-reset-defaults",
            "Reset all settings",
            "Restore factory defaults across keyboard, voice, and appearance",
            "Reset defaults",
            ButtonVariant::Secondary,
            false,
            appearance,
            move |_, _, cx| {
                store_reset.update(cx, |s, cx| {
                    let _ = s.reset_config(cx);
                });
            },
        );

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Quick settings", appearance))
            .child(encoding_row)
            .child(preview_mode_row)
            .child(color_mode_row)
            .child(show_preview_row)
            .child(low_perf_row)
            .child(pause_learning_row)
            .child(section_label("Shortcuts & Storage", appearance))
            .child(overlays_row)
            .child(memory_row)
            .child(reset_row)
    }
}

impl Render for DashboardScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = main_window_appearance(self.store.read(cx));

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(self.render_overview_grid(&appearance, cx))
            .child(self.render_quick_controls(&appearance, cx))
    }
}
