//! Non-activating floating phonetic candidate and next-word prediction popup window.

use arun_core::{CandidateItem, CandidateSource, WindowKind};
use arun_runtime::PopupMode;
use gpui::{
    div, prelude::*, px, Context, Entity, FontWeight, Hsla, Render, Role, SharedString, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    badge, bangla_font, glass_specular_sheen, layered_glass_shadow, tabular_numerals,
    ui_font_family, BadgeTone, GlassElevation,
};
use crate::ui::themes::{resolve_window_appearance_with_look, ResolvedAppearance};

const MAX_VISIBLE_CANDIDATES: usize = 8;
const MAX_VISIBLE_PREDICTIONS: usize = 5;

/// GPUI view for the non-activating floating candidate & prediction popup (`340x280`).
pub struct CandidateWindowView {
    store: Entity<ArunStore>,
}

impl CandidateWindowView {
    /// Creates a new [`CandidateWindowView`] observing `store` for reactive updates.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        Self { store }
    }

    fn render_header(
        &self,
        is_prediction: bool,
        active_spelling: Option<&str>,
        popup: &arun_runtime::CandidatePopupState,
        has_autocorrect: bool,
        appearance: &ResolvedAppearance,
    ) -> gpui::Div {
        let p = &appearance.palette;

        let left = if is_prediction {
            let mut row = div()
                .flex()
                .items_center()
                .gap_1p5()
                .min_w_0()
                .flex_1()
                .child(badge("Next word", BadgeTone::Accent, appearance));

            if let Some(word) = popup.context_word.as_deref().filter(|w| !w.is_empty()) {
                row = row.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                        .text_xs()
                        .text_color(p.text_primary)
                        .child(format!("{word} →")),
                );
            }
            row
        } else {
            let display_raw = if popup.raw_input.is_empty() {
                "…"
            } else {
                popup.raw_input.as_str()
            };
            let mut row = div()
                .flex()
                .items_center()
                .gap_1p5()
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .size(px(8.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(p.accent),
                );
            if let Some(current_word) = active_spelling.filter(|w| !w.is_empty()) {
                row = row.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font(bangla_font(appearance, FontWeight::BOLD))
                        .text_sm()
                        .text_color(p.text_primary)
                        .child(SharedString::from(current_word.to_string())),
                );
            }
            row.child(
                div()
                    .flex_shrink_0()
                    .font_family(appearance.font_mono)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text_muted)
                    .child(SharedString::from(display_raw.to_string())),
            )
        };

        let mut badges = div().flex().items_center().flex_shrink_0().gap_1();
        if has_autocorrect {
            badges = badges.child(badge("AutoCorrect", BadgeTone::Accent, appearance));
        }
        if popup.target_elevated {
            badges = badges.child(badge("Elevated app", BadgeTone::Warning, appearance));
        }
        if !popup.caret_available {
            badges = badges.child(badge("Caret fallback", BadgeTone::Neutral, appearance));
        }

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2p5()
            .py_1p5()
            .border_b_1()
            .border_color(p.border)
            .bg(p.elevated)
            .child(left)
            .child(badges)
    }

    fn render_row(
        &self,
        idx: usize,
        item: &CandidateItem,
        is_selected: bool,
        is_prediction: bool,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = &appearance.palette;
        let row_bg = if is_selected {
            p.accent
        } else {
            Hsla::transparent_black()
        };
        let text_fg = if is_selected {
            p.pill_text
        } else {
            p.text_primary
        };
        let hover_bg = p.hover;

        let index_bg = if is_selected {
            p.pill_text.alpha(0.20)
        } else {
            p.elevated
        };
        let index_fg = if is_selected {
            p.pill_text
        } else {
            p.text_muted
        };
        let index_border = if is_selected {
            Hsla::transparent_black()
        } else {
            p.border
        };

        let tag_label: &'static str = if is_prediction {
            "Next"
        } else {
            format_source_label(item.source)
        };
        let (tag_bg, tag_fg) = if is_selected {
            (p.pill_text.alpha(0.20), p.pill_text)
        } else if !is_prediction && item.source == CandidateSource::AutoCorrect {
            (p.accent_soft, p.accent)
        } else {
            (Hsla::transparent_black(), p.text_muted)
        };

        let mut row = div()
            .id(("candidate-row", idx))
            .role(Role::ListBoxOption)
            .aria_selected(is_selected)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .w_full()
            .px_2()
            .py_0p5()
            .rounded(px(appearance.radius_sm_px()))
            .bg(row_bg)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.store.update(cx, |s, cx| {
                    if is_prediction {
                        let _ = s.select_prediction(idx, cx);
                    } else {
                        let _ = s.select_candidate(idx, cx);
                    }
                });
            }));

        if !is_selected {
            row = row.hover(move |s| s.bg(hover_bg));
        }

        row.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .size(px(17.0))
                        .rounded(px(appearance.radius_sm_px().min(4.0)))
                        .border_1()
                        .border_color(index_border)
                        .bg(index_bg)
                        .font_family(appearance.font_mono)
                        .font_features(tabular_numerals())
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(index_fg)
                        .child(format!("{}", idx + 1)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font(bangla_font(appearance, FontWeight::MEDIUM))
                        .text_size(px(15.0))
                        .line_height(px(20.0))
                        .text_color(text_fg)
                        .child(SharedString::from(item.text.clone())),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .px_1p5()
                .py_0p5()
                .rounded(px(appearance.radius_sm_px().min(4.0)))
                .bg(tag_bg)
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tag_fg)
                .child(tag_label),
        )
    }

    fn render_prediction_chips(
        &self,
        predictions: &[CandidateItem],
        appearance: &ResolvedAppearance,
    ) -> gpui::Div {
        let p = &appearance.palette;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(p.border)
            .bg(p.elevated)
            .child(
                div()
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.accent)
                    .child("Next:"),
            )
            .children(predictions.iter().map(|pred| {
                div()
                    .px_1p5()
                    .py_0p5()
                    .rounded(px(appearance.radius_sm_px().min(6.0)))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.solid)
                    .font(bangla_font(appearance, FontWeight::MEDIUM))
                    .text_size(px(11.0))
                    .text_color(p.text_primary)
                    .child(SharedString::from(pred.text.clone()))
            }))
    }
}

impl Render for CandidateWindowView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (appearance, popup) = {
            let s = self.store.read(cx);
            let appearance = resolve_window_appearance_with_look(
                &s.config.appearance,
                WindowKind::Candidate,
                &s.system_look,
                s.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
            );
            (appearance, s.candidate_state.clone())
        };

        let is_prediction = popup.popup_mode == PopupMode::Prediction;
        let visible_predictions =
            &popup.predictions[..popup.predictions.len().min(MAX_VISIBLE_PREDICTIONS)];
        let candidate_cap = if !is_prediction && !visible_predictions.is_empty() {
            6
        } else {
            MAX_VISIBLE_CANDIDATES
        };
        let visible_candidates = &popup.candidates[..popup.candidates.len().min(candidate_cap)];
        let active_items = if is_prediction {
            visible_predictions
        } else {
            visible_candidates
        };

        let is_visible = popup.visible && !active_items.is_empty();
        if !is_visible {
            return div().id("candidate-popup-hidden").size_full();
        }

        let selected_index = popup
            .selected_index
            .min(active_items.len().saturating_sub(1));
        let active_spelling = if !is_prediction {
            visible_candidates
                .get(selected_index)
                .map(|c| c.text.as_str())
        } else {
            None
        };
        let has_autocorrect = !is_prediction
            && (visible_candidates
                .get(selected_index)
                .is_some_and(|c| c.source == CandidateSource::AutoCorrect)
                || visible_candidates
                    .first()
                    .is_some_and(|c| c.source == CandidateSource::AutoCorrect));

        let p = &appearance.palette;
        let border_w = f32::from(appearance.border_width_px.max(1));

        let mut surface = div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .overflow_hidden()
            .rounded(px(appearance.radius_capsule_px()))
            .border(px(border_w))
            .border_color(
                appearance
                    .smooth
                    .edge
                    .unwrap_or_else(|| appearance.smooth.rim_top.alpha(0.36)),
            )
            .bg(if appearance.smooth.edge.is_some() {
                p.popup
            } else {
                appearance.smooth.solid.alpha(0.94)
            })
            .text_color(appearance.smooth.text)
            .font_family(ui_font_family(&appearance))
            .child(self.render_header(
                is_prediction,
                active_spelling,
                &popup,
                has_autocorrect,
                &appearance,
            ));

        // Show Next-Word / prefix suggestions right under the header (on top of fallback candidates).
        if !is_prediction && !visible_predictions.is_empty() {
            surface = surface.child(self.render_prediction_chips(visible_predictions, &appearance));
        }

        surface = surface.child(
            div()
                .id("candidate-listbox")
                .role(Role::ListBox)
                .flex()
                .flex_col()
                .gap_0p5()
                .p_1()
                .children(active_items.iter().enumerate().map(|(idx, item)| {
                    self.render_row(
                        idx,
                        item,
                        idx == selected_index,
                        is_prediction,
                        &appearance,
                        cx,
                    )
                })),
        );

        if let Some(sheen) = glass_specular_sheen(&appearance) {
            surface = surface.child(sheen);
        }

        let shadows = layered_glass_shadow(&appearance, GlassElevation::Overlay);
        if !shadows.is_empty() {
            surface = surface.shadow(shadows);
        }

        let hint = if is_prediction {
            "↑↓ / 1–5 · Tab / Enter accept · Esc close"
        } else {
            "↑↓ / Tab · Space commit · Esc cancel"
        };

        let mut footer = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2p5()
            .py_1()
            .border_t_1()
            .border_color(p.border)
            .bg(p.elevated)
            .text_size(px(10.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text_muted)
            .child(hint);

        if let Some(proc_name) = popup.target_process.as_deref().filter(|s| !s.is_empty()) {
            footer = footer.child(
                div()
                    .max_w(px(85.0))
                    .truncate()
                    .font_family(appearance.font_mono)
                    .child(SharedString::from(proc_name.to_string())),
            );
        }

        surface = surface.child(footer);

        div()
            .id("candidate-popup")
            .flex()
            .items_start()
            .justify_start()
            .size_full()
            .p(px(6.0))
            .child(surface)
    }
}

fn format_source_label(source: CandidateSource) -> &'static str {
    match source {
        CandidateSource::Phonetic => "Phonetic",
        CandidateSource::Dictionary => "Dictionary",
        CandidateSource::AutoCorrect => "AutoCorrect",
        CandidateSource::Prediction => "Prediction",
        CandidateSource::Raw => "Raw",
    }
}
