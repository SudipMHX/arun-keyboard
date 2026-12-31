//! Global Keyboard Shortcuts settings screen.

use std::collections::HashMap;

use arun_core::ShortcutsConfig;
use arun_runtime::services::validate_hotkey;
use gpui::{
    div, prelude::*, px, Context, Entity, Render, Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, badge, feedback_banner, section_label, smooth_row, ArunTextInput, BadgeTone,
    ButtonVariant,
};
use crate::ui::screens::main_window_appearance;
use crate::ui::themes::ResolvedAppearance;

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
                "Switch output between Unicode UTF-8 and legacy Bijoy ANSI"
            }
            ShortcutField::VoiceTyping => "Show or start the live voice typing overlay",
            ShortcutField::OnScreenKeyboard => "Show or hide the interactive on-screen keyboard",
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
            (s.config.shortcuts.clone(), main_window_appearance(s))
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
        main_window_appearance(self.store.read(cx))
    }

    fn sync_from_store(&mut self, store: &Entity<ArunStore>, cx: &mut Context<Self>) {
        let (shortcuts, resolved) = {
            let s = store.read(cx);
            (s.config.shortcuts.clone(), main_window_appearance(s))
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

        let mut root = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Global Keyboard Shortcuts", &appearance));

        for field in ShortcutField::ALL {
            let idx = field as usize;
            let input_box = div().w(px(200.0)).child(self.inputs[idx].clone());
            let mut row = smooth_row(field.label(), field.description(), input_box, &appearance);
            if let Some(err) = &self.field_errors[idx] {
                row = row
                    .border_1()
                    .border_color(appearance.palette.danger);
                root = root.child(row).child(feedback_banner(
                    true,
                    err,
                    &appearance,
                    cx.listener(move |this, _, _window, cx| {
                        this.field_errors[idx] = None;
                        cx.notify();
                    }),
                ));
            } else {
                root = root.child(row);
            }
        }

        let actions_row = smooth_row(
            "Validation & persistence",
            self.status_message.clone().unwrap_or_else(|| {
                "All shortcuts use Win32 modifiers (Ctrl, Shift, Alt, Win) plus a key."
                    .to_string()
            }),
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .when(self.status_message.is_some(), |el| {
                    el.child(badge("Saved", BadgeTone::Success, &appearance))
                })
                .child(arun_button(
                    "shortcuts-restore-defaults",
                    "Restore Defaults",
                    ButtonVariant::Secondary,
                    false,
                    &appearance,
                    cx.listener(|this, _, _window, cx| this.handle_restore_defaults(cx)),
                ))
                .child(arun_button(
                    "shortcuts-save",
                    "Save Shortcuts",
                    ButtonVariant::Primary,
                    false,
                    &appearance,
                    cx.listener(|this, _, _window, cx| this.handle_save(cx)),
                )),
            &appearance,
        );

        root.child(section_label("Actions", &appearance))
            .child(actions_row)
    }
}
