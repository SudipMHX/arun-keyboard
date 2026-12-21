//! Dashboard screen: System Readiness, Live Typing Status, and Quick Settings.

use arun_core::{OutputEncoding, TypingLanguage, TypingPreviewMode, VoiceState, WindowKind};
use gpui::{div, prelude::*, px, Context, Entity, FontWeight, SharedString, Subscription, Window};

use crate::app_bridge::{ArunStore, StudioTab};
use crate::ui::components::{
    arun_button, arun_card, arun_segmented_control, arun_switch_row, badge, section_header,
    BadgeTone, ButtonVariant,
};
use crate::ui::screens::{format_count, format_input_mode_label, format_memory_bytes};
use crate::ui::themes::{resolve_window_appearance, theme_display_name, ResolvedAppearance};

/// Dashboard hub showing live IME/hook readiness and quick atomic configuration controls.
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

    fn render_metric_tile(
        label: &'static str,
        value: SharedString,
        monospace: bool,
        appearance: &ResolvedAppearance,
    ) -> impl IntoElement {
        let p = &appearance.palette;
        let mut val_el = div()
            .mt_1()
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(p.text_primary)
            .child(value);
        if monospace {
            val_el = val_el.font_family(appearance.font_mono);
        }

        div()
            .flex()
            .flex_col()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .px_3()
            .py_2p5()
            .child(
                div()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text_muted)
                    .child(label),
            )
            .child(val_el)
    }

    fn render_readiness_grid(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let snap = self.store.read(cx);
        let app_info = snap.state.app_info();
        let typing = &snap.typing_status;
        let hook = &snap.hook_status;
        let p = &appearance.palette;

        let mut root = div().flex().flex_col().gap_4();

        if hook.target_elevated {
            let process_suffix = hook
                .target_process
                .as_deref()
                .map(|name| format!(" ({name})"))
                .unwrap_or_default();
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(p.warning.alpha(0.45))
                    .bg(p.warning_bg)
                    .px_4()
                    .py_3()
                    .text_xs()
                    .text_color(p.warning)
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(SharedString::from(format!(
                                "Elevated target window detected{process_suffix}"
                            ))),
                    )
                    .child(
                        "Windows UIPI restricts standard desktop apps from injecting Bangla keystrokes \
                         into elevated/Administrator windows. Focus a standard application or run ARUN \
                         with matching privileges.",
                    ),
            );
        }

        let hook_ready = hook.hook_installed || app_info.hook_ready;
        let hook_badge = if hook.hook_installed {
            badge("Installed", BadgeTone::Success, appearance)
        } else if app_info.hook_ready {
            badge("Ready", BadgeTone::Success, appearance)
        } else {
            badge("Standby", BadgeTone::Warning, appearance)
        };

        let voice_badge = match typing.voice_state {
            VoiceState::Listening => badge("Listening", BadgeTone::Success, appearance),
            VoiceState::Processing => badge("Processing", BadgeTone::Warning, appearance),
            VoiceState::Error => badge("Error", BadgeTone::Danger, appearance),
            VoiceState::Idle => {
                if app_info.voice_ready {
                    badge("Ready", BadgeTone::Success, appearance)
                } else {
                    badge("Setup Needed", BadgeTone::Warning, appearance)
                }
            }
        };

        let _ = hook_ready;

        let readiness_card = arun_card(appearance)
            .gap_4()
            .child(section_header(
                "System Readiness",
                "Win32 hook, caret & foreground target diagnostics",
                Some((
                    SharedString::from(format!("v{}", app_info.version)),
                    BadgeTone::Neutral,
                )),
                appearance,
            ))
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .rounded(px(appearance.radius_sm_px()))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.elevated)
                            .p_3()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_muted)
                                    .child("Keyboard Hook"),
                            )
                            .child(div().flex().child(hook_badge)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .rounded(px(appearance.radius_sm_px()))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.elevated)
                            .p_3()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_muted)
                                    .child("Voice Pipeline"),
                            )
                            .child(div().flex().child(voice_badge)),
                    )
                    .child(Self::render_metric_tile(
                        "Focused Target",
                        SharedString::from(
                            hook.target_process
                                .clone()
                                .unwrap_or_else(|| "No active target".into()),
                        ),
                        true,
                        appearance,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .rounded(px(appearance.radius_sm_px()))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.elevated)
                            .px_3()
                            .py_2p5()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_muted)
                                    .child("Caret & Elevation"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_primary)
                                    .child(if hook.caret_available {
                                        "Native Caret"
                                    } else {
                                        "Window Fallback"
                                    })
                                    .when(hook.target_elevated, |this| {
                                        this.child(badge("UIPI", BadgeTone::Warning, appearance))
                                    }),
                            ),
                    ),
            );

        let lang_label = match typing.language {
            TypingLanguage::Bangla => "Bangla",
            TypingLanguage::English => "English",
        };
        let preview_label = match typing.preview_mode {
            TypingPreviewMode::ClassicPreview => "Classic Preview",
            TypingPreviewMode::LiveInline => "Live Inline",
        };
        let encoding_label = match typing.output_encoding {
            OutputEncoding::Unicode => "Unicode (UTF-8)",
            OutputEncoding::BijoyAnsi => "Bijoy ANSI",
        };

        let status_card = arun_card(appearance)
            .gap_4()
            .child(section_header(
                "Live Typing Status",
                "Synchronized with Rust AppState",
                Some((SharedString::from(lang_label), BadgeTone::Accent)),
                appearance,
            ))
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_3()
                    .child(Self::render_metric_tile(
                        "Active Method",
                        SharedString::from(format_input_mode_label(&typing.input_mode)),
                        false,
                        appearance,
                    ))
                    .child(Self::render_metric_tile(
                        "Preview Mode",
                        SharedString::from(preview_label),
                        false,
                        appearance,
                    ))
                    .child(Self::render_metric_tile(
                        "Output Encoding",
                        SharedString::from(encoding_label),
                        false,
                        appearance,
                    ))
                    .child(Self::render_metric_tile(
                        "Platform",
                        SharedString::from(format!(
                            "{} · {:?}",
                            app_info.platform, typing.voice_state
                        )),
                        false,
                        appearance,
                    )),
            );

        root.child(
            div()
                .grid()
                .grid_cols(2)
                .gap_4()
                .child(readiness_card)
                .child(status_card),
        )
    }

    fn render_quick_settings(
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
        let p = &appearance.palette;

        let store_topbar = self.store.clone();
        let store_osk = self.store.clone();
        let store_reset = self.store.clone();
        let store_enc = self.store.clone();
        let store_preview_mode = self.store.clone();
        let store_preview_win = self.store.clone();
        let store_low_perf = self.store.clone();
        let store_pause = self.store.clone();
        let store_color_mode = self.store.clone();
        let store_jump = self.store.clone();
        let store_clear = self.store.clone();

        let current_encoding = match typing.output_encoding {
            OutputEncoding::Unicode => "Unicode",
            OutputEncoding::BijoyAnsi => "BijoyAnsi",
        };
        let current_preview_mode = match typing.preview_mode {
            TypingPreviewMode::ClassicPreview => "ClassicPreview",
            TypingPreviewMode::LiveInline => "LiveInline",
        };

        let header_actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(arun_button(
                "dash-toggle-topbar",
                if topbar_visible {
                    "Hide Floating Top Bar"
                } else {
                    "Floating Top Bar"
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
                    "Hide On-Screen Keyboard"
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
            ))
            .child(arun_button(
                "dash-reset-defaults",
                "Reset Defaults",
                ButtonVariant::Secondary,
                false,
                appearance,
                move |_, _, cx| {
                    store_reset.update(cx, |s, cx| {
                        let _ = s.reset_config(cx);
                    });
                },
            ));

        let encoding_row = div()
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
                            .child("Output Encoding"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Switch live output between Unicode UTF-8 and Bijoy ANSI"),
                    ),
            )
            .child(arun_segmented_control(
                "dash-encoding",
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
            ));

        let preview_mode_row = div()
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
                            .child("Phonetic Preview Mode"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Choose floating candidate popup or direct live inline typing"),
                    ),
            )
            .child(arun_segmented_control(
                "dash-preview-mode",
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
            ));

        let cfg_preview = config.clone();
        let show_preview_row = arun_switch_row(
            "dash-show-preview-win",
            "Show Phonetic Preview Window",
            "Persist floating candidate popup preference in ARUN config",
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

        let cfg_perf = config.clone();
        let low_perf_row = arun_switch_row(
            "dash-low-perf",
            "Low Performance Mode",
            "Disable backdrop blur and heavy gradients for low-spec PCs",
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

        let pause_learning_row = arun_switch_row(
            "dash-pause-learning",
            "Pause Local Word Learning",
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

        let cfg_color = config.clone();
        let active_theme_name = theme_display_name(&config.appearance.active_theme);
        let color_mode_row = div()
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
                            .child("Appearance Color Mode"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(SharedString::from(format!(
                                "Switch {active_theme_name} between System, Light, or Dark"
                            ))),
                    ),
            )
            .child(arun_segmented_control(
                "dash-color-mode",
                &[("system", "System"), ("light", "Light"), ("dark", "Dark")],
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
            ));

        let memory_footer = div()
            .flex()
            .flex_wrap()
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
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_primary)
                                    .child("Prediction Memory & Privacy"),
                            )
                            .child(badge(
                                format_memory_bytes(stats.memory_bytes),
                                BadgeTone::Accent,
                                appearance,
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(SharedString::from(format!(
                                "{} words · {} bigrams · {} trigrams stored locally",
                                format_count(stats.word_count),
                                format_count(stats.bigram_count),
                                format_count(stats.trigram_count),
                            ))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(arun_button(
                        "dash-open-prediction",
                        "Privacy & Excluded Apps",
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
                        "Clear Learned History",
                        ButtonVariant::Danger,
                        false,
                        appearance,
                        move |_, _, cx| {
                            store_clear.update(cx, |s, cx| {
                                let _ = s.clear_learned_history(cx);
                            });
                        },
                    )),
            );

        arun_card(appearance)
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(div().flex_1().min_w(px(220.0)).child(section_header(
                        "Quick Settings",
                        "Changes validate and persist atomically to ARUN config & live IME",
                        None,
                        appearance,
                    )))
                    .child(header_actions),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_3()
                    .child(encoding_row)
                    .child(preview_mode_row)
                    .child(show_preview_row)
                    .child(low_perf_row)
                    .child(pause_learning_row)
                    .child(color_mode_row),
            )
            .child(memory_footer)
    }
}

impl Render for DashboardScreen {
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
            .child(self.render_readiness_grid(&appearance, cx))
            .child(self.render_quick_settings(&appearance, cx))
    }
}
