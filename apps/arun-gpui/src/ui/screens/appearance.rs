//! Appearance Studio screen (`13-Theme Engine`, surfaces, typography, presets & per-window overrides).

use std::fs;
use std::path::PathBuf;

use arun_core::{AppearanceConfig, WindowAppearanceOverride, WindowKind};
use arun_runtime::services::{export_theme_preset, import_theme_preset, write_text_atomic};
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, ClipboardItem, Context, Div, Entity,
    FontWeight, PathPromptOptions, Render, SharedString, Stateful, Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_card, arun_segmented_control, arun_slider_row, arun_switch_row, badge,
    bangla_font, card_box_shadow, glass_button, glass_panel, section_header, ArunTextInput,
    BadgeTone, ButtonVariant,
};
use crate::ui::themes::{
    all_themes, find_theme, is_valid_hex_color, resolve_window_appearance, themes_by_category,
    ColorMode, ResolvedAppearance, ThemeCategory, ThemeDefinition, BANGLA_FONT_OPTIONS,
    SAFE_BACKGROUND_OPTIONS, SUNRISE_ACCENT_SWATCHES,
};

const WINDOW_TABS: [(WindowKind, &str, &str); 5] = [
    (
        WindowKind::Main,
        "Main Studio",
        "Settings & configuration studio window",
    ),
    (
        WindowKind::TopBar,
        "Floating Top Bar",
        "Always-on-top compact mode & layout bar",
    ),
    (
        WindowKind::Candidate,
        "Candidate Popup",
        "Fast phonetic & prediction suggestion list",
    ),
    (
        WindowKind::Voice,
        "Voice Pill",
        "Floating live speech transcription pill",
    ),
    (
        WindowKind::OnScreenKeyboard,
        "On-Screen Keyboard",
        "Interactive visual Bangla keyboard overlay",
    ),
];

const COLOR_MODE_OPTIONS: [(&str, &str); 3] =
    [("system", "System"), ("light", "Light"), ("dark", "Dark")];

const OVERRIDE_MODE_OPTIONS: [(&str, &str); 4] = [
    ("", "Inherit"),
    ("system", "System"),
    ("light", "Light"),
    ("dark", "Dark"),
];

const OVERRIDE_BLUR_OPTIONS: [(&str, &str); 3] =
    [("", "Inherit"), ("true", "Blur On"), ("false", "Blur Off")];

fn window_kind_key(kind: WindowKind) -> &'static str {
    match kind {
        WindowKind::Main => "main",
        WindowKind::TopBar => "topbar",
        WindowKind::Candidate => "candidate",
        WindowKind::Voice => "voice",
        WindowKind::OnScreenKeyboard => "osk",
    }
}

fn has_window_override(ov: Option<&WindowAppearanceOverride>) -> bool {
    let Some(o) = ov else {
        return false;
    };
    o.theme_id.is_some()
        || o.color_mode.is_some()
        || o.accent_color.is_some()
        || o.transparency.is_some()
        || o.blur_enabled.is_some()
        || o.border_radius.is_some()
        || o.shadow_intensity.is_some()
}

/// Appearance Studio screen managing the 13-theme engine, presets, sliders, typography,
/// accessibility toggles, and independent per-window overrides.
pub struct AppearanceScreen {
    store: Entity<ArunStore>,
    selected_category: Option<ThemeCategory>,
    selected_window: WindowKind,
    exported_json: Option<String>,
    export_notice: Option<String>,
    import_open: bool,
    import_error: Option<String>,
    custom_bg_error: Option<String>,
    accent_hex_input: Entity<ArunTextInput>,
    custom_bg_hex_input: Entity<ArunTextInput>,
    import_json_input: Entity<ArunTextInput>,
    window_accent_input: Entity<ArunTextInput>,
    last_synced_accent: String,
    last_synced_bg: String,
    _store_subscription: Subscription,
}

impl AppearanceScreen {
    /// Creates a new [`AppearanceScreen`] subscribed to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (appearance_cfg, resolved) = {
            let s = store.read(cx);
            (
                s.config.appearance.clone(),
                resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark),
            )
        };

        let initial_accent = appearance_cfg.accent_color.clone();
        let initial_bg = if is_valid_hex_color(&appearance_cfg.custom_background) {
            appearance_cfg.custom_background.clone()
        } else {
            "#141824".to_string()
        };
        let selected_window = WindowKind::Candidate;
        let initial_win_accent = appearance_cfg
            .window_overrides
            .get(&selected_window)
            .and_then(|o| o.accent_color.clone())
            .unwrap_or_default();

        let weak_for_accent = cx.weak_entity();
        let accent_hex_input = cx.new(|cx| {
            ArunTextInput::new("#FF6B35", resolved.clone(), cx)
                .with_monospace(true)
                .with_text(initial_accent.clone())
                .with_on_change(move |val, _window, cx| {
                    let trimmed = val.trim().to_string();
                    if is_valid_hex_color(&trimmed) {
                        let upper = trimmed.to_ascii_uppercase();
                        let _ = weak_for_accent.update(cx, |this, cx| {
                            this.last_synced_accent = upper.clone();
                            this.update_appearance(
                                cx,
                                |a| a.accent_color = upper.clone(),
                                format!("Accent color set to {upper}."),
                            );
                        });
                    }
                })
        });

        let weak_for_bg = cx.weak_entity();
        let custom_bg_hex_input = cx.new(|cx| {
            ArunTextInput::new("#141824", resolved.clone(), cx)
                .with_monospace(true)
                .with_text(initial_bg.clone())
                .with_on_change(move |_val, _window, cx| {
                    let _ = weak_for_bg.update(cx, |this, cx| {
                        if this.custom_bg_error.take().is_some() {
                            cx.notify();
                        }
                    });
                })
        });

        let import_json_input = cx.new(|cx| {
            ArunTextInput::new(
                "{\"schema_version\": 1, \"name\": \"My Theme\", \"appearance\": { ... }}",
                resolved.clone(),
                cx,
            )
            .with_multiline(true)
            .with_monospace(true)
        });

        let weak_for_win_accent = cx.weak_entity();
        let window_accent_input = cx.new(|cx| {
            ArunTextInput::new(
                format!("Inherit ({})", appearance_cfg.accent_color),
                resolved.clone(),
                cx,
            )
            .with_monospace(true)
            .with_text(initial_win_accent)
            .with_on_change(move |val, _window, cx| {
                let trimmed = val.trim().to_string();
                let _ = weak_for_win_accent.update(cx, |this, cx| {
                    let kind = this.selected_window;
                    if trimmed.is_empty() {
                        this.update_window_override(
                            kind,
                            |o| o.accent_color = None,
                            format!("{kind:?} accent reset to Inherit."),
                            cx,
                        );
                    } else if is_valid_hex_color(&trimmed) {
                        let upper = trimmed.to_ascii_uppercase();
                        this.update_window_override(
                            kind,
                            |o| o.accent_color = Some(upper.clone()),
                            format!("{kind:?} accent set to {upper}."),
                            cx,
                        );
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
            selected_category: None,
            selected_window,
            exported_json: None,
            export_notice: None,
            import_open: false,
            import_error: None,
            custom_bg_error: None,
            accent_hex_input,
            custom_bg_hex_input,
            import_json_input,
            window_accent_input,
            last_synced_accent: initial_accent,
            last_synced_bg: appearance_cfg.custom_background,
            _store_subscription: subscription,
        }
    }

    fn resolved_appearance(&self, cx: &Context<Self>) -> ResolvedAppearance {
        let s = self.store.read(cx);
        resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark)
    }

    fn sync_from_store(&mut self, store: &Entity<ArunStore>, cx: &mut Context<Self>) {
        let (cfg, resolved) = {
            let s = store.read(cx);
            (
                s.config.appearance.clone(),
                resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark),
            )
        };

        self.accent_hex_input
            .update(cx, |i, cx| i.set_appearance(resolved.clone(), cx));
        self.custom_bg_hex_input
            .update(cx, |i, cx| i.set_appearance(resolved.clone(), cx));
        self.import_json_input
            .update(cx, |i, cx| i.set_appearance(resolved.clone(), cx));
        self.window_accent_input.update(cx, |i, cx| {
            i.set_appearance(resolved.clone(), cx);
            i.set_placeholder(format!("Inherit ({})", cfg.accent_color), cx);
        });

        if cfg.accent_color != self.last_synced_accent {
            self.last_synced_accent = cfg.accent_color.clone();
            let accent = cfg.accent_color.clone();
            self.accent_hex_input
                .update(cx, |i, cx| i.set_text(accent, cx));
        }

        if cfg.custom_background != self.last_synced_bg {
            self.last_synced_bg = cfg.custom_background.clone();
            if is_valid_hex_color(&cfg.custom_background) {
                let hex = cfg.custom_background.clone();
                self.custom_bg_hex_input
                    .update(cx, |i, cx| i.set_text(hex, cx));
            }
        }
    }

    fn update_appearance(
        &mut self,
        cx: &mut Context<Self>,
        mutate: impl FnOnce(&mut AppearanceConfig),
        action_label: impl Into<String>,
    ) {
        let label = action_label.into();
        let mut next = self.store.read(cx).config.clone();
        mutate(&mut next.appearance);
        self.store.update(cx, |s, cx| {
            if s.update_config(next, cx).is_ok() {
                s.set_feedback(true, label, cx);
            }
        });
    }

    fn update_window_override(
        &mut self,
        kind: WindowKind,
        mutate: impl FnOnce(&mut WindowAppearanceOverride),
        action_label: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        let label = action_label.into();
        let mut next = self.store.read(cx).config.clone();
        let mut merged = next
            .appearance
            .window_overrides
            .get(&kind)
            .cloned()
            .unwrap_or_default();
        mutate(&mut merged);

        if has_window_override(Some(&merged)) {
            next.appearance.window_overrides.insert(kind, merged);
        } else {
            next.appearance.window_overrides.remove(&kind);
        }

        self.store.update(cx, |s, cx| {
            if s.update_config(next, cx).is_ok() {
                s.set_feedback(true, label, cx);
            }
        });
    }

    fn clear_window_override(&mut self, kind: WindowKind, cx: &mut Context<Self>) {
        self.window_accent_input
            .update(cx, |i, cx| i.set_text(String::new(), cx));
        let mut next = self.store.read(cx).config.clone();
        next.appearance.window_overrides.remove(&kind);
        self.store.update(cx, |s, cx| {
            if s.update_config(next, cx).is_ok() {
                s.set_feedback(
                    true,
                    format!("Cleared visual overrides for {kind:?} window."),
                    cx,
                );
            }
        });
    }

    fn select_window_tab(&mut self, kind: WindowKind, cx: &mut Context<Self>) {
        self.selected_window = kind;
        let accent = self
            .store
            .read(cx)
            .config
            .appearance
            .window_overrides
            .get(&kind)
            .and_then(|o| o.accent_color.clone())
            .unwrap_or_default();
        self.window_accent_input
            .update(cx, |i, cx| i.set_text(accent, cx));
        cx.notify();
    }

    fn handle_export_preset(&mut self, cx: &mut Context<Self>) {
        let (state, active_theme_id) = {
            let s = self.store.read(cx);
            (s.state.clone(), s.config.appearance.active_theme.clone())
        };
        let active_theme = find_theme(&active_theme_id);
        match export_theme_preset(&state, Some(active_theme.name)) {
            Ok(json) => {
                cx.write_to_clipboard(ClipboardItem::new_string(json.clone()));
                self.exported_json = Some(json);
                self.export_notice = Some(format!(
                    "Exported \"{}\" preset JSON and copied it to your clipboard.",
                    active_theme.name
                ));
                self.store.update(cx, |s, cx| {
                    s.set_feedback(
                        true,
                        format!(
                            "Exported \"{}\" preset JSON to clipboard.",
                            active_theme.name
                        ),
                        cx,
                    );
                });
            }
            Err(err) => {
                self.export_notice = Some(err.clone());
                self.store
                    .update(cx, |s, cx| s.set_feedback(false, err, cx));
            }
        }
        cx.notify();
    }

    fn handle_save_exported_file(&mut self, cx: &mut Context<Self>) {
        let Some(json) = self.exported_json.clone() else {
            return;
        };
        let (theme_id, initial_dir) = {
            let s = self.store.read(cx);
            let dir = s
                .state
                .config_path
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            (s.config.appearance.active_theme.clone(), dir)
        };
        let suggested = format!("{}.arun-theme.json", find_theme(&theme_id).id);
        let rx = cx.prompt_for_new_path(&initial_dir, Some(&suggested));

        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let write_res = write_text_atomic(&path, &json);
                let _ = this.update(cx, |this, cx| {
                    match write_res {
                        Ok(()) => {
                            let msg = format!("Saved preset JSON to {}.", path.display());
                            this.export_notice = Some(msg.clone());
                            this.store.update(cx, |s, cx| s.set_feedback(true, msg, cx));
                        }
                        Err(err) => {
                            this.export_notice = Some(err.clone());
                            this.store
                                .update(cx, |s, cx| s.set_feedback(false, err, cx));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn handle_choose_import_file(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose ARUN Theme Preset (.json / .arun-theme.json)".into()),
        });

        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    let read_res = fs::read_to_string(&path);
                    let _ = this.update(cx, |this, cx| {
                        match read_res {
                            Ok(content) => {
                                this.import_error = None;
                                this.import_json_input
                                    .update(cx, |input, cx| input.set_text(content, cx));
                            }
                            Err(err) => {
                                this.import_error =
                                    Some(format!("Could not read {}: {err}", path.display()));
                            }
                        }
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn handle_apply_import_preset(&mut self, cx: &mut Context<Self>) {
        let json = self.import_json_input.read(cx).text().to_string();
        let state = self.store.read(cx).state.clone();
        match import_theme_preset(&state, &json) {
            Ok(imported_cfg) => {
                let theme_name = find_theme(&imported_cfg.appearance.active_theme).name;
                self.import_error = None;
                self.import_open = false;
                self.import_json_input
                    .update(cx, |input, cx| input.set_text(String::new(), cx));
                self.store.update(cx, |s, cx| {
                    s.sync_from_runtime(cx);
                    s.set_feedback(true, format!("Imported theme preset \"{theme_name}\"."), cx);
                });
            }
            Err(err) => {
                self.import_error = Some(err);
            }
        }
        cx.notify();
    }

    fn handle_apply_custom_bg_hex(&mut self, cx: &mut Context<Self>) {
        let cleaned = self
            .custom_bg_hex_input
            .read(cx)
            .text()
            .trim()
            .to_ascii_uppercase();
        if !is_valid_hex_color(&cleaned) {
            self.custom_bg_error =
                Some("Enter a valid #RRGGBB or #RRGGBBAA hex color.".to_string());
            cx.notify();
            return;
        }
        self.custom_bg_error = None;
        self.last_synced_bg = cleaned.clone();
        self.custom_bg_hex_input
            .update(cx, |i, cx| i.set_text(cleaned.clone(), cx));
        self.update_appearance(
            cx,
            |a| a.custom_background = cleaned.clone(),
            format!("Custom background color set to {cleaned}."),
        );
    }

    fn render_theme_card(
        &self,
        theme: &'static ThemeDefinition,
        idx: usize,
        is_selected: bool,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let preview_palette = theme.palette(theme.is_dark_default);
        let preview_radius = f32::from(theme.default_radius_px.min(14));
        let card_radius = f32::from(theme.default_radius_px.min(10));
        let border_w = f32::from(theme.default_border_width_px.max(1));
        let theme_id = theme.id;
        let theme_name = theme.name;
        let default_accent = theme.default_accent_hex;
        let default_radius = theme.default_radius_px;
        let default_blur = theme.default_blur_px;
        let default_shadow = theme.default_shadow_intensity;

        let mut mini_preview = div()
            .flex()
            .flex_col()
            .justify_between()
            .w_full()
            .h(px(96.0))
            .p_2p5()
            .overflow_hidden()
            .bg(preview_palette.canvas)
            .rounded(px(preview_radius))
            .border(px(border_w))
            .border_color(preview_palette.border)
            .text_color(preview_palette.text_primary)
            .font_family(theme.font_ui)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(px(preview_radius.min(99.0)))
                            .bg(preview_palette.accent)
                            .text_color(preview_palette.pill_text)
                            .font(bangla_font(appearance, FontWeight::BOLD))
                            .text_size(px(10.0))
                            .child(theme.bangla_sample),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded(px(preview_radius.min(6.0)))
                            .border_1()
                            .border_color(preview_palette.border)
                            .bg(preview_palette.elevated)
                            .text_color(preview_palette.text_muted)
                            .text_size(px(9.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(theme.badge_label),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(px(card_radius))
                    .border(px(border_w))
                    .border_color(preview_palette.border)
                    .bg(preview_palette.surface)
                    .child(
                        div()
                            .font(bangla_font(appearance, FontWeight::SEMIBOLD))
                            .text_xs()
                            .text_color(preview_palette.text_primary)
                            .child("১. আমি বাংলা"),
                    )
                    .child(
                        div()
                            .h(px(8.0))
                            .w(px(28.0))
                            .rounded(px(preview_radius.min(99.0)))
                            .bg(linear_gradient(
                                90.0,
                                linear_color_stop(preview_palette.accent, 0.0),
                                linear_color_stop(preview_palette.accent_secondary, 1.0),
                            )),
                    ),
            );

        if theme.default_shadow_intensity > 0 {
            if let Some(shadow) = card_box_shadow(appearance) {
                mini_preview = mini_preview.shadow(vec![shadow]);
            }
        }

        let border_color = if is_selected {
            appearance.palette.accent
        } else {
            appearance.palette.border
        };
        let hover_border = appearance.palette.border_strong;
        let card_border_w = if is_selected { 2.0 } else { 1.0 };

        let mut footer = div()
            .flex()
            .items_start()
            .justify_between()
            .gap_2()
            .mt_2p5()
            .px_0p5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(appearance.palette.text_primary)
                            .child(theme.name),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(appearance.palette.text_muted)
                            .child(theme.description),
                    ),
            );

        if is_selected {
            footer = footer.child(badge("Active", BadgeTone::Accent, appearance));
        }

        div()
            .id(("theme-card", idx))
            .flex()
            .flex_col()
            .min_w_0()
            .p_2p5()
            .rounded(px(appearance.radius_md_px()))
            .border(px(card_border_w))
            .border_color(border_color)
            .bg(appearance.palette.elevated)
            .cursor_pointer()
            .hover(move |s| s.border_color(hover_border))
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.last_synced_accent = default_accent.to_string();
                let accent_str = default_accent.to_string();
                this.accent_hex_input
                    .update(cx, |i, cx| i.set_text(accent_str, cx));
                this.update_appearance(
                    cx,
                    |a| {
                        a.active_theme = theme_id.to_string();
                        a.accent_color = default_accent.to_string();
                        a.border_radius = default_radius;
                        a.blur_intensity = default_blur;
                        a.shadow_intensity = default_shadow;
                    },
                    format!("Theme switched to {theme_name}."),
                );
            }))
            .child(mini_preview)
            .child(footer)
    }

    fn render_gallery_card(
        &self,
        cfg: &AppearanceConfig,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let all = all_themes();
        let active_theme = find_theme(&cfg.active_theme);
        let filtered: Vec<&'static ThemeDefinition> = match self.selected_category {
            None => all.iter().collect(),
            Some(cat) => themes_by_category(cat),
        };

        let header_actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(arun_button(
                "appearance-export-preset",
                "Export Preset JSON",
                ButtonVariant::Secondary,
                false,
                appearance,
                cx.listener(|this, _, _window, cx| this.handle_export_preset(cx)),
            ))
            .child(arun_button(
                "appearance-toggle-import",
                if self.import_open {
                    "Close Import"
                } else {
                    "Import Preset JSON"
                },
                ButtonVariant::Secondary,
                false,
                appearance,
                cx.listener(|this, _, _window, cx| {
                    this.import_open = !this.import_open;
                    this.import_error = None;
                    cx.notify();
                }),
            ))
            .child(arun_button(
                "appearance-restore-defaults",
                "Restore Defaults",
                ButtonVariant::Secondary,
                false,
                appearance,
                cx.listener(|this, _, _window, cx| {
                    this.store.update(cx, |s, cx| {
                        let _ = s.reset_config(cx);
                    });
                }),
            ));

        let active_summary = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .px_3p5()
            .py_2()
            .rounded(px(appearance.radius_sm_px()))
            .border_1()
            .border_color(appearance.palette.border)
            .bg(appearance.palette.elevated)
            .child(
                div()
                    .text_xs()
                    .text_color(appearance.palette.text_secondary)
                    .child(format!(
                        "Active Theme: {} ({} — {})",
                        active_theme.name,
                        active_theme.category.label(),
                        active_theme.description
                    )),
            )
            .child(badge(
                format!("{} themes registered", all.len()),
                BadgeTone::Neutral,
                appearance,
            ));

        let mut category_pills = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(appearance.palette.text_secondary)
                    .child(format!("Design Language Gallery ({})", filtered.len())),
            );

        let mut pills_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .child(arun_button(
                "cat-filter-all",
                "All",
                if self.selected_category.is_none() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                false,
                appearance,
                cx.listener(|this, _, _window, cx| {
                    this.selected_category = None;
                    cx.notify();
                }),
            ));

        for (idx, cat) in ThemeCategory::ALL.into_iter().enumerate() {
            let active = self.selected_category == Some(cat);
            pills_row = pills_row.child(arun_button(
                ("cat-filter", idx),
                cat.label(),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                false,
                appearance,
                cx.listener(move |this, _, _window, cx| {
                    this.selected_category = Some(cat);
                    cx.notify();
                }),
            ));
        }
        category_pills = category_pills.child(pills_row);

        let is_dark_glass = cfg.active_theme == "glassmorphism" && cfg.color_mode == "dark";
        let is_light_glass = cfg.active_theme == "glassmorphism" && cfg.color_mode == "light";
        let is_sunrise_glass = cfg.active_theme == "liquid-glass";
        let is_windows_mica = cfg.active_theme == "windows-fluent";

        let quick_glass_panel = glass_panel(appearance)
            .p_3()
            .gap_2()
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
                            .text_color(appearance.palette.text_primary)
                            .child("Liquid Glass & Native Backdrop Modes"),
                    )
                    .child(badge(
                        if appearance.is_glass_backdrop {
                            "DWM Blur Active"
                        } else {
                            "Flat Surface"
                        },
                        if appearance.is_glass_backdrop {
                            BadgeTone::Success
                        } else {
                            BadgeTone::Neutral
                        },
                        appearance,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(glass_button(
                        "quick-dark-glass",
                        "Dark Glass",
                        if is_dark_glass {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                        false,
                        appearance,
                        cx.listener(|this, _, _window, cx| {
                            this.update_appearance(
                                cx,
                                |a| {
                                    a.active_theme = "glassmorphism".into();
                                    a.color_mode = "dark".into();
                                    a.blur_enabled = true;
                                    a.no_transparency_mode = false;
                                },
                                "Switched to Dark Glass with Windows Acrylic blur.",
                            );
                        }),
                    ))
                    .child(glass_button(
                        "quick-light-glass",
                        "Light Glass",
                        if is_light_glass {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                        false,
                        appearance,
                        cx.listener(|this, _, _window, cx| {
                            this.update_appearance(
                                cx,
                                |a| {
                                    a.active_theme = "glassmorphism".into();
                                    a.color_mode = "light".into();
                                    a.blur_enabled = true;
                                    a.no_transparency_mode = false;
                                },
                                "Switched to Light Glass with Windows Acrylic blur.",
                            );
                        }),
                    ))
                    .child(glass_button(
                        "quick-sunrise-glass",
                        "ARUN Sunrise Glass",
                        if is_sunrise_glass {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                        false,
                        appearance,
                        cx.listener(|this, _, _window, cx| {
                            this.update_appearance(
                                cx,
                                |a| {
                                    a.active_theme = "liquid-glass".into();
                                    a.blur_enabled = true;
                                    a.no_transparency_mode = false;
                                },
                                "Switched to ARUN Sunrise Glass.",
                            );
                        }),
                    ))
                    .child(glass_button(
                        "quick-windows-mica",
                        "Windows Mica",
                        if is_windows_mica {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                        false,
                        appearance,
                        cx.listener(|this, _, _window, cx| {
                            this.update_appearance(
                                cx,
                                |a| {
                                    a.active_theme = "windows-fluent".into();
                                    a.blur_enabled = true;
                                    a.no_transparency_mode = false;
                                },
                                "Switched to Windows 11 Fluent Mica.",
                            );
                        }),
                    )),
            );

        let mut card = arun_card(appearance)
            .gap_3p5()
            .child(section_header(
                "Appearance Studio — 13-Theme Engine",
                "Choose a design language, customize surfaces, per-window themes, and export presets",
                Some((
                    SharedString::from(active_theme.badge_label),
                    BadgeTone::Accent,
                )),
                appearance,
            ))
            .child(header_actions)
            .child(quick_glass_panel)
            .child(active_summary);

        if let Some(notice) = &self.export_notice {
            let mut export_box = div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(appearance.palette.border_strong)
                .bg(appearance.palette.elevated)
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
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(appearance.palette.text_primary)
                                .child(SharedString::from(notice.clone())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .when(self.exported_json.is_some(), |d| {
                                    d.child(arun_button(
                                        "export-save-file",
                                        "Save to File…",
                                        ButtonVariant::Secondary,
                                        false,
                                        appearance,
                                        cx.listener(|this, _, _window, cx| {
                                            this.handle_save_exported_file(cx)
                                        }),
                                    ))
                                })
                                .child(arun_button(
                                    "export-close-notice",
                                    "Close",
                                    ButtonVariant::Ghost,
                                    false,
                                    appearance,
                                    cx.listener(|this, _, _window, cx| {
                                        this.export_notice = None;
                                        this.exported_json = None;
                                        cx.notify();
                                    }),
                                )),
                        ),
                );

            if let Some(json) = &self.exported_json {
                export_box = export_box.child(
                    div()
                        .id("exported-json-preview")
                        .max_h(px(140.0))
                        .overflow_y_scroll()
                        .p_2p5()
                        .rounded(px(appearance.radius_sm_px()))
                        .border_1()
                        .border_color(appearance.palette.border)
                        .bg(appearance.palette.solid)
                        .font_family(appearance.font_mono)
                        .text_size(px(11.0))
                        .text_color(appearance.palette.text_secondary)
                        .child(SharedString::from(json.clone())),
                );
            }

            card = card.child(export_box);
        }

        if self.import_open {
            let mut import_panel = div()
                .flex()
                .flex_col()
                .gap_2p5()
                .p_3p5()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(appearance.palette.border_strong)
                .bg(appearance.palette.elevated)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(appearance.palette.text_primary)
                                        .child("Import ARUN Theme Preset (.arun-theme.json)"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(appearance.palette.text_muted)
                                        .child("Choose a JSON file or paste preset JSON below. All values are strictly validated."),
                                ),
                        )
                        .child(arun_button(
                            "import-choose-file",
                            "Choose File",
                            ButtonVariant::Secondary,
                            false,
                            appearance,
                            cx.listener(|this, _, _window, cx| {
                                this.handle_choose_import_file(cx);
                            }),
                        )),
                )
                .child(self.import_json_input.clone());

            if let Some(err) = &self.import_error {
                import_panel = import_panel.child(
                    div()
                        .px_3()
                        .py_1p5()
                        .rounded(px(appearance.radius_sm_px()))
                        .bg(appearance.palette.danger_bg)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(appearance.palette.danger)
                        .child(SharedString::from(err.clone())),
                );
            }

            import_panel = import_panel.child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(arun_button(
                        "import-cancel",
                        "Cancel",
                        ButtonVariant::Secondary,
                        false,
                        appearance,
                        cx.listener(|this, _, _window, cx| {
                            this.import_open = false;
                            this.import_error = None;
                            cx.notify();
                        }),
                    ))
                    .child(arun_button(
                        "import-apply",
                        "Apply Preset",
                        ButtonVariant::Primary,
                        false,
                        appearance,
                        cx.listener(|this, _, _window, cx| {
                            this.handle_apply_import_preset(cx);
                        }),
                    )),
            );

            card = card.child(import_panel);
        }

        let mut grid = div().grid().grid_cols(3).gap_3().w_full();
        for (idx, theme) in filtered.into_iter().enumerate() {
            let is_selected = cfg.active_theme.eq_ignore_ascii_case(theme.id);
            grid = grid.child(self.render_theme_card(theme, idx, is_selected, appearance, cx));
        }

        card.child(category_pills).child(grid)
    }

    fn render_colors_and_background_card(
        &self,
        cfg: &AppearanceConfig,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let view_mode = cx.entity();
        let mode_control = arun_segmented_control(
            "appearance-color-mode",
            &COLOR_MODE_OPTIONS,
            ColorMode::from_str_lossy(&cfg.color_mode).as_str(),
            false,
            appearance,
            move |mode, _window, cx| {
                let mode_owned = mode.to_string();
                view_mode.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.color_mode = mode_owned.clone(),
                        format!("Color mode set to {mode_owned}."),
                    );
                });
            },
        );

        let mut swatches_row = div().flex().flex_wrap().items_center().gap_2();
        for (idx, swatch) in SUNRISE_ACCENT_SWATCHES.iter().enumerate() {
            let active = cfg.accent_color.eq_ignore_ascii_case(swatch.hex);
            let swatch_hex = swatch.hex;
            let swatch_name = swatch.name;
            let swatch_color =
                crate::ui::themes::parse_hex_hsla(swatch.hex).unwrap_or(appearance.palette.accent);
            let border_col = if active {
                appearance.palette.text_primary
            } else {
                appearance.palette.border_strong
            };
            swatches_row = swatches_row.child(
                div()
                    .id(("accent-swatch", idx))
                    .aria_label(SharedString::from(format!("Accent {swatch_name}")))
                    .size(px(28.0))
                    .rounded_full()
                    .border(px(if active { 2.5 } else { 1.5 }))
                    .border_color(border_col)
                    .bg(swatch_color)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.last_synced_accent = swatch_hex.to_string();
                        this.accent_hex_input
                            .update(cx, |i, cx| i.set_text(swatch_hex.to_string(), cx));
                        this.update_appearance(
                            cx,
                            |a| a.accent_color = swatch_hex.to_string(),
                            format!("Accent color updated to {swatch_name}."),
                        );
                    })),
            );
        }

        let accent_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(swatches_row)
            .child(div().w(px(120.0)).child(self.accent_hex_input.clone()));

        let mut bg_options_row = div().flex().flex_wrap().items_center().gap_1p5();
        for (idx, opt) in SAFE_BACKGROUND_OPTIONS.iter().enumerate() {
            let active = cfg.custom_background == opt.id;
            let opt_id = opt.id;
            let opt_label = opt.label;
            bg_options_row = bg_options_row.child(arun_button(
                ("bg-preset", idx),
                opt_label,
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                false,
                appearance,
                cx.listener(move |this, _, _window, cx| {
                    this.custom_bg_error = None;
                    this.last_synced_bg = opt_id.to_string();
                    this.update_appearance(
                        cx,
                        |a| a.custom_background = opt_id.to_string(),
                        format!("Background canvas updated to {opt_label}."),
                    );
                }),
            ));
        }

        let mut bg_box = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .p_4()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(appearance.palette.border)
            .bg(appearance.palette.elevated)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(appearance.palette.text_primary)
                            .child("Custom Background Canvas"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(appearance.palette.text_muted)
                            .child("Safe preset gradient/mesh or a custom solid #RRGGBB hex color (disabled in Low Performance Mode)"),
                    ),
            )
            .child(bg_options_row)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(136.0)).child(self.custom_bg_hex_input.clone()))
                    .child(arun_button(
                        "apply-custom-bg-hex",
                        "Apply Hex",
                        ButtonVariant::Secondary,
                        false,
                        appearance,
                        cx.listener(|this, _, _window, cx| this.handle_apply_custom_bg_hex(cx)),
                    )),
            );

        if let Some(err) = &self.custom_bg_error {
            bg_box = bg_box.child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(appearance.palette.danger)
                    .child(SharedString::from(err.clone())),
            );
        }

        let top_grid = div()
            .grid()
            .grid_cols(2)
            .gap_3p5()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(appearance.palette.border)
                    .bg(appearance.palette.elevated)
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(appearance.palette.text_primary)
                            .child("Color Mode"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(appearance.palette.text_muted)
                            .child("Follow Windows theme or lock Light / Dark palette"),
                    )
                    .child(mode_control),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(appearance.palette.border)
                    .bg(appearance.palette.elevated)
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(appearance.palette.text_primary)
                            .child("Accent Color"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(appearance.palette.text_muted)
                            .child("Select a curated swatch or enter a custom #RRGGBB hex accent"),
                    )
                    .child(accent_row),
            );

        arun_card(appearance)
            .gap_3p5()
            .child(section_header(
                "Color Mode, Accent & Canvas",
                "Customize palette polarity, primary brand accent, and studio canvas background",
                None,
                appearance,
            ))
            .child(top_grid)
            .child(bg_box)
    }

    fn render_sliders_typography_accessibility_card(
        &self,
        cfg: &AppearanceConfig,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let v1 = cx.entity();
        let opacity_slider = arun_slider_row(
            "appearance-transparency",
            format!(
                "Surface Opacity ({}%)",
                ((f32::from(cfg.transparency) / 255.0) * 100.0).round() as u32
            ),
            i32::from(cfg.transparency),
            120,
            255,
            "",
            false,
            appearance,
            move |val, _window, cx| {
                v1.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.transparency = val.clamp(120, 255) as u8,
                        "Surface transparency updated.",
                    );
                });
            },
        );

        let v2 = cx.entity();
        let blur_slider = arun_slider_row(
            "appearance-blur-intensity",
            "Blur Intensity",
            i32::from(cfg.blur_intensity),
            0,
            32,
            " px",
            !cfg.blur_enabled,
            appearance,
            move |val, _window, cx| {
                v2.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.blur_intensity = val.clamp(0, 32) as u8,
                        "Backdrop blur intensity updated.",
                    );
                });
            },
        );

        let v3 = cx.entity();
        let radius_slider = arun_slider_row(
            "appearance-border-radius",
            "Corner Radius",
            i32::from(cfg.border_radius),
            0,
            32,
            " px",
            false,
            appearance,
            move |val, _window, cx| {
                v3.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.border_radius = val.clamp(0, 32) as u8,
                        "Corner radius updated.",
                    );
                });
            },
        );

        let v4 = cx.entity();
        let shadow_slider = arun_slider_row(
            "appearance-shadow-intensity",
            "Shadow Intensity",
            i32::from(cfg.shadow_intensity),
            0,
            100,
            "%",
            false,
            appearance,
            move |val, _window, cx| {
                v4.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.shadow_intensity = val.clamp(0, 100) as u8,
                        "Shadow intensity updated.",
                    );
                });
            },
        );

        let v5 = cx.entity();
        let anim_slider = arun_slider_row(
            "appearance-animation-intensity",
            "Animation Intensity",
            i32::from(cfg.animation_intensity),
            0,
            100,
            "%",
            cfg.reduced_motion,
            appearance,
            move |val, _window, cx| {
                v5.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.animation_intensity = val.clamp(0, 100) as u8,
                        "Animation intensity updated.",
                    );
                });
            },
        );

        let mut font_buttons = div().flex().flex_wrap().gap_1p5();
        for (idx, font_name) in BANGLA_FONT_OPTIONS.iter().enumerate() {
            let active = cfg.bangla_font == *font_name;
            let font_owned = (*font_name).to_string();
            font_buttons = font_buttons.child(arun_button(
                ("bangla-font-opt", idx),
                *font_name,
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                false,
                appearance,
                cx.listener(move |this, _, _window, cx| {
                    let f = font_owned.clone();
                    this.update_appearance(
                        cx,
                        |a| a.bangla_font = f.clone(),
                        format!("Bangla font set to {f}."),
                    );
                }),
            ));
        }

        let font_box = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3p5()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(appearance.palette.border)
            .bg(appearance.palette.elevated)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(appearance.palette.text_primary)
                    .child("Bangla Display Font"),
            )
            .child(font_buttons)
            .child(
                div()
                    .p_2()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(appearance.palette.border)
                    .bg(appearance.palette.solid)
                    .font(bangla_font(appearance, FontWeight::NORMAL))
                    .text_sm()
                    .text_color(appearance.palette.text_secondary)
                    .child("আমার সোনার বাংলা, আমি তোমায় ভালোবাসি।"),
            );

        let sliders_grid = div()
            .grid()
            .grid_cols(2)
            .gap_3()
            .w_full()
            .child(opacity_slider)
            .child(blur_slider)
            .child(radius_slider)
            .child(shadow_slider)
            .child(anim_slider)
            .child(font_box);

        let sw1 = cx.entity();
        let sw_blur = arun_switch_row(
            "appearance-blur",
            "Backdrop Glass Blur",
            "Enable frosted glass blur on Studio cards (never applied to floating overlays)",
            cfg.blur_enabled,
            false,
            appearance,
            move |checked, _window, cx| {
                sw1.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.blur_enabled = checked,
                        "Backdrop blur preference updated.",
                    );
                });
            },
        );

        let sw2 = cx.entity();
        let sw_low_perf = arun_switch_row(
            "appearance-low-perf",
            "Low Performance Mode",
            "Use solid crisp surfaces with zero blur or ambient glow",
            cfg.low_performance_mode,
            false,
            appearance,
            move |checked, _window, cx| {
                sw2.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.low_performance_mode = checked,
                        "Low performance mode updated.",
                    );
                });
            },
        );

        let sw3 = cx.entity();
        let sw_no_trans = arun_switch_row(
            "appearance-no-transparency",
            "No Transparency Mode",
            "Force fully opaque surfaces for high contrast",
            cfg.no_transparency_mode,
            false,
            appearance,
            move |checked, _window, cx| {
                sw3.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.no_transparency_mode = checked,
                        "No transparency mode updated.",
                    );
                });
            },
        );

        let sw4 = cx.entity();
        let sw_reduced = arun_switch_row(
            "appearance-reduced-motion",
            "Reduced Motion",
            "Disable transitions and animations across all ARUN windows",
            cfg.reduced_motion,
            false,
            appearance,
            move |checked, _window, cx| {
                sw4.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.reduced_motion = checked,
                        "Reduced motion preference updated.",
                    );
                });
            },
        );

        let switches_grid = div()
            .grid()
            .grid_cols(2)
            .gap_3()
            .w_full()
            .child(sw_blur)
            .child(sw_low_perf)
            .child(sw_no_trans)
            .child(sw_reduced);

        arun_card(appearance)
            .gap_3p5()
            .child(section_header(
                "Surface Geometry, Typography & Accessibility",
                "Fine-tune opacity, blur, corners, shadows, Bangla display font, and contrast/motion guards",
                None,
                appearance,
            ))
            .child(sliders_grid)
            .child(switches_grid)
    }

    fn render_per_window_overrides_card(
        &self,
        cfg: &AppearanceConfig,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let kind = self.selected_window;
        let current_override = cfg.window_overrides.get(&kind).cloned().unwrap_or_default();
        let is_customized = has_window_override(Some(&current_override));
        let active_global_theme = find_theme(&cfg.active_theme);

        let mut header_row = section_header(
            "Independent Per-Window Themes",
            "Assign a distinct theme, color mode, accent, or surface tuning to any ARUN window",
            None,
            appearance,
        );
        if is_customized {
            header_row = header_row.child(arun_button(
                "clear-window-override",
                "Clear Override",
                ButtonVariant::Danger,
                false,
                appearance,
                cx.listener(move |this, _, _window, cx| {
                    this.clear_window_override(kind, cx);
                }),
            ));
        }

        let mut tabs_row = div().flex().flex_wrap().gap_1p5();
        for (idx, (tab_kind, tab_label, _)) in WINDOW_TABS.iter().enumerate() {
            let active = *tab_kind == kind;
            let customized = has_window_override(cfg.window_overrides.get(tab_kind));
            let label = if customized {
                format!("{tab_label} •")
            } else {
                (*tab_label).to_string()
            };
            let target_kind = *tab_kind;
            tabs_row = tabs_row.child(arun_button(
                ("window-override-tab", idx),
                label,
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                false,
                appearance,
                cx.listener(move |this, _, _window, cx| {
                    this.select_window_tab(target_kind, cx);
                }),
            ));
        }

        let short_desc = WINDOW_TABS
            .iter()
            .find(|(k, _, _)| *k == kind)
            .map(|(_, _, d)| *d)
            .unwrap_or("");

        // Window Theme selector pills
        let mut theme_pills = div().flex().flex_wrap().gap_1p5().child(arun_button(
            "win-theme-inherit",
            format!("Inherit ({})", active_global_theme.name),
            if current_override.theme_id.is_none() {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            false,
            appearance,
            cx.listener(move |this, _, _window, cx| {
                this.update_window_override(
                    kind,
                    |o| o.theme_id = None,
                    format!("{kind:?} window theme set to Inherit Global."),
                    cx,
                );
            }),
        ));

        for (idx, theme) in all_themes().iter().enumerate() {
            let selected = current_override
                .theme_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(theme.id));
            let tid = theme.id;
            let tname = theme.name;
            theme_pills = theme_pills.child(arun_button(
                ("win-theme-opt", idx),
                tname,
                if selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                false,
                appearance,
                cx.listener(move |this, _, _window, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.theme_id = Some(tid.to_string()),
                        format!("{kind:?} window theme set to {tname}."),
                        cx,
                    );
                }),
            ));
        }

        let win_theme_box = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3p5()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(appearance.palette.border)
            .bg(appearance.palette.elevated)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(appearance.palette.text_primary)
                    .child("Window Theme Override"),
            )
            .child(theme_pills);

        let view_mode = cx.entity();
        let mode_val = current_override.color_mode.as_deref().unwrap_or("");
        let win_mode_control = arun_segmented_control(
            &format!("win-mode-{}", window_kind_key(kind)),
            &OVERRIDE_MODE_OPTIONS,
            mode_val,
            false,
            appearance,
            move |val, _window, cx| {
                let next_mode = if val.is_empty() {
                    None
                } else {
                    Some(val.to_string())
                };
                view_mode.update(cx, |this, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.color_mode = next_mode.clone(),
                        format!("{kind:?} color mode updated."),
                        cx,
                    );
                });
            },
        );

        let mut win_accent_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().child(self.window_accent_input.clone()));
        if current_override.accent_color.is_some() {
            win_accent_row = win_accent_row.child(arun_button(
                "win-accent-inherit",
                "Inherit",
                ButtonVariant::Secondary,
                false,
                appearance,
                cx.listener(move |this, _, _window, cx| {
                    this.window_accent_input
                        .update(cx, |i, cx| i.set_text(String::new(), cx));
                    this.update_window_override(
                        kind,
                        |o| o.accent_color = None,
                        format!("{kind:?} accent reset to Inherit."),
                        cx,
                    );
                }),
            ));
        }

        let view_blur = cx.entity();
        let blur_val = match current_override.blur_enabled {
            None => "",
            Some(true) => "true",
            Some(false) => "false",
        };
        let win_blur_control = arun_segmented_control(
            &format!("win-blur-{}", window_kind_key(kind)),
            &OVERRIDE_BLUR_OPTIONS,
            blur_val,
            false,
            appearance,
            move |val, _window, cx| {
                let next_blur = match val {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                };
                view_blur.update(cx, |this, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.blur_enabled = next_blur,
                        format!("{kind:?} blur override updated."),
                        cx,
                    );
                });
            },
        );

        let view_opacity = cx.entity();
        let win_opacity_label = match current_override.transparency {
            Some(t) => format!(
                "Window Opacity ({}%)",
                ((f32::from(t) / 255.0) * 100.0).round() as u32
            ),
            None => "Window Opacity (Inherit)".to_string(),
        };
        let win_opacity_slider = arun_slider_row(
            format!("win-opacity-{}", window_kind_key(kind)),
            win_opacity_label,
            i32::from(current_override.transparency.unwrap_or(cfg.transparency)),
            120,
            255,
            "",
            false,
            appearance,
            move |val, _window, cx| {
                view_opacity.update(cx, |this, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.transparency = Some(val.clamp(120, 255) as u8),
                        format!("{kind:?} opacity updated."),
                        cx,
                    );
                });
            },
        );

        let view_radius = cx.entity();
        let win_radius_label = match current_override.border_radius {
            Some(_) => "Window Radius".to_string(),
            None => "Window Radius (Inherit)".to_string(),
        };
        let win_radius_slider = arun_slider_row(
            format!("win-radius-{}", window_kind_key(kind)),
            win_radius_label,
            i32::from(current_override.border_radius.unwrap_or(cfg.border_radius)),
            0,
            32,
            " px",
            false,
            appearance,
            move |val, _window, cx| {
                view_radius.update(cx, |this, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.border_radius = Some(val.clamp(0, 32) as u8),
                        format!("{kind:?} corner radius updated."),
                        cx,
                    );
                });
            },
        );

        let view_shadow = cx.entity();
        let win_shadow_label = match current_override.shadow_intensity {
            Some(_) => "Window Shadow".to_string(),
            None => "Window Shadow (Inherit)".to_string(),
        };
        let win_shadow_slider = arun_slider_row(
            format!("win-shadow-{}", window_kind_key(kind)),
            win_shadow_label,
            i32::from(
                current_override
                    .shadow_intensity
                    .unwrap_or(cfg.shadow_intensity),
            ),
            0,
            100,
            "%",
            false,
            appearance,
            move |val, _window, cx| {
                view_shadow.update(cx, |this, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.shadow_intensity = Some(val.clamp(0, 100) as u8),
                        format!("{kind:?} shadow intensity updated."),
                        cx,
                    );
                });
            },
        );

        let overrides_grid = div()
            .grid()
            .grid_cols(2)
            .gap_3()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3p5()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(appearance.palette.border)
                    .bg(appearance.palette.elevated)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(appearance.palette.text_primary)
                            .child("Window Color Mode"),
                    )
                    .child(win_mode_control),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3p5()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(appearance.palette.border)
                    .bg(appearance.palette.elevated)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(appearance.palette.text_primary)
                            .child("Window Accent Hex"),
                    )
                    .child(win_accent_row),
            )
            .child(win_opacity_slider)
            .child(win_radius_slider)
            .child(win_shadow_slider)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3p5()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(appearance.palette.border)
                    .bg(appearance.palette.elevated)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(appearance.palette.text_primary)
                            .child("Window Backdrop Blur"),
                    )
                    .child(win_blur_control),
            );

        arun_card(appearance)
            .gap_3p5()
            .child(header_row)
            .child(tabs_row)
            .child(
                div()
                    .text_xs()
                    .text_color(appearance.palette.text_muted)
                    .child(short_desc),
            )
            .child(win_theme_box)
            .child(overrides_grid)
    }
}

impl Render for AppearanceScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = self.resolved_appearance(cx);
        let cfg = self.store.read(cx).config.appearance.clone();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(self.render_gallery_card(&cfg, &appearance, cx))
            .child(self.render_colors_and_background_card(&cfg, &appearance, cx))
            .child(self.render_sliders_typography_accessibility_card(&cfg, &appearance, cx))
            .child(self.render_per_window_overrides_card(&cfg, &appearance, cx))
    }
}
