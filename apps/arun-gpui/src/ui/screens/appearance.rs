//! Appearance Studio screen: Smooth Glass & Motion controls, 13-Theme Engine, presets,
//! typography, accessibility guards, and per-window customization.

use std::fs;
use std::path::PathBuf;

use arun_core::{AppearanceConfig, WindowAppearanceOverride, WindowKind};
use arun_runtime::services::{export_theme_preset, import_theme_preset, write_text_atomic};
use gpui::{
    div, prelude::*, px, ClipboardItem, Context, CursorStyle, Div, Entity, FontWeight,
    PathPromptOptions, Render, Role, Stateful, Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_card, arun_segmented_control, arun_slider_row, arun_switch_row,
    bangla_font, feedback_banner, section_label, smooth_accent_row, smooth_row,
    smooth_segment_row, smooth_select_row, smooth_slider_row, ArunTextInput, ButtonVariant,
};
use crate::ui::screens::main_window_appearance;
use crate::ui::themes::{
    all_themes, find_theme, is_safe_font_name, is_valid_hex_color, rgb_u32_to_hsla,
    themes_by_category, BackdropMode, ColorMode, ResolvedAppearance, ThemeCategory,
    ThemeDefinition, BANGLA_FONT_OPTIONS, SAFE_BACKGROUND_OPTIONS,
};

const WINDOW_TABS: [(WindowKind, &str, &str); 5] = [
    (
        WindowKind::Main,
        "Main Studio",
        "Settings and configuration studio window",
    ),
    (
        WindowKind::TopBar,
        "Floating Top Bar",
        "Always-on-top compact language and layout pill",
    ),
    (
        WindowKind::Candidate,
        "Candidate Popup",
        "Fast phonetic and prediction suggestion popup",
    ),
    (
        WindowKind::Voice,
        "Voice Pill",
        "Floating live speech transcription pill",
    ),
    (
        WindowKind::OnScreenKeyboard,
        "On-Screen Keyboard",
        "Visual Bangla keyboard overlay",
    ),
];

const THEME_POLARITY_OPTIONS: [(&str, &str); 3] = [
    ("dark", "Dark"),
    ("light", "Light"),
    ("system", "Like Windows"),
];

const BACKDROP_OPTIONS: [(&str, &str); 3] = [
    ("live", "Live"),
    ("wallpaper", "Wallpaper"),
    ("solid", "Solid"),
];

const BORDER_OPTIONS: [(&str, &str); 3] = [
    ("normal", "Normal"),
    ("clear", "Clear"),
    ("off", "Off"),
];

const MOTION_STYLE_OPTIONS: [(&str, &str); 2] =
    [("springy", "Springy"), ("calm", "Calm")];

const MOTION_SPEED_OPTIONS: [(&str, &str); 3] = [
    ("relaxed", "Relaxed"),
    ("normal", "Normal"),
    ("snappy", "Snappy"),
];

const OVERRIDE_MODE_OPTIONS: [(&str, &str); 4] = [
    ("", "Inherit"),
    ("system", "System"),
    ("light", "Light"),
    ("dark", "Dark"),
];

const OVERRIDE_BLUR_OPTIONS: [(&str, &str); 3] =
    [("", "Inherit"), ("true", "Blur On"), ("false", "Blur Off")];

const OVERRIDE_BACKDROP_OPTIONS: [(&str, &str); 4] = [
    ("", "Inherit"),
    ("live", "Live"),
    ("wallpaper", "Wallpaper"),
    ("solid", "Solid"),
];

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
        || o.backdrop_mode.is_some()
}

/// Appearance Studio screen managing Smooth Glass, Motion, 13 themes, presets, and overrides.
pub struct AppearanceScreen {
    store: Entity<ArunStore>,
    selected_category: Option<ThemeCategory>,
    selected_window: WindowKind,
    show_bangla_fonts: bool,
    show_gallery: bool,
    show_geometry: bool,
    show_overrides: bool,
    exported_json: Option<String>,
    export_notice: Option<String>,
    import_open: bool,
    import_error: Option<String>,
    custom_bg_error: Option<String>,
    ui_font_input: Entity<ArunTextInput>,
    accent_hex_input: Entity<ArunTextInput>,
    custom_bg_hex_input: Entity<ArunTextInput>,
    import_json_input: Entity<ArunTextInput>,
    window_accent_input: Entity<ArunTextInput>,
    last_synced_ui_font: String,
    last_synced_accent: String,
    last_synced_bg: String,
    _store_subscription: Subscription,
}

impl AppearanceScreen {
    /// Creates a new [`AppearanceScreen`] subscribed to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (appearance_cfg, resolved) = {
            let s = store.read(cx);
            (s.config.appearance.clone(), main_window_appearance(s))
        };

        let initial_ui_font = appearance_cfg.ui_font.clone();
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

        let weak_for_ui_font = cx.weak_entity();
        let ui_font_input = cx.new(|cx| {
            ArunTextInput::new("Segoe UI", resolved.clone(), cx)
                .with_text(initial_ui_font.clone())
                .with_on_change(move |val, _window, cx| {
                    let trimmed = val.trim().to_string();
                    if trimmed.is_empty() || is_safe_font_name(&trimmed) {
                        let _ = weak_for_ui_font.update(cx, |this, cx| {
                            this.last_synced_ui_font = trimmed.clone();
                            this.update_appearance(
                                cx,
                                |a| a.ui_font = trimmed.clone(),
                                if trimmed.is_empty() {
                                    "Typeface reset to system default.".to_string()
                                } else {
                                    format!("Typeface set to {trimmed}.")
                                },
                            );
                        });
                    }
                })
        });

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
            show_bangla_fonts: false,
            show_gallery: true,
            show_geometry: false,
            show_overrides: false,
            exported_json: None,
            export_notice: None,
            import_open: false,
            import_error: None,
            custom_bg_error: None,
            ui_font_input,
            accent_hex_input,
            custom_bg_hex_input,
            import_json_input,
            window_accent_input,
            last_synced_ui_font: initial_ui_font,
            last_synced_accent: initial_accent,
            last_synced_bg: initial_bg,
            _store_subscription: subscription,
        }
    }

    fn sync_from_store(&mut self, store: &Entity<ArunStore>, cx: &mut Context<Self>) {
        let (cfg, resolved) = {
            let s = store.read(cx);
            (s.config.appearance.clone(), main_window_appearance(s))
        };

        self.ui_font_input
            .update(cx, |i, cx| i.set_appearance(resolved.clone(), cx));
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

        if cfg.ui_font != self.last_synced_ui_font {
            self.last_synced_ui_font = cfg.ui_font.clone();
            let font_val = cfg.ui_font.clone();
            self.ui_font_input
                .update(cx, |i, cx| i.set_text(font_val, cx));
        }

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
                    "Exported \"{}\" preset JSON and copied it to clipboard.",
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

    fn render_glass_section(
        &self,
        cfg: &AppearanceConfig,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let snap = self.store.read(cx);
        let windows_accent = snap.system_look.accent_rgb.map(rgb_u32_to_hsla);

        let v_mode = cx.entity();
        let theme_row = smooth_segment_row(
            "appearance-color-mode",
            "Theme",
            "",
            &THEME_POLARITY_OPTIONS,
            ColorMode::from_str_lossy(&cfg.color_mode).as_str(),
            false,
            appearance,
            move |mode, _window, cx| {
                let mode_owned = mode.to_string();
                v_mode.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.color_mode = mode_owned.clone(),
                        format!("Color polarity set to {mode_owned}."),
                    );
                });
            },
        );

        let v_backdrop = cx.entity();
        let backdrop_row = smooth_segment_row(
            "appearance-backdrop-mode",
            "Background",
            "Live blurs what is behind; wallpaper costs less",
            &BACKDROP_OPTIONS,
            appearance.backdrop_mode.as_str(),
            false,
            appearance,
            move |mode, _window, cx| {
                let mode_owned = mode.to_string();
                let feedback = match mode_owned.as_str() {
                    "live" => "Live glass enabled, design language themes deselected.",
                    "wallpaper" => "Wallpaper glass enabled, design language themes deselected.",
                    _ => "Solid theme background enabled.",
                };
                v_backdrop.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| {
                            a.backdrop_mode = mode_owned.clone();
                            if mode_owned != "solid" {
                                a.blur_enabled = true;
                                a.no_transparency_mode = false;
                            }
                        },
                        feedback,
                    );
                });
            },
        );

        let v_tint = cx.entity();
        let tint_row = smooth_slider_row(
            "appearance-tint",
            "Tint",
            "How strongly the glass is coloured",
            i32::from(cfg.transparency),
            120,
            255,
            false,
            appearance,
            move |val, _window, cx| {
                v_tint.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.transparency = val.clamp(120, 255) as u8,
                        format!("Glass tint set to {val}."),
                    );
                });
            },
        );

        let v_accent = cx.entity();
        let accent_row = smooth_accent_row(
            "appearance-accent",
            &cfg.accent_color,
            appearance.accent_source,
            appearance.smooth.accent_fill,
            windows_accent,
            false,
            appearance,
            move |val, _window, cx| {
                let val_owned = val.to_string();
                v_accent.update(cx, |this, cx| {
                    this.last_synced_accent = val_owned.clone();
                    this.accent_hex_input
                        .update(cx, |i, cx| i.set_text(val_owned.clone(), cx));
                    this.update_appearance(
                        cx,
                        |a| a.accent_color = val_owned.clone(),
                        format!("Accent updated to {val_owned}."),
                    );
                });
            },
        );

        let v_borders = cx.entity();
        let borders_row = smooth_segment_row(
            "appearance-border-style",
            "Borders",
            "Specular rim highlight clarity around glass edges",
            &BORDER_OPTIONS,
            appearance.border_style.as_str(),
            false,
            appearance,
            move |style, _window, cx| {
                let owned = style.to_string();
                v_borders.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.border_style = owned.clone(),
                        format!("Border clarity set to {owned}."),
                    );
                });
            },
        );

        let typeface_row = smooth_row(
            "Typeface",
            "Name of an installed font; empty for the system one",
            div().w(px(210.0)).child(self.ui_font_input.clone()),
            appearance,
        );

        let bangla_font_cycle = smooth_select_row(
            "appearance-bangla-font-cycle",
            "Bangla typeface",
            "Font used for Bangla candidate suggestions and previews",
            cfg.bangla_font.clone(),
            false,
            appearance,
            cx.listener(|this, _, _window, cx| {
                this.show_bangla_fonts = !this.show_bangla_fonts;
                cx.notify();
            }),
        );

        let mut sec = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Glass", appearance))
            .child(theme_row)
            .child(backdrop_row)
            .child(tint_row)
            .child(accent_row)
            .child(borders_row)
            .child(typeface_row)
            .child(bangla_font_cycle);

        if self.show_bangla_fonts {
            let mut chips = div().flex().flex_wrap().gap_1p5();
            for (idx, font_name) in BANGLA_FONT_OPTIONS.iter().enumerate() {
                let selected = cfg.bangla_font.eq_ignore_ascii_case(font_name);
                let fname = *font_name;
                chips = chips.child(arun_button(
                    ("appearance-bangla-font", idx),
                    fname,
                    if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    false,
                    appearance,
                    cx.listener(move |this, _, _window, cx| {
                        this.update_appearance(
                            cx,
                            |a| a.bangla_font = fname.to_string(),
                            format!("Bangla font changed to {fname}."),
                        );
                    }),
                ));
            }
            let sample_box = div()
                .flex()
                .flex_col()
                .gap_2p5()
                .w_full()
                .rounded(px(appearance.radius_capsule_px()))
                .bg(appearance.smooth.card)
                .p_3p5()
                .child(chips)
                .child(
                    div()
                        .rounded(px(10.0))
                        .bg(appearance.smooth.well)
                        .px_3()
                        .py_2()
                        .font(bangla_font(appearance, FontWeight::NORMAL))
                        .text_sm()
                        .text_color(appearance.smooth.text)
                        .child("আমার সোনার বাংলা, আমি তোমায় ভালোবাসি।"),
                );
            sec = sec.child(sample_box);
        }

        sec
    }

    fn render_motion_section(
        &self,
        cfg: &AppearanceConfig,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let v_style = cx.entity();
        let style_row = smooth_segment_row(
            "appearance-motion-style",
            "Character",
            "Springy adds subtle overshoot; Calm settles without bounce",
            &MOTION_STYLE_OPTIONS,
            appearance.motion.style.as_str(),
            false,
            appearance,
            move |val, _window, cx| {
                let owned = val.to_string();
                v_style.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.motion_style = owned.clone(),
                        format!("Motion character set to {owned}."),
                    );
                });
            },
        );

        let v_speed = cx.entity();
        let speed_row = smooth_segment_row(
            "appearance-motion-speed",
            "Speed",
            "Overall tempo of panel glides and switch springs",
            &MOTION_SPEED_OPTIONS,
            appearance.motion.speed.as_str(),
            false,
            appearance,
            move |val, _window, cx| {
                let owned = val.to_string();
                v_speed.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.motion_speed = owned.clone(),
                        format!("Motion speed set to {owned}."),
                    );
                });
            },
        );

        let v_red = cx.entity();
        let reduced_row = arun_switch_row(
            "appearance-reduced-motion",
            "Reduce motion",
            "Disable non-essential spring motion across all ARUN windows",
            cfg.reduced_motion,
            false,
            appearance,
            move |checked, _window, cx| {
                v_red.update(cx, |this, cx| {
                    this.update_appearance(
                        cx,
                        |a| a.reduced_motion = checked,
                        "Reduced motion preference updated.",
                    );
                });
            },
        );

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Motion", appearance))
            .child(style_row)
            .child(speed_row)
            .child(reduced_row)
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
        let preview_radius = f32::from(theme.default_radius_px.min(12));
        let theme_id = theme.id;
        let theme_name = theme.name;
        let default_accent = theme.default_accent_hex;
        let default_radius = theme.default_radius_px;
        let default_blur = theme.default_blur_px;
        let default_shadow = theme.default_shadow_intensity;
        let focus_ring = appearance.smooth.accent;
        let hover_bg = appearance.smooth.card_hover;

        let mini_preview = div()
            .flex()
            .flex_col()
            .justify_between()
            .w_full()
            .h(px(74.0))
            .p_2p5()
            .overflow_hidden()
            .bg(preview_palette.canvas)
            .rounded(px(preview_radius))
            .border_1()
            .border_color(preview_palette.border)
            .text_color(preview_palette.text_primary)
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
                            .rounded(px(4.0))
                            .bg(preview_palette.elevated)
                            .text_size(px(9.0))
                            .text_color(preview_palette.text_muted)
                            .child(theme.badge_label),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(14.0))
                    .rounded(px(preview_radius.min(8.0)))
                    .bg(preview_palette.surface)
                    .border_1()
                    .border_color(preview_palette.border),
            );

        let mut card = div()
            .id(("theme-gallery-card", idx))
            .role(Role::RadioButton)
            .aria_selected(is_selected)
            .aria_label(theme_name)
            .focusable()
            .tab_stop(true)
            .cursor(CursorStyle::PointingHand)
            .flex()
            .flex_col()
            .gap_2()
            .p_2p5()
            .rounded(px(appearance.radius_capsule_px()))
            .bg(if is_selected {
                appearance.smooth.card_hover
            } else {
                appearance.smooth.card
            })
            .border(px(if is_selected { 1.5 } else { 1.0 }))
            .border_color(if is_selected {
                appearance.smooth.accent
            } else {
                appearance.smooth.edge.unwrap_or(appearance.smooth.line)
            })
            .hover(move |s| s.bg(hover_bg))
            .focus_visible(move |s| s.border_2().border_color(focus_ring))
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.last_synced_accent = default_accent.to_string();
                this.accent_hex_input
                    .update(cx, |i, cx| i.set_text(default_accent.to_string(), cx));
                this.update_appearance(
                    cx,
                    |a| {
                        a.backdrop_mode = "solid".into();
                        a.no_transparency_mode = false;
                        a.custom_background.clear();
                        a.active_theme = theme_id.to_string();
                        a.accent_color = default_accent.to_string();
                        a.border_radius = default_radius;
                        a.blur_intensity = default_blur;
                        a.shadow_intensity = default_shadow;
                    },
                    format!("Activated theme \"{theme_name}\" (Solid background)."),
                );
            }))
            .child(mini_preview)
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
                            .text_color(appearance.smooth.text)
                            .child(theme_name),
                    )
                    .child(if is_selected {
                        div()
                            .size(px(7.0))
                            .rounded_full()
                            .bg(appearance.smooth.accent_fill)
                    } else {
                        div()
                    }),
            );

        if is_selected && appearance.shadow_intensity > 0 {
            card = card.shadow_xs();
        }
        card
    }

    fn render_gallery_section(
        &self,
        cfg: &AppearanceConfig,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let active_theme = find_theme(&cfg.active_theme);
        let theme_active = appearance.backdrop_mode == BackdropMode::Solid;
        let gallery_subtitle = match appearance.backdrop_mode {
            BackdropMode::Solid => format!(
                "Active: {} (Solid, {} themes available)",
                active_theme.name,
                all_themes().len()
            ),
            BackdropMode::Live => format!(
                "Live glass active, themes deselected ({} themes available)",
                all_themes().len()
            ),
            BackdropMode::Wallpaper => format!(
                "Wallpaper glass active, themes deselected ({} themes available)",
                all_themes().len()
            ),
        };
        let toggle_row = smooth_select_row(
            "appearance-toggle-gallery",
            "Design language themes",
            gallery_subtitle,
            if self.show_gallery { "Hide" } else { "Show" },
            false,
            appearance,
            cx.listener(|this, _, _window, cx| {
                this.show_gallery = !this.show_gallery;
                cx.notify();
            }),
        );

        let mut sec = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Design Language & Presets", appearance))
            .child(toggle_row);

        if !self.show_gallery {
            return sec;
        }

        let all = all_themes();
        let filtered: Vec<&'static ThemeDefinition> = match self.selected_category {
            None => all.iter().collect(),
            Some(cat) => themes_by_category(cat),
        };

        let mut cat_strip = div().flex().flex_wrap().items_center().gap_1p5().child(arun_button(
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
            cat_strip = cat_strip.child(arun_button(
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

        let mut grid = div().grid().grid_cols(3).gap_2p5().w_full();
        for (idx, theme) in filtered.into_iter().enumerate() {
            let selected = theme_active && cfg.active_theme.eq_ignore_ascii_case(theme.id);
            grid = grid.child(self.render_theme_card(theme, idx, selected, appearance, cx));
        }

        let preset_actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(cat_strip)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1p5()
                    .child(arun_button(
                        "appearance-export-preset",
                        "Export JSON",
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
                            "Import JSON"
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
                    )),
            );

        sec = sec.child(preset_actions).child(grid);

        if let Some(json) = &self.exported_json {
            let notice = self
                .export_notice
                .clone()
                .unwrap_or_else(|| "Preset JSON ready.".to_string());
            let export_box = arun_card(appearance)
                .p_3p5()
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
                                .text_color(appearance.smooth.dim)
                                .child(notice),
                        )
                        .child(arun_button(
                            "appearance-save-exported-file",
                            "Save to File",
                            ButtonVariant::Secondary,
                            false,
                            appearance,
                            cx.listener(|this, _, _window, cx| this.handle_save_exported_file(cx)),
                        )),
                )
                .child(
                    div()
                        .rounded(px(10.0))
                        .bg(appearance.smooth.well)
                        .p_2p5()
                        .font_family(appearance.font_mono)
                        .text_size(px(11.0))
                        .text_color(appearance.smooth.dim)
                        .max_h(px(120.0))
                        .overflow_hidden()
                        .child(json.clone()),
                );
            sec = sec.child(export_box);
        }

        if self.import_open {
            let mut import_box = arun_card(appearance)
                .p_3p5()
                .gap_2p5()
                .child(self.import_json_input.clone())
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(arun_button(
                            "appearance-choose-import-file",
                            "Load .json File",
                            ButtonVariant::Secondary,
                            false,
                            appearance,
                            cx.listener(|this, _, _window, cx| this.handle_choose_import_file(cx)),
                        ))
                        .child(arun_button(
                            "appearance-apply-import",
                            "Apply Imported Preset",
                            ButtonVariant::Primary,
                            false,
                            appearance,
                            cx.listener(|this, _, _window, cx| this.handle_apply_import_preset(cx)),
                        )),
                );
            if let Some(err) = &self.import_error {
                import_box = import_box.child(feedback_banner(true, err, appearance, cx.listener(
                    |this, _, _window, cx| {
                        this.import_error = None;
                        cx.notify();
                    },
                )));
            }
            sec = sec.child(import_box);
        }

        sec
    }

    fn render_geometry_and_overrides_section(
        &self,
        cfg: &AppearanceConfig,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let toggle_geom = smooth_select_row(
            "appearance-toggle-geometry",
            "Geometry, Custom Hex & Performance",
            "Corner radius, shadow depth, custom #RRGGBB colors, and low-spec guards",
            if self.show_geometry { "Hide" } else { "Show" },
            false,
            appearance,
            cx.listener(|this, _, _window, cx| {
                this.show_geometry = !this.show_geometry;
                cx.notify();
            }),
        );

        let customized_count = cfg.window_overrides.len();
        let toggle_overrides = smooth_select_row(
            "appearance-toggle-overrides",
            "Per-Window Customization",
            format!("{customized_count} window override(s) active"),
            if self.show_overrides { "Hide" } else { "Show" },
            false,
            appearance,
            cx.listener(|this, _, _window, cx| {
                this.show_overrides = !this.show_overrides;
                cx.notify();
            }),
        );

        let mut sec = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Advanced", appearance))
            .child(toggle_geom);

        if self.show_geometry {
            let v_hex = cx.entity();
            let custom_hex_row = smooth_row(
                "Custom accent hex",
                "Override accent with any #RRGGBB value",
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(120.0)).child(self.accent_hex_input.clone()))
                    .child(arun_button(
                        "appearance-accent-reset",
                        "Auto",
                        ButtonVariant::Secondary,
                        false,
                        appearance,
                        move |_, _, cx| {
                            v_hex.update(cx, |this, cx| {
                                this.last_synced_accent = "auto".into();
                                this.accent_hex_input
                                    .update(cx, |i, cx| i.set_text("auto".into(), cx));
                                this.update_appearance(
                                    cx,
                                    |a| a.accent_color = "auto".into(),
                                    "Accent set to automatic wallpaper color.",
                                );
                            });
                        },
                    )),
                appearance,
            );

            let mut bg_pills = div().flex().flex_wrap().gap_1p5();
            for (idx, opt) in SAFE_BACKGROUND_OPTIONS.iter().enumerate() {
                let active = cfg.custom_background == opt.id;
                let bg_id = opt.id;
                let label = opt.label;
                bg_pills = bg_pills.child(arun_button(
                    ("bg-preset", idx),
                    label,
                    if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    false,
                    appearance,
                    cx.listener(move |this, _, _window, cx| {
                        this.custom_bg_error = None;
                        this.update_appearance(
                            cx,
                            |a| a.custom_background = bg_id.to_string(),
                            format!("Background preset set to {label}."),
                        );
                    }),
                ));
            }
            let bg_preset_row = smooth_row(
                "Canvas preset or hex",
                "Optional solid fill (#141824) or ambient shader backdrop",
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(108.0)).child(self.custom_bg_hex_input.clone()))
                    .child(arun_button(
                        "appearance-apply-bg-hex",
                        "Apply",
                        ButtonVariant::Secondary,
                        false,
                        appearance,
                        cx.listener(|this, _, _window, cx| this.handle_apply_custom_bg_hex(cx)),
                    )),
                appearance,
            );

            let v_radius = cx.entity();
            let radius_slider = arun_slider_row(
                "appearance-radius",
                "Corner Radius",
                i32::from(cfg.border_radius),
                0,
                32,
                "px",
                false,
                appearance,
                move |val, _window, cx| {
                    v_radius.update(cx, |this, cx| {
                        this.update_appearance(
                            cx,
                            |a| a.border_radius = val.clamp(0, 32) as u8,
                            format!("Corner radius set to {val}px."),
                        );
                    });
                },
            );

            let v_blur = cx.entity();
            let blur_slider = arun_slider_row(
                "appearance-blur-px",
                "Blur Strength",
                i32::from(cfg.blur_intensity),
                0,
                32,
                "px",
                false,
                appearance,
                move |val, _window, cx| {
                    v_blur.update(cx, |this, cx| {
                        this.update_appearance(
                            cx,
                            |a| a.blur_intensity = val.clamp(0, 32) as u8,
                            format!("Blur strength set to {val}px."),
                        );
                    });
                },
            );

            let v_shadow = cx.entity();
            let shadow_slider = arun_slider_row(
                "appearance-shadow",
                "Shadow Intensity",
                i32::from(cfg.shadow_intensity),
                0,
                100,
                "%",
                false,
                appearance,
                move |val, _window, cx| {
                    v_shadow.update(cx, |this, cx| {
                        this.update_appearance(
                            cx,
                            |a| a.shadow_intensity = val.clamp(0, 100) as u8,
                            format!("Shadow intensity set to {val}%."),
                        );
                    });
                },
            );

            let v_anim = cx.entity();
            let anim_slider = arun_slider_row(
                "appearance-anim",
                "Animation Intensity",
                i32::from(cfg.animation_intensity),
                0,
                100,
                "%",
                false,
                appearance,
                move |val, _window, cx| {
                    v_anim.update(cx, |this, cx| {
                        this.update_appearance(
                            cx,
                            |a| a.animation_intensity = val.clamp(0, 100) as u8,
                            format!("Animation intensity set to {val}%."),
                        );
                    });
                },
            );

            let sw1 = cx.entity();
            let sw_blur = arun_switch_row(
                "appearance-blur",
                "Backdrop glass blur",
                "Enable Windows Acrylic or Mica blur on main Settings Studio",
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
                "Low-performance mode",
                "Use solid crisp surfaces with zero blur or spring motion",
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
                "Opaque surfaces",
                "Disable window translucency across all surfaces",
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

            sec = sec
                .child(custom_hex_row)
                .child(
                    div()
                        .rounded(px(appearance.radius_capsule_px()))
                        .bg(appearance.smooth.card)
                        .p_3()
                        .child(bg_pills),
                )
                .child(bg_preset_row)
                .child(radius_slider)
                .child(blur_slider)
                .child(shadow_slider)
                .child(anim_slider)
                .child(sw_blur)
                .child(sw_low_perf)
                .child(sw_no_trans);

            if let Some(err) = &self.custom_bg_error {
                sec = sec.child(feedback_banner(true, err, appearance, cx.listener(
                    |this, _, _window, cx| {
                        this.custom_bg_error = None;
                        cx.notify();
                    },
                )));
            }
        }

        sec = sec.child(toggle_overrides);

        if self.show_overrides {
            sec = sec.child(self.render_per_window_overrides_box(cfg, appearance, cx));
        }

        sec
    }

    fn render_per_window_overrides_box(
        &self,
        cfg: &AppearanceConfig,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Div {
        let kind = self.selected_window;
        let current_override = cfg.window_overrides.get(&kind).cloned().unwrap_or_default();
        let is_customized = has_window_override(Some(&current_override));
        let active_global_theme = find_theme(&cfg.active_theme);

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

        if is_customized {
            tabs_row = tabs_row.child(arun_button(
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
                        |o| {
                            o.theme_id = Some(tid.to_string());
                            o.backdrop_mode = Some("solid".into());
                        },
                        format!("{kind:?} window theme set to {tname} (Solid)."),
                        cx,
                    );
                }),
            ));
        }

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
                        format!("{kind:?} blur setting updated."),
                        cx,
                    );
                });
            },
        );

        let view_backdrop = cx.entity();
        let backdrop_val = current_override.backdrop_mode.as_deref().unwrap_or("");
        let win_backdrop_control = arun_segmented_control(
            &format!("win-backdrop-{}", window_kind_key(kind)),
            &OVERRIDE_BACKDROP_OPTIONS,
            backdrop_val,
            false,
            appearance,
            move |val, _window, cx| {
                let next_backdrop = if val.is_empty() {
                    None
                } else {
                    Some(val.to_string())
                };
                view_backdrop.update(cx, |this, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.backdrop_mode = next_backdrop.clone(),
                        format!("{kind:?} background mode updated."),
                        cx,
                    );
                });
            },
        );

        let view_op = cx.entity();
        let win_op_slider = arun_slider_row(
            format!("win-op-{}", window_kind_key(kind)),
            "Window Opacity",
            i32::from(current_override.transparency.unwrap_or(cfg.transparency)),
            120,
            255,
            "",
            false,
            appearance,
            move |val, _window, cx| {
                view_op.update(cx, |this, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.transparency = Some(val.clamp(120, 255) as u8),
                        format!("{kind:?} opacity updated."),
                        cx,
                    );
                });
            },
        );

        let view_rad = cx.entity();
        let win_rad_slider = arun_slider_row(
            format!("win-rad-{}", window_kind_key(kind)),
            "Window Radius",
            i32::from(current_override.border_radius.unwrap_or(cfg.border_radius)),
            0,
            32,
            "px",
            false,
            appearance,
            move |val, _window, cx| {
                view_rad.update(cx, |this, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.border_radius = Some(val.clamp(0, 32) as u8),
                        format!("{kind:?} radius updated."),
                        cx,
                    );
                });
            },
        );

        let view_sh = cx.entity();
        let win_sh_slider = arun_slider_row(
            format!("win-shadow-{}", window_kind_key(kind)),
            "Window Shadow",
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
                view_sh.update(cx, |this, cx| {
                    this.update_window_override(
                        kind,
                        |o| o.shadow_intensity = Some(val.clamp(0, 100) as u8),
                        format!("{kind:?} shadow updated."),
                        cx,
                    );
                });
            },
        );

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(
                div()
                    .rounded(px(appearance.radius_capsule_px()))
                    .bg(appearance.smooth.card)
                    .p_3()
                    .child(tabs_row),
            )
            .child(
                div()
                    .rounded(px(appearance.radius_capsule_px()))
                    .bg(appearance.smooth.card)
                    .p_3()
                    .child(theme_pills),
            )
            .child(smooth_row(
                "Window background",
                "Use Live glass, Wallpaper glass, or Solid theme per window",
                win_backdrop_control,
                appearance,
            ))
            .child(smooth_row("Window color mode", "", win_mode_control, appearance))
            .child(smooth_row("Window blur", "", win_blur_control, appearance))
            .child(smooth_row(
                "Window accent hex",
                "Optional #RRGGBB override (blank inherits global)",
                div().w(px(140.0)).child(self.window_accent_input.clone()),
                appearance,
            ))
            .child(win_op_slider)
            .child(win_rad_slider)
            .child(win_sh_slider)
    }
}

impl Render for AppearanceScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = main_window_appearance(self.store.read(cx));
        let cfg = self.store.read(cx).config.appearance.clone();

        div()
            .flex()
            .flex_col()
            .gap_2p5()
            .w_full()
            .child(self.render_glass_section(&cfg, &appearance, cx))
            .child(self.render_motion_section(&cfg, &appearance, cx))
            .child(self.render_gallery_section(&cfg, &appearance, cx))
            .child(self.render_geometry_and_overrides_section(&cfg, &appearance, cx))
    }
}
