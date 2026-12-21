//! Voice Typing Studio screen: live controls, STT providers, microphones, VAD timing, and Cloud BYOK.

use arun_core::{VoiceState, WindowKind};
use arun_runtime::voice_runtime::{list_voice_microphones, list_voice_providers};
use arun_runtime::VoiceProviderSummary;
use arun_voice::AudioDeviceInfo;
use gpui::{
    div, prelude::*, px, relative, Context, CursorStyle, Entity, FontWeight, Role, SharedString,
    Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_card, arun_switch_row, badge, bangla_font, section_header, ArunTextInput,
    BadgeTone, ButtonVariant,
};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

const SPOKEN_COMMANDS: [(&str, &str); 4] = [
    ("দাঁড়ি", "।"),
    ("কমা", ","),
    ("প্রশ্নবোধক", "?"),
    ("নতুন লাইন", "↵ \\n"),
];

const LANGUAGE_OPTIONS: [(&str, &str, &str); 2] = [
    ("bn-BD", "বাংলা (bn-BD)", "Bangla (Bangladesh)"),
    ("en-US", "English (en-US)", "English (US)"),
];

/// Voice Typing Studio screen wired to `VoiceRuntime` and `ArunConfig::voice`.
pub struct VoiceScreen {
    store: Entity<ArunStore>,
    _subscription: Subscription,
    providers: Vec<VoiceProviderSummary>,
    microphones: Vec<AudioDeviceInfo>,
    silence_input: Entity<ArunTextInput>,
    max_utterance_input: Entity<ArunTextInput>,
    cloud_endpoint_input: Entity<ArunTextInput>,
    cloud_model_input: Entity<ArunTextInput>,
    api_key_input: Entity<ArunTextInput>,
    last_synced_silence: u32,
    last_synced_max_utterance: u32,
    last_synced_endpoint: String,
    last_synced_model: String,
    timing_error: Option<String>,
    key_status_note: Option<String>,
    local_error: Option<String>,
}

impl VoiceScreen {
    /// Creates a new [`VoiceScreen`] bound to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (appearance, voice_cfg, providers, microphones) = {
            let snap = store.read(cx);
            let appearance = resolve_window_appearance(
                &snap.config.appearance,
                WindowKind::Main,
                snap.system_is_dark,
            );
            let providers = list_voice_providers(&snap.state);
            let microphones = list_voice_microphones().unwrap_or_default();
            (
                appearance,
                snap.config.voice.clone(),
                providers,
                microphones,
            )
        };

        let silence_input = cx.new(|cx| {
            ArunTextInput::new("1500", appearance.clone(), cx)
                .with_monospace(true)
                .with_text(voice_cfg.silence_timeout_ms.to_string())
        });
        let max_utterance_input = cx.new(|cx| {
            ArunTextInput::new("30000", appearance.clone(), cx)
                .with_monospace(true)
                .with_text(voice_cfg.max_utterance_ms.to_string())
        });
        let cloud_endpoint_input = cx.new(|cx| {
            ArunTextInput::new(
                "https://api.openai.com/v1/audio/transcriptions",
                appearance.clone(),
                cx,
            )
            .with_monospace(true)
            .with_text(voice_cfg.cloud_endpoint.clone())
        });
        let cloud_model_input = cx.new(|cx| {
            ArunTextInput::new("whisper-large-v3-turbo", appearance.clone(), cx)
                .with_monospace(true)
                .with_text(voice_cfg.cloud_model.clone())
        });
        let api_key_input = cx.new(|cx| {
            ArunTextInput::new("Paste API key (e.g. sk-...)", appearance, cx)
                .with_masked(true)
                .with_monospace(true)
        });

        let subscription = cx.observe(&store, |this, store, cx| {
            let (appearance, voice_cfg, providers) = {
                let snap = store.read(cx);
                let appearance = resolve_window_appearance(
                    &snap.config.appearance,
                    WindowKind::Main,
                    snap.system_is_dark,
                );
                let providers = list_voice_providers(&snap.state);
                (appearance, snap.config.voice.clone(), providers)
            };

            this.providers = providers;

            if this.last_synced_silence != voice_cfg.silence_timeout_ms {
                this.last_synced_silence = voice_cfg.silence_timeout_ms;
                this.silence_input.update(cx, |input, cx| {
                    input.set_text(voice_cfg.silence_timeout_ms.to_string(), cx);
                });
            }
            if this.last_synced_max_utterance != voice_cfg.max_utterance_ms {
                this.last_synced_max_utterance = voice_cfg.max_utterance_ms;
                this.max_utterance_input.update(cx, |input, cx| {
                    input.set_text(voice_cfg.max_utterance_ms.to_string(), cx);
                });
            }
            if this.last_synced_endpoint != voice_cfg.cloud_endpoint {
                this.last_synced_endpoint = voice_cfg.cloud_endpoint.clone();
                this.cloud_endpoint_input.update(cx, |input, cx| {
                    input.set_text(voice_cfg.cloud_endpoint.clone(), cx);
                });
            }
            if this.last_synced_model != voice_cfg.cloud_model {
                this.last_synced_model = voice_cfg.cloud_model.clone();
                this.cloud_model_input.update(cx, |input, cx| {
                    input.set_text(voice_cfg.cloud_model.clone(), cx);
                });
            }

            for entity in [
                &this.silence_input,
                &this.max_utterance_input,
                &this.cloud_endpoint_input,
                &this.cloud_model_input,
                &this.api_key_input,
            ] {
                entity.update(cx, |input, cx| {
                    input.set_appearance(appearance.clone(), cx);
                });
            }

            cx.notify();
        });

        Self {
            store,
            _subscription: subscription,
            providers,
            microphones,
            silence_input,
            max_utterance_input,
            cloud_endpoint_input,
            cloud_model_input,
            api_key_input,
            last_synced_silence: voice_cfg.silence_timeout_ms,
            last_synced_max_utterance: voice_cfg.max_utterance_ms,
            last_synced_endpoint: voice_cfg.cloud_endpoint,
            last_synced_model: voice_cfg.cloud_model,
            timing_error: None,
            key_status_note: None,
            local_error: None,
        }
    }

    fn refresh_microphones(&mut self, cx: &mut Context<Self>) {
        match list_voice_microphones() {
            Ok(devices) => {
                self.microphones = devices;
                self.local_error = None;
            }
            Err(err) => {
                self.local_error = Some(err);
            }
        }
        cx.notify();
    }

    fn save_vad_timing(&mut self, cx: &mut Context<Self>) {
        let silence_raw = self.silence_input.read(cx).text().trim().to_string();
        let max_raw = self.max_utterance_input.read(cx).text().trim().to_string();

        let Ok(silence_ms) = silence_raw.parse::<u32>() else {
            self.timing_error =
                Some("Silence timeout must be a whole number (500–10000 ms).".into());
            cx.notify();
            return;
        };
        if !(500..=10_000).contains(&silence_ms) {
            self.timing_error = Some("Silence timeout must be between 500 and 10000 ms.".into());
            cx.notify();
            return;
        }

        let Ok(max_ms) = max_raw.parse::<u32>() else {
            self.timing_error =
                Some("Max utterance must be a whole number (3000–120000 ms).".into());
            cx.notify();
            return;
        };
        if !(3_000..=120_000).contains(&max_ms) {
            self.timing_error = Some("Max utterance must be between 3000 and 120000 ms.".into());
            cx.notify();
            return;
        }

        self.timing_error = None;
        let mut next = self.store.read(cx).config.clone();
        next.voice.silence_timeout_ms = silence_ms;
        next.voice.max_utterance_ms = max_ms;
        self.store.update(cx, |s, cx| {
            if s.update_config(next, cx).is_ok() {
                s.set_feedback(true, "Voice VAD timing parameters updated.", cx);
            }
        });
    }

    fn save_cloud_config(&mut self, cx: &mut Context<Self>) {
        let endpoint = self.cloud_endpoint_input.read(cx).text().trim().to_string();
        let model_raw = self.cloud_model_input.read(cx).text().trim().to_string();
        let model = if model_raw.is_empty() {
            "whisper-large-v3-turbo".to_string()
        } else {
            model_raw
        };

        let mut next = self.store.read(cx).config.clone();
        next.voice.cloud_endpoint = endpoint;
        next.voice.cloud_model = model;
        self.store.update(cx, |s, cx| {
            if s.update_config(next, cx).is_ok() {
                s.set_feedback(true, "Cloud Whisper endpoint and model saved.", cx);
            }
        });
    }

    fn apply_api_key(&mut self, clear: bool, cx: &mut Context<Self>) {
        let key_opt = if clear {
            None
        } else {
            let text = self.api_key_input.read(cx).text().trim().to_string();
            if text.is_empty() {
                None
            } else {
                Some(text)
            }
        };

        let pill = self
            .store
            .update(cx, |s, cx| s.set_voice_api_key(key_opt, cx));
        self.api_key_input.update(cx, |input, cx| {
            input.set_text(String::new(), cx);
        });
        self.key_status_note = Some(if pill.has_api_key {
            "API key applied in RAM (never saved to config.json).".into()
        } else {
            "Runtime API key cleared from RAM.".into()
        });
        cx.notify();
    }

    fn render_studio_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (config, voice_pill, voice_level, voice_speech_active) = {
            let snap = self.store.read(cx);
            (
                snap.config.clone(),
                snap.voice_pill.clone(),
                snap.voice_level,
                snap.voice_speech_active,
            )
        };
        let p = &appearance.palette;
        let shortcut_label = if config.shortcuts.voice_typing.is_empty() {
            "Ctrl+Shift+V".to_string()
        } else {
            config.shortcuts.voice_typing.clone()
        };

        let (state_label, state_tone) = match voice_pill.state {
            VoiceState::Idle => ("Idle", BadgeTone::Neutral),
            VoiceState::Listening => ("Listening", BadgeTone::Success),
            VoiceState::Processing => ("Processing", BadgeTone::Warning),
            VoiceState::Error => ("Error", BadgeTone::Danger),
        };
        let is_active = matches!(
            voice_pill.state,
            VoiceState::Listening | VoiceState::Processing
        );

        let primary_action_btn = if is_active {
            arun_button(
                "voice-stop-btn",
                "Stop Voice Typing",
                ButtonVariant::Danger,
                false,
                appearance,
                cx.listener(|this, _, _, cx| {
                    this.local_error = None;
                    if let Err(err) = this.store.update(cx, |s, cx| s.stop_voice(cx)) {
                        this.local_error = Some(err);
                        cx.notify();
                    }
                }),
            )
        } else {
            arun_button(
                "voice-start-btn",
                "Start Voice Typing",
                ButtonVariant::Primary,
                false,
                appearance,
                cx.listener(|this, _, _, cx| {
                    this.local_error = None;
                    if let Err(err) = this.store.update(cx, |s, cx| s.start_voice(cx)) {
                        this.local_error = Some(err);
                        cx.notify();
                    }
                }),
            )
        };

        let toggle_btn = arun_button(
            "voice-toggle-btn",
            "Toggle",
            ButtonVariant::Secondary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                this.local_error = None;
                if let Err(err) = this.store.update(cx, |s, cx| s.toggle_voice(cx)) {
                    this.local_error = Some(err);
                    cx.notify();
                }
            }),
        );

        let store_enable = self.store.clone();
        let cfg_enable = config.clone();
        let enable_row = arun_switch_row(
            "voice-enabled-switch",
            "Enable Voice Typing",
            "Allow Ctrl+Shift+V hotkey and system tray Voice Typing activation.",
            config.voice.enabled,
            false,
            appearance,
            move |checked, _, cx| {
                let mut next = cfg_enable.clone();
                next.voice.enabled = checked;
                store_enable.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(
                            true,
                            if checked {
                                "Voice Typing enabled."
                            } else {
                                "Voice Typing disabled."
                            },
                            cx,
                        );
                    }
                });
            },
        );

        let clamped_level = voice_level.clamp(0.0, 1.0);
        let meter_percent = (clamped_level * 100.0).round() as u32;
        let transcript_text = if !voice_pill.interim_text.trim().is_empty() {
            voice_pill.interim_text.clone()
        } else if !voice_pill.final_text.trim().is_empty() {
            voice_pill.final_text.clone()
        } else {
            "Start a voice test to preview live Bangla or English output.".to_string()
        };

        let meters_row = div()
            .grid()
            .grid_cols(2)
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.elevated)
                    .px_4()
                    .py_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_primary)
                                    .child("Live Audio Meter"),
                            )
                            .child(
                                div()
                                    .font_family(appearance.font_mono)
                                    .text_color(p.text_muted)
                                    .child(SharedString::from(if voice_speech_active {
                                        format!("Speech Active · {meter_percent}%")
                                    } else {
                                        format!("{meter_percent}%")
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(10.0))
                            .rounded_full()
                            .bg(p.solid)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(clamped_level)).rounded_full().bg(
                                if voice_speech_active {
                                    p.accent
                                } else {
                                    p.accent_secondary
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.elevated)
                    .px_4()
                    .py_3()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_primary)
                            .child("Transcript Preview"),
                    )
                    .child(
                        div()
                            .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                            .text_sm()
                            .text_color(p.text_primary)
                            .child(SharedString::from(transcript_text)),
                    ),
            );

        let effective_error = if voice_pill.state == VoiceState::Error {
            Some(
                voice_pill
                    .error_message
                    .clone()
                    .unwrap_or_else(|| "Voice typing encountered an error.".into()),
            )
        } else {
            self.local_error.clone()
        };

        let mut card = arun_card(appearance)
            .gap_3p5()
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
                                            .child("Voice Typing Studio"),
                                    )
                                    .child(badge(state_label, state_tone, appearance)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(SharedString::from(format!(
                                        "Dictate Bangla & English anywhere via {shortcut_label} with automatic spoken punctuation"
                                    ))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(primary_action_btn)
                            .child(toggle_btn),
                    ),
            )
            .child(enable_row)
            .child(meters_row);

        if let Some(err_msg) = effective_error {
            card = card.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(p.danger.alpha(0.35))
                    .bg(p.danger_bg)
                    .px_4()
                    .py_2p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.0))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.danger)
                            .child(SharedString::from(err_msg)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(arun_button(
                                "voice-error-retry",
                                "Retry",
                                ButtonVariant::Secondary,
                                false,
                                appearance,
                                cx.listener(|this, _, _, cx| {
                                    this.local_error = None;
                                    if let Err(err) =
                                        this.store.update(cx, |s, cx| s.start_voice(cx))
                                    {
                                        this.local_error = Some(err);
                                        cx.notify();
                                    }
                                }),
                            ))
                            .child(arun_button(
                                "voice-error-dismiss",
                                "Dismiss",
                                ButtonVariant::Ghost,
                                false,
                                appearance,
                                cx.listener(|this, _, _, cx| {
                                    this.local_error = None;
                                    this.store.update(cx, |s, cx| {
                                        s.dismiss_voice_error(cx);
                                    });
                                    cx.notify();
                                }),
                            )),
                    ),
            );
        }

        card
    }

    fn render_providers_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let config = self.store.read(cx).config.clone();
        let p = &appearance.palette;
        let web_speech_selected = config.voice.provider == "web-speech";

        let mut grid = div().grid().grid_cols(2).gap_3();
        for (idx, provider) in self.providers.iter().enumerate() {
            let selected = config.voice.provider == provider.id;
            let store = self.store.clone();
            let cfg_clone = config.clone();
            let prov_id = provider.id.clone();
            let prov_name = provider.name.clone();
            let hover_border = p.border_strong;
            let focus_ring = p.accent;

            let mut badges_row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1p5()
                .child(badge(
                    if provider.is_offline {
                        "Offline"
                    } else {
                        "Online"
                    },
                    if provider.is_offline {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Neutral
                    },
                    appearance,
                ));

            if provider.supports_bangla {
                badges_row = badges_row.child(badge("Bangla", BadgeTone::Neutral, appearance));
            }
            if provider.supports_english {
                badges_row = badges_row.child(badge("English", BadgeTone::Neutral, appearance));
            }
            badges_row = badges_row.child(badge(
                provider.license.clone(),
                BadgeTone::Neutral,
                appearance,
            ));

            let mut card = div()
                .id(("voice-provider", idx))
                .role(Role::RadioButton)
                .aria_selected(selected)
                .aria_label(SharedString::from(provider.name.clone()))
                .focusable()
                .tab_stop(true)
                .cursor(CursorStyle::PointingHand)
                .flex()
                .flex_col()
                .justify_between()
                .gap_2p5()
                .rounded(px(appearance.radius_md_px()))
                .border_1()
                .border_color(if selected { p.accent } else { p.border })
                .bg(if selected { p.accent_soft } else { p.elevated })
                .p_4()
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, _, cx| {
                    let mut next = cfg_clone.clone();
                    next.voice.provider = prov_id.clone();
                    store.update(cx, |s, cx| {
                        if s.update_config(next, cx).is_ok() {
                            s.set_feedback(
                                true,
                                format!("Switched STT provider to {prov_name}."),
                                cx,
                            );
                        }
                    });
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text_primary)
                                        .child(SharedString::from(provider.name.clone())),
                                )
                                .child(badge(
                                    if provider.available {
                                        "Ready"
                                    } else {
                                        "Setup Needed"
                                    },
                                    if provider.available {
                                        BadgeTone::Success
                                    } else {
                                        BadgeTone::Warning
                                    },
                                    appearance,
                                )),
                        )
                        .child(badges_row)
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child(SharedString::from(provider.privacy_note.clone())),
                        ),
                )
                .child(
                    div()
                        .border_t_1()
                        .border_color(p.border)
                        .pt_2()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(SharedString::from(format!(
                            "Limitations: {}",
                            provider.limitations
                        ))),
                );

            if !selected {
                card = card.hover(move |s| s.border_color(hover_border));
            }
            grid = grid.child(card);
        }

        let mut section = arun_card(appearance).gap_3p5().child(section_header(
            "Speech-to-Text Providers",
            "Choose between 100% offline local models or BYOK Cloud Whisper",
            None,
            appearance,
        ));

        if web_speech_selected {
            section = section.child(
                div()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(p.warning.alpha(0.45))
                    .bg(p.warning_bg)
                    .px_4()
                    .py_2p5()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.warning)
                    .child(
                        "Web Speech API requires a browser/WebView2 SpeechRecognition bridge and is \
                         unavailable in GPUI Native mode. Select Local Whisper, Sherpa-ONNX, or \
                         Cloud Whisper (BYOK) for native voice typing.",
                    ),
            );
        }

        section.child(grid)
    }

    fn render_hardware_and_mode_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let config = self.store.read(cx).config.clone();
        let p = &appearance.palette;
        let shortcut_label = if config.shortcuts.voice_typing.is_empty() {
            "Ctrl+Shift+V".to_string()
        } else {
            config.shortcuts.voice_typing.clone()
        };

        // Microphone list panel
        let mut mic_list = div().flex().flex_col().gap_1p5();
        let default_selected = config.voice.microphone_id.is_none();
        let store_default_mic = self.store.clone();
        let cfg_default_mic = config.clone();
        let hover_bg = p.hover;
        let focus_ring = p.accent;

        let mut default_btn = div()
            .id("voice-mic-default")
            .role(Role::RadioButton)
            .aria_selected(default_selected)
            .focusable()
            .tab_stop(true)
            .cursor(CursorStyle::PointingHand)
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(if default_selected { p.accent } else { p.border })
            .bg(if default_selected {
                p.accent_soft
            } else {
                p.solid
            })
            .px_2p5()
            .py_1p5()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text_primary)
            .focus_visible(move |s| s.border_2().border_color(focus_ring))
            .on_click(move |_, _, cx| {
                let mut next = cfg_default_mic.clone();
                next.voice.microphone_id = None;
                store_default_mic.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(true, "Selected system default microphone.", cx);
                    }
                });
            })
            .child("System Default Microphone");
        if !default_selected {
            default_btn = default_btn.hover(move |s| s.bg(hover_bg));
        }
        mic_list = mic_list.child(default_btn);

        for (idx, mic) in self.microphones.iter().enumerate() {
            let selected = config.voice.microphone_id.as_deref() == Some(mic.id.as_str());
            let store_mic = self.store.clone();
            let cfg_mic = config.clone();
            let mic_id = mic.id.clone();
            let mic_name = mic.name.clone();
            let label = format!(
                "{}{} · {} kHz",
                mic.name,
                if mic.is_default { " (Default)" } else { "" },
                (mic.sample_rate as f32 / 1000.0).round() as u32
            );

            let mut item = div()
                .id(("voice-mic-item", idx))
                .role(Role::RadioButton)
                .aria_selected(selected)
                .focusable()
                .tab_stop(true)
                .cursor(CursorStyle::PointingHand)
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(if selected { p.accent } else { p.border })
                .bg(if selected { p.accent_soft } else { p.solid })
                .px_2p5()
                .py_1p5()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_primary)
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, _, cx| {
                    let mut next = cfg_mic.clone();
                    next.voice.microphone_id = Some(mic_id.clone());
                    store_mic.update(cx, |s, cx| {
                        if s.update_config(next, cx).is_ok() {
                            s.set_feedback(true, format!("Selected microphone: {mic_name}"), cx);
                        }
                    });
                })
                .child(SharedString::from(label));
            if !selected {
                item = item.hover(move |s| s.bg(hover_bg));
            }
            mic_list = mic_list.child(item);
        }

        let mic_panel = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .p_3p5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text_primary)
                            .child("Microphone"),
                    )
                    .child(arun_button(
                        "voice-refresh-mics",
                        "Refresh",
                        ButtonVariant::Secondary,
                        false,
                        appearance,
                        cx.listener(|this, _, _, cx| {
                            this.refresh_microphones(cx);
                        }),
                    )),
            )
            .child(mic_list);

        // Language panel
        let mut lang_grid = div().grid().grid_cols(2).gap_2();
        for (value, label, sublabel) in LANGUAGE_OPTIONS {
            let selected = config.voice.language == value;
            let store_lang = self.store.clone();
            let cfg_lang = config.clone();
            let mut btn = div()
                .id(SharedString::from(format!("voice-lang-{value}")))
                .role(Role::RadioButton)
                .aria_selected(selected)
                .focusable()
                .tab_stop(true)
                .cursor(CursorStyle::PointingHand)
                .flex()
                .flex_col()
                .gap_0p5()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(if selected { p.accent } else { p.border })
                .bg(if selected { p.accent } else { p.solid })
                .text_color(if selected {
                    p.pill_text
                } else {
                    p.text_primary
                })
                .px_3()
                .py_2()
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, _, cx| {
                    let mut next = cfg_lang.clone();
                    next.voice.language = value.to_string();
                    store_lang.update(cx, |s, cx| {
                        if s.update_config(next, cx).is_ok() {
                            s.set_feedback(true, format!("Voice language set to {label}."), cx);
                        }
                    });
                })
                .child(
                    div()
                        .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                        .text_xs()
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .opacity(if selected { 0.85 } else { 0.7 })
                        .child(sublabel),
                );
            if !selected {
                btn = btn.hover(move |s| s.bg(hover_bg));
            }
            lang_grid = lang_grid.child(btn);
        }

        let lang_panel = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .p_3p5()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.text_primary)
                    .child("Recognition Language"),
            )
            .child(lang_grid);

        // Activation Mode panel
        let mode_options = [
            (
                "ptt",
                "Push-to-Talk",
                format!("Hold {shortcut_label}"),
                true,
            ),
            ("toggle", "Toggle", format!("Press {shortcut_label}"), false),
        ];
        let mut mode_grid = div().grid().grid_cols(2).gap_2();
        for (id, title, sub, is_ptt) in mode_options {
            let selected = config.voice.push_to_talk == is_ptt;
            let store_mode = self.store.clone();
            let cfg_mode = config.clone();
            let mut btn = div()
                .id(SharedString::from(format!("voice-mode-{id}")))
                .role(Role::RadioButton)
                .aria_selected(selected)
                .focusable()
                .tab_stop(true)
                .cursor(CursorStyle::PointingHand)
                .flex()
                .flex_col()
                .gap_0p5()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(if selected { p.accent } else { p.border })
                .bg(if selected { p.accent } else { p.solid })
                .text_color(if selected {
                    p.pill_text
                } else {
                    p.text_primary
                })
                .px_3()
                .py_2()
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, _, cx| {
                    let mut next = cfg_mode.clone();
                    next.voice.push_to_talk = is_ptt;
                    store_mode.update(cx, |s, cx| {
                        if s.update_config(next, cx).is_ok() {
                            s.set_feedback(true, format!("Activation mode set to {title}."), cx);
                        }
                    });
                })
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .opacity(if selected { 0.85 } else { 0.7 })
                        .child(SharedString::from(sub)),
                );
            if !selected {
                btn = btn.hover(move |s| s.bg(hover_bg));
            }
            mode_grid = mode_grid.child(btn);
        }

        let mode_panel = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .p_3p5()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.text_primary)
                    .child(SharedString::from(format!(
                        "Activation Mode ({shortcut_label})"
                    ))),
            )
            .child(mode_grid);

        arun_card(appearance)
            .gap_4()
            .child(section_header(
                "Microphone, Language & Activation Mode",
                format!(
                    "Configure audio input hardware, dictation language, and {shortcut_label} behavior"
                ),
                None,
                appearance,
            ))
            .child(
                div()
                    .grid()
                    .grid_cols(3)
                    .gap_3()
                    .child(mic_panel)
                    .child(lang_panel)
                    .child(mode_panel),
            )
    }

    fn render_punctuation_and_vad_row(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let config = self.store.read(cx).config.clone();
        let p = &appearance.palette;

        let store_punct = self.store.clone();
        let cfg_punct = config.clone();
        let punct_switch = arun_switch_row(
            "voice-spoken-punct",
            "Enable Spoken Punctuation",
            "Replace spoken command words like দাঁড়ি and কমা with punctuation symbols.",
            config.voice.spoken_punctuation,
            false,
            appearance,
            move |checked, _, cx| {
                let mut next = cfg_punct.clone();
                next.voice.spoken_punctuation = checked;
                store_punct.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(
                            true,
                            if checked {
                                "Spoken punctuation enabled."
                            } else {
                                "Spoken punctuation disabled."
                            },
                            cx,
                        );
                    }
                });
            },
        );

        let mut cmds_grid = div().grid().grid_cols(2).gap_2();
        for (spoken, output) in SPOKEN_COMMANDS {
            cmds_grid = cmds_grid.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.solid)
                    .px_2p5()
                    .py_1p5()
                    .text_xs()
                    .child(
                        div()
                            .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                            .text_color(p.text_primary)
                            .child(spoken),
                    )
                    .child(badge(output, BadgeTone::Accent, appearance)),
            );
        }

        let punct_card = arun_card(appearance)
            .gap_3()
            .child(section_header(
                "Spoken Punctuation",
                "Automatically convert spoken Bangla punctuation phrases",
                None,
                appearance,
            ))
            .child(punct_switch)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.elevated)
                    .p_3p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text_primary)
                            .child("Spoken Commands Reference"),
                    )
                    .child(cmds_grid),
            );

        let mut vad_card = arun_card(appearance)
            .gap_3()
            .child(section_header(
                "Silence & Utterance Limits",
                "Configure native VAD auto-finalization and safety stop windows",
                None,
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
                            .rounded(px(appearance.radius_md_px()))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.elevated)
                            .p_3()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_primary)
                                    .child("Silence Timeout (ms)"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child("Range: 500–10000 ms"),
                            )
                            .child(self.silence_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .rounded(px(appearance.radius_md_px()))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.elevated)
                            .p_3()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_primary)
                                    .child("Max Utterance (ms)"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child("Range: 3000–120000 ms"),
                            )
                            .child(self.max_utterance_input.clone()),
                    ),
            );

        if let Some(err) = &self.timing_error {
            vad_card = vad_card.child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.danger)
                    .child(SharedString::from(err.clone())),
            );
        }

        vad_card = vad_card.child(div().flex().justify_end().child(arun_button(
            "voice-apply-timing",
            "Apply Timing",
            ButtonVariant::Secondary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                this.save_vad_timing(cx);
            }),
        )));

        div()
            .grid()
            .grid_cols(2)
            .gap_4()
            .child(punct_card)
            .child(vad_card)
    }

    fn render_cloud_byok_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let has_api_key = self.store.read(cx).voice_pill.has_api_key;
        let p = &appearance.palette;

        let key_badge = if has_api_key {
            ("Key Loaded in RAM", BadgeTone::Success)
        } else {
            ("No Key in RAM", BadgeTone::Neutral)
        };

        let save_cloud_btn = arun_button(
            "voice-save-cloud",
            "Save Cloud",
            ButtonVariant::Secondary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                this.save_cloud_config(cx);
            }),
        );

        let apply_key_btn = arun_button(
            "voice-apply-api-key",
            "Apply Key in RAM",
            ButtonVariant::Primary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                this.apply_api_key(false, cx);
            }),
        );

        let mut key_actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.0))
                    .child(self.api_key_input.clone()),
            )
            .child(apply_key_btn);

        if has_api_key {
            key_actions = key_actions.child(arun_button(
                "voice-clear-api-key",
                "Clear Key",
                ButtonVariant::Danger,
                false,
                appearance,
                cx.listener(|this, _, _, cx| {
                    this.apply_api_key(true, cx);
                }),
            ));
        }

        let mut ram_box = div()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .p_3p5()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text_primary)
                            .child("Runtime API Key (RAM Only)"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child("Held strictly in RAM — never written to config.json or logs"),
                    ),
            )
            .child(key_actions);

        if let Some(note) = &self.key_status_note {
            ram_box = ram_box.child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.success)
                    .child(SharedString::from(note.clone())),
            );
        }

        arun_card(appearance)
            .gap_4()
            .child(section_header(
                "Cloud Whisper Configuration (BYOK)",
                "OpenAI-compatible /audio/transcriptions endpoint over HTTPS (or localhost)",
                Some((SharedString::from(key_badge.0), key_badge.1)),
                appearance,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w(px(240.0))
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_primary)
                                    .child("Endpoint URL"),
                            )
                            .child(self.cloud_endpoint_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .w(px(220.0))
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_primary)
                                    .child("Model Name"),
                            )
                            .child(self.cloud_model_input.clone()),
                    )
                    .child(save_cloud_btn),
            )
            .child(ram_box)
    }
}

impl Render for VoiceScreen {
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
            .child(self.render_studio_card(&appearance, cx))
            .child(self.render_providers_card(&appearance, cx))
            .child(self.render_hardware_and_mode_card(&appearance, cx))
            .child(self.render_punctuation_and_vad_row(&appearance, cx))
            .child(self.render_cloud_byok_card(&appearance, cx))
    }
}
