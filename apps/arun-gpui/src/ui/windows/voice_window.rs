//! Non-activating floating Voice Typing pill overlay driven purely by runtime events.

use arun_core::{VoiceState, WindowKind};
use gpui::{
    div, prelude::*, px, AnimationExt, Context, Entity, FontWeight, Render, Role, SharedString,
    SpringAnimation, Window,
};

use crate::app_bridge::ArunStore;
use crate::platform::extract_hwnd;
use crate::ui::components::{
    badge, bangla_font, glass_specular_sheen, layered_glass_shadow, overlay_backdrop_layer,
    overlay_surface_border_color, ui_font_family, BadgeTone, GlassElevation,
};
use crate::ui::themes::{resolve_window_appearance_with_look, BackdropMode};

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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (appearance, pill, voice_level, voice_speech_active, wallpaper) = {
            let st = self.store.read(cx);
            let appearance = resolve_window_appearance_with_look(
                &st.config.appearance,
                WindowKind::Voice,
                &st.system_look,
                st.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
            );
            (
                appearance,
                st.voice_pill.clone(),
                st.voice_level,
                st.voice_speech_active,
                st.wallpaper.clone(),
            )
        };

        let is_visible = pill.visible || pill.state != VoiceState::Idle;
        if !is_visible {
            return div().id("voice-pill-hidden").size_full();
        }

        let hwnd = extract_hwnd(window);
        let dpi_scale = window.scale_factor();
        let s = &appearance.smooth;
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
        let inner_well_bg = if appearance.backdrop_mode == BackdropMode::Solid
            || appearance.low_performance_mode
            || appearance.no_transparency_mode
        {
            s.well
        } else {
            s.card
        };

        let follow_cfg = appearance.motion.follow.to_gpui_config();
        let waveform = div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .h(px(22.0))
            .px_2()
            .rounded_full()
            .bg(s.well)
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
                    s.accent_fill
                } else {
                    s.dim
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
                .border_color(s.line)
                .bg(inner_well_bg)
                .font_family(appearance.font_mono)
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(s.accent)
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
                    .hover(move |st| st.bg(stop_hover))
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
                            .text_color(s.dim)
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
            let hover_bg = s.card_hover;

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
                                .bg(s.well)
                                .text_color(s.text)
                                .text_size(px(10.0))
                                .font_weight(FontWeight::BOLD)
                                .cursor_pointer()
                                .hover(move |st| st.bg(hover_bg))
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
                                .hover(move |st| st.bg(s.well))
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
                .border_color(s.line)
                .bg(inner_well_bg)
                .child(div().size(px(8.0)).flex_shrink_0().rounded_full().bg(
                    if effective_speech_active || is_listening {
                        s.accent_fill
                    } else {
                        s.faint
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
                        .text_color(if has_transcript { s.text } else { s.faint })
                        .child(SharedString::from(display_text.to_string())),
                )
        };

        let border_w = f32::from(appearance.border_width_px.max(1));
        let pill_radius = px(appearance.radius_capsule_px());
        let mut surface = div()
            .relative()
            .flex()
            .flex_col()
            .justify_between()
            .gap_1p5()
            .size_full()
            .px_3()
            .py_2()
            .rounded(pill_radius)
            .border(px(border_w))
            .border_color(overlay_surface_border_color(&appearance))
            .text_color(s.text)
            .font_family(ui_font_family(&appearance))
            .child(overlay_backdrop_layer(
                &appearance,
                pill_radius,
                wallpaper.as_ref(),
                hwnd,
                dpi_scale,
                (6.0, 6.0),
                0.88,
            ))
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
