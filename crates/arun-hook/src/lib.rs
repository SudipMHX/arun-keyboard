//! Windows keyboard/mouse hook, caret tracking, and batched Unicode `SendInput` foundation for অরুণ : ARUN.

#[cfg(windows)]
pub mod caret;
pub mod controller;
pub mod error;
pub mod injector;
#[cfg(windows)]
pub mod platform;
pub mod types;
#[cfg(windows)]
pub mod window;
#[cfg(windows)]
pub mod windows_hook;

pub use controller::HookController;
pub use error::HookError;
pub use injector::{build_delta_plan, build_text_plan, build_virtual_key_tap, InjectedEvent};
#[cfg(windows)]
pub use platform::monitor_work_area_for_point;
pub use types::{
    CaretPosition, CaretResolution, ForegroundAppInfo, HookConfig, HookDecision, HookInputEvent,
    HotkeyAction, HotkeyBinding, HotkeySet, KeyEvent, MouseButtonKind, ARUN_INJECTED_TAG,
};
#[cfg(windows)]
pub use windows_hook::{HookFilterOutcome, HookFilterState, WindowsHookHandle};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-hook"
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use arun_core::{OutputEncoding, TextEditDelta, TypingLanguage, TypingPreviewMode};

    use super::*;

    #[test]
    fn anti_recursion_detects_injected_flag_and_arun_tag() {
        let controller = HookController::default();

        let normal = KeyEvent {
            vk_code: 0x41,
            key_down: true,
            ..KeyEvent::default()
        };
        assert!(!controller.should_ignore_injected(&normal));

        let injected_flag = KeyEvent {
            injected: true,
            ..normal
        };
        assert!(controller.should_ignore_injected(&injected_flag));
        assert_eq!(
            controller.preflight_key(&injected_flag),
            Some(HookDecision::PassThrough)
        );

        let tagged_only = KeyEvent {
            extra_info: ARUN_INJECTED_TAG,
            ..normal
        };
        assert!(controller.should_ignore_injected(&tagged_only));
        assert_eq!(
            controller.preflight_key(&tagged_only),
            Some(HookDecision::PassThrough)
        );
    }

    #[test]
    fn shortcut_chords_preserve_ctrl_win_and_left_alt_while_allowing_altgr_and_shift() {
        let controller = HookController::default();

        let ctrl_c = KeyEvent {
            vk_code: 0x43,
            ctrl: true,
            key_down: true,
            ..KeyEvent::default()
        };
        assert!(controller.is_shortcut_chord(&ctrl_c));
        assert_eq!(
            controller.preflight_key(&ctrl_c),
            Some(HookDecision::PassThrough)
        );

        let alt_f4 = KeyEvent {
            vk_code: 0x73,
            alt: true,
            key_down: true,
            ..KeyEvent::default()
        };
        assert!(controller.is_shortcut_chord(&alt_f4));

        let win_r = KeyEvent {
            vk_code: 0x52,
            win: true,
            key_down: true,
            ..KeyEvent::default()
        };
        assert!(controller.is_shortcut_chord(&win_r));

        let win_altgr = KeyEvent {
            win: true,
            alt_gr: true,
            ..win_r
        };
        assert!(controller.is_shortcut_chord(&win_altgr));

        let altgr_key = KeyEvent {
            vk_code: 0x4B,
            ctrl: true,
            alt: true,
            alt_gr: true,
            key_down: true,
            ..KeyEvent::default()
        };
        assert!(!controller.is_shortcut_chord(&altgr_key));
        assert_eq!(controller.preflight_key(&altgr_key), None);

        let shift_a = KeyEvent {
            vk_code: 0x41,
            shift: true,
            key_down: true,
            ..KeyEvent::default()
        };
        assert!(!controller.is_shortcut_chord(&shift_a));
        assert_eq!(controller.preflight_key(&shift_a), None);
    }

    #[test]
    fn drop_guard_clears_atomic_running_state() {
        let controller = HookController::new(HookConfig {
            typing_language: TypingLanguage::Bangla,
            preview_mode: TypingPreviewMode::ClassicPreview,
            output_encoding: OutputEncoding::Unicode,
            intercept_enabled: true,
        });
        let flag = controller.running_flag();

        assert!(!controller.is_running());
        controller.start().unwrap();
        assert!(controller.is_running());
        assert_eq!(controller.start(), Err(HookError::AlreadyRunning));

        drop(controller);
        assert!(!flag.load(Ordering::SeqCst));
    }

    #[test]
    fn intercept_disabled_passes_through_and_caret_clamps_to_work_area() {
        let controller = HookController::new(HookConfig {
            intercept_enabled: false,
            ..HookConfig::default()
        });
        let key = KeyEvent {
            vk_code: 0x41,
            key_down: true,
            ..KeyEvent::default()
        };
        assert_eq!(
            controller.preflight_key(&key),
            Some(HookDecision::PassThrough)
        );

        let delta = TextEditDelta {
            backspaces: 1,
            insert: "আ".into(),
        };
        let decision = HookDecision::ApplyDelta(delta.clone());
        assert_eq!(decision, HookDecision::ApplyDelta(delta));

        let caret = CaretPosition {
            x: 1890,
            y: 1050,
            height: 20,
            monitor_work_area: Some((0, 0, 1920, 1040)),
        };
        assert_eq!(caret.clamp_to_work_area(240, 180), (1680, 850));

        #[cfg(windows)]
        {
            let area = monitor_work_area_for_point(0, 0).expect("primary monitor work area");
            assert!(area.2 > area.0);
            assert!(area.3 > area.1);
        }
    }

    #[test]
    fn injector_plan_tags_all_events_and_handles_utf16_surrogate_pairs() {
        let delta = TextEditDelta {
            backspaces: 2,
            insert: "আ😀".into(),
        };
        let plan = build_delta_plan(&delta);
        // 2 backspaces (4 events) + 'আ' (2 events) + '😀' surrogate pair (4 events) = 10 events
        assert_eq!(plan.len(), 10);

        for ev in &plan {
            match *ev {
                InjectedEvent::VirtualKey { extra_info, .. }
                | InjectedEvent::UnicodeUnit { extra_info, .. } => {
                    assert_eq!(extra_info, ARUN_INJECTED_TAG);
                }
            }
        }

        assert_eq!(
            plan[0],
            InjectedEvent::VirtualKey {
                vk: 0x08,
                key_up: false,
                extra_info: ARUN_INJECTED_TAG,
            }
        );
        assert_eq!(
            plan[4],
            InjectedEvent::UnicodeUnit {
                code_unit: 'আ' as u16,
                key_up: false,
                extra_info: ARUN_INJECTED_TAG,
            }
        );
        // '😀' (U+1F600) encodes to UTF-16 [0xD83D, 0xDE00]
        assert_eq!(
            plan[6],
            InjectedEvent::UnicodeUnit {
                code_unit: 0xD83D,
                key_up: false,
                extra_info: ARUN_INJECTED_TAG,
            }
        );
        assert_eq!(
            plan[8],
            InjectedEvent::UnicodeUnit {
                code_unit: 0xDE00,
                key_up: false,
                extra_info: ARUN_INJECTED_TAG,
            }
        );

        let tap = build_virtual_key_tap(0x20);
        assert_eq!(
            tap,
            [
                InjectedEvent::VirtualKey {
                    vk: 0x20,
                    key_up: false,
                    extra_info: ARUN_INJECTED_TAG,
                },
                InjectedEvent::VirtualKey {
                    vk: 0x20,
                    key_up: true,
                    extra_info: ARUN_INJECTED_TAG,
                },
            ]
        );
    }

    #[test]
    fn caret_dpi_scaling_and_mixed_monitor_clamping() {
        assert!((CaretPosition::scale_factor_for_dpi(96) - 1.0).abs() < f64::EPSILON);
        assert!((CaretPosition::scale_factor_for_dpi(144) - 1.5).abs() < f64::EPSILON);
        assert!((CaretPosition::scale_factor_for_dpi(0) - 1.0).abs() < f64::EPSILON);

        assert_eq!(
            CaretPosition::logical_size_to_physical(340, 280, 144),
            (510, 420)
        );

        // Secondary left monitor with negative X coordinates at 150% DPI (144)
        let caret = CaretPosition {
            x: -200,
            y: 950,
            height: 30,
            monitor_work_area: Some((-1920, 0, 0, 1040)),
        };
        // Scaled popup is 510x420 -> x=-200 overflows right edge 0 (max_x=-510);
        // y=950 + 420 > 1040 so flips above caret: 950 - 30 - 420 = 500.
        assert_eq!(caret.clamp_logical_to_work_area(340, 280, 144), (-510, 500));
    }

    #[test]
    fn hotkey_parsing_packing_and_matching() {
        let f12 = HotkeyBinding::parse("F12").expect("F12");
        assert_eq!(
            f12,
            HotkeyBinding {
                vk_code: 0x7B,
                ctrl: false,
                shift: false,
                alt: false,
                win: false,
            }
        );

        let shift_f12 = HotkeyBinding::parse("Shift+F12").expect("Shift+F12");
        assert!(shift_f12.shift);
        assert_eq!(shift_f12.vk_code, 0x7B);

        let ctrl_shift_v = HotkeyBinding::parse(" ctrl + shift + v ").expect("Ctrl+Shift+V");
        assert!(ctrl_shift_v.ctrl && ctrl_shift_v.shift && !ctrl_shift_v.alt && !ctrl_shift_v.win);
        assert_eq!(ctrl_shift_v.vk_code, 0x56);

        let packed = ctrl_shift_v.to_packed_u64();
        assert_eq!(HotkeyBinding::from_packed_u64(packed), Some(ctrl_shift_v));
        assert_eq!(HotkeyBinding::from_packed_u64(0), None);
        assert_eq!(HotkeyBinding::parse(""), None);
        assert_eq!(HotkeyBinding::parse("Ctrl+"), None);

        let matching_event = KeyEvent {
            vk_code: 0x56,
            ctrl: true,
            shift: true,
            key_down: true,
            ..KeyEvent::default()
        };
        assert!(ctrl_shift_v.matches(&matching_event));
        assert!(!f12.matches(&matching_event));
    }

    #[cfg(windows)]
    #[test]
    fn lock_free_hook_filter_enforces_hotkeys_anti_recursion_and_composition_keys() {
        let filter = HookFilterState::new(true, true, true);
        filter.set_hotkeys(&HotkeySet {
            toggle_language: HotkeyBinding::parse("F12"),
            toggle_output_encoding: HotkeyBinding::parse("Shift+F12"),
            voice_typing: HotkeyBinding::parse("Ctrl+Shift+V"),
            on_screen_keyboard: HotkeyBinding::parse("Ctrl+Shift+K"),
        });

        // Injected & ARUN-tagged events always pass through.
        assert_eq!(
            filter.evaluate_key(&KeyEvent {
                vk_code: 0x41,
                key_down: true,
                injected: true,
                ..KeyEvent::default()
            }),
            HookFilterOutcome::PassThrough
        );
        assert_eq!(
            filter.evaluate_key(&KeyEvent {
                vk_code: 0x41,
                key_down: true,
                extra_info: ARUN_INJECTED_TAG,
                ..KeyEvent::default()
            }),
            HookFilterOutcome::PassThrough
        );
        // Ghost VK_NUMLOCK (144) & VK_PACKET (0xE7) pass through.
        assert_eq!(
            filter.evaluate_key(&KeyEvent {
                vk_code: 144,
                key_down: true,
                ..KeyEvent::default()
            }),
            HookFilterOutcome::PassThrough
        );

        // Hotkey works even when intercept_enabled == false and swallows matching KeyUp.
        filter.set_intercept_enabled(false);
        assert_eq!(
            filter.evaluate_key(&KeyEvent {
                vk_code: 0x7B,
                key_down: true,
                ..KeyEvent::default()
            }),
            HookFilterOutcome::SwallowHotkey {
                action: HotkeyAction::ToggleLanguage,
                key_down: true,
            }
        );
        assert_eq!(
            filter.evaluate_key(&KeyEvent {
                vk_code: 0x7B,
                key_down: false,
                ..KeyEvent::default()
            }),
            HookFilterOutcome::SwallowHotkey {
                action: HotkeyAction::ToggleLanguage,
                key_down: false,
            }
        );

        // Space/Escape pass through when not composing.
        filter.set_intercept_enabled(true);
        assert_eq!(
            filter.evaluate_key(&KeyEvent {
                vk_code: 0x20,
                key_down: true,
                ..KeyEvent::default()
            }),
            HookFilterOutcome::PassThrough
        );

        // During active composition + preview visible: Space, Backspace, Up, Tab, Escape swallow.
        filter.set_composing(true, true);
        for vk in [0x08u32, 0x26, 0x28, 0x09, 0x1B, 0x20, 0x0D] {
            assert_eq!(
                filter.evaluate_key(&KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..KeyEvent::default()
                }),
                HookFilterOutcome::SwallowAndDispatchKey,
                "expected vk {vk:#x} to swallow while composing"
            );
            assert_eq!(
                filter.evaluate_key(&KeyEvent {
                    vk_code: vk,
                    key_down: false,
                    ..KeyEvent::default()
                }),
                HookFilterOutcome::SwallowOnly
            );
            filter.decrement_pending_keys();
        }
    }

    #[cfg(windows)]
    #[test]
    fn lock_free_hook_filter_prediction_mode_swallows_navigation_and_digits() {
        let filter = HookFilterState::new(true, true, true);
        assert_eq!(filter.prediction_count(), 0);

        // When not composing and prediction_count == 0, nav/commit/dismiss keys pass through.
        for vk in [
            0x26u32, // VK_UP
            0x28,    // VK_DOWN
            0x25,    // VK_LEFT
            0x27,    // VK_RIGHT
            0x09,    // VK_TAB
            0x0D,    // VK_RETURN
            0x1B,    // VK_ESCAPE
            0x08,    // VK_BACK
            0x20,    // VK_SPACE
        ] {
            assert_eq!(
                filter.evaluate_key(&KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..KeyEvent::default()
                }),
                HookFilterOutcome::PassThrough,
                "expected vk {vk:#x} to pass through when prediction_count == 0"
            );
        }

        // Clamped to 0..=5
        filter.set_prediction_count(9);
        assert_eq!(filter.prediction_count(), 5);
        filter.set_prediction_count(3);
        assert_eq!(filter.prediction_count(), 3);

        // When prediction_count > 0 and !composing: nav, Tab, Enter, Esc, Back, Space swallow.
        for vk in [0x26u32, 0x28, 0x25, 0x27, 0x09, 0x0D, 0x1B, 0x08, 0x20] {
            assert_eq!(
                filter.evaluate_key(&KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..KeyEvent::default()
                }),
                HookFilterOutcome::SwallowAndDispatchKey,
                "expected vk {vk:#x} to swallow in prediction mode"
            );
            assert_eq!(
                filter.evaluate_key(&KeyEvent {
                    vk_code: vk,
                    key_down: false,
                    ..KeyEvent::default()
                }),
                HookFilterOutcome::SwallowOnly
            );
            filter.decrement_pending_keys();
        }

        // Unshifted digits '1'..='3' swallow for prediction selection; '4'/'5'/letters also
        // dispatch so the IME worker can transition from prediction to composing.
        for vk in 0x31u32..=0x35 {
            assert_eq!(
                filter.evaluate_key(&KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..KeyEvent::default()
                }),
                HookFilterOutcome::SwallowAndDispatchKey
            );
            assert_eq!(
                filter.evaluate_key(&KeyEvent {
                    vk_code: vk,
                    key_down: false,
                    ..KeyEvent::default()
                }),
                HookFilterOutcome::SwallowOnly
            );
            filter.decrement_pending_keys();
        }

        // Ctrl/Alt/Win shortcuts still pass through even during prediction mode.
        assert_eq!(
            filter.evaluate_key(&KeyEvent {
                vk_code: 0x31,
                ctrl: true,
                key_down: true,
                ..KeyEvent::default()
            }),
            HookFilterOutcome::PassThrough
        );

        // Composing without preview preserves existing composing behavior (arrows/Tab/Esc pass through).
        filter.set_composing(true, false);
        for vk in [0x26u32, 0x28, 0x09, 0x1B] {
            assert_eq!(
                filter.evaluate_key(&KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..KeyEvent::default()
                }),
                HookFilterOutcome::PassThrough
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn overlay_window_helpers_handle_null_hwnd_and_clamp_to_work_area() {
        assert_eq!(window::get_window_rect(0), None);
        assert_eq!(window::window_size(0), None);
        window::move_overlay_by(0, 25, -10);

        // Clamp off-screen top-left and bottom-right coordinates into primary/secondary work area
        assert_eq!(
            window::clamp_overlay_to_work_area(-50, -20, 560, 56, (0, 0, 1920, 1040)),
            (0, 0)
        );
        assert_eq!(
            window::clamp_overlay_to_work_area(1800, 1020, 560, 56, (0, 0, 1920, 1040)),
            (1360, 984)
        );
        // Secondary monitor with negative coordinates
        assert_eq!(
            window::clamp_overlay_to_work_area(-2000, 2000, 560, 56, (-1920, 0, 0, 1040)),
            (-1920, 984)
        );
    }
}
