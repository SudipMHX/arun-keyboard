//! Dedicated IME composition worker, dictionary loader, and Win32 hook bridge.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use arun_core::{
    compute_edit_delta, unicode_to_bijoy, ArunConfig, CandidateItem, InputMethodMode,
    OutputEncoding, TextEditDelta, TypingLanguage, TypingPreviewMode,
};
#[cfg(windows)]
use arun_hook::WindowsHookHandle;
use arun_hook::{
    HookFilterState, HookInputEvent, HotkeyAction, HotkeyBinding, HotkeySet, KeyEvent,
};
use arun_layouts::{KeyCode, LayoutEngine, Modifiers};
use arun_phonetic::{AutoCorrectDict, PhoneticSession, MAX_RAW_BUFFER_CHARS};
use arun_predict::{LearningStore, PhoneticSearchEngine, PrivacyGuard, WordDictionary};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::{
    AppState, CandidatePopupState, HookEnvironmentStatus, TypingStatus, EVENT_CANDIDATES_UPDATED,
    EVENT_HOOK_ENVIRONMENT_CHANGED, EVENT_TYPING_STATUS_CHANGED,
};
use crate::tray::update_tray_tooltip;

const VK_BACK_U32: u32 = 0x08;
const VK_TAB_U32: u32 = 0x09;
const VK_RETURN_U32: u32 = 0x0D;
const VK_ESCAPE_U32: u32 = 0x1B;
const VK_SPACE_U32: u32 = 0x20;
const VK_END_U32: u32 = 0x23;
const VK_HOME_U32: u32 = 0x24;
const VK_LEFT_U32: u32 = 0x25;
const VK_UP_U32: u32 = 0x26;
const VK_RIGHT_U32: u32 = 0x27;
const VK_DOWN_U32: u32 = 0x28;
const VK_DELETE_U32: u32 = 0x2E;

const CANDIDATE_LOGICAL_WIDTH: i32 = 340;
const CANDIDATE_LOGICAL_HEIGHT: i32 = 280;

/// Side-effect action emitted by [`ImeCompositionState`] in strict FIFO order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeOutputAction {
    /// Incremental text edit delta to apply via `SendInput`.
    ApplyDelta(TextEditDelta),
    /// Virtual-key tap to forward via `SendInput` (e.g. `VK_SPACE`, `VK_RETURN`, `VK_BACK`).
    SendVirtualKey(u16),
    /// Updated candidate popup visibility/items snapshot.
    CandidatesChanged(CandidatePopupState),
}

/// Pure, deterministic IME composition state shared between the live worker and unit tests.
#[derive(Debug, Default)]
pub struct ImeCompositionState {
    pub injected_text: String,
    pub candidates: Vec<CandidateItem>,
    pub selected_index: usize,
    pub last_committed_word: Option<String>,
    pub is_password_field: bool,
    pub target_process: Option<String>,
    pub target_elevated: bool,
    pub caret_available: bool,
}

impl ImeCompositionState {
    /// Returns `true` when either the phonetic buffer or fixed-layout word buffer is active.
    pub fn is_composing(
        &self,
        phonetic: &PhoneticSession,
        layout: &LayoutEngine,
        mode: &InputMethodMode,
    ) -> bool {
        match mode {
            InputMethodMode::Phonetic => !phonetic.raw_buffer().is_empty(),
            InputMethodMode::FixedLayout { .. } => !layout.committed_text().is_empty(),
        }
    }

    /// Returns `true` when the floating candidate popup should be shown.
    pub fn preview_visible(&self, mode: &InputMethodMode, preview_mode: TypingPreviewMode) -> bool {
        *mode == InputMethodMode::Phonetic
            && preview_mode == TypingPreviewMode::ClassicPreview
            && !self.candidates.is_empty()
    }

    /// Builds the serializable [`CandidatePopupState`] for the UI and IPC.
    pub fn snapshot_popup(
        &self,
        phonetic: &PhoneticSession,
        status: &TypingStatus,
    ) -> CandidatePopupState {
        let is_phonetic = status.input_mode == InputMethodMode::Phonetic;
        CandidatePopupState {
            visible: self.preview_visible(&status.input_mode, status.preview_mode),
            raw_input: if is_phonetic {
                phonetic.raw_buffer().to_owned()
            } else {
                String::new()
            },
            selected_index: self.selected_index,
            candidates: if is_phonetic {
                self.candidates.clone()
            } else {
                Vec::new()
            },
            caret_available: self.caret_available,
            target_elevated: self.target_elevated,
            target_process: self.target_process.clone(),
        }
    }

    /// Processes a single intercepted key-down event and returns ordered output actions.
    pub fn process_key(
        &mut self,
        event: &KeyEvent,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
    ) -> Vec<ImeOutputAction> {
        if !event.key_down || status.language == TypingLanguage::English {
            return Vec::new();
        }

        match &status.input_mode {
            InputMethodMode::Phonetic => {
                self.process_phonetic_key(event, phonetic, learning, status, config)
            }
            InputMethodMode::FixedLayout { .. } => {
                self.process_fixed_layout_key(event, layout, learning, status, config)
            }
        }
    }

    /// Commits any active composition upon an external mouse click outside ARUN windows.
    pub fn process_mouse_commit(
        &mut self,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
    ) -> Vec<ImeOutputAction> {
        let had_popup = !self.candidates.is_empty() || !phonetic.raw_buffer().is_empty();
        self.commit_active_context(phonetic, layout, learning, config);
        if had_popup {
            vec![ImeOutputAction::CandidatesChanged(
                self.snapshot_popup(phonetic, status),
            )]
        } else {
            Vec::new()
        }
    }

    /// Commits/resets active composition when focus moves to another window or control.
    pub fn process_focus_changed(
        &mut self,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
    ) -> Vec<ImeOutputAction> {
        self.process_mouse_commit(phonetic, layout, learning, status, config)
    }

    /// Selects candidate `index` (applying its live delta without closing composition yet).
    pub fn process_select_candidate(
        &mut self,
        index: usize,
        phonetic: &mut PhoneticSession,
        status: &TypingStatus,
        config: &ArunConfig,
    ) -> Result<Vec<ImeOutputAction>, String> {
        if index >= self.candidates.len() {
            return Err(format!(
                "candidate index {index} out of bounds (len {})",
                self.candidates.len()
            ));
        }

        self.selected_index = index;
        let chosen = self.candidates[index].text.clone();
        let suppressed = self.is_privacy_suppressed(config);
        select_candidate_with_privacy(phonetic, &chosen, suppressed);

        let next_encoded = encode_output(&chosen, status.output_encoding);
        let delta = compute_edit_delta(&self.injected_text, &next_encoded);
        self.injected_text = next_encoded;

        let mut actions = Vec::new();
        if delta.backspaces > 0 || !delta.insert.is_empty() {
            actions.push(ImeOutputAction::ApplyDelta(delta));
        }
        actions.push(ImeOutputAction::CandidatesChanged(
            self.snapshot_popup(phonetic, status),
        ));
        Ok(actions)
    }

    /// Commits the active phonetic candidate and hides the popup.
    pub fn process_commit_candidate(
        &mut self,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
    ) -> Vec<ImeOutputAction> {
        self.commit_active_context(phonetic, layout, learning, config);
        vec![ImeOutputAction::CandidatesChanged(
            self.snapshot_popup(phonetic, status),
        )]
    }

    /// Dismisses/cancels active composition and hides the popup.
    pub fn process_dismiss_candidate(
        &mut self,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        status: &TypingStatus,
    ) -> Vec<ImeOutputAction> {
        phonetic.reset();
        layout.reset();
        self.injected_text.clear();
        self.candidates.clear();
        self.selected_index = 0;
        vec![ImeOutputAction::CandidatesChanged(
            self.snapshot_popup(phonetic, status),
        )]
    }

    fn process_phonetic_key(
        &mut self,
        event: &KeyEvent,
        phonetic: &mut PhoneticSession,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
    ) -> Vec<ImeOutputAction> {
        let mut actions = Vec::new();

        match event.vk_code {
            VK_BACK_U32 => {
                if phonetic.raw_buffer().is_empty() {
                    actions.push(ImeOutputAction::SendVirtualKey(VK_BACK_U32 as u16));
                    return actions;
                }

                let prev_injected = self.injected_text.clone();
                let _ = phonetic.pop_char();
                if phonetic.raw_buffer().is_empty() {
                    self.candidates.clear();
                    self.selected_index = 0;
                    self.injected_text.clear();
                    let delta = compute_edit_delta(&prev_injected, "");
                    if delta.backspaces > 0 || !delta.insert.is_empty() {
                        actions.push(ImeOutputAction::ApplyDelta(delta));
                    }
                    actions.push(ImeOutputAction::CandidatesChanged(
                        self.snapshot_popup(phonetic, status),
                    ));
                } else {
                    self.refresh_phonetic_candidates_and_delta(
                        &prev_injected,
                        phonetic,
                        status,
                        &mut actions,
                    );
                }
                actions
            }
            VK_DOWN_U32 => {
                if !self.candidates.is_empty() {
                    let next_idx = (self.selected_index + 1) % self.candidates.len();
                    if let Ok(sel_actions) =
                        self.process_select_candidate(next_idx, phonetic, status, config)
                    {
                        actions.extend(sel_actions);
                    }
                }
                actions
            }
            VK_UP_U32 => {
                if !self.candidates.is_empty() {
                    let prev_idx = if self.selected_index == 0 {
                        self.candidates.len() - 1
                    } else {
                        self.selected_index - 1
                    };
                    if let Ok(sel_actions) =
                        self.process_select_candidate(prev_idx, phonetic, status, config)
                    {
                        actions.extend(sel_actions);
                    }
                }
                actions
            }
            VK_TAB_U32 if config.phonetic.tab_browsing => {
                if !self.candidates.is_empty() {
                    let next_idx = if event.shift {
                        if self.selected_index == 0 {
                            self.candidates.len() - 1
                        } else {
                            self.selected_index - 1
                        }
                    } else {
                        (self.selected_index + 1) % self.candidates.len()
                    };
                    if let Ok(sel_actions) =
                        self.process_select_candidate(next_idx, phonetic, status, config)
                    {
                        actions.extend(sel_actions);
                    }
                }
                actions
            }
            VK_SPACE_U32 | VK_RETURN_U32 => {
                self.commit_phonetic_word(phonetic, learning, config);
                actions.push(ImeOutputAction::SendVirtualKey(event.vk_code as u16));
                actions.push(ImeOutputAction::CandidatesChanged(
                    self.snapshot_popup(phonetic, status),
                ));
                actions
            }
            VK_ESCAPE_U32 => {
                phonetic.reset();
                self.injected_text.clear();
                self.candidates.clear();
                self.selected_index = 0;
                actions.push(ImeOutputAction::CandidatesChanged(
                    self.snapshot_popup(phonetic, status),
                ));
                actions
            }
            VK_LEFT_U32 | VK_RIGHT_U32 | VK_HOME_U32 | VK_END_U32 | VK_DELETE_U32 => {
                self.commit_phonetic_word(phonetic, learning, config);
                actions.push(ImeOutputAction::SendVirtualKey(event.vk_code as u16));
                actions.push(ImeOutputAction::CandidatesChanged(
                    self.snapshot_popup(phonetic, status),
                ));
                actions
            }
            _ => {
                let Some(ch) = key_event_to_ascii_char(event) else {
                    actions.push(ImeOutputAction::SendVirtualKey(event.vk_code as u16));
                    return actions;
                };

                if phonetic.raw_buffer().chars().count() >= MAX_RAW_BUFFER_CHARS {
                    self.commit_phonetic_word(phonetic, learning, config);
                }

                let prev_injected = self.injected_text.clone();
                if phonetic.push_char(ch).is_ok() {
                    self.refresh_phonetic_candidates_and_delta(
                        &prev_injected,
                        phonetic,
                        status,
                        &mut actions,
                    );
                }
                actions
            }
        }
    }

    fn process_fixed_layout_key(
        &mut self,
        event: &KeyEvent,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
    ) -> Vec<ImeOutputAction> {
        let mut actions = Vec::new();

        match event.vk_code {
            VK_BACK_U32 => {
                if layout.backspace().is_some() {
                    let next_encoded =
                        encode_output(layout.committed_text(), status.output_encoding);
                    let delta = compute_edit_delta(&self.injected_text, &next_encoded);
                    self.injected_text = next_encoded;
                    if delta.backspaces > 0 || !delta.insert.is_empty() {
                        actions.push(ImeOutputAction::ApplyDelta(delta));
                    }
                } else {
                    actions.push(ImeOutputAction::SendVirtualKey(VK_BACK_U32 as u16));
                }
                actions
            }
            VK_SPACE_U32 | VK_RETURN_U32 | VK_TAB_U32 => {
                let word = layout.committed_text().trim().to_owned();
                if !word.is_empty() {
                    self.record_committed_word(&word, learning, config);
                }
                layout.on_word_boundary();
                self.injected_text.clear();
                actions.push(ImeOutputAction::SendVirtualKey(event.vk_code as u16));
                actions
            }
            VK_LEFT_U32 | VK_RIGHT_U32 | VK_HOME_U32 | VK_END_U32 | VK_DELETE_U32
            | VK_ESCAPE_U32 => {
                layout.reset();
                self.injected_text.clear();
                actions.push(ImeOutputAction::SendVirtualKey(event.vk_code as u16));
                actions
            }
            _ => {
                if let Some(key_code) = key_event_to_layout_keycode(event) {
                    let modifiers = Modifiers {
                        true_shift: event.shift,
                        caps_lock: event.caps_lock,
                        alt_gr: event.alt_gr,
                    };
                    if layout.process_key(key_code, modifiers).is_some() {
                        let next_encoded =
                            encode_output(layout.committed_text(), status.output_encoding);
                        let delta = compute_edit_delta(&self.injected_text, &next_encoded);
                        self.injected_text = next_encoded;
                        if delta.backspaces > 0 || !delta.insert.is_empty() {
                            actions.push(ImeOutputAction::ApplyDelta(delta));
                        }
                        return actions;
                    }
                }

                // Unmapped key in fixed layout: reset word boundary and emit unmodified character/VK.
                layout.on_word_boundary();
                self.injected_text.clear();
                if let Some(ch) = key_event_to_ascii_char(event) {
                    actions.push(ImeOutputAction::ApplyDelta(TextEditDelta {
                        backspaces: 0,
                        insert: ch.to_string(),
                    }));
                } else {
                    actions.push(ImeOutputAction::SendVirtualKey(event.vk_code as u16));
                }
                actions
            }
        }
    }

    fn refresh_phonetic_candidates_and_delta(
        &mut self,
        prev_injected: &str,
        phonetic: &PhoneticSession,
        status: &TypingStatus,
        actions: &mut Vec<ImeOutputAction>,
    ) {
        self.candidates = phonetic.candidates();
        let active_unicode = phonetic.committed_preview();
        self.selected_index = self
            .candidates
            .iter()
            .position(|c| c.text == active_unicode)
            .unwrap_or(0);

        let next_encoded = encode_output(active_unicode, status.output_encoding);
        let delta = compute_edit_delta(prev_injected, &next_encoded);
        self.injected_text = next_encoded;

        if delta.backspaces > 0 || !delta.insert.is_empty() {
            actions.push(ImeOutputAction::ApplyDelta(delta));
        }
        actions.push(ImeOutputAction::CandidatesChanged(
            self.snapshot_popup(phonetic, status),
        ));
    }

    fn commit_active_context(
        &mut self,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        config: &ArunConfig,
    ) {
        self.commit_phonetic_word(phonetic, learning, config);
        let fixed_word = layout.committed_text().trim().to_owned();
        if !fixed_word.is_empty() {
            self.record_committed_word(&fixed_word, learning, config);
        }
        layout.reset();
        self.injected_text.clear();
    }

    fn commit_phonetic_word(
        &mut self,
        phonetic: &mut PhoneticSession,
        learning: &LearningStore,
        config: &ArunConfig,
    ) {
        let committed = phonetic.commit_word();
        let trimmed = committed.trim();
        if !trimmed.is_empty() {
            self.record_committed_word(trimmed, learning, config);
        }
        self.injected_text.clear();
        self.candidates.clear();
        self.selected_index = 0;
    }

    fn is_privacy_suppressed(&self, config: &ArunConfig) -> bool {
        let guard = PrivacyGuard::new(
            config.prediction.learning_paused,
            config.prediction.excluded_apps.clone(),
        );
        guard.should_suppress(self.is_password_field, self.target_process.as_deref())
    }

    fn record_committed_word(&mut self, word: &str, learning: &LearningStore, config: &ArunConfig) {
        if !config.prediction.learn_locally {
            self.last_committed_word = None;
            return;
        }
        let guard = PrivacyGuard::new(
            config.prediction.learning_paused,
            config.prediction.excluded_apps.clone(),
        );
        if guard.should_suppress(self.is_password_field, self.target_process.as_deref()) {
            self.last_committed_word = None;
            return;
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let _ = learning.record_word_guarded(
            &guard,
            self.is_password_field,
            self.target_process.as_deref(),
            word,
            now,
        );
        if let Some(prev) = &self.last_committed_word {
            let _ = learning.record_bigram_guarded(
                &guard,
                self.is_password_field,
                self.target_process.as_deref(),
                prev,
                word,
                now,
            );
        }
        self.last_committed_word = Some(word.to_owned());
    }
}

fn select_candidate_with_privacy(
    phonetic: &mut PhoneticSession,
    chosen: &str,
    privacy_suppressed: bool,
) {
    let prev_opts = phonetic.options().clone();
    if privacy_suppressed && prev_opts.save_candidates {
        let mut temp = prev_opts.clone();
        temp.save_candidates = false;
        phonetic.set_options(temp);
        let _ = phonetic.select_candidate(chosen);
        phonetic.set_options(prev_opts);
    } else {
        let _ = phonetic.select_candidate(chosen);
    }
}

/// Encodes Unicode Bangla output according to `encoding`.
pub fn encode_output(unicode_text: &str, encoding: OutputEncoding) -> String {
    match encoding {
        OutputEncoding::Unicode => unicode_text.to_owned(),
        OutputEncoding::BijoyAnsi => unicode_to_bijoy(unicode_text),
    }
}

/// Maps a US-QWERTY [`KeyEvent`] to an ASCII `char` for phonetic processing.
pub fn key_event_to_ascii_char(event: &KeyEvent) -> Option<char> {
    let vk = event.vk_code;
    if (0x41..=0x5A).contains(&vk) {
        let upper = vk as u8 as char;
        return Some(if event.logical_shift() {
            upper
        } else {
            upper.to_ascii_lowercase()
        });
    }

    if (0x30..=0x39).contains(&vk) {
        let digit = vk as u8;
        if !event.shift {
            return Some(digit as char);
        }
        return Some(match digit {
            b'1' => '!',
            b'2' => '@',
            b'3' => '#',
            b'4' => '$',
            b'5' => '%',
            b'6' => '^',
            b'7' => '&',
            b'8' => '*',
            b'9' => '(',
            b'0' => ')',
            _ => return None,
        });
    }

    match vk {
        0x60..=0x69 => Some(char::from(b'0' + (vk - 0x60) as u8)),
        0x6A => Some('*'),
        0x6B => Some('+'),
        0x6D => Some('-'),
        0x6E => Some('.'),
        0x6F => Some('/'),
        0xBA => Some(if event.shift { ':' } else { ';' }),
        0xBB => Some(if event.shift { '+' } else { '=' }),
        0xBC => Some(if event.shift { '<' } else { ',' }),
        0xBD => Some(if event.shift { '_' } else { '-' }),
        0xBE => Some(if event.shift { '>' } else { '.' }),
        0xBF => Some(if event.shift { '?' } else { '/' }),
        0xC0 => Some(if event.shift { '~' } else { '`' }),
        0xDB => Some(if event.shift { '{' } else { '[' }),
        0xDC => Some(if event.shift { '|' } else { '\\' }),
        0xDD => Some(if event.shift { '}' } else { ']' }),
        0xDE => Some(if event.shift { '"' } else { '\'' }),
        _ => None,
    }
}

/// Maps a Windows virtual-key code in [`KeyEvent`] to an `arun_layouts::KeyCode`.
pub fn key_event_to_layout_keycode(event: &KeyEvent) -> Option<KeyCode> {
    match event.vk_code {
        0xC0 => Some(KeyCode::Oem3),
        0x31 => Some(KeyCode::Digit1),
        0x32 => Some(KeyCode::Digit2),
        0x33 => Some(KeyCode::Digit3),
        0x34 => Some(KeyCode::Digit4),
        0x35 => Some(KeyCode::Digit5),
        0x36 => Some(KeyCode::Digit6),
        0x37 => Some(KeyCode::Digit7),
        0x38 => Some(KeyCode::Digit8),
        0x39 => Some(KeyCode::Digit9),
        0x30 => Some(KeyCode::Digit0),
        0xBD => Some(KeyCode::Minus),
        0xBB => Some(KeyCode::Plus),
        0x51 => Some(KeyCode::Q),
        0x57 => Some(KeyCode::W),
        0x45 => Some(KeyCode::E),
        0x52 => Some(KeyCode::R),
        0x54 => Some(KeyCode::T),
        0x59 => Some(KeyCode::Y),
        0x55 => Some(KeyCode::U),
        0x49 => Some(KeyCode::I),
        0x4F => Some(KeyCode::O),
        0x50 => Some(KeyCode::P),
        0xDB => Some(KeyCode::Oem4),
        0xDD => Some(KeyCode::Oem6),
        0xDC => Some(KeyCode::Oem5),
        0x41 => Some(KeyCode::A),
        0x53 => Some(KeyCode::S),
        0x44 => Some(KeyCode::D),
        0x46 => Some(KeyCode::F),
        0x47 => Some(KeyCode::G),
        0x48 => Some(KeyCode::H),
        0x4A => Some(KeyCode::J),
        0x4B => Some(KeyCode::K),
        0x4C => Some(KeyCode::L),
        0xBA => Some(KeyCode::Oem1),
        0xDE => Some(KeyCode::Oem7),
        0x5A => Some(KeyCode::Z),
        0x58 => Some(KeyCode::X),
        0x43 => Some(KeyCode::C),
        0x56 => Some(KeyCode::V),
        0x42 => Some(KeyCode::B),
        0x4E => Some(KeyCode::N),
        0x4D => Some(KeyCode::M),
        0xBC => Some(KeyCode::Comma),
        0xBE => Some(KeyCode::Period),
        0xBF => Some(KeyCode::Oem2),
        0x60 => Some(KeyCode::Num0),
        0x61 => Some(KeyCode::Num1),
        0x62 => Some(KeyCode::Num2),
        0x63 => Some(KeyCode::Num3),
        0x64 => Some(KeyCode::Num4),
        0x65 => Some(KeyCode::Num5),
        0x66 => Some(KeyCode::Num6),
        0x67 => Some(KeyCode::Num7),
        0x68 => Some(KeyCode::Num8),
        0x69 => Some(KeyCode::Num9),
        0x6A => Some(KeyCode::NumMultiply),
        0x6B => Some(KeyCode::NumAdd),
        0x6D => Some(KeyCode::NumSubtract),
        0x6E => Some(KeyCode::NumDecimal),
        0x6F => Some(KeyCode::NumDivide),
        _ => None,
    }
}

/// Converts [`arun_core::ShortcutsConfig`] into a [`HotkeySet`].
pub fn hotkeys_from_config(config: &ArunConfig) -> HotkeySet {
    HotkeySet {
        toggle_language: HotkeyBinding::parse(&config.shortcuts.toggle_language),
        toggle_output_encoding: HotkeyBinding::parse(&config.shortcuts.toggle_output_encoding),
        voice_typing: HotkeyBinding::parse(&config.shortcuts.voice_typing),
        on_screen_keyboard: HotkeyBinding::parse(&config.shortcuts.on_screen_keyboard),
    }
}

/// Control messages sent from Tauri IPC commands to the live IME worker thread.
#[derive(Debug)]
pub enum ImeControlCommand {
    SelectCandidate {
        index: usize,
        reply: mpsc::SyncSender<Result<(), String>>,
    },
    CommitCandidate {
        reply: mpsc::SyncSender<Result<(), String>>,
    },
    DismissCandidate {
        reply: mpsc::SyncSender<Result<(), String>>,
    },
    SyncFilter,
    Shutdown,
}

#[derive(Debug)]
enum WorkerMessage {
    Hook(HookInputEvent),
    Control(ImeControlCommand),
}

/// Live Win32 hook + IME worker runtime managed by [`AppState`].
pub struct LiveImeRuntime {
    pub filter: Arc<HookFilterState>,
    control_tx: Sender<ImeControlCommand>,
    #[cfg(windows)]
    hook_handle: Option<WindowsHookHandle>,
    worker_join: Mutex<Option<JoinHandle<()>>>,
}

impl LiveImeRuntime {
    pub fn sync_filter(&self, config: &ArunConfig, status: &TypingStatus) {
        self.filter
            .set_intercept_enabled(status.language == TypingLanguage::Bangla);
        self.filter.set_tab_browsing(config.phonetic.tab_browsing);
        self.filter.set_numpad_bangla(config.layouts.numpad_bangla);
        self.filter.set_hotkeys(&hotkeys_from_config(config));
        let _ = self.control_tx.send(ImeControlCommand::SyncFilter);
    }

    pub fn select_candidate(&self, index: usize) -> Result<(), String> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.control_tx
            .send(ImeControlCommand::SelectCandidate { index, reply: tx })
            .map_err(|_| "IME worker channel closed".to_owned())?;
        rx.recv()
            .map_err(|_| "IME worker failed to reply".to_owned())?
    }

    pub fn commit_candidate(&self) -> Result<(), String> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.control_tx
            .send(ImeControlCommand::CommitCandidate { reply: tx })
            .map_err(|_| "IME worker channel closed".to_owned())?;
        rx.recv()
            .map_err(|_| "IME worker failed to reply".to_owned())?
    }

    pub fn dismiss_candidate(&self) -> Result<(), String> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.control_tx
            .send(ImeControlCommand::DismissCandidate { reply: tx })
            .map_err(|_| "IME worker channel closed".to_owned())?;
        rx.recv()
            .map_err(|_| "IME worker failed to reply".to_owned())?
    }

    pub fn shutdown(&mut self) {
        #[cfg(windows)]
        if let Some(handle) = self.hook_handle.take() {
            handle.shutdown();
        }
        let _ = self.control_tx.send(ImeControlCommand::Shutdown);
        if let Some(join) = self
            .worker_join
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            let _ = join.join();
        }
    }
}

impl Drop for LiveImeRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Initializes dictionaries, Win32 overlay styles, global hooks, and the `"arun-ime-worker"` thread.
pub fn start_live_runtime(app_handle: AppHandle) -> Result<LiveImeRuntime, String> {
    let state = app_handle.state::<AppState>();
    let config = state.get_config();
    let status = state.get_typing_status();

    let filter = Arc::new(HookFilterState::new(
        status.language == TypingLanguage::Bangla,
        config.phonetic.tab_browsing,
        config.layouts.numpad_bangla,
    ));
    filter.set_hotkeys(&hotkeys_from_config(&config));

    let candidate_hwnd = resolve_window_hwnd(&app_handle, "candidate");
    let main_hwnd = resolve_window_hwnd(&app_handle, "main");
    filter.register_arun_hwnd(candidate_hwnd);
    filter.register_arun_hwnd(main_hwnd);

    #[cfg(windows)]
    if candidate_hwnd != 0 {
        if let Err(err) = arun_hook::window::configure_non_activating_overlay(candidate_hwnd) {
            tracing::warn!(error = %err, "failed to configure non-activating candidate overlay");
        }
    }

    let (worker_tx, worker_rx) = mpsc::channel::<WorkerMessage>();
    let (hook_tx, hook_rx) = mpsc::channel::<HookInputEvent>();
    let (control_tx, control_rx) = mpsc::channel::<ImeControlCommand>();

    // Forward hook events and control commands onto a single unified FIFO worker queue.
    let fwd_hook_tx = worker_tx.clone();
    let _hook_fwd = thread::Builder::new()
        .name("arun-hook-relay".into())
        .spawn(move || {
            while let Ok(ev) = hook_rx.recv() {
                if fwd_hook_tx.send(WorkerMessage::Hook(ev)).is_err() {
                    break;
                }
            }
        });

    let fwd_ctrl_tx = worker_tx;
    let _ctrl_fwd = thread::Builder::new()
        .name("arun-ctrl-relay".into())
        .spawn(move || {
            while let Ok(cmd) = control_rx.recv() {
                let is_shutdown = matches!(cmd, ImeControlCommand::Shutdown);
                if fwd_ctrl_tx.send(WorkerMessage::Control(cmd)).is_err() || is_shutdown {
                    break;
                }
            }
        });

    #[cfg(windows)]
    let hook_handle =
        Some(WindowsHookHandle::install(Arc::clone(&filter), hook_tx).map_err(|e| e.to_string())?);

    {
        let mut hook_status = state
            .hook_status
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        hook_status.hook_installed = cfg!(windows);
    }

    let worker_filter = Arc::clone(&filter);
    let worker_app = app_handle.clone();
    let worker_join = thread::Builder::new()
        .name("arun-ime-worker".into())
        .spawn(move || {
            load_dictionaries_into_state(&worker_app);
            run_ime_worker_loop(worker_app, worker_filter, candidate_hwnd, worker_rx);
        })
        .map_err(|e| format!("failed to spawn IME worker thread: {e}"))?;

    Ok(LiveImeRuntime {
        filter,
        control_tx,
        #[cfg(windows)]
        hook_handle,
        worker_join: Mutex::new(Some(worker_join)),
    })
}

fn resolve_window_hwnd(app_handle: &AppHandle, label: &str) -> isize {
    #[cfg(windows)]
    {
        if let Some(win) = app_handle.get_webview_window(label) {
            if let Ok(hwnd) = win.hwnd() {
                return hwnd.0 as isize;
            }
        }
        0
    }
    #[cfg(not(windows))]
    {
        let _ = (app_handle, label);
        0
    }
}

fn resolve_asset_path(app_handle: &AppHandle, relative: &str) -> Option<PathBuf> {
    if let Ok(res_dir) = app_handle.path().resource_dir() {
        let direct = res_dir.join(relative);
        if direct.exists() {
            return Some(direct);
        }
        let stripped = relative.strip_prefix("assets/").unwrap_or(relative);
        let under_res = res_dir.join(stripped);
        if under_res.exists() {
            return Some(under_res);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(relative);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    let workspace_asset = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(relative);
    if workspace_asset.exists() {
        return Some(workspace_asset);
    }

    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join(relative);
        if candidate.exists() {
            return Some(candidate);
        }
    }

    None
}

fn load_dictionaries_into_state(app_handle: &AppHandle) {
    let state = app_handle.state::<AppState>();

    let autocorrect =
        resolve_asset_path(app_handle, "assets/dictionaries/autodict.dct").and_then(|path| {
            match AutoCorrectDict::load_from_file(&path) {
                Ok(dict) => {
                    tracing::info!(entries = dict.len(), "loaded autocorrect dictionary");
                    Some(dict)
                }
                Err(err) => {
                    tracing::warn!(error = %err, "failed to load autodict.dct");
                    None
                }
            }
        });

    let search_engine = resolve_asset_path(app_handle, "assets/dictionaries/Database.db3")
        .and_then(|path| match WordDictionary::load_from_sqlite(&path) {
            Ok(dict) => {
                let stats = dict.stats();
                tracing::info!(words = stats.total_words, "loaded Bangla dictionary");
                Some(PhoneticSearchEngine::new(Arc::new(dict)))
            }
            Err(err) => {
                tracing::warn!(error = %err, "failed to load Database.db3");
                None
            }
        });

    let mut phonetic = state
        .phonetic
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(dict) = autocorrect {
        *phonetic.autocorrect_mut() = dict;
    }
    if let Some(engine) = search_engine {
        phonetic.set_suggestion_provider(Some(Box::new(engine)));
    }
}

fn run_ime_worker_loop(
    app_handle: AppHandle,
    filter: Arc<HookFilterState>,
    candidate_hwnd: isize,
    rx: mpsc::Receiver<WorkerMessage>,
) {
    let state = app_handle.state::<AppState>();
    let mut active_fg_hwnd = 0isize;

    while let Ok(msg) = rx.recv() {
        match msg {
            WorkerMessage::Control(ImeControlCommand::Shutdown) => break,
            WorkerMessage::Control(ImeControlCommand::SyncFilter) => {
                let status = state.get_typing_status();
                let mut ime = state
                    .ime_composition
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let phonetic = state
                    .phonetic
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let layout = state
                    .layout_engine
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let composing = ime.is_composing(&phonetic, &layout, &status.input_mode);
                let preview = ime.preview_visible(&status.input_mode, status.preview_mode);
                filter.set_composing(composing, preview);
                if !preview {
                    ime.candidates.clear();
                    ime.selected_index = 0;
                    let popup = ime.snapshot_popup(&phonetic, &status);
                    drop(layout);
                    drop(phonetic);
                    drop(ime);
                    apply_actions(
                        &app_handle,
                        &state,
                        candidate_hwnd,
                        active_fg_hwnd,
                        vec![ImeOutputAction::CandidatesChanged(popup)],
                    );
                }
            }
            WorkerMessage::Control(ImeControlCommand::SelectCandidate { index, reply }) => {
                let config = state.get_config();
                let status = state.get_typing_status();
                let result = {
                    let mut ime = state
                        .ime_composition
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut phonetic = state
                        .phonetic
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let layout = state
                        .layout_engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let res = ime.process_select_candidate(index, &mut phonetic, &status, &config);
                    if res.is_ok() {
                        let composing = ime.is_composing(&phonetic, &layout, &status.input_mode);
                        let preview = ime.preview_visible(&status.input_mode, status.preview_mode);
                        filter.set_composing(composing, preview);
                    }
                    res
                };
                match result {
                    Ok(actions) => {
                        apply_actions(&app_handle, &state, candidate_hwnd, active_fg_hwnd, actions);
                        let _ = reply.send(Ok(()));
                    }
                    Err(err) => {
                        let _ = reply.send(Err(err));
                    }
                }
            }
            WorkerMessage::Control(ImeControlCommand::CommitCandidate { reply }) => {
                let config = state.get_config();
                let status = state.get_typing_status();
                let actions = {
                    let mut ime = state
                        .ime_composition
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut phonetic = state
                        .phonetic
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut layout = state
                        .layout_engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let learning = state
                        .learning_store
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    ime.process_commit_candidate(
                        &mut phonetic,
                        &mut layout,
                        &learning,
                        &status,
                        &config,
                    )
                };
                filter.set_composing(false, false);
                apply_actions(&app_handle, &state, candidate_hwnd, active_fg_hwnd, actions);
                let _ = reply.send(Ok(()));
            }
            WorkerMessage::Control(ImeControlCommand::DismissCandidate { reply }) => {
                let status = state.get_typing_status();
                let actions = {
                    let mut ime = state
                        .ime_composition
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut phonetic = state
                        .phonetic
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut layout = state
                        .layout_engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    ime.process_dismiss_candidate(&mut phonetic, &mut layout, &status)
                };
                filter.set_composing(false, false);
                apply_actions(&app_handle, &state, candidate_hwnd, active_fg_hwnd, actions);
                let _ = reply.send(Ok(()));
            }
            WorkerMessage::Hook(HookInputEvent::Key(key_event)) => {
                if active_fg_hwnd == 0 {
                    active_fg_hwnd = refresh_foreground_env(&app_handle, &state, 0);
                }
                let config = state.get_config();
                let status = state.get_typing_status();
                let (actions, composing, preview) = {
                    let mut ime = state
                        .ime_composition
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut phonetic = state
                        .phonetic
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut layout = state
                        .layout_engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let learning = state
                        .learning_store
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let actions = ime.process_key(
                        &key_event,
                        &mut phonetic,
                        &mut layout,
                        &learning,
                        &status,
                        &config,
                    );
                    let composing = ime.is_composing(&phonetic, &layout, &status.input_mode);
                    let preview = ime.preview_visible(&status.input_mode, status.preview_mode);
                    (actions, composing, preview)
                };
                filter.set_composing(composing, preview);
                filter.decrement_pending_keys();
                apply_actions(&app_handle, &state, candidate_hwnd, active_fg_hwnd, actions);
            }
            WorkerMessage::Hook(HookInputEvent::Hotkey { action, key_down }) => {
                if !key_down {
                    continue;
                }
                handle_hotkey_action(
                    &app_handle,
                    &state,
                    &filter,
                    candidate_hwnd,
                    active_fg_hwnd,
                    action,
                );
            }
            WorkerMessage::Hook(HookInputEvent::MouseCommit { .. }) => {
                let config = state.get_config();
                let status = state.get_typing_status();
                let actions = {
                    let mut ime = state
                        .ime_composition
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut phonetic = state
                        .phonetic
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut layout = state
                        .layout_engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let learning = state
                        .learning_store
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    ime.process_mouse_commit(
                        &mut phonetic,
                        &mut layout,
                        &learning,
                        &status,
                        &config,
                    )
                };
                filter.set_composing(false, false);
                apply_actions(&app_handle, &state, candidate_hwnd, active_fg_hwnd, actions);
            }
            WorkerMessage::Hook(HookInputEvent::FocusChanged { hwnd }) => {
                let config = state.get_config();
                let status = state.get_typing_status();
                let actions = {
                    let mut ime = state
                        .ime_composition
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut phonetic = state
                        .phonetic
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut layout = state
                        .layout_engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let learning = state
                        .learning_store
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    ime.process_focus_changed(
                        &mut phonetic,
                        &mut layout,
                        &learning,
                        &status,
                        &config,
                    )
                };
                filter.set_composing(false, false);
                active_fg_hwnd = refresh_foreground_env(&app_handle, &state, hwnd);
                apply_actions(&app_handle, &state, candidate_hwnd, active_fg_hwnd, actions);
            }
            WorkerMessage::Hook(HookInputEvent::CaretMoved { hwnd }) => {
                let target_hwnd = if hwnd != 0 { hwnd } else { active_fg_hwnd };
                let popup_visible = state
                    .candidate_state
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .visible;
                if popup_visible && candidate_hwnd != 0 {
                    position_candidate_near_caret(&state, candidate_hwnd, target_hwnd, true);
                }
            }
        }
    }
}

fn handle_hotkey_action(
    app_handle: &AppHandle,
    state: &AppState,
    filter: &HookFilterState,
    candidate_hwnd: isize,
    active_fg_hwnd: isize,
    action: HotkeyAction,
) {
    match action {
        HotkeyAction::ToggleLanguage => {
            let status = state.get_typing_status();
            let config = state.get_config();
            let commit_actions = {
                let mut ime = state
                    .ime_composition
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let mut phonetic = state
                    .phonetic
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let mut layout = state
                    .layout_engine
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let learning = state
                    .learning_store
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                ime.process_commit_candidate(
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &config,
                )
            };
            filter.set_composing(false, false);
            apply_actions(
                app_handle,
                state,
                candidate_hwnd,
                active_fg_hwnd,
                commit_actions,
            );

            let new_status = state.toggle_typing_language();
            filter.set_intercept_enabled(new_status.language == TypingLanguage::Bangla);
            let _ = app_handle.emit(EVENT_TYPING_STATUS_CHANGED, &new_status);
            update_tray_tooltip(app_handle, &new_status);
        }
        HotkeyAction::ToggleOutputEncoding => {
            let status = state.get_typing_status();
            let config = state.get_config();
            let commit_actions = {
                let mut ime = state
                    .ime_composition
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let mut phonetic = state
                    .phonetic
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let mut layout = state
                    .layout_engine
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let learning = state
                    .learning_store
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                ime.process_commit_candidate(
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &config,
                )
            };
            filter.set_composing(false, false);
            apply_actions(
                app_handle,
                state,
                candidate_hwnd,
                active_fg_hwnd,
                commit_actions,
            );

            let new_status = state.toggle_output_encoding();
            let _ = app_handle.emit(EVENT_TYPING_STATUS_CHANGED, &new_status);
            update_tray_tooltip(app_handle, &new_status);
        }
        HotkeyAction::VoiceTyping => {
            tracing::debug!("voice typing hotkey pressed (Phase 4 integration)");
        }
        HotkeyAction::OnScreenKeyboard => {
            tracing::debug!("on-screen keyboard hotkey pressed (Phase 5 integration)");
        }
    }
}

fn refresh_foreground_env(app_handle: &AppHandle, state: &AppState, hint_hwnd: isize) -> isize {
    #[cfg(windows)]
    {
        let fg = arun_hook::caret::foreground_window_hwnd();
        let target_hwnd = if fg != 0 { fg } else { hint_hwnd };
        let app_info = arun_hook::caret::foreground_app_info(target_hwnd);
        let resolution = arun_hook::caret::resolve_caret_and_work_area(target_hwnd);
        let caret_available = !resolution.unavailable;

        {
            let mut ime = state
                .ime_composition
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            ime.is_password_field = app_info.is_password_field;
            ime.target_process = app_info.process_name.clone();
            ime.target_elevated = app_info.is_elevated;
            ime.caret_available = caret_available;
        }

        let new_env = HookEnvironmentStatus {
            hook_installed: true,
            target_elevated: app_info.is_elevated,
            target_process: app_info.process_name,
            caret_available,
        };

        let changed = {
            let mut current = state
                .hook_status
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if *current != new_env {
                *current = new_env.clone();
                true
            } else {
                false
            }
        };

        if changed {
            let _ = app_handle.emit(EVENT_HOOK_ENVIRONMENT_CHANGED, &new_env);
        }
        target_hwnd
    }
    #[cfg(not(windows))]
    {
        let _ = (app_handle, state, hint_hwnd);
        0
    }
}

fn position_candidate_near_caret(
    state: &AppState,
    candidate_hwnd: isize,
    fg_hwnd: isize,
    show: bool,
) {
    #[cfg(windows)]
    {
        let target = if fg_hwnd != 0 {
            fg_hwnd
        } else {
            arun_hook::caret::foreground_window_hwnd()
        };
        let resolution = arun_hook::caret::resolve_caret_and_work_area(target);
        let caret_available = !resolution.unavailable;

        {
            let mut ime = state
                .ime_composition
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            ime.caret_available = caret_available;
        }
        {
            let mut hook_status = state
                .hook_status
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            hook_status.caret_available = caret_available;
        }

        let coords = if let Some(caret) = resolution.caret {
            Some(caret.clamp_logical_to_work_area(
                CANDIDATE_LOGICAL_WIDTH,
                CANDIDATE_LOGICAL_HEIGHT,
                resolution.dpi,
            ))
        } else if let Some((left, _top, _right, bottom)) = resolution.fallback_rect {
            let fallback_caret = arun_hook::CaretPosition {
                x: left + 24,
                y: bottom - 48,
                height: 24,
                monitor_work_area: arun_hook::monitor_work_area_for_point(left + 24, bottom - 48),
            };
            Some(fallback_caret.clamp_logical_to_work_area(
                CANDIDATE_LOGICAL_WIDTH,
                CANDIDATE_LOGICAL_HEIGHT,
                resolution.dpi,
            ))
        } else {
            None
        };

        if let Some((x, y)) = coords {
            arun_hook::window::position_overlay_no_activate(candidate_hwnd, x, y, show);
        } else if show {
            arun_hook::window::position_overlay_no_activate(candidate_hwnd, 48, 48, true);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (state, candidate_hwnd, fg_hwnd, show);
    }
}

fn apply_actions(
    app_handle: &AppHandle,
    state: &AppState,
    candidate_hwnd: isize,
    fg_hwnd: isize,
    actions: Vec<ImeOutputAction>,
) {
    for action in actions {
        match action {
            ImeOutputAction::ApplyDelta(_delta) => {
                #[cfg(windows)]
                if let Err(err) = arun_hook::injector::apply_text_delta(&_delta) {
                    tracing::warn!(error = %err, "SendInput text delta failed");
                }
            }
            ImeOutputAction::SendVirtualKey(_vk) => {
                #[cfg(windows)]
                if let Err(err) = arun_hook::injector::send_virtual_key(_vk) {
                    tracing::warn!(error = %err, "SendInput virtual key failed");
                }
            }
            ImeOutputAction::CandidatesChanged(mut popup) => {
                #[cfg(windows)]
                if candidate_hwnd != 0 {
                    if popup.visible {
                        position_candidate_near_caret(state, candidate_hwnd, fg_hwnd, true);
                        popup.caret_available = state
                            .hook_status
                            .read()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .caret_available;
                    } else {
                        arun_hook::window::hide_overlay(candidate_hwnd);
                    }
                }

                {
                    let mut guard = state
                        .candidate_state
                        .write()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *guard = popup.clone();
                }
                let _ = app_handle.emit(EVENT_CANDIDATES_UPDATED, &popup);
            }
        }
    }
}
