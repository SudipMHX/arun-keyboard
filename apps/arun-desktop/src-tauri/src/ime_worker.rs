//! Dedicated IME composition worker, dictionary loader, and Win32 hook bridge.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use arun_core::{
    compute_edit_delta, unicode_to_bijoy, ArunConfig, CandidateItem, CandidateSource,
    InputMethodMode, OutputEncoding, TextEditDelta, TypingLanguage, TypingPreviewMode,
};
#[cfg(windows)]
use arun_hook::WindowsHookHandle;
use arun_hook::{
    HookFilterState, HookInputEvent, HotkeyAction, HotkeyBinding, HotkeySet, KeyEvent,
};
use arun_layouts::{KeyCode, LayoutEngine, Modifiers};
use arun_phonetic::{AutoCorrectDict, PhoneticSession, MAX_RAW_BUFFER_CHARS};
use arun_predict::{
    LearningStore, NextWordPredictor, PhoneticSearchEngine, PredictionContext, PredictionItem,
    PrivacyGuard, WordDictionary,
};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::{
    AppState, CandidatePopupState, HookEnvironmentStatus, PopupMode, TypingStatus,
    EVENT_CANDIDATES_UPDATED, EVENT_HOOK_ENVIRONMENT_CHANGED, EVENT_TYPING_STATUS_CHANGED,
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
    pub prev2_word: Option<String>,
    pub prev1_word: Option<String>,
    pub predictions: Vec<CandidateItem>,
    pub popup_mode: PopupMode,
    pub context_word: Option<String>,
    pub prediction_selected_index: usize,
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

    /// Returns `true` when the phonetic composition preview popup is active.
    pub fn composition_preview_visible(
        &self,
        mode: &InputMethodMode,
        preview_mode: TypingPreviewMode,
    ) -> bool {
        *mode == InputMethodMode::Phonetic
            && preview_mode == TypingPreviewMode::ClassicPreview
            && !self.candidates.is_empty()
    }

    /// Returns `true` when the floating candidate/prediction popup should be shown.
    pub fn preview_visible(&self, mode: &InputMethodMode, preview_mode: TypingPreviewMode) -> bool {
        match self.popup_mode {
            PopupMode::Prediction => !self.predictions.is_empty(),
            PopupMode::Composition => self.composition_preview_visible(mode, preview_mode),
        }
    }

    /// Builds the serializable [`CandidatePopupState`] for the UI and IPC.
    pub fn snapshot_popup(
        &self,
        phonetic: &PhoneticSession,
        status: &TypingStatus,
    ) -> CandidatePopupState {
        let is_phonetic = status.input_mode == InputMethodMode::Phonetic;
        match self.popup_mode {
            PopupMode::Prediction => CandidatePopupState {
                visible: !self.predictions.is_empty(),
                raw_input: String::new(),
                selected_index: if self.predictions.is_empty() {
                    0
                } else {
                    self.prediction_selected_index
                        .min(self.predictions.len() - 1)
                },
                candidates: Vec::new(),
                popup_mode: PopupMode::Prediction,
                predictions: self.predictions.clone(),
                context_word: self.context_word.clone(),
                caret_available: self.caret_available,
                target_elevated: self.target_elevated,
                target_process: self.target_process.clone(),
            },
            PopupMode::Composition => CandidatePopupState {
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
                popup_mode: PopupMode::Composition,
                predictions: self.predictions.clone(),
                context_word: self.context_word.clone(),
                caret_available: self.caret_available,
                target_elevated: self.target_elevated,
                target_process: self.target_process.clone(),
            },
        }
    }

    /// Processes a single intercepted key-down event and returns ordered output actions.
    #[allow(clippy::too_many_arguments)]
    pub fn process_key(
        &mut self,
        event: &KeyEvent,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> Vec<ImeOutputAction> {
        if !event.key_down || status.language == TypingLanguage::English {
            return Vec::new();
        }

        let was_prediction_popup =
            self.popup_mode == PopupMode::Prediction && !self.predictions.is_empty();

        if was_prediction_popup && !self.is_composing(phonetic, layout, &status.input_mode) {
            if let Some(actions) = self
                .process_prediction_mode_key(event, phonetic, learning, status, config, predictor)
            {
                return actions;
            }
        }

        let mut actions = match &status.input_mode {
            InputMethodMode::Phonetic => {
                self.process_phonetic_key(event, phonetic, learning, status, config, predictor)
            }
            InputMethodMode::FixedLayout { .. } => {
                self.process_fixed_layout_key(event, layout, learning, status, config, predictor)
            }
        };

        if was_prediction_popup
            && !actions
                .iter()
                .any(|action| matches!(action, ImeOutputAction::CandidatesChanged(_)))
        {
            actions.push(ImeOutputAction::CandidatesChanged(
                self.snapshot_popup(phonetic, status),
            ));
        }

        actions
    }

    /// Commits any active composition upon an external mouse click outside ARUN windows.
    pub fn process_mouse_commit(
        &mut self,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> Vec<ImeOutputAction> {
        let had_popup = !self.candidates.is_empty()
            || !phonetic.raw_buffer().is_empty()
            || !self.predictions.is_empty()
            || self.popup_mode == PopupMode::Prediction;
        self.commit_active_context(phonetic, layout, learning, config, predictor);
        self.dismiss_predictions();
        if had_popup {
            vec![ImeOutputAction::CandidatesChanged(
                self.snapshot_popup(phonetic, status),
            )]
        } else {
            Vec::new()
        }
    }

    /// Commits/resets active composition and clears n-gram context when focus moves to another control/app.
    pub fn process_focus_changed(
        &mut self,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> Vec<ImeOutputAction> {
        let had_popup = !self.candidates.is_empty()
            || !phonetic.raw_buffer().is_empty()
            || !self.predictions.is_empty()
            || self.popup_mode == PopupMode::Prediction;
        self.commit_active_context(phonetic, layout, learning, config, predictor);
        self.dismiss_predictions();
        self.prev2_word = None;
        self.prev1_word = None;
        self.last_committed_word = None;
        self.context_word = None;
        if had_popup {
            vec![ImeOutputAction::CandidatesChanged(
                self.snapshot_popup(phonetic, status),
            )]
        } else {
            Vec::new()
        }
    }

    /// Selects candidate `index` (applying its live delta without closing composition yet).
    pub fn process_select_candidate(
        &mut self,
        index: usize,
        phonetic: &mut PhoneticSession,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &NextWordPredictor,
    ) -> Result<Vec<ImeOutputAction>, String> {
        if index >= self.candidates.len() {
            return Err(format!(
                "candidate index {index} out of bounds (len {})",
                self.candidates.len()
            ));
        }

        self.popup_mode = PopupMode::Composition;
        self.selected_index = index;
        let chosen = self.candidates[index].text.clone();
        let suppressed = self.is_privacy_suppressed(config);
        select_candidate_with_privacy(phonetic, &chosen, suppressed);
        self.update_composition_predictions(&chosen, learning, config, predictor);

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

    /// Selects and commits prediction `index` (+ trailing space), updates context, and refreshes predictions.
    #[allow(clippy::too_many_arguments)]
    pub fn process_select_prediction(
        &mut self,
        index: usize,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> Result<Vec<ImeOutputAction>, String> {
        if self.popup_mode != PopupMode::Prediction || index >= self.predictions.len() {
            return Err(format!(
                "prediction index {index} out of bounds (mode {:?}, len {})",
                self.popup_mode,
                self.predictions.len()
            ));
        }
        phonetic.reset();
        layout.reset();
        self.injected_text.clear();
        self.candidates.clear();
        self.selected_index = 0;

        Ok(self.commit_prediction_at(index, phonetic, learning, status, config, predictor))
    }

    /// Commits the active phonetic candidate and refreshes post-commit predictions.
    pub fn process_commit_candidate(
        &mut self,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> Vec<ImeOutputAction> {
        let committed_any =
            self.commit_active_context(phonetic, layout, learning, config, predictor);
        if committed_any {
            self.refresh_post_commit_predictions(learning, config, predictor);
        } else {
            self.dismiss_predictions();
        }
        vec![ImeOutputAction::CandidatesChanged(
            self.snapshot_popup(phonetic, status),
        )]
    }

    /// Dismisses/cancels active composition and predictions and hides the popup.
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
        self.dismiss_predictions();
        vec![ImeOutputAction::CandidatesChanged(
            self.snapshot_popup(phonetic, status),
        )]
    }

    /// Clears learned prediction context/suggestions after history wipe.
    pub fn clear_learned_context(
        &mut self,
        phonetic: &PhoneticSession,
        status: &TypingStatus,
    ) -> Vec<ImeOutputAction> {
        let had_predictions =
            self.popup_mode == PopupMode::Prediction || !self.predictions.is_empty();
        self.prev2_word = None;
        self.prev1_word = None;
        self.last_committed_word = None;
        self.context_word = None;
        self.dismiss_predictions();
        if had_predictions {
            vec![ImeOutputAction::CandidatesChanged(
                self.snapshot_popup(phonetic, status),
            )]
        } else {
            Vec::new()
        }
    }

    fn process_prediction_mode_key(
        &mut self,
        event: &KeyEvent,
        phonetic: &PhoneticSession,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> Option<Vec<ImeOutputAction>> {
        if self.predictions.is_empty() {
            self.dismiss_predictions();
            return None;
        }

        match event.vk_code {
            VK_UP_U32 | VK_LEFT_U32 => {
                self.prediction_selected_index = if self.prediction_selected_index == 0 {
                    self.predictions.len() - 1
                } else {
                    self.prediction_selected_index - 1
                };
                Some(vec![ImeOutputAction::CandidatesChanged(
                    self.snapshot_popup(phonetic, status),
                )])
            }
            VK_DOWN_U32 | VK_RIGHT_U32 => {
                self.prediction_selected_index =
                    (self.prediction_selected_index + 1) % self.predictions.len();
                Some(vec![ImeOutputAction::CandidatesChanged(
                    self.snapshot_popup(phonetic, status),
                )])
            }
            VK_TAB_U32 => {
                if event.shift {
                    self.prediction_selected_index = if self.prediction_selected_index == 0 {
                        self.predictions.len() - 1
                    } else {
                        self.prediction_selected_index - 1
                    };
                    Some(vec![ImeOutputAction::CandidatesChanged(
                        self.snapshot_popup(phonetic, status),
                    )])
                } else {
                    let idx = self
                        .prediction_selected_index
                        .min(self.predictions.len() - 1);
                    Some(
                        self.commit_prediction_at(
                            idx, phonetic, learning, status, config, predictor,
                        ),
                    )
                }
            }
            VK_RETURN_U32 => {
                let idx = self
                    .prediction_selected_index
                    .min(self.predictions.len() - 1);
                Some(self.commit_prediction_at(idx, phonetic, learning, status, config, predictor))
            }
            0x31..=0x35 if !event.shift && !event.ctrl && !event.alt && !event.alt_gr => {
                let digit_idx = (event.vk_code - 0x31) as usize;
                if digit_idx < self.predictions.len() {
                    Some(self.commit_prediction_at(
                        digit_idx, phonetic, learning, status, config, predictor,
                    ))
                } else {
                    self.dismiss_predictions();
                    None
                }
            }
            VK_ESCAPE_U32 => {
                self.dismiss_predictions();
                Some(vec![ImeOutputAction::CandidatesChanged(
                    self.snapshot_popup(phonetic, status),
                )])
            }
            VK_BACK_U32 | VK_SPACE_U32 => {
                self.dismiss_predictions();
                Some(vec![
                    ImeOutputAction::SendVirtualKey(event.vk_code as u16),
                    ImeOutputAction::CandidatesChanged(self.snapshot_popup(phonetic, status)),
                ])
            }
            _ => {
                self.dismiss_predictions();
                None
            }
        }
    }

    fn commit_prediction_at(
        &mut self,
        index: usize,
        phonetic: &PhoneticSession,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> Vec<ImeOutputAction> {
        let chosen = self.predictions[index].text.clone();
        let mut insert = encode_output(&chosen, status.output_encoding);
        insert.push(' ');

        self.record_committed_word(&chosen, learning, config, predictor);
        self.refresh_post_commit_predictions(learning, config, predictor);

        vec![
            ImeOutputAction::ApplyDelta(TextEditDelta {
                backspaces: 0,
                insert,
            }),
            ImeOutputAction::CandidatesChanged(self.snapshot_popup(phonetic, status)),
        ]
    }

    fn process_phonetic_key(
        &mut self,
        event: &KeyEvent,
        phonetic: &mut PhoneticSession,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> Vec<ImeOutputAction> {
        let mut actions = Vec::new();
        self.popup_mode = PopupMode::Composition;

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
                    self.dismiss_predictions();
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
                        learning,
                        status,
                        config,
                        predictor,
                        &mut actions,
                    );
                }
                actions
            }
            VK_DOWN_U32 => {
                if !self.candidates.is_empty() {
                    let next_idx = (self.selected_index + 1) % self.candidates.len();
                    if let Ok(sel_actions) = self.process_select_candidate(
                        next_idx, phonetic, learning, status, config, predictor,
                    ) {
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
                    if let Ok(sel_actions) = self.process_select_candidate(
                        prev_idx, phonetic, learning, status, config, predictor,
                    ) {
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
                    if let Ok(sel_actions) = self.process_select_candidate(
                        next_idx, phonetic, learning, status, config, predictor,
                    ) {
                        actions.extend(sel_actions);
                    }
                }
                actions
            }
            VK_SPACE_U32 | VK_RETURN_U32 => {
                let committed = self.commit_phonetic_word(phonetic, learning, config, predictor);
                if committed.is_some() {
                    self.refresh_post_commit_predictions(learning, config, predictor);
                } else {
                    self.dismiss_predictions();
                }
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
                self.dismiss_predictions();
                actions.push(ImeOutputAction::CandidatesChanged(
                    self.snapshot_popup(phonetic, status),
                ));
                actions
            }
            VK_LEFT_U32 | VK_RIGHT_U32 | VK_HOME_U32 | VK_END_U32 | VK_DELETE_U32 => {
                self.commit_phonetic_word(phonetic, learning, config, predictor);
                self.dismiss_predictions();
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
                    self.commit_phonetic_word(phonetic, learning, config, predictor);
                }

                let prev_injected = self.injected_text.clone();
                if phonetic.push_char(ch).is_ok() {
                    self.refresh_phonetic_candidates_and_delta(
                        &prev_injected,
                        phonetic,
                        learning,
                        status,
                        config,
                        predictor,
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
        predictor: &mut NextWordPredictor,
    ) -> Vec<ImeOutputAction> {
        let mut actions = Vec::new();
        self.popup_mode = PopupMode::Composition;

        match event.vk_code {
            VK_BACK_U32 => {
                if layout.backspace().is_some() {
                    let next_encoded =
                        encode_output(layout.committed_text(), status.output_encoding);
                    let delta = compute_edit_delta(&self.injected_text, &next_encoded);
                    self.injected_text = next_encoded;
                    self.update_composition_predictions(
                        layout.committed_text(),
                        learning,
                        config,
                        predictor,
                    );
                    if delta.backspaces > 0 || !delta.insert.is_empty() {
                        actions.push(ImeOutputAction::ApplyDelta(delta));
                    }
                } else {
                    self.dismiss_predictions();
                    actions.push(ImeOutputAction::SendVirtualKey(VK_BACK_U32 as u16));
                }
                actions
            }
            VK_SPACE_U32 | VK_RETURN_U32 => {
                let word = layout.committed_text().trim().to_owned();
                layout.on_word_boundary();
                self.injected_text.clear();
                actions.push(ImeOutputAction::SendVirtualKey(event.vk_code as u16));
                if !word.is_empty() {
                    self.record_committed_word(&word, learning, config, predictor);
                    self.refresh_post_commit_predictions(learning, config, predictor);
                    actions.push(ImeOutputAction::CandidatesChanged(
                        self.snapshot_popup(&PhoneticSession::default(), status),
                    ));
                } else {
                    self.dismiss_predictions();
                }
                actions
            }
            VK_TAB_U32 => {
                let word = layout.committed_text().trim().to_owned();
                if !word.is_empty() {
                    self.record_committed_word(&word, learning, config, predictor);
                }
                layout.on_word_boundary();
                self.injected_text.clear();
                self.dismiss_predictions();
                actions.push(ImeOutputAction::SendVirtualKey(event.vk_code as u16));
                actions
            }
            VK_LEFT_U32 | VK_RIGHT_U32 | VK_HOME_U32 | VK_END_U32 | VK_DELETE_U32
            | VK_ESCAPE_U32 => {
                layout.reset();
                self.injected_text.clear();
                self.dismiss_predictions();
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
                        self.update_composition_predictions(
                            layout.committed_text(),
                            learning,
                            config,
                            predictor,
                        );
                        if delta.backspaces > 0 || !delta.insert.is_empty() {
                            actions.push(ImeOutputAction::ApplyDelta(delta));
                        }
                        return actions;
                    }
                }

                // Unmapped key in fixed layout: reset word boundary and emit unmodified character/VK.
                let prev_word = layout.committed_text().trim().to_owned();
                if !prev_word.is_empty() {
                    self.record_committed_word(&prev_word, learning, config, predictor);
                }
                layout.on_word_boundary();
                self.injected_text.clear();
                self.dismiss_predictions();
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

    #[allow(clippy::too_many_arguments)]
    fn refresh_phonetic_candidates_and_delta(
        &mut self,
        prev_injected: &str,
        phonetic: &PhoneticSession,
        learning: &LearningStore,
        status: &TypingStatus,
        config: &ArunConfig,
        predictor: &NextWordPredictor,
        actions: &mut Vec<ImeOutputAction>,
    ) {
        self.popup_mode = PopupMode::Composition;
        self.candidates = phonetic.candidates();
        let active_unicode = phonetic.committed_preview();
        self.selected_index = self
            .candidates
            .iter()
            .position(|c| c.text == active_unicode)
            .unwrap_or(0);
        self.update_composition_predictions(active_unicode, learning, config, predictor);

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

    fn update_composition_predictions(
        &mut self,
        prefix: &str,
        learning: &LearningStore,
        config: &ArunConfig,
        predictor: &NextWordPredictor,
    ) {
        self.predictions.clear();
        self.prediction_selected_index = 0;

        let max_suggestions = config.prediction.max_suggestions.min(5);
        if !config.prediction.enabled || max_suggestions == 0 {
            return;
        }
        let guard = PrivacyGuard::new(
            config.prediction.learning_paused,
            config.prediction.excluded_apps.clone(),
        );
        if self.is_password_field || guard.is_app_excluded(self.target_process.as_deref()) {
            return;
        }
        let prefix = prefix.trim();
        if prefix.is_empty() {
            return;
        }

        let ctx = PredictionContext {
            prev2: self.prev2_word.as_deref(),
            prev1: self.prev1_word.as_deref(),
            prefix,
        };
        let items = predictor.predict(
            &ctx,
            Some(learning),
            &guard,
            self.is_password_field,
            self.target_process.as_deref(),
            max_suggestions,
        );
        self.predictions = items.into_iter().map(prediction_to_candidate).collect();
        self.context_word = if self.predictions.is_empty() {
            None
        } else {
            self.prev1_word.clone()
        };
    }

    fn refresh_post_commit_predictions(
        &mut self,
        learning: &LearningStore,
        config: &ArunConfig,
        predictor: &NextWordPredictor,
    ) {
        self.predictions.clear();
        self.prediction_selected_index = 0;

        let max_suggestions = config.prediction.max_suggestions.min(5);
        if !config.prediction.enabled || max_suggestions == 0 {
            self.popup_mode = PopupMode::Composition;
            self.context_word = None;
            return;
        }

        let guard = PrivacyGuard::new(
            config.prediction.learning_paused,
            config.prediction.excluded_apps.clone(),
        );
        if self.is_password_field || guard.is_app_excluded(self.target_process.as_deref()) {
            self.popup_mode = PopupMode::Composition;
            self.context_word = None;
            return;
        }

        let ctx = PredictionContext {
            prev2: self.prev2_word.as_deref(),
            prev1: self.prev1_word.as_deref(),
            prefix: "",
        };
        let items = predictor.predict(
            &ctx,
            Some(learning),
            &guard,
            self.is_password_field,
            self.target_process.as_deref(),
            max_suggestions,
        );
        self.predictions = items.into_iter().map(prediction_to_candidate).collect();
        self.context_word = if self.predictions.is_empty() {
            None
        } else {
            self.prev1_word.clone()
        };
        self.popup_mode = if self.predictions.is_empty() {
            PopupMode::Composition
        } else {
            PopupMode::Prediction
        };
    }

    pub(crate) fn dismiss_predictions(&mut self) {
        self.predictions.clear();
        self.prediction_selected_index = 0;
        self.context_word = None;
        self.popup_mode = PopupMode::Composition;
    }

    fn commit_active_context(
        &mut self,
        phonetic: &mut PhoneticSession,
        layout: &mut LayoutEngine,
        learning: &LearningStore,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> bool {
        let phonetic_committed = self
            .commit_phonetic_word(phonetic, learning, config, predictor)
            .is_some();
        let fixed_word = layout.committed_text().trim().to_owned();
        let fixed_committed = if !fixed_word.is_empty() {
            self.record_committed_word(&fixed_word, learning, config, predictor);
            true
        } else {
            false
        };
        layout.reset();
        self.injected_text.clear();
        phonetic_committed || fixed_committed
    }

    fn commit_phonetic_word(
        &mut self,
        phonetic: &mut PhoneticSession,
        learning: &LearningStore,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) -> Option<String> {
        let committed = phonetic.commit_word();
        let trimmed = committed.trim().to_owned();
        let result = if !trimmed.is_empty() {
            self.record_committed_word(&trimmed, learning, config, predictor);
            Some(trimmed)
        } else {
            None
        };
        self.injected_text.clear();
        self.candidates.clear();
        self.selected_index = 0;
        result
    }

    fn is_privacy_suppressed(&self, config: &ArunConfig) -> bool {
        let guard = PrivacyGuard::new(
            config.prediction.learning_paused,
            config.prediction.excluded_apps.clone(),
        );
        guard.should_suppress(self.is_password_field, self.target_process.as_deref())
    }

    pub(crate) fn record_committed_word(
        &mut self,
        word: &str,
        learning: &LearningStore,
        config: &ArunConfig,
        predictor: &mut NextWordPredictor,
    ) {
        let trimmed = word.trim();
        if trimmed.is_empty() {
            return;
        }

        let ends_sentence = trimmed.ends_with(['।', '?', '!', '.']);
        let clean_word = trimmed.trim_end_matches(['।', '?', '!', '.']).trim();

        let guard = PrivacyGuard::new(
            config.prediction.learning_paused,
            config.prediction.excluded_apps.clone(),
        );
        if self.is_password_field || guard.is_app_excluded(self.target_process.as_deref()) {
            self.last_committed_word = None;
            self.prev1_word = None;
            self.prev2_word = None;
            return;
        }

        if clean_word.is_empty() {
            if ends_sentence {
                self.last_committed_word = None;
                self.prev1_word = None;
                self.prev2_word = None;
            }
            return;
        }

        if config.prediction.learn_locally
            && !guard.should_suppress(self.is_password_field, self.target_process.as_deref())
        {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            let _ = predictor.record_committed_sequence(
                learning,
                &guard,
                self.is_password_field,
                self.target_process.as_deref(),
                self.prev2_word.as_deref(),
                self.prev1_word.as_deref(),
                clean_word,
                now,
            );
        }

        if ends_sentence {
            self.last_committed_word = None;
            self.prev1_word = None;
            self.prev2_word = None;
        } else {
            self.prev2_word = self.prev1_word.take();
            self.prev1_word = Some(clean_word.to_owned());
            self.last_committed_word = self.prev1_word.clone();
        }
    }
}

fn prediction_to_candidate(item: PredictionItem) -> CandidateItem {
    let score = if item.score.is_finite() && item.score > 0.0 {
        item.score.min(f64::from(u32::MAX)).round() as u32
    } else {
        item.frequency.min(u64::from(u32::MAX)) as u32
    };
    CandidateItem {
        text: item.word,
        source: CandidateSource::Prediction,
        score,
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
    SelectPrediction {
        index: usize,
        reply: mpsc::SyncSender<Result<(), String>>,
    },
    CommitCandidate {
        reply: mpsc::SyncSender<Result<(), String>>,
    },
    DismissCandidate {
        reply: mpsc::SyncSender<Result<(), String>>,
    },
    ClearLearnedHistory {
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

    pub fn select_prediction(&self, index: usize) -> Result<(), String> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.control_tx
            .send(ImeControlCommand::SelectPrediction { index, reply: tx })
            .map_err(|_| "IME worker channel closed".to_owned())?;
        rx.recv()
            .map_err(|_| "IME worker failed to reply".to_owned())?
    }

    pub fn clear_learned_history(&self) -> Result<(), String> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.control_tx
            .send(ImeControlCommand::ClearLearnedHistory { reply: tx })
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
    let voice_hwnd = resolve_window_hwnd(&app_handle, "voice");
    let main_hwnd = resolve_window_hwnd(&app_handle, "main");
    let topbar_hwnd = resolve_window_hwnd(&app_handle, "topbar");
    let osk_hwnd = resolve_window_hwnd(&app_handle, "osk");
    filter.register_arun_hwnd(candidate_hwnd);
    filter.register_arun_hwnd(voice_hwnd);
    filter.register_arun_hwnd(main_hwnd);
    filter.register_arun_hwnd(topbar_hwnd);
    filter.register_arun_hwnd(osk_hwnd);
    state.voice_runtime.set_voice_hwnd(voice_hwnd);
    state
        .topbar_hwnd
        .store(topbar_hwnd, std::sync::atomic::Ordering::Release);
    state
        .osk_hwnd
        .store(osk_hwnd, std::sync::atomic::Ordering::Release);

    #[cfg(windows)]
    if candidate_hwnd != 0 {
        if let Err(err) = arun_hook::window::configure_non_activating_overlay(candidate_hwnd) {
            tracing::warn!(error = %err, "failed to configure non-activating candidate overlay");
        }
    }

    #[cfg(windows)]
    if voice_hwnd != 0 {
        if let Err(err) = arun_hook::window::configure_non_activating_overlay(voice_hwnd) {
            tracing::warn!(error = %err, "failed to configure non-activating voice overlay");
        }
    }

    #[cfg(windows)]
    if topbar_hwnd != 0 {
        if let Err(err) = arun_hook::window::configure_non_activating_overlay(topbar_hwnd) {
            tracing::warn!(error = %err, "failed to configure non-activating topbar overlay");
        }
    }

    #[cfg(windows)]
    if osk_hwnd != 0 {
        if let Err(err) = arun_hook::window::configure_non_activating_overlay(osk_hwnd) {
            tracing::warn!(error = %err, "failed to configure non-activating osk overlay");
        }
    }

    if config.general.default_ui_mode == "top-bar" {
        crate::desktop_services::dock_topbar_window(&app_handle, &state, "top-center", true);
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
                let shared = Arc::new(dict);
                state.set_word_dictionary(Arc::clone(&shared));
                Some(PhoneticSearchEngine::new(shared))
            }
            Err(err) => {
                tracing::warn!(error = %err, "failed to load Database.db3");
                None
            }
        });

    let custom_autocorrect = state
        .custom_autocorrect
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();

    let personal_words: Vec<String> = {
        let mut phonetic = state
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(mut dict) = autocorrect {
            for (k, v) in custom_autocorrect.entries() {
                dict.add_entry(k, v);
            }
            *phonetic.autocorrect_mut() = dict;
        }
        if let Some(engine) = search_engine {
            phonetic.set_suggestion_provider(Some(Box::new(engine)));
        }
        phonetic
            .personal_dict()
            .words()
            .map(str::to_owned)
            .collect()
    };

    let learned_words = state
        .learning_store
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .all_user_words()
        .unwrap_or_default();

    let mut predictor = state
        .predictor
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    for word in &personal_words {
        predictor.add_user_word(word);
    }
    if !learned_words.is_empty() {
        let synced: Vec<(String, u32)> = learned_words
            .into_iter()
            .map(|(word, freq)| (word, freq.min(u64::from(u32::MAX)) as u32))
            .collect();
        predictor.sync_user_words(&synced);
    }
}

fn sync_hook_filter_state(
    filter: &HookFilterState,
    ime: &ImeCompositionState,
    phonetic: &PhoneticSession,
    layout: &LayoutEngine,
    status: &TypingStatus,
) {
    let composing = ime.is_composing(phonetic, layout, &status.input_mode);
    let preview = ime.composition_preview_visible(&status.input_mode, status.preview_mode);
    filter.set_composing(composing, preview);
    let pred_count = if !composing && ime.popup_mode == PopupMode::Prediction {
        ime.predictions.len().min(5) as u8
    } else {
        0
    };
    filter.set_prediction_count(pred_count);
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
                let config = state.get_config();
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
                let mut changed = false;
                if (status.language == TypingLanguage::English || !config.prediction.enabled)
                    && (ime.popup_mode == PopupMode::Prediction || !ime.predictions.is_empty())
                {
                    ime.dismiss_predictions();
                    changed = true;
                }
                let preview =
                    ime.composition_preview_visible(&status.input_mode, status.preview_mode);
                if !preview
                    && ime.popup_mode == PopupMode::Composition
                    && !ime.candidates.is_empty()
                {
                    ime.candidates.clear();
                    ime.selected_index = 0;
                    changed = true;
                }
                sync_hook_filter_state(&filter, &ime, &phonetic, &layout, &status);
                if changed {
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
                    let learning = state
                        .learning_store
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let predictor = state
                        .predictor
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let res = ime.process_select_candidate(
                        index,
                        &mut phonetic,
                        &learning,
                        &status,
                        &config,
                        &predictor,
                    );
                    if res.is_ok() {
                        sync_hook_filter_state(&filter, &ime, &phonetic, &layout, &status);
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
            WorkerMessage::Control(ImeControlCommand::SelectPrediction { index, reply }) => {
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
                    let mut layout = state
                        .layout_engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let learning = state
                        .learning_store
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut predictor = state
                        .predictor
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let res = ime.process_select_prediction(
                        index,
                        &mut phonetic,
                        &mut layout,
                        &learning,
                        &status,
                        &config,
                        &mut predictor,
                    );
                    if res.is_ok() {
                        sync_hook_filter_state(&filter, &ime, &phonetic, &layout, &status);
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
                    let mut predictor = state
                        .predictor
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let actions = ime.process_commit_candidate(
                        &mut phonetic,
                        &mut layout,
                        &learning,
                        &status,
                        &config,
                        &mut predictor,
                    );
                    sync_hook_filter_state(&filter, &ime, &phonetic, &layout, &status);
                    actions
                };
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
                    let actions =
                        ime.process_dismiss_candidate(&mut phonetic, &mut layout, &status);
                    sync_hook_filter_state(&filter, &ime, &phonetic, &layout, &status);
                    actions
                };
                apply_actions(&app_handle, &state, candidate_hwnd, active_fg_hwnd, actions);
                let _ = reply.send(Ok(()));
            }
            WorkerMessage::Control(ImeControlCommand::ClearLearnedHistory { reply }) => {
                let status = state.get_typing_status();
                let result = {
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
                    let learning = state
                        .learning_store
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let mut predictor = state
                        .predictor
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    match predictor.clear_learned(&learning) {
                        Ok(()) => {
                            let actions = ime.clear_learned_context(&phonetic, &status);
                            sync_hook_filter_state(&filter, &ime, &phonetic, &layout, &status);
                            Ok(actions)
                        }
                        Err(err) => Err(err.to_string()),
                    }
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
            WorkerMessage::Hook(HookInputEvent::Key(key_event)) => {
                if active_fg_hwnd == 0 {
                    active_fg_hwnd = refresh_foreground_env(&app_handle, &state, 0);
                }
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
                    let mut predictor = state
                        .predictor
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let actions = ime.process_key(
                        &key_event,
                        &mut phonetic,
                        &mut layout,
                        &learning,
                        &status,
                        &config,
                        &mut predictor,
                    );
                    sync_hook_filter_state(&filter, &ime, &phonetic, &layout, &status);
                    actions
                };
                filter.decrement_pending_keys();
                apply_actions(&app_handle, &state, candidate_hwnd, active_fg_hwnd, actions);
            }
            WorkerMessage::Hook(HookInputEvent::Hotkey { action, key_down }) => {
                if action == HotkeyAction::VoiceTyping {
                    crate::voice_runtime::handle_voice_hotkey(&app_handle, &state, key_down);
                    continue;
                }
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
                    let mut predictor = state
                        .predictor
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let actions = ime.process_mouse_commit(
                        &mut phonetic,
                        &mut layout,
                        &learning,
                        &status,
                        &config,
                        &mut predictor,
                    );
                    sync_hook_filter_state(&filter, &ime, &phonetic, &layout, &status);
                    actions
                };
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
                    let mut predictor = state
                        .predictor
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let actions = ime.process_focus_changed(
                        &mut phonetic,
                        &mut layout,
                        &learning,
                        &status,
                        &config,
                        &mut predictor,
                    );
                    sync_hook_filter_state(&filter, &ime, &phonetic, &layout, &status);
                    actions
                };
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
                let mut predictor = state
                    .predictor
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let actions = ime.process_mouse_commit(
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &config,
                    &mut predictor,
                );
                sync_hook_filter_state(filter, &ime, &phonetic, &layout, &status);
                actions
            };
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
                let mut predictor = state
                    .predictor
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let actions = ime.process_commit_candidate(
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &config,
                    &mut predictor,
                );
                sync_hook_filter_state(filter, &ime, &phonetic, &layout, &status);
                actions
            };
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
            crate::desktop_services::toggle_osk_window(app_handle, state);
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
