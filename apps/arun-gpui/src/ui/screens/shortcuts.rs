//! Global Keyboard Shortcuts settings screen.

use std::collections::HashMap;

use arun_core::{ShortcutsConfig, WindowKind};
use arun_runtime::services::validate_hotkey;
use gpui::{
    div, prelude::*, px, Context, Entity, FontWeight, Render, SharedString, Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_card, badge, section_header, ArunTextInput, BadgeTone, ButtonVariant,
};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ShortcutField {
    ToggleLanguage = 0,
    ToggleOutputEncoding = 1,
    VoiceTyping = 2,
    OnScreenKeyboard = 3,
}

impl ShortcutField {
    const ALL: [ShortcutField; 4] = [
        ShortcutField::ToggleLanguage,
        ShortcutField::ToggleOutputEncoding,
        ShortcutField::VoiceTyping,
        ShortcutField::OnScreenKeyboard,
    ];

    const fn label(self) -> &'static str {
        match self {
            ShortcutField::ToggleLanguage => "Toggle Bangla / English",
            ShortcutField::ToggleOutputEncoding => "Toggle Unicode / Bijoy ANSI",
            ShortcutField::VoiceTyping => "Toggle Voice Typing",
            ShortcutField::OnScreenKeyboard => "Toggle On-Screen Keyboard",
        }
    }

    const fn description(self) -> &'static str {
        match self {
            ShortcutField::ToggleLanguage => "Switch active keyboard language anywhere in Windows",
            ShortcutField::ToggleOutputEncoding => {
                "Switch live output encoding between Unicode and Bijoy"
            }
            ShortcutField::VoiceTyping => "Start or stop the floating Voice Pill microphone",
            ShortcutField::OnScreenKeyboard => {
                "Show or hide Avro Mouse interactive Bangla keyboard"
            }
        }
    }

    const fn placeholder(self) -> &'static str {
        match self {
            ShortcutField::ToggleLanguage => "F12",
            ShortcutField::ToggleOutputEncoding => "Shift+F12",
            ShortcutField::VoiceTyping => "Ctrl+Shift+V",
            ShortcutField::OnScreenKeyboard => "Ctrl+Shift+K",
        }
    }

    fn get(self, cfg: &ShortcutsConfig) -> &str {
        match self {
            ShortcutField::ToggleLanguage => &cfg.toggle_language,
            ShortcutField::ToggleOutputEncoding => &cfg.toggle_output_encoding,
            ShortcutField::VoiceTyping => &cfg.voice_typing,
            ShortcutField::OnScreenKeyboard => &cfg.on_screen_keyboard,
        }
    }

    fn set(self, cfg: &mut ShortcutsConfig, value: String) {
        match self {
            ShortcutField::ToggleLanguage => cfg.toggle_language = value,
            ShortcutField::ToggleOutputEncoding => cfg.toggle_output_encoding = value,
            ShortcutField::VoiceTyping => cfg.voice_typing = value,
            ShortcutField::OnScreenKeyboard => cfg.on_screen_keyboard = value,
        }
    }
}

/// Global Keyboard Shortcuts configuration screen.
pub struct ShortcutsScreen {
    store: Entity<ArunStore>,
    inputs: [Entity<ArunTextInput>; 4],
    field_errors: [Option<String>; 4],
    status_message: Option<String>,
    last_synced_shortcuts: ShortcutsConfig,
    _store_subscription: Subscription,
}

impl ShortcutsScreen {
    /// Creates a new [`ShortcutsScreen`] subscribed to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (shortcuts_cfg, resolved) = {
            let s = store.read(cx);
            (
                s.config.shortcuts.clone(),
                resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark),
            )
        };

        let inputs = ShortcutField::ALL.map(|field| {
            let initial = field.get(&shortcuts_cfg).to_string();
            let placeholder = field.placeholder();
            let appearance = resolved.clone();
            let weak_self = cx.weak_entity();
            let idx = field as usize;

            cx.new(|cx| {
                ArunTextInput::new(placeholder, appearance, cx)
                    .with_monospace(true)
                    .with_text(initial)
                    .with_on_change(move |_val, _window, cx| {
                        let _ = weak_self.update(cx, |this, cx| {
                            if this.field_errors[idx].take().is_some()
                                || this.status_message.take().is_some()
                            {
                                cx.notify();
                            }
                        });
                    })
            })
        });

        let subscription = cx.observe(&store, |this, store, cx| {
            this.sync_from_store(&store, cx);
            cx.notify();
        });

        Self {
            store,
            inputs,
            field_errors: [None, None, None, None],
            status_message: None,
            last_synced_shortcuts: shortcuts_cfg,
            _store_subscription: subscription,
        }
    }

    fn resolved_appearance(&self, cx: &Context<Self>) -> ResolvedAppearance {
        let s = self.store.read(cx);
        resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark)
    }

    fn sync_from_store(&mut self, store: &Entity<ArunStore>, cx: &mut Context<Self>) {
        let (shortcuts, resolved) = {
            let s = store.read(cx);
            (
                s.config.shortcuts.clone(),
                resolve_window_appearance(&s.config.appearance, WindowKind::Main, s.system_is_dark),
            )
        };

        for input in &self.inputs {
            input.update(cx, |i, cx| i.set_appearance(resolved.clone(), cx));
        }

        if shortcuts != self.last_synced_shortcuts {
            self.last_synced_shortcuts = shortcuts.clone();
            for field in ShortcutField::ALL {
                let text = field.get(&shortcuts).to_string();
                self.inputs[field as usize].update(cx, |i, cx| i.set_text(text, cx));
            }
            self.field_errors = [None, None, None, None];
        }
    }

    fn handle_save(&mut self, cx: &mut Context<Self>) {
        self.status_message = None;
        let mut next_errors: [Option<String>; 4] = [None, None, None, None];
        let mut canonical = self.store.read(cx).config.shortcuts.clone();

        for field in ShortcutField::ALL {
            let idx = field as usize;
            let raw = self.inputs[idx].read(cx).text().to_string();
            match validate_hotkey(&raw) {
                Ok(binding) => field.set(&mut canonical, binding),
                Err(err) => next_errors[idx] = Some(err),
            }
        }

        let mut seen: HashMap<String, usize> = HashMap::new();
        for field in ShortcutField::ALL {
            let idx = field as usize;
            if next_errors[idx].is_some() {
                continue;
            }
            let binding = field.get(&canonical);
            let norm = binding.to_ascii_lowercase();
            if let Some(&first_idx) = seen.get(&norm) {
                let msg =
                    format!("Duplicate shortcut \"{binding}\" conflicts with another action.");
                if next_errors[first_idx].is_none() {
                    next_errors[first_idx] = Some(msg.clone());
                }
                next_errors[idx] = Some(msg);
            } else {
                seen.insert(norm, idx);
            }
        }

        self.field_errors = next_errors;
        if self.field_errors.iter().any(Option::is_some) {
            cx.notify();
            return;
        }

        for field in ShortcutField::ALL {
            let idx = field as usize;
            let clean = field.get(&canonical).to_string();
            self.inputs[idx].update(cx, |i, cx| i.set_text(clean, cx));
        }

        self.last_synced_shortcuts = canonical.clone();
        let mut next_config = self.store.read(cx).config.clone();
        next_config.shortcuts = canonical;

        self.store.update(cx, |s, cx| {
            if s.update_config(next_config, cx).is_ok() {
                s.set_feedback(true, "Global keyboard shortcuts saved.", cx);
            }
        });
        self.status_message = Some("Shortcuts validated and saved.".to_string());
        cx.notify();
    }

    fn handle_restore_defaults(&mut self, cx: &mut Context<Self>) {
        let defaults = ShortcutsConfig::default();
        self.field_errors = [None, None, None, None];
        for field in ShortcutField::ALL {
            let idx = field as usize;
            let text = field.get(&defaults).to_string();
            self.inputs[idx].update(cx, |i, cx| i.set_text(text, cx));
        }

        self.last_synced_shortcuts = defaults.clone();
        let mut next_config = self.store.read(cx).config.clone();
        next_config.shortcuts = defaults;

        self.store.update(cx, |s, cx| {
            if s.update_config(next_config, cx).is_ok() {
                s.set_feedback(true, "Default global shortcuts restored.", cx);
            }
        });
        self.status_message = Some("Default shortcuts restored.".to_string());
        cx.notify();
    }
}

impl Render for ShortcutsScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = self.resolved_appearance(cx);

        let mut header_row = section_header(
            "Global Keyboard Shortcuts",
            "Use modifiers (Ctrl, Shift, Alt, Win) plus a key (e.g. F12, Shift+F12, Ctrl+Shift+V)",
            None,
            &appearance,
        );
        header_row = header_row.child(arun_button(
            "shortcuts-restore-defaults",
            "Restore Defaults",
            ButtonVariant::Secondary,
            false,
            &appearance,
            cx.listener(|this, _, _window, cx| this.handle_restore_defaults(cx)),
        ));

        let mut fields_col = div().flex().flex_col().gap_3().w_full();
        for field in ShortcutField::ALL {
            let idx = field as usize;
            let error = self.field_errors[idx].as_ref();

            let mut row_card = div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .p_3p5()
                .rounded(px(appearance.radius_md_px()))
                .border_1()
                .border_color(if error.is_some() {
                    appearance.palette.danger
                } else {
                    appearance.palette.border
                })
                .bg(appearance.palette.elevated)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_3()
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
                                        .text_color(appearance.palette.text_primary)
                                        .child(field.label()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(appearance.palette.text_muted)
                                        .child(field.description()),
                                ),
                        )
                        .child(div().w(px(210.0)).child(self.inputs[idx].clone())),
                );

            if let Some(err) = error {
                row_card = row_card.child(
                    div()
                        .px_2p5()
                        .py_1()
                        .rounded(px(appearance.radius_sm_px()))
                        .bg(appearance.palette.danger_bg)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(appearance.palette.danger)
                        .child(SharedString::from(err.clone())),
                );
            }

            fields_col = fields_col.child(row_card);
        }

        let footer_left = if let Some(status) = &self.status_message {
            badge(status.clone(), BadgeTone::Success, &appearance)
        } else {
            div()
                .text_xs()
                .text_color(appearance.palette.text_muted)
                .child("All shortcuts are validated against Win32 hotkey bindings before saving.")
        };

        let footer_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .pt_1()
            .child(footer_left)
            .child(arun_button(
                "shortcuts-save",
                "Save Shortcuts",
                ButtonVariant::Primary,
                false,
                &appearance,
                cx.listener(|this, _, _window, cx| this.handle_save(cx)),
            ));

        div().flex().flex_col().gap_4().w_full().child(
            arun_card(&appearance)
                .gap_4()
                .child(header_row)
                .child(fields_col)
                .child(footer_row),
        )
    }
}
