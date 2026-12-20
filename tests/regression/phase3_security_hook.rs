//! Phase 3 security, anti-recursion, focus-safety, privacy, and injector regression tests.

use std::path::PathBuf;

use arun_core::{
    ArunConfig, InputMethodMode, OutputEncoding, TextEditDelta, TypingLanguage, TypingPreviewMode,
    VoiceState,
};
use arun_desktop_lib::ime_worker::{ImeCompositionState, ImeOutputAction};
use arun_desktop_lib::state::TypingStatus;
use arun_hook::{
    build_delta_plan, build_virtual_key_tap, HookFilterOutcome, HookFilterState, InjectedEvent,
    KeyEvent, ARUN_INJECTED_TAG,
};
use arun_layouts::{load_builtin, BuiltInLayout, LayoutEngine, LayoutStyle};
use arun_phonetic::{AutoCorrectDict, PersonalDictionary, PhoneticOptions, PhoneticSession};
use arun_predict::{LearningStore, NextWordPredictor};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn collect_rs_files(dir: PathBuf, out: &mut Vec<PathBuf>) {
    let mut stack = vec![dir];
    while let Some(cur) = stack.pop() {
        for entry in std::fs::read_dir(&cur).expect("read directory") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }
}

#[test]
fn static_source_invariants_hold_for_phase3_hook_and_desktop() {
    let root = workspace_root();
    let mut rs_files = Vec::new();
    collect_rs_files(root.join("crates").join("arun-hook"), &mut rs_files);
    collect_rs_files(
        root.join("apps")
            .join("arun-desktop")
            .join("src-tauri")
            .join("src"),
        &mut rs_files,
    );

    assert!(!rs_files.is_empty());

    for path in &rs_files {
        let text = std::fs::read_to_string(path).expect("read rs file");
        assert!(
            !text.contains("LowLevelHooksTimeout"),
            "forbidden LowLevelHooksTimeout in {}",
            path.display()
        );
        assert!(
            !text.contains("OutputDebugString"),
            "forbidden OutputDebugString in {}",
            path.display()
        );
        assert!(
            !text.contains("VK_NONAME"),
            "forbidden VK_NONAME in {}",
            path.display()
        );
        assert!(
            !text.contains("Sleep("),
            "forbidden Win32 Sleep() in {}",
            path.display()
        );

        let mut in_tests = false;
        for (ln, line) in text.lines().enumerate() {
            if line.contains("#[cfg(test)]") {
                in_tests = true;
            }
            if !in_tests && !line.trim_start().starts_with("//") {
                assert!(
                    !line.contains("todo!(") && !line.contains("unimplemented!("),
                    "placeholder macro at {}:{}",
                    path.display(),
                    ln + 1
                );
            }
        }
    }

    // Verify WH_KEYBOARD_LL / WH_MOUSE_LL callback invariants in windows_hook.rs.
    let windows_hook_src = std::fs::read_to_string(
        root.join("crates")
            .join("arun-hook")
            .join("src")
            .join("windows_hook.rs"),
    )
    .expect("read windows_hook.rs");
    let non_comment_hook_src: String = windows_hook_src
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(non_comment_hook_src.contains("LLKHF_INJECTED"));
    assert!(non_comment_hook_src.contains("ARUN_INJECTED_TAG"));
    assert!(!non_comment_hook_src.contains("SendInput"));
    assert!(!non_comment_hook_src.contains("CoCreateInstance"));
    assert!(!non_comment_hook_src.contains("Regex"));

    let kb_proc_body = non_comment_hook_src
        .split("unsafe extern \"system\" fn low_level_keyboard_proc")
        .nth(1)
        .and_then(|s| {
            s.split("unsafe extern \"system\" fn low_level_mouse_proc")
                .next()
        })
        .expect("low_level_keyboard_proc must exist");
    assert!(!kb_proc_body.contains("Mutex"));
    assert!(!kb_proc_body.contains("RwLock"));

    // Verify non-activating overlay styles & WM_MOUSEACTIVATE in window.rs.
    let window_src = std::fs::read_to_string(
        root.join("crates")
            .join("arun-hook")
            .join("src")
            .join("window.rs"),
    )
    .expect("read window.rs");
    assert!(window_src.contains("WS_EX_NOACTIVATE"));
    assert!(window_src.contains("WS_EX_TOOLWINDOW"));
    assert!(window_src.contains("WS_EX_TOPMOST"));
    assert!(window_src.contains("WM_MOUSEACTIVATE"));
    assert!(window_src.contains("MA_NOACTIVATE"));

    // Verify CandidatePopup.tsx prevents mouse focus steal & index.css avoids backdrop-filter blur.
    let popup_tsx = std::fs::read_to_string(
        root.join("apps")
            .join("arun-desktop")
            .join("src")
            .join("components")
            .join("CandidatePopup.tsx"),
    )
    .expect("read CandidatePopup.tsx");
    assert!(popup_tsx.contains("onMouseDown={(event) => event.preventDefault()}"));

    let index_css = std::fs::read_to_string(
        root.join("apps")
            .join("arun-desktop")
            .join("src")
            .join("styles")
            .join("index.css"),
    )
    .expect("read index.css");
    let candidate_surface_block = index_css
        .split(".arun-candidate-surface")
        .nth(1)
        .and_then(|s| s.split('}').next())
        .expect(".arun-candidate-surface CSS block must exist");
    assert!(
        !candidate_surface_block.contains("backdrop-filter"),
        "candidate popup surface must not use backdrop-filter blur"
    );

    // Verify tauri.conf.json marks candidate window non-focusable.
    let tauri_conf = std::fs::read_to_string(
        root.join("apps")
            .join("arun-desktop")
            .join("src-tauri")
            .join("tauri.conf.json"),
    )
    .expect("read tauri.conf.json");
    assert!(tauri_conf.contains("\"label\": \"candidate\""));
    assert!(tauri_conf.contains("\"focusable\": false"));
}

#[test]
fn hook_filter_enforces_anti_recursion_and_shortcut_isolation() {
    let filter = HookFilterState::new(true, true, true);

    // 1. Anti-recursion: LLKHF_INJECTED, ARUN_INJECTED_TAG, VK_PACKET (0xE7), ghost VK_NUMLOCK (0x90)
    for ev in [
        KeyEvent {
            vk_code: 0x41,
            key_down: true,
            injected: true,
            ..KeyEvent::default()
        },
        KeyEvent {
            vk_code: 0x41,
            key_down: true,
            extra_info: ARUN_INJECTED_TAG,
            ..KeyEvent::default()
        },
        KeyEvent {
            vk_code: 0xE7, // VK_PACKET
            key_down: true,
            ..KeyEvent::default()
        },
        KeyEvent {
            vk_code: 0x90, // VK_NUMLOCK
            key_down: true,
            ..KeyEvent::default()
        },
    ] {
        assert_eq!(filter.evaluate_key(&ev), HookFilterOutcome::PassThrough);
    }

    // 2. OS & app shortcuts: Ctrl+C, Alt+F4, Win+R must always PassThrough.
    let ctrl_c = KeyEvent {
        vk_code: 0x43,
        ctrl: true,
        key_down: true,
        ..KeyEvent::default()
    };
    assert_eq!(filter.evaluate_key(&ctrl_c), HookFilterOutcome::PassThrough);

    let alt_f4 = KeyEvent {
        vk_code: 0x73,
        alt: true,
        key_down: true,
        ..KeyEvent::default()
    };
    assert_eq!(filter.evaluate_key(&alt_f4), HookFilterOutcome::PassThrough);

    let win_r = KeyEvent {
        vk_code: 0x52,
        win: true,
        key_down: true,
        ..KeyEvent::default()
    };
    assert_eq!(filter.evaluate_key(&win_r), HookFilterOutcome::PassThrough);

    // 3. AltGr (Right Alt / Ctrl+Alt+AltGr) is allowed for Bangla fixed layouts.
    let altgr_k = KeyEvent {
        vk_code: 0x4B,
        ctrl: true,
        alt: true,
        alt_gr: true,
        key_down: true,
        ..KeyEvent::default()
    };
    assert_eq!(
        filter.evaluate_key(&altgr_k),
        HookFilterOutcome::SwallowAndDispatchKey
    );
    filter.decrement_pending_keys();
    assert_eq!(
        filter.evaluate_key(&KeyEvent {
            key_down: false,
            ..altgr_k
        }),
        HookFilterOutcome::SwallowOnly
    );
}

#[test]
fn privacy_suppression_blocks_learning_and_candidate_saving_on_password_and_excluded_apps() {
    let mut config = ArunConfig::default();
    config.prediction.learn_locally = true;
    config.phonetic.save_candidates = true;
    config.prediction.excluded_apps = vec!["keepass.exe".into()];

    let status = TypingStatus {
        language: TypingLanguage::Bangla,
        input_mode: InputMethodMode::Phonetic,
        preview_mode: TypingPreviewMode::ClassicPreview,
        output_encoding: OutputEncoding::Unicode,
        voice_state: VoiceState::Idle,
    };

    let mut ime = ImeCompositionState::default();
    let mut phonetic = PhoneticSession::with_dictionaries(
        PhoneticOptions {
            save_candidates: true,
            ..PhoneticOptions::default()
        },
        AutoCorrectDict::default(),
        PersonalDictionary::new(),
    );
    let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let mut layout = LayoutEngine::new(probhat, LayoutStyle::Modern);
    let learning = LearningStore::open_in_memory().expect("open learning store");
    let mut predictor = NextWordPredictor::new();

    // Case 1: Password field inside an otherwise allowed app (notepad.exe)
    ime.is_password_field = true;
    ime.target_process = Some("notepad.exe".into());

    for vk in [0x41u32, 0x4D, 0x49] {
        let _ = ime.process_key(
            &KeyEvent {
                vk_code: vk,
                key_down: true,
                ..KeyEvent::default()
            },
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &config,
            &mut predictor,
        );
    }
    if ime.candidates.len() > 1 {
        let _ =
            ime.process_select_candidate(1, &mut phonetic, &learning, &status, &config, &predictor);
    }
    let _ = ime.process_key(
        &KeyEvent {
            vk_code: 0x20,
            key_down: true,
            ..KeyEvent::default()
        },
        &mut phonetic,
        &mut layout,
        &learning,
        &status,
        &config,
        &mut predictor,
    );

    assert_eq!(learning.word_frequency("আমি").unwrap(), 0);
    assert!(
        phonetic.candidate_pref("ami").is_none(),
        "password field must not persist candidate selection"
    );

    // Case 2: Non-password field inside an excluded app (KeePass.EXE)
    ime.is_password_field = false;
    ime.target_process = Some("KeePass.EXE".into());

    for vk in [0x41u32, 0x4D, 0x49] {
        let _ = ime.process_key(
            &KeyEvent {
                vk_code: vk,
                key_down: true,
                ..KeyEvent::default()
            },
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &config,
            &mut predictor,
        );
    }
    if ime.candidates.len() > 1 {
        let _ =
            ime.process_select_candidate(1, &mut phonetic, &learning, &status, &config, &predictor);
    }
    let _ = ime.process_key(
        &KeyEvent {
            vk_code: 0x20,
            key_down: true,
            ..KeyEvent::default()
        },
        &mut phonetic,
        &mut layout,
        &learning,
        &status,
        &config,
        &mut predictor,
    );

    assert_eq!(learning.word_frequency("আমি").unwrap(), 0);
    assert!(
        phonetic.candidate_pref("ami").is_none(),
        "excluded app must not persist candidate selection"
    );
}

#[test]
fn injector_and_ime_handle_extended_navigation_keys_and_utf16_surrogate_pairs() {
    // Extended VKs: VK_LEFT (0x25), VK_RIGHT (0x27), VK_HOME (0x24), VK_END (0x23), VK_DELETE (0x2E)
    for vk in [0x25u16, 0x27, 0x24, 0x23, 0x2E] {
        let tap = build_virtual_key_tap(vk);
        assert_eq!(
            tap,
            [
                InjectedEvent::VirtualKey {
                    vk,
                    key_up: false,
                    extra_info: ARUN_INJECTED_TAG,
                },
                InjectedEvent::VirtualKey {
                    vk,
                    key_up: true,
                    extra_info: ARUN_INJECTED_TAG,
                },
            ]
        );
    }

    // Verify ImeCompositionState commits active phonetic word and emits extended VK cleanly.
    let mut ime = ImeCompositionState::default();
    let mut phonetic = PhoneticSession::new(PhoneticOptions::default());
    let probhat = load_builtin(BuiltInLayout::Probhat).expect("load probhat");
    let mut layout = LayoutEngine::new(probhat, LayoutStyle::Modern);
    let learning = LearningStore::open_in_memory().expect("open learning store");
    let mut predictor = NextWordPredictor::new();
    let config = ArunConfig::default();
    let status = TypingStatus {
        language: TypingLanguage::Bangla,
        input_mode: InputMethodMode::Phonetic,
        preview_mode: TypingPreviewMode::ClassicPreview,
        output_encoding: OutputEncoding::Unicode,
        voice_state: VoiceState::Idle,
    };

    for nav_vk in [0x25u32, 0x27, 0x24, 0x23, 0x2E] {
        let _ = ime.process_key(
            &KeyEvent {
                vk_code: 0x41,
                key_down: true,
                ..KeyEvent::default()
            },
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &config,
            &mut predictor,
        );
        let actions = ime.process_key(
            &KeyEvent {
                vk_code: nav_vk,
                key_down: true,
                ..KeyEvent::default()
            },
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &config,
            &mut predictor,
        );
        assert!(matches!(
            actions.as_slice(),
            [
                ImeOutputAction::SendVirtualKey(vk),
                ImeOutputAction::CandidatesChanged(p)
            ] if *vk == nav_vk as u16 && !p.visible
        ));
    }

    // UTF-16 surrogate pairs (e.g. U+1F600 '😀') + Bangla BMP char 'আ'
    let plan = build_delta_plan(&TextEditDelta {
        backspaces: 1,
        insert: "আ😀".into(),
    });
    assert_eq!(plan.len(), 8);
    assert!(plan.iter().all(|ev| match *ev {
        InjectedEvent::VirtualKey { extra_info, .. }
        | InjectedEvent::UnicodeUnit { extra_info, .. } => extra_info == ARUN_INJECTED_TAG,
    }));
    assert_eq!(
        plan[4],
        InjectedEvent::UnicodeUnit {
            code_unit: 0xD83D,
            key_up: false,
            extra_info: ARUN_INJECTED_TAG,
        }
    );
    assert_eq!(
        plan[6],
        InjectedEvent::UnicodeUnit {
            code_unit: 0xDE00,
            key_up: false,
            extra_info: ARUN_INJECTED_TAG,
        }
    );
}
