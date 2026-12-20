//! Platform-neutral hook configuration, key events, decisions, and caret geometry.

use arun_core::{OutputEncoding, TextEditDelta, TypingLanguage, TypingPreviewMode};
use serde::{Deserialize, Serialize};

/// Magic `dwExtraInfo` tag stamped on all `SendInput` events synthesized by ARUN (`"ARUN"`).
pub const ARUN_INJECTED_TAG: usize = 0x4152_554E;

/// Runtime configuration controlling keyboard interception and output formatting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookConfig {
    /// Active typing language (`Bangla` or `English`).
    pub typing_language: TypingLanguage,
    /// Preview presentation mode (`ClassicPreview` or `LiveInline`).
    pub preview_mode: TypingPreviewMode,
    /// Committed character encoding (`Unicode` or `BijoyAnsi`).
    pub output_encoding: OutputEncoding,
    /// Master switch enabling keyboard hook interception.
    pub intercept_enabled: bool,
}

impl Default for HookConfig {
    fn default() -> Self {
        Self {
            typing_language: TypingLanguage::Bangla,
            preview_mode: TypingPreviewMode::ClassicPreview,
            output_encoding: OutputEncoding::Unicode,
            intercept_enabled: true,
        }
    }
}

/// Platform-neutral representation of a low-level keyboard event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct KeyEvent {
    /// Virtual-key code (e.g., Windows `VK_*`).
    pub vk_code: u32,
    /// Hardware scan code.
    pub scan_code: u32,
    /// Physical `Shift` key is currently pressed.
    pub shift: bool,
    /// `Control` key is currently pressed.
    pub ctrl: bool,
    /// `Alt` (`Menu`) key is currently pressed.
    pub alt: bool,
    /// `AltGr` (`Right Alt` or `Left Ctrl + Left Alt`) is currently active.
    pub alt_gr: bool,
    /// `Windows` (`LWin` or `RWin`) key is currently pressed.
    pub win: bool,
    /// `CapsLock` toggle state is currently active.
    pub caps_lock: bool,
    /// `true` on key press (`WM_KEYDOWN`/`WM_SYSKEYDOWN`), `false` on release.
    pub key_down: bool,
    /// `true` if `LLKHF_INJECTED` (or equivalent injected flag) is set.
    pub injected: bool,
    /// Platform-supplied extra payload (`KBDLLHOOKSTRUCT::dwExtraInfo` on Windows).
    pub extra_info: usize,
}

impl KeyEvent {
    /// Returns the effective shift state for alphabetic keys (`shift ^ caps_lock`).
    pub fn logical_shift(&self) -> bool {
        self.shift ^ self.caps_lock
    }
}

/// Decision returned by hook evaluation for a single [`KeyEvent`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HookDecision {
    /// Forward the key unmodified to the target application.
    PassThrough,
    /// Swallow the key without injecting replacement characters.
    Block,
    /// Swallow the key and apply an incremental [`TextEditDelta`].
    ApplyDelta(TextEditDelta),
}

/// Screen-space caret position and optional monitor work-area bounds (`left, top, right, bottom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CaretPosition {
    /// Caret X coordinate in physical screen pixels.
    pub x: i32,
    /// Caret Y coordinate (typically bottom of caret) in physical screen pixels.
    pub y: i32,
    /// Caret line height in physical pixels.
    pub height: i32,
    /// Optional monitor work area `(left, top, right, bottom)` excluding taskbar.
    pub monitor_work_area: Option<(i32, i32, i32, i32)>,
}

impl CaretPosition {
    /// Clamps a popup of size `(popup_width, popup_height)` inside `monitor_work_area` when present.
    pub fn clamp_to_work_area(&self, popup_width: i32, popup_height: i32) -> (i32, i32) {
        let Some((left, top, right, bottom)) = self.monitor_work_area else {
            return (self.x, self.y);
        };

        let max_x = (right - popup_width).max(left);
        let max_y = (bottom - popup_height).max(top);

        let clamped_x = self.x.clamp(left, max_x);
        let clamped_y = if self.y + popup_height > bottom {
            (self.y - self.height - popup_height).clamp(top, max_y)
        } else {
            self.y.clamp(top, max_y)
        };

        (clamped_x, clamped_y)
    }
}
