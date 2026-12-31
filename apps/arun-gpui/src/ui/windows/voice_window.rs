//! Non-activating floating Voice Typing pill overlay driven purely by runtime events.

use arun_core::{VoiceState, WindowKind};
use gpui::{
    div, prelude::*, px, AnimationExt, Context, Entity, FontWeight, Render, Role, SharedString,
    SpringAnimation, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    badge, bangla_font, glass_specular_sheen, layered_glass_shadow, ui_font_family, BadgeTone,
    GlassElevation,
};
use crate::ui::themes::resolve_window_appearance_with_look;

const WAVEFORM_WEIGHTS: [f32; 5] = [0.45, 0.78, 1.0, 0.78, 0.45];

/// GPUI view for the non-activating floating Voice Pill overlay (`360x112`).
///
/// Renders zero continuous timers; waveform bars and transcripts update solely on
/// [`arun_core::VoiceEvent`] and [`arun_runtime::VoicePillState`] notifications.
pub struct VoicePillWindowView {
    store: Entity<ArunStore>,
}

impl VoicePillWindowView {
    /// Creates a new [`VoicePillWindowView`] observing `store` for reactive updates.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        Self { store }
    }
}

impl Render for VoicePillWindowView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (appearance, pill, voice_level, voice_speech_active) = {
            let s = self.store.read(cx);
            let appearance = resolve_window_appearance_with_look(
                &s.config.appearance,
                WindowKind::Voice,
                &s.system_look,
                s.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
            );
            (
                appearance,
                s.voice_pill.clone(),
                s.voice_level,
                s.voice_speech_active,
            )
        };

        let is_visible = pill.visible || pill.state != VoiceState::Idle;
        if !is_visible {
            return div().id("voice-pill-hidden").size_full();
        }

        let p = &appearance.palette;
        let is_error = pill.state == VoiceState::Error;
        let is_listening = pill.state == VoiceState::Listening;
        let is_processing = pill.state == VoiceState::Processing;
        let effective_speech_active = voice_speech_active || pill.speech_active;
        let effective_level = if voice_level > 0.0 {
            voice_level
        } else {
            pill.level
        };

        let (state_label, state_tone) = match pill.state {
            VoiceState::Idle => ("Idle", BadgeTone::Neutral),
            VoiceState::Listening => ("Listening", BadgeTone::Success),
            VoiceState::Processing => ("Processing", BadgeTone::Warning),
            VoiceState::Error => ("Error", BadgeTone::Danger),
        };

        let provider_label = format_provider_short_label(&pill.provider_id, &pill.provider_name);
        let language_tag = format_language_tag(&pill.language);

        let follow_cfg = appearance.motion.follow.to_gpui_config();
        let waveform = div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .h(px(22.0))
            .px_2()
            .rounded_full()
            .bg(appearance.smooth.well)
            .children((0..WAVEFORM_WEIGHTS.len()).map(|idx| {
                let bar_h = compute_bar_height_px(
                    idx,
                    pill.state,
                    effective_level,
                    effective_speech_active,
                    appearance.reduced_motion,
                );
                let bar_color = if is_error {
                    p.danger
                } else if effective_speech_active || is_listening {
                    appearance.smooth.accent_fill
                } else {
                    appearance.smooth.dim
                };

                div()
                    .w(px(3.5))
                    .h(px(bar_h))
                    .rounded_full()
                    .bg(bar_color)
                    .with_spring(
                        ("voice-wave-bar", idx),
                        SpringAnimation::new(follow_cfg).to(bar_h),
                        |el, h| el.h(px(h.clamp(4.0, 20.0))),
                    )
            }));

        let mut right_controls = div().flex().items_center().flex_shrink_0().gap_1p5().child(
            div()
                .px_1p5()
                .py_0p5()
                .rounded(px(appearance.radius_sm_px().min(6.0)))
                .border_1()
                .border_color(p.border)
                .bg(p.elevated)
                .font_family(appearance.font_mono)
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(p.accent)
                .child(SharedString::from(language_tag)),
        );

        if !is_error {
            let stop_hover = p.danger.alpha(0.22);
            right_controls = right_controls.child(
                div()
                    .id("voice-stop-button")
                    .role(Role::Button)
                    .aria_label("Stop voice typing")
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_0p5()
                    .rounded(px(appearance.radius_sm_px()))
                    .bg(p.danger_bg)
                    .text_color(p.danger)
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .cursor_pointer()
                    .hover(move |s| s.bg(stop_hover))
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.store.update(cx, |s, cx| {
                            let _ = s.stop_voice(cx);
                        });
                    }))
                    .child("■ Stop"),
            );
        }

        let top_row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .min_w_0()
                    .flex_1()
                    .child(waveform)
                    .child(badge(state_label, state_tone, &appearance))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_secondary)
                            .child(SharedString::from(provider_label)),
                    ),
            )
            .child(right_controls);

        let bottom_row = if is_error {
            let err_msg = pill
                .error_message
                .as_deref()
                .filter(|m| !m.trim().is_empty())
                .unwrap_or("Voice typing failed.");
            let hover_bg = p.hover;

            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .w_full()
                .px_2p5()
                .py_1p5()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(p.danger.alpha(0.35))
                .bg(p.danger_bg)
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.danger)
                        .child(SharedString::from(err_msg.to_string())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap_1()
                        .child(
                            div()
                                .id("voice-retry-button")
                                .role(Role::Button)
                                .aria_label("Retry voice typing")
                                .px_2()
                                .py_0p5()
                                .rounded(px(appearance.radius_sm_px()))
                                .bg(p.solid)
                                .text_color(p.text_primary)
                                .text_size(px(10.0))
                                .font_weight(FontWeight::BOLD)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .on_click(cx.listener(|this, _event, _window, cx| {
                                    this.store.update(cx, |s, cx| {
                                        let _ = s.start_voice(cx);
                                    });
                                }))
                                .child("Retry"),
                        )
                        .child(
                            div()
                                .id("voice-dismiss-error-button")
                                .role(Role::Button)
                                .aria_label("Dismiss voice error")
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(appearance.radius_sm_px()))
                                .text_color(p.danger)
                                .text_size(px(10.0))
                                .font_weight(FontWeight::BOLD)
                                .cursor_pointer()
                                .hover(move |s| s.bg(p.solid.alpha(0.6)))
                                .on_click(cx.listener(|this, _event, _window, cx| {
                                    this.store.update(cx, |s, cx| {
                                        let _ = s.dismiss_voice_error(cx);
                                    });
                                }))
                                .child("Dismiss"),
                        ),
                )
        } else {
            let interim = pill.interim_text.trim();
            let final_text = pill.final_text.trim();
            let has_transcript = !interim.is_empty() || !final_text.is_empty();
            let display_text = if !interim.is_empty() {
                interim
            } else if !final_text.is_empty() {
                final_text
            } else if is_processing {
                "Transcribing speech…"
            } else if pill.language.trim().to_ascii_lowercase().starts_with("bn") {
                "বাংলায় কথা বলুন…"
            } else {
                "Speak now…"
            };

            div()
                .flex()
                .items_center()
                .gap_2()
                .w_full()
                .px_2p5()
                .py_1p5()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(p.border)
                .bg(p.elevated)
                .child(div().size(px(8.0)).flex_shrink_0().rounded_full().bg(
                    if effective_speech_active || is_listening {
                        p.accent
                    } else {
                        p.text_muted
                    },
                ))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .font(bangla_font(
                            &appearance,
                            if has_transcript {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            },
                        ))
                        .text_sm()
                        .text_color(if has_transcript {
                            p.text_primary
                        } else {
                            p.text_muted
                        })
                        .child(SharedString::from(display_text.to_string())),
                )
        };

        let border_w = f32::from(appearance.border_width_px.max(1));
        let mut surface = div()
            .relative()
            .flex()
            .flex_col()
            .justify_between()
            .gap_1p5()
            .size_full()
            .px_3()
            .py_2()
            .rounded(px(appearance.radius_capsule_px()))
            .border(px(border_w))
            .border_color(
                appearance
                    .smooth
                    .edge
                    .unwrap_or_else(|| appearance.smooth.rim_top.alpha(0.38)),
            )
            .bg(if appearance.smooth.edge.is_some() {
                p.popup
            } else {
                appearance.smooth.solid.alpha(0.92)
            })
            .text_color(appearance.smooth.text)
            .font_family(ui_font_family(&appearance))
            .child(top_row)
            .child(bottom_row);

        if let Some(sheen) = glass_specular_sheen(&appearance) {
            surface = surface.child(sheen);
        }

        let shadows = layered_glass_shadow(&appearance, GlassElevation::Overlay);
        if !shadows.is_empty() {
            surface = surface.shadow(shadows);
        }

        div().id("voice-pill").size_full().p(px(6.0)).child(surface)
    }
}

fn compute_bar_height_px(
    index: usize,
    state: VoiceState,
    level: f32,
    speech_active: bool,
    reduced_motion: bool,
) -> f32 {
    let max_h = 16.0_f32;
    let is_active = matches!(state, VoiceState::Listening | VoiceState::Processing);
    let scale = if !is_active {
        0.22
    } else {
        let weight = WAVEFORM_WEIGHTS.get(index).copied().unwrap_or(0.5);
        if reduced_motion {
            if speech_active {
                0.35 + weight * 0.45
            } else {
                0.30 + weight * 0.20
            }
        } else if level > 0.0 {
            let visual_level = (level.clamp(0.0, 1.0) * 6.0).sqrt().clamp(0.0, 1.0);
            let clamped = visual_level.clamp(0.08, 1.0);
            let speech_boost = if speech_active { 0.20 } else { 0.04 };
            (0.20 + clamped * weight * 0.80 + speech_boost * weight).min(1.0)
        } else if speech_active {
            0.35 + weight * 0.45
        } else {
            0.24 + weight * 0.25
        }
    };
    (max_h * scale).clamp(3.0, max_h)
}

fn format_provider_short_label(provider_id: &str, provider_name: &str) -> String {
    match provider_id {
        "web-speech" => "Web Speech".into(),
        "local-whisper" => "Local Whisper".into(),
        "sherpa-onnx" => "Sherpa-ONNX".into(),
        "cloud-whisper" => "Cloud Whisper".into(),
        _ if !provider_name.trim().is_empty() => provider_name.to_string(),
        _ => provider_id.to_string(),
    }
}

fn format_language_tag(language: &str) -> String {
    let trimmed = language.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("bn")
        || trimmed.eq_ignore_ascii_case("bn-bd")
    {
        "bn-BD".into()
    } else if trimmed.eq_ignore_ascii_case("en") || trimmed.eq_ignore_ascii_case("en-us") {
        "en-US".into()
    } else {
        trimmed.to_string()
    }
}
