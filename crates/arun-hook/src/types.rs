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

    /// Returns the DPI scale factor relative to Windows' 96 DPI baseline (`1.0` at 96 DPI).
    pub fn scale_factor_for_dpi(dpi: u32) -> f64 {
        let effective_dpi = if dpi == 0 { 96 } else { dpi };
        effective_dpi as f64 / 96.0
    }

    /// Converts a logical popup size `(logical_width, logical_height)` into physical pixels for `dpi`.
    pub fn logical_size_to_physical(
        logical_width: i32,
        logical_height: i32,
        dpi: u32,
    ) -> (i32, i32) {
        let scale = Self::scale_factor_for_dpi(dpi);
        (
            (logical_width as f64 * scale).round() as i32,
            (logical_height as f64 * scale).round() as i32,
        )
    }

    /// Scales a logical popup size using `dpi` and clamps its origin inside `monitor_work_area`.
    pub fn clamp_logical_to_work_area(
        &self,
        logical_width: i32,
        logical_height: i32,
        dpi: u32,
    ) -> (i32, i32) {
        let (phys_w, phys_h) = Self::logical_size_to_physical(logical_width, logical_height, dpi);
        self.clamp_to_work_area(phys_w, phys_h)
    }
}

/// Result of resolving caret coordinates, fallback window bounds, and monitor DPI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CaretResolution {
    /// Resolved caret position when available from UIA, MSAA, or `GetGUIThreadInfo`.
    pub caret: Option<CaretPosition>,
    /// Fallback foreground window rectangle `(left, top, right, bottom)` in physical pixels.
    pub fallback_rect: Option<(i32, i32, i32, i32)>,
    /// Monitor/window DPI (defaults to `96` when unavailable).
    pub dpi: u32,
    /// `true` when no caret coordinates could be obtained from any resolver tier.
    pub unavailable: bool,
}

/// Non-invasive metadata about the active foreground target window.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ForegroundAppInfo {
    /// Target top-level foreground window handle (`0` if none).
    pub hwnd: isize,
    /// Lowercase process executable basename (e.g. `"notepad.exe"`), if accessible.
    pub process_name: Option<String>,
    /// `true` if the target process is elevated (or inaccessible with `ERROR_ACCESS_DENIED`).
    pub is_elevated: bool,
    /// `true` if the focused control appears to be a password field.
    pub is_password_field: bool,
}

/// Mouse button kind reported on external click-to-commit events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MouseButtonKind {
    Left,
    Right,
    Middle,
}

/// Global shortcut actions intercepted by the low-level keyboard hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HotkeyAction {
    ToggleLanguage,
    ToggleOutputEncoding,
    VoiceTyping,
    OnScreenKeyboard,
}

/// Parsed global hotkey combination (`modifiers + virtual-key code`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct HotkeyBinding {
    /// Windows virtual-key code (`VK_*`).
    pub vk_code: u32,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
}

impl HotkeyBinding {
    /// Parses a human-readable hotkey specification such as `"F12"`, `"Shift+F12"`,
    /// `"Ctrl+Shift+V"`, or `"Ctrl+Alt+Space"`.
    pub fn parse(spec: &str) -> Option<Self> {
        let mut binding = Self::default();
        let mut has_key = false;

        for raw_part in spec.split('+') {
            let part = raw_part.trim();
            if part.is_empty() {
                return None;
            }
            let upper = part.to_ascii_uppercase();
            match upper.as_str() {
                "CTRL" | "CONTROL" => binding.ctrl = true,
                "SHIFT" => binding.shift = true,
                "ALT" | "MENU" => binding.alt = true,
                "WIN" | "SUPER" | "META" => binding.win = true,
                _ => {
                    if has_key {
                        return None;
                    }
                    binding.vk_code = parse_vk_token(&upper)?;
                    has_key = true;
                }
            }
        }

        if has_key {
            Some(binding)
        } else {
            None
        }
    }

    /// Returns `true` if `event` matches this hotkey binding's virtual-key and modifier flags.
    pub fn matches(&self, event: &KeyEvent) -> bool {
        event.vk_code == self.vk_code
            && event.ctrl == self.ctrl
            && event.shift == self.shift
            && event.alt == self.alt
            && event.win == self.win
    }

    /// Packs this binding into a non-zero `u64` for lock-free atomic storage in the hook filter.
    pub fn to_packed_u64(self) -> u64 {
        let mut mods = 0u64;
        if self.ctrl {
            mods |= 1 << 0;
        }
        if self.shift {
            mods |= 1 << 1;
        }
        if self.alt {
            mods |= 1 << 2;
        }
        if self.win {
            mods |= 1 << 3;
        }
        (1u64 << 63) | (mods << 32) | u64::from(self.vk_code)
    }

    /// Unpacks a `u64` produced by [`Self::to_packed_u64`], returning `None` when `0`.
    pub fn from_packed_u64(packed: u64) -> Option<Self> {
        if (packed & (1u64 << 63)) == 0 {
            return None;
        }
        let mods = (packed >> 32) & 0x0F;
        let vk_code = (packed & 0xFFFF_FFFF) as u32;
        if vk_code == 0 {
            return None;
        }
        Some(Self {
            vk_code,
            ctrl: (mods & (1 << 0)) != 0,
            shift: (mods & (1 << 1)) != 0,
            alt: (mods & (1 << 2)) != 0,
            win: (mods & (1 << 3)) != 0,
        })
    }
}

/// Active global hotkey bindings tracked atomically by the hook thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HotkeySet {
    pub toggle_language: Option<HotkeyBinding>,
    pub toggle_output_encoding: Option<HotkeyBinding>,
    pub voice_typing: Option<HotkeyBinding>,
    pub on_screen_keyboard: Option<HotkeyBinding>,
}

/// Events forwarded in FIFO order from the low-level Win32 hook/event thread to the IME worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookInputEvent {
    /// Intercepted keyboard event (or non-swallowed boundary notification).
    Key(KeyEvent),
    /// Global hotkey matched and swallowed in the keyboard hook.
    Hotkey {
        action: HotkeyAction,
        key_down: bool,
    },
    /// Mouse click outside ARUN's own windows while composing.
    MouseCommit {
        x: i32,
        y: i32,
        button: MouseButtonKind,
    },
    /// Foreground window or focused control changed (`EVENT_SYSTEM_FOREGROUND` / `EVENT_OBJECT_FOCUS`).
    FocusChanged { hwnd: isize },
    /// Text caret moved (`EVENT_OBJECT_LOCATIONCHANGE` for `OBJID_CARET`).
    CaretMoved { hwnd: isize },
}

fn parse_vk_token(token: &str) -> Option<u32> {
    if token.len() == 1 {
        let ch = token.bytes().next()?;
        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
            return Some(u32::from(ch));
        }
    }

    if let Some(rest) = token.strip_prefix('F') {
        if let Ok(num) = rest.parse::<u32>() {
            if (1..=24).contains(&num) {
                return Some(0x70 + (num - 1));
            }
        }
    }

    match token {
        "SPACE" | "SPACEBAR" => Some(0x20),
        "TAB" => Some(0x09),
        "ENTER" | "RETURN" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "BACKSPACE" | "BACK" => Some(0x08),
        "INSERT" | "INS" => Some(0x2D),
        "DELETE" | "DEL" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "UP" => Some(0x26),
        "DOWN" => Some(0x28),
        "LEFT" => Some(0x25),
        "RIGHT" => Some(0x27),
        "CAPSLOCK" | "CAPS" => Some(0x14),
        "SCROLLLOCK" => Some(0x91),
        "PAUSE" => Some(0x13),
        "PRINTSCREEN" | "PRTSC" => Some(0x2C),
        "OEM3" | "GRAVE" | "TILDE" | "`" | "~" => Some(0xC0),
        "OEM1" | "SEMICOLON" | ";" => Some(0xBA),
        "OEMPLUS" | "EQUALS" | "=" => Some(0xBB),
        "OEMCOMMA" | "COMMA" | "," => Some(0xBC),
        "OEMMINUS" | "MINUS" | "-" => Some(0xBD),
        "OEMPERIOD" | "PERIOD" | "." => Some(0xBE),
        "OEM2" | "SLASH" | "/" => Some(0xBF),
        "OEM4" | "LBRACKET" | "[" => Some(0xDB),
        "OEM5" | "BACKSLASH" | "\\" => Some(0xDC),
        "OEM6" | "RBRACKET" | "]" => Some(0xDD),
        "OEM7" | "QUOTE" | "'" => Some(0xDE),
        _ => None,
    }
}
