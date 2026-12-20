//! Windows keyboard/mouse hook, caret tracking, and batched Unicode `SendInput` foundation for অরুণ : ARUN.

pub mod controller;
pub mod error;
#[cfg(windows)]
pub mod platform;
pub mod types;

pub use controller::HookController;
pub use error::HookError;
#[cfg(windows)]
pub use platform::monitor_work_area_for_point;
pub use types::{CaretPosition, HookConfig, HookDecision, KeyEvent, ARUN_INJECTED_TAG};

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
}
