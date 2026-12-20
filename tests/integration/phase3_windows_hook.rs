//! Cross-crate Phase 3 integration tests covering the deterministic Windows IME pipeline:
//! `HookFilterState` -> `ImeCompositionState` -> `build_delta_plan` (and `CaretPosition`).
//!
//! Note: These tests never install OS-wide `WH_KEYBOARD_LL` hooks or dispatch global `SendInput`
//! to desktop windows so CI remains deterministic and side-effect-free.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use arun_core::{
    unicode_to_bijoy, ArunConfig, CandidateSource, InputMethodMode, OutputEncoding, TypingLanguage,
    TypingPreviewMode, VoiceState,
};
use arun_desktop_lib::ime_worker::{ImeCompositionState, ImeOutputAction};
use arun_desktop_lib::state::TypingStatus;
use arun_hook::{
    build_delta_plan, build_virtual_key_tap, CaretPosition, HookFilterOutcome, HookFilterState,
    InjectedEvent, KeyEvent, ARUN_INJECTED_TAG,
};
use arun_layouts::{load_builtin, BuiltInLayout, LayoutEngine, LayoutStyle};
use arun_phonetic::{AutoCorrectDict, PhoneticOptions, PhoneticSession};
use arun_predict::{LearningStore, NextWordPredictor, PhoneticSearchEngine, WordDictionary};

fn assets_dict_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("dictionaries")
}

fn shared_dictionary() -> Arc<WordDictionary> {
    static DICT: OnceLock<Arc<WordDictionary>> = OnceLock::new();
    Arc::clone(DICT.get_or_init(|| {
        Arc::new(
            WordDictionary::load_from_sqlite(assets_dict_dir().join("Database.db3"))
                .expect("assets/dictionaries/Database.db3 must load cleanly"),
        )
    }))
}

fn shared_autocorrect() -> AutoCorrectDict {
    AutoCorrectDict::load_from_file(assets_dict_dir().join("autodict.dct"))
        .expect("assets/dictionaries/autodict.dct must load cleanly")
}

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

fn typing_status(
    input_mode: InputMethodMode,
    preview_mode: TypingPreviewMode,
    output_encoding: OutputEncoding,
) -> TypingStatus {
    TypingStatus {
        language: TypingLanguage::Bangla,
        input_mode,
        preview_mode,
        output_encoding,
        voice_state: VoiceState::Idle,
    }
}

struct PipelineHarness {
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

impl PipelineHarness {
    fn new(
        phonetic: PhoneticSession,
        layout: LayoutEngine,
        status: TypingStatus,
        mut config: ArunConfig,
    ) -> Self {
        // Phase 3 composition harness tests composition/preview isolation without Phase 4 prediction popup.
        config.prediction.enabled = false;
        Self {
            filter: HookFilterState::new(true, true, true),
            ime: ImeCompositionState::default(),
            phonetic,
            layout,
            learning: LearningStore::open_in_memory().expect("open learning store"),
            predictor: NextWordPredictor::new(),
            status,
            config,
            screen_utf16: Vec::new(),
        }
    }

    /// Simulates `HookFilterState::evaluate_key` -> `ImeCompositionState::process_key` ->
    /// `build_delta_plan` / `build_virtual_key_tap`, verifying every `InjectedEvent` carries
    /// `ARUN_INJECTED_TAG` and replaying the resulting UTF-16 stream into `screen_utf16`.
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
        let composing =
            self.ime
                .is_composing(&self.phonetic, &self.layout, &self.status.input_mode);
        let preview = self
            .ime
            .preview_visible(&self.status.input_mode, self.status.preview_mode);
        self.filter.set_composing(composing, preview);
        self.filter.decrement_pending_keys();

        assert_eq!(
            self.filter.evaluate_key(&key_up(event.vk_code)),
            HookFilterOutcome::SwallowOnly
        );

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
fn phonetic_classic_preview_pipeline_handles_candidates_space_enter_backspace_escape_and_mouse_commit(
) {
    let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let mut h = PipelineHarness::new(
        PhoneticSession::new(PhoneticOptions::default()),
        LayoutEngine::new(probhat, LayoutStyle::Modern),
        typing_status(
            InputMethodMode::Phonetic,
            TypingPreviewMode::ClassicPreview,
            OutputEncoding::Unicode,
        ),
        ArunConfig::default(),
    );

    // 1. Type "ami" -> "আমি", popup visible, then Space commits with ordered VK_SPACE.
    for vk in [0x41u32, 0x4D, 0x49] {
        let actions = h.dispatch(&key_down(vk));
        assert!(actions.iter().any(
            |a| matches!(a, ImeOutputAction::CandidatesChanged(p) if p.visible && !p.candidates.is_empty())
        ));
    }
    assert_eq!(h.screen_text(), "আমি");
    assert!(h.filter.is_composing());
    assert!(h.filter.preview_visible());

    // Down selects candidate #2, Tab selects next.
    let down_actions = h.dispatch(&key_down(0x28)); // VK_DOWN
    assert!(down_actions
        .iter()
        .any(|a| matches!(a, ImeOutputAction::CandidatesChanged(p) if p.selected_index == 1)));

    let tab_actions = h.dispatch(&key_down(0x09)); // VK_TAB
    assert!(tab_actions
        .iter()
        .any(|a| matches!(a, ImeOutputAction::CandidatesChanged(_))));

    // Space commits active candidate + emits VK_SPACE after commit.
    let space_actions = h.dispatch(&key_down(0x20)); // VK_SPACE
    assert!(matches!(
        space_actions.as_slice(),
        [
            ImeOutputAction::SendVirtualKey(0x20),
            ImeOutputAction::CandidatesChanged(p)
        ] if !p.visible
    ));
    assert!(!h.filter.is_composing());
    assert!(!h.filter.preview_visible());
    assert!(h.screen_text().ends_with(' '));

    // 2. Backspace edits buffer, Enter commits with VK_RETURN.
    h.screen_utf16.clear();
    for vk in [0x41u32, 0x4D, 0x49] {
        h.dispatch(&key_down(vk));
    }
    assert_eq!(h.screen_text(), "আমি");
    h.dispatch(&key_down(0x08)); // VK_BACK -> "আম"
    assert_eq!(h.screen_text(), "আম");

    let enter_actions = h.dispatch(&key_down(0x0D)); // VK_RETURN
    assert!(matches!(
        enter_actions.as_slice(),
        [
            ImeOutputAction::SendVirtualKey(0x0D),
            ImeOutputAction::CandidatesChanged(p)
        ] if !p.visible
    ));
    assert_eq!(h.screen_text(), "আম\n");

    // 3. Escape cancels popup & clears composition buffer without deleting inline text.
    h.screen_utf16.clear();
    for vk in [0x41u32, 0x4D] {
        h.dispatch(&key_down(vk));
    }
    let esc_actions = h.dispatch(&key_down(0x1B)); // VK_ESCAPE
    assert!(matches!(
        esc_actions.as_slice(),
        [ImeOutputAction::CandidatesChanged(p)] if !p.visible && p.raw_input.is_empty()
    ));
    assert!(!h.filter.is_composing());

    // 4. MouseCommit closes popup & resets buffer cleanly.
    for vk in [0x41u32, 0x4D, 0x49] {
        h.dispatch(&key_down(vk));
    }
    let mouse_actions = h.ime.process_mouse_commit(
        &mut h.phonetic,
        &mut h.layout,
        &h.learning,
        &h.status,
        &h.config,
        &mut h.predictor,
    );
    h.filter.set_composing(false, false);
    assert!(matches!(
        mouse_actions.as_slice(),
        [ImeOutputAction::CandidatesChanged(p)] if !p.visible && p.raw_input.is_empty()
    ));
    assert!(!h.filter.is_composing());
}

#[test]
fn phonetic_live_inline_and_bijoy_ansi_delta_plans_are_exact() {
    let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let mut config = ArunConfig::default();
    config.phonetic.show_preview_window = false;

    let mut h = PipelineHarness::new(
        PhoneticSession::new(PhoneticOptions::default()),
        LayoutEngine::new(probhat, LayoutStyle::Modern),
        typing_status(
            InputMethodMode::Phonetic,
            TypingPreviewMode::LiveInline,
            OutputEncoding::Unicode,
        ),
        config,
    );

    // LiveInline Unicode: "ami" -> "আমি" with popup visible: false
    for vk in [0x41u32, 0x4D, 0x49] {
        let actions = h.dispatch(&key_down(vk));
        assert!(actions
            .iter()
            .any(|a| matches!(a, ImeOutputAction::CandidatesChanged(p) if !p.visible)));
    }
    assert_eq!(h.screen_text(), "আমি");
    assert!(!h.filter.preview_visible());

    // Reset for BijoyAnsi live delta test: type "ami" -> unicode_to_bijoy("আমি")
    let _ = h
        .ime
        .process_dismiss_candidate(&mut h.phonetic, &mut h.layout, &h.status);
    h.filter.set_composing(false, false);
    h.screen_utf16.clear();
    h.status.output_encoding = OutputEncoding::BijoyAnsi;

    for vk in [0x41u32, 0x4D, 0x49] {
        h.dispatch(&key_down(vk));
    }
    assert_eq!(h.screen_text(), unicode_to_bijoy("আমি"));

    // Backspace from "আমি" -> "আম": verify VK_BACK count matches Bijoy delta backspaces.
    let back_actions = h.dispatch(&key_down(0x08));
    assert_eq!(h.screen_text(), unicode_to_bijoy("আম"));

    let delta = back_actions
        .iter()
        .find_map(|a| match a {
            ImeOutputAction::ApplyDelta(d) => Some(d),
            _ => None,
        })
        .expect("expected ApplyDelta on backspace");
    let plan = build_delta_plan(delta);
    let vk_back_down_count = plan
        .iter()
        .filter(|ev| {
            matches!(
                ev,
                InjectedEvent::VirtualKey {
                    vk: 0x08,
                    key_up: false,
                    extra_info: ARUN_INJECTED_TAG
                }
            )
        })
        .count();
    assert_eq!(vk_back_down_count, delta.backspaces);
}

#[test]
fn fixed_layout_probhat_modern_and_old_style_drive_ime_and_sendinput_plans() {
    let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let fixed_status = typing_status(
        InputMethodMode::FixedLayout {
            id: "probhat".into(),
        },
        TypingPreviewMode::ClassicPreview,
        OutputEncoding::Unicode,
    );

    // 1. Modern Probhat: 'k' ('ক') + 'i' ('ি') -> "কি"
    let mut modern = PipelineHarness::new(
        PhoneticSession::new(PhoneticOptions::default()),
        LayoutEngine::new(probhat.clone(), LayoutStyle::Modern),
        fixed_status.clone(),
        ArunConfig::default(),
    );
    for vk in [0x4Bu32, 0x49] {
        modern.dispatch(&key_down(vk));
    }
    assert_eq!(modern.screen_text(), "কি");

    // 2. OldStyle Probhat: 'i' ('ি') + 'k' ('ক') -> "কি" (pre-base kar reordered cleanly via delta)
    let mut old_style = PipelineHarness::new(
        PhoneticSession::new(PhoneticOptions::default()),
        LayoutEngine::new(probhat, LayoutStyle::OldStyle),
        fixed_status,
        ArunConfig::default(),
    );
    for vk in [0x49u32, 0x4B] {
        old_style.dispatch(&key_down(vk));
    }
    assert_eq!(old_style.screen_text(), "কি");
}

#[test]
fn real_database_and_autodict_flow_through_ime_composition_and_delta_plan() {
    let dict = shared_dictionary();
    let autodict = shared_autocorrect();
    let search_engine = PhoneticSearchEngine::new(dict);

    let mut phonetic = PhoneticSession::with_dictionaries(
        PhoneticOptions::default(),
        autodict,
        Default::default(),
    );
    phonetic.set_suggestion_provider(Some(Box::new(search_engine)));

    let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let mut h = PipelineHarness::new(
        phonetic,
        LayoutEngine::new(probhat, LayoutStyle::Modern),
        typing_status(
            InputMethodMode::Phonetic,
            TypingPreviewMode::ClassicPreview,
            OutputEncoding::Unicode,
        ),
        ArunConfig::default(),
    );

    // Type "bangladesh" (b a n g l a d e s h)
    for vk in [
        0x42u32, 0x41, 0x4E, 0x47, 0x4C, 0x41, 0x44, 0x45, 0x53, 0x48,
    ] {
        h.dispatch(&key_down(vk));
    }

    assert_eq!(h.screen_text(), "বাংলাদেশ");
    let popup = h.ime.snapshot_popup(&h.phonetic, &h.status);
    assert!(popup.visible);
    assert!(
        popup.candidates.len() > 1,
        "expected dictionary/phonetic candidates for 'bangladesh'"
    );
    assert!(popup.candidates.iter().any(|c| c.text == "বাংলাদেশ"
        && matches!(
            c.source,
            CandidateSource::Dictionary | CandidateSource::Phonetic | CandidateSource::AutoCorrect
        )));
}

#[test]
fn caret_position_clamps_across_multi_monitor_and_high_dpi_bounds() {
    // 100% DPI (96): 340x280 physical on primary 1920x1040 monitor
    let primary = CaretPosition {
        x: 1850,
        y: 950,
        height: 20,
        monitor_work_area: Some((0, 0, 1920, 1040)),
    };
    // 950 + 280 = 1230 > 1040 -> flips above caret: 950 - 20 - 280 = 650; x clamps to 1920 - 340 = 1580
    assert_eq!(
        primary.clamp_logical_to_work_area(340, 280, 96),
        (1580, 650)
    );

    // 150% DPI (144): logical 340x280 -> physical 510x420 on negative-X secondary monitor
    let left_hidpi = CaretPosition {
        x: -300,
        y: 200,
        height: 28,
        monitor_work_area: Some((-1920, 0, 0, 1040)),
    };
    // max_x = 0 - 510 = -510; y = 200 + 420 = 620 <= 1040
    assert_eq!(
        left_hidpi.clamp_logical_to_work_area(340, 280, 144),
        (-510, 200)
    );

    // 200% DPI (192): logical 340x280 -> physical 680x560 on top-right monitor
    let right_uhd = CaretPosition {
        x: 3700,
        y: 1900,
        height: 40,
        monitor_work_area: Some((1920, 0, 3840, 2080)),
    };
    // max_x = 3840 - 680 = 3160; y = 1900 + 560 > 2080 -> flips above: 1900 - 40 - 560 = 1300
    assert_eq!(
        right_uhd.clamp_logical_to_work_area(340, 280, 192),
        (3160, 1300)
    );
}

#[cfg(windows)]
#[test]
#[ignore = "live Windows interactive desktop verification"]
fn live_windows_hook_install_shutdown_and_caret_probe() {
    use std::sync::{mpsc, Arc};

    use arun_hook::caret::{
        foreground_app_info, foreground_window_hwnd, resolve_caret_and_work_area,
    };
    use arun_hook::{HookError, WindowsHookHandle};

    // 1. Install WH_KEYBOARD_LL + WH_MOUSE_LL + SetWinEventHook, verify AlreadyRunning guard,
    //    then shut down cleanly and verify re-install + RAII Drop works without leaked hooks.
    let filter = Arc::new(HookFilterState::new(true, true, true));
    let (tx, _rx) = mpsc::channel();
    let handle = WindowsHookHandle::install(Arc::clone(&filter), tx.clone())
        .expect("WindowsHookHandle::install should succeed on interactive desktop");

    assert!(matches!(
        WindowsHookHandle::install(Arc::clone(&filter), tx),
        Err(HookError::AlreadyRunning)
    ));
    handle.shutdown();
    drop(handle);

    let (tx2, _rx2) = mpsc::channel();
    let handle2 = WindowsHookHandle::install(filter, tx2)
        .expect("WindowsHookHandle::install should succeed after clean shutdown");
    drop(handle2); // RAII Drop shutdown

    // 2. Inspect target HWND (ARUN_TEST_HWND if provided, else current foreground window).
    let target_hwnd = std::env::var("ARUN_TEST_HWND")
        .ok()
        .and_then(|v| v.parse::<isize>().ok())
        .unwrap_or_else(foreground_window_hwnd);
    assert_ne!(target_hwnd, 0, "expected non-zero target HWND");

    let app_info = foreground_app_info(target_hwnd);
    let caret_res = resolve_caret_and_work_area(target_hwnd);
    println!("LIVE_APP_INFO={app_info:?}");
    println!("LIVE_CARET_RES={caret_res:?}");

    assert!(app_info.process_name.is_some());
    assert!(caret_res.dpi >= 96);
    assert!(caret_res.fallback_rect.is_some());
}
