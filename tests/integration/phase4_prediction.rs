//! Cross-crate Phase 4 integration tests for Bangla next-word & prefix prediction:
//! `HookFilterState` -> `ImeCompositionState` -> `NextWordPredictor` -> `LearningStore` -> `build_delta_plan`.

use arun_core::{
    unicode_to_bijoy, ArunConfig, InputMethodMode, OutputEncoding, TypingLanguage,
    TypingPreviewMode, VoiceState,
};
use arun_desktop_lib::ime_worker::{ImeCompositionState, ImeOutputAction};
use arun_desktop_lib::state::{PopupMode, TypingStatus};
use arun_hook::{
    build_delta_plan, build_virtual_key_tap, HookFilterOutcome, HookFilterState, InjectedEvent,
    KeyEvent, ARUN_INJECTED_TAG,
};
use arun_layouts::{load_builtin, BuiltInLayout, LayoutEngine, LayoutStyle};
use arun_phonetic::{PhoneticOptions, PhoneticSession};
use arun_predict::{
    CustomDictionary, LearningStore, NextWordPredictor, PredictionContext, PrivacyGuard,
};

fn key_down(vk_code: u32) -> KeyEvent {
    KeyEvent {
        vk_code,
        key_down: true,
        ..KeyEvent::default()
    }
}

fn key_up(vk_code: u32) -> KeyEvent {
    KeyEvent {
        vk_code,
        key_down: false,
        ..KeyEvent::default()
    }
}

fn default_bangla_status(
    input_mode: InputMethodMode,
    output_encoding: OutputEncoding,
) -> TypingStatus {
    TypingStatus {
        language: TypingLanguage::Bangla,
        input_mode,
        preview_mode: TypingPreviewMode::ClassicPreview,
        output_encoding,
        voice_state: VoiceState::Idle,
    }
}

struct Phase4Harness {
    filter: HookFilterState,
    ime: ImeCompositionState,
    phonetic: PhoneticSession,
    layout: LayoutEngine,
    learning: LearningStore,
    predictor: NextWordPredictor,
    status: TypingStatus,
    config: ArunConfig,
    screen_utf16: Vec<u16>,
}

impl Phase4Harness {
    fn new(status: TypingStatus, config: ArunConfig, predictor: NextWordPredictor) -> Self {
        let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
        Self {
            filter: HookFilterState::new(true, true, true),
            ime: ImeCompositionState::default(),
            phonetic: PhoneticSession::new(PhoneticOptions::default()),
            layout: LayoutEngine::new(probhat, LayoutStyle::Modern),
            learning: LearningStore::open_in_memory().expect("open learning store"),
            predictor,
            status,
            config,
            screen_utf16: Vec::new(),
        }
    }

    fn sync_filter(&self) {
        let composing =
            self.ime
                .is_composing(&self.phonetic, &self.layout, &self.status.input_mode);
        let preview = self
            .ime
            .composition_preview_visible(&self.status.input_mode, self.status.preview_mode);
        self.filter.set_composing(composing, preview);
        let pred_count = if !composing && self.ime.popup_mode == PopupMode::Prediction {
            self.ime.predictions.len().min(5) as u8
        } else {
            0
        };
        self.filter.set_prediction_count(pred_count);
    }

    fn dispatch(&mut self, event: &KeyEvent) -> Vec<ImeOutputAction> {
        let outcome = self.filter.evaluate_key(event);
        assert_eq!(
            outcome,
            HookFilterOutcome::SwallowAndDispatchKey,
            "expected vk {:#x} to be swallowed and dispatched",
            event.vk_code
        );

        let actions = self.ime.process_key(
            event,
            &mut self.phonetic,
            &mut self.layout,
            &self.learning,
            &self.status,
            &self.config,
            &mut self.predictor,
        );
        self.sync_filter();
        self.filter.decrement_pending_keys();

        assert_eq!(
            self.filter.evaluate_key(&key_up(event.vk_code)),
            HookFilterOutcome::SwallowOnly
        );

        replay_actions(&actions, &mut self.screen_utf16);
        actions
    }

    fn select_prediction_mouse(&mut self, index: usize) -> Vec<ImeOutputAction> {
        let actions = self
            .ime
            .process_select_prediction(
                index,
                &mut self.phonetic,
                &mut self.layout,
                &self.learning,
                &self.status,
                &self.config,
                &mut self.predictor,
            )
            .expect("select_prediction should succeed");
        self.sync_filter();
        replay_actions(&actions, &mut self.screen_utf16);
        actions
    }

    fn screen_text(&self) -> String {
        String::from_utf16_lossy(&self.screen_utf16)
    }
}

fn replay_actions(actions: &[ImeOutputAction], screen_utf16: &mut Vec<u16>) {
    for action in actions {
        match action {
            ImeOutputAction::ApplyDelta(delta) => {
                let plan = build_delta_plan(delta);
                for ev in &plan {
                    match *ev {
                        InjectedEvent::VirtualKey {
                            vk,
                            key_up,
                            extra_info,
                        } => {
                            assert_eq!(extra_info, ARUN_INJECTED_TAG);
                            if !key_up && vk == 0x08 {
                                screen_utf16.pop();
                            }
                        }
                        InjectedEvent::UnicodeUnit {
                            code_unit,
                            key_up,
                            extra_info,
                        } => {
                            assert_eq!(extra_info, ARUN_INJECTED_TAG);
                            if !key_up {
                                screen_utf16.push(code_unit);
                            }
                        }
                    }
                }
            }
            ImeOutputAction::SendVirtualKey(vk) => {
                let tap = build_virtual_key_tap(*vk);
                for ev in &tap {
                    match *ev {
                        InjectedEvent::VirtualKey {
                            vk,
                            key_up,
                            extra_info,
                        } => {
                            assert_eq!(extra_info, ARUN_INJECTED_TAG);
                            if !key_up {
                                match vk {
                                    0x20 => screen_utf16.push(b' ' as u16),
                                    0x0D => screen_utf16.push(b'\n' as u16),
                                    0x08 => {
                                        screen_utf16.pop();
                                    }
                                    _ => {}
                                }
                            }
                        }
                        InjectedEvent::UnicodeUnit { extra_info, .. } => {
                            assert_eq!(extra_info, ARUN_INJECTED_TAG);
                        }
                    }
                }
            }
            ImeOutputAction::CandidatesChanged(_) => {}
        }
    }
}

#[test]
fn end_to_end_prediction_selection_navigation_and_chaining_with_sendinput_plan() {
    let mut h = Phase4Harness::new(
        default_bangla_status(InputMethodMode::Phonetic, OutputEncoding::Unicode),
        ArunConfig::default(),
        NextWordPredictor::new(),
    );

    // 1. Type "amar" -> "আমার" with prefix suggestions in Composition mode.
    for vk in [0x41u32, 0x4D, 0x41, 0x52] {
        let actions = h.dispatch(&key_down(vk));
        assert!(actions.iter().any(|a| matches!(
            a,
            ImeOutputAction::CandidatesChanged(p)
                if p.popup_mode == PopupMode::Composition && !p.predictions.is_empty()
        )));
    }
    assert_eq!(h.screen_text(), "আমার");

    // 2. Space commits "আমার" -> PopupMode::Prediction with up to 5 suggestions.
    let space_actions = h.dispatch(&key_down(0x20));
    let pred_len = space_actions
        .iter()
        .find_map(|a| match a {
            ImeOutputAction::CandidatesChanged(p) if p.popup_mode == PopupMode::Prediction => {
                Some(p.predictions.len())
            }
            _ => None,
        })
        .expect("expected PopupMode::Prediction after Space commit");
    assert!((1..=5).contains(&pred_len));
    assert_eq!(h.filter.prediction_count() as usize, pred_len);

    // HookFilterState must still pass through OS shortcuts (Ctrl+C, Alt+F4) and non-hotkey F-keys in prediction mode.
    assert_eq!(
        h.filter.evaluate_key(&KeyEvent {
            vk_code: 0x43,
            ctrl: true,
            key_down: true,
            ..KeyEvent::default()
        }),
        HookFilterOutcome::PassThrough
    );
    assert_eq!(
        h.filter.evaluate_key(&KeyEvent {
            vk_code: 0x74, // VK_F5
            key_down: true,
            ..KeyEvent::default()
        }),
        HookFilterOutcome::PassThrough
    );

    // 3. Arrow navigation (Down/Up/Right/Left) + Tab commit -> "আমার সোনার " (or top prediction)
    //    Starter corpus ranks "সোনার" #1 after "আমার".
    assert_eq!(h.ime.predictions[0].text, "সোনার");
    h.dispatch(&key_down(0x28)); // VK_DOWN -> index 1
    assert_eq!(h.ime.prediction_selected_index, 1);
    h.dispatch(&key_down(0x26)); // VK_UP -> index 0
    assert_eq!(h.ime.prediction_selected_index, 0);
    h.dispatch(&key_down(0x27)); // VK_RIGHT -> index 1
    assert_eq!(h.ime.prediction_selected_index, 1);
    h.dispatch(&key_down(0x25)); // VK_LEFT -> index 0
    assert_eq!(h.ime.prediction_selected_index, 0);

    let tab_actions = h.dispatch(&key_down(0x09)); // VK_TAB commits "সোনার "
    assert!(tab_actions.iter().any(|a| matches!(
        a,
        ImeOutputAction::ApplyDelta(d) if d.backspaces == 0 && d.insert == "সোনার "
    )));
    assert_eq!(h.screen_text(), "আমার সোনার ");

    // 4. Trigram chain: ("আমার", "সোনার") -> "বাংলা" #1! Accept via number key '1'.
    assert_eq!(h.ime.popup_mode, PopupMode::Prediction);
    assert_eq!(h.ime.predictions[0].text, "বাংলা");
    h.dispatch(&key_down(0x31)); // '1'
    assert_eq!(h.screen_text(), "আমার সোনার বাংলা ");

    // 5. Next trigram chain: ("সোনার", "বাংলা") -> "আমি" #1! Accept via Enter.
    assert_eq!(h.ime.predictions[0].text, "আমি");
    h.dispatch(&key_down(0x0D)); // VK_RETURN
    assert_eq!(h.screen_text(), "আমার সোনার বাংলা আমি ");

    // 6. Next trigram chain: ("বাংলা", "আমি") -> "তোমায়" #1! Accept via mouse click.
    assert_eq!(h.ime.predictions[0].text, "তোমায়");
    h.select_prediction_mouse(0);
    assert_eq!(h.screen_text(), "আমার সোনার বাংলা আমি তোমায় ");

    // Verify SQLite recorded unigrams, bigrams, and trigrams for the committed chain.
    let stats = h.learning.learned_stats().expect("learned_stats");
    assert_eq!(stats.word_count, 5);
    assert_eq!(stats.bigram_count, 4);
    assert_eq!(stats.trigram_count, 3);
}

#[test]
fn prefix_completion_with_radix_trie_and_custom_personal_dictionary_boosting() {
    let mut custom = CustomDictionary::new();
    custom.add("অরুণমৈত্রী");
    let personal_words = vec!["অরুণধ্বনি".to_owned()];

    let predictor = NextWordPredictor::with_user_dictionary(&custom, &personal_words);
    assert!(predictor.contains_word("অরুণমৈত্রী"));
    assert!(predictor.contains_word("অরুণধ্বনি"));

    // Direct predictor prefix lookup ranks boosted user words and enforces max 5 cap.
    let guard = PrivacyGuard::default();
    let direct = predictor.predict(
        &PredictionContext {
            prev2: None,
            prev1: None,
            prefix: "অরুণ",
        },
        None,
        &guard,
        false,
        None,
        10,
    );
    assert!(direct.len() <= 5);
    assert!(direct.iter().any(|p| p.word == "অরুণমৈত্রী"));
    assert!(direct.iter().any(|p| p.word == "অরুণধ্বনি"));

    // End-to-end typing "orun" in IME composition mode surfaces user-dict RadixTrie matches.
    let mut h = Phase4Harness::new(
        default_bangla_status(InputMethodMode::Phonetic, OutputEncoding::Unicode),
        ArunConfig::default(),
        predictor,
    );
    for vk in [0x4Fu32, 0x52, 0x55, 0x4E] {
        // "oruN" -> wait: 'N' needs shift for ণ; let's type "oruN" with shift on 'N'
        let ev = KeyEvent {
            vk_code: vk,
            shift: vk == 0x4E,
            key_down: true,
            ..KeyEvent::default()
        };
        h.dispatch(&ev);
    }
    assert_eq!(h.screen_text(), "অরুণ");
    let popup = h.ime.snapshot_popup(&h.phonetic, &h.status);
    assert_eq!(popup.popup_mode, PopupMode::Composition);
    assert!(popup.predictions.iter().any(|p| p.text == "অরুণমৈত্রী"));
    assert!(popup.predictions.iter().any(|p| p.text == "অরুণধ্বনি"));
}

#[test]
fn fixed_layout_probhat_commit_predictions_and_bijoy_ansi_encoding() {
    let mut cfg = ArunConfig::default();
    cfg.layouts.active_layout_id = "probhat".into();

    let mut h = Phase4Harness::new(
        default_bangla_status(
            InputMethodMode::FixedLayout {
                id: "probhat".into(),
            },
            OutputEncoding::BijoyAnsi,
        ),
        cfg,
        NextWordPredictor::new(),
    );

    // Probhat: 'k' ('ক') + 'i' ('ি') -> "কি"
    h.dispatch(&key_down(0x4B));
    h.dispatch(&key_down(0x49));
    assert_eq!(h.screen_text(), unicode_to_bijoy("কি"));

    // Space commits "কি" and enters PopupMode::Prediction.
    h.dispatch(&key_down(0x20));
    assert_eq!(h.ime.popup_mode, PopupMode::Prediction);
    assert!(!h.ime.predictions.is_empty());
    assert!(h.ime.predictions.len() <= 5);
    let expected_unicode = h.ime.predictions[0].text.clone();
    let expected_bijoy = format!("{} ", unicode_to_bijoy(&expected_unicode));

    // Selecting prediction #1 emits BijoyAnsi encoded text + trailing space.
    let actions = h.dispatch(&key_down(0x31));
    assert!(actions.iter().any(|a| matches!(
        a,
        ImeOutputAction::ApplyDelta(d) if d.backspaces == 0 && d.insert == expected_bijoy
    )));
}

#[test]
fn sentence_punctuation_and_focus_changed_reset_ngram_context() {
    let mut h = Phase4Harness::new(
        default_bangla_status(InputMethodMode::Phonetic, OutputEncoding::Unicode),
        ArunConfig::default(),
        NextWordPredictor::new(),
    );

    // Commit "আমার" then "সোনার"
    for vk in [0x41u32, 0x4D, 0x41, 0x52, 0x20] {
        h.dispatch(&key_down(vk));
    }
    assert_eq!(h.ime.prev1_word.as_deref(), Some("আমার"));
    h.dispatch(&key_down(0x31)); // "সোনার"
    assert_eq!(h.ime.prev2_word.as_deref(), Some("আমার"));
    assert_eq!(h.ime.prev1_word.as_deref(), Some("সোনার"));

    // Type "bangla." -> "বাংলা।" + Space -> sentence terminator '।' resets trigram/bigram context!
    for vk in [0x42u32, 0x41, 0x4E, 0x47, 0x4C, 0x41, 0xBE, 0x20] {
        h.dispatch(&key_down(vk));
    }
    assert!(h.ime.prev1_word.is_none());
    assert!(h.ime.prev2_word.is_none());
    assert!(h.ime.last_committed_word.is_none());

    // Build context again ("আমি"), then simulate FocusChanged -> everything resets cleanly.
    for vk in [0x41u32, 0x4D, 0x49, 0x20] {
        h.dispatch(&key_down(vk));
    }
    assert_eq!(h.ime.prev1_word.as_deref(), Some("আমি"));
    assert_eq!(h.ime.popup_mode, PopupMode::Prediction);

    let focus_actions = h.ime.process_focus_changed(
        &mut h.phonetic,
        &mut h.layout,
        &h.learning,
        &h.status,
        &h.config,
        &mut h.predictor,
    );
    h.sync_filter();
    assert!(focus_actions.iter().any(|a| matches!(
        a,
        ImeOutputAction::CandidatesChanged(p) if !p.visible && p.predictions.is_empty()
    )));
    assert!(h.ime.prev1_word.is_none());
    assert!(h.ime.prev2_word.is_none());
    assert!(h.ime.last_committed_word.is_none());
    assert!(h.ime.context_word.is_none());
    assert_eq!(h.filter.prediction_count(), 0);
}
