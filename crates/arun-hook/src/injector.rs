//! Batched, atomic `SendInput` Unicode and virtual-key injection with anti-recursion tagging.

use arun_core::TextEditDelta;

use crate::types::ARUN_INJECTED_TAG;

/// Windows `VK_BACK` virtual-key code.
pub const VK_BACK_U16: u16 = 0x08;
/// Windows `VK_TAB` virtual-key code.
pub const VK_TAB_U16: u16 = 0x09;
/// Windows `VK_RETURN` virtual-key code.
pub const VK_RETURN_U16: u16 = 0x0D;
/// Windows `VK_SPACE` virtual-key code.
pub const VK_SPACE_U16: u16 = 0x20;

/// Platform-neutral representation of a single `SendInput` keyboard event packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectedEvent {
    /// Virtual-key press or release (used for `VK_BACK`, `VK_SPACE`, `VK_RETURN`, navigation).
    VirtualKey {
        vk: u16,
        key_up: bool,
        extra_info: usize,
    },
    /// Unicode UTF-16 code unit sent via `KEYEVENTF_UNICODE` (handles BMP and surrogate pairs).
    UnicodeUnit {
        code_unit: u16,
        key_up: bool,
        extra_info: usize,
    },
}

/// Builds the ordered sequence of [`InjectedEvent`] packets for an incremental [`TextEditDelta`].
///
/// Every generated event is tagged with [`ARUN_INJECTED_TAG`] and encodes Unicode scalar values
/// via `char::encode_utf16` so supplementary-plane surrogate pairs are emitted cleanly.
pub fn build_delta_plan(delta: &TextEditDelta) -> Vec<InjectedEvent> {
    let mut plan = Vec::with_capacity(delta.backspaces * 2 + delta.insert.len() * 2);

    for _ in 0..delta.backspaces {
        plan.push(InjectedEvent::VirtualKey {
            vk: VK_BACK_U16,
            key_up: false,
            extra_info: ARUN_INJECTED_TAG,
        });
        plan.push(InjectedEvent::VirtualKey {
            vk: VK_BACK_U16,
            key_up: true,
            extra_info: ARUN_INJECTED_TAG,
        });
    }

    let mut utf16_buf = [0u16; 2];
    for ch in delta.insert.chars() {
        let units = ch.encode_utf16(&mut utf16_buf);
        for &unit in units.iter() {
            plan.push(InjectedEvent::UnicodeUnit {
                code_unit: unit,
                key_up: false,
                extra_info: ARUN_INJECTED_TAG,
            });
            plan.push(InjectedEvent::UnicodeUnit {
                code_unit: unit,
                key_up: true,
                extra_info: ARUN_INJECTED_TAG,
            });
        }
    }

    plan
}

/// Builds a packet plan that inserts `text` with zero backspaces.
pub fn build_text_plan(text: &str) -> Vec<InjectedEvent> {
    build_delta_plan(&TextEditDelta {
        backspaces: 0,
        insert: text.to_owned(),
    })
}

/// Builds a key-down + key-up pair for virtual-key `vk`, tagged with [`ARUN_INJECTED_TAG`].
pub fn build_virtual_key_tap(vk: u16) -> [InjectedEvent; 2] {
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
}

#[cfg(windows)]
mod win32 {
    use std::mem::size_of;

    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, VIRTUAL_KEY,
    };

    use super::{
        build_delta_plan, build_text_plan, build_virtual_key_tap, InjectedEvent, VK_BACK_U16,
        VK_RETURN_U16, VK_SPACE_U16,
    };
    use crate::error::HookError;

    fn is_extended_vk(vk: u16) -> bool {
        matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x6F)
    }

    fn to_win32_input(event: &InjectedEvent) -> INPUT {
        let ki = match event {
            InjectedEvent::VirtualKey {
                vk,
                key_up,
                extra_info,
            } => {
                let scan = unsafe { MapVirtualKeyW(u32::from(*vk), MAPVK_VK_TO_VSC) as u16 };
                let mut flags = if *key_up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                };
                if is_extended_vk(*vk) {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                KEYBDINPUT {
                    wVk: VIRTUAL_KEY(*vk),
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: *extra_info,
                }
            }
            InjectedEvent::UnicodeUnit {
                code_unit,
                key_up,
                extra_info,
            } => {
                let flags = if *key_up {
                    KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
                } else {
                    KEYEVENTF_UNICODE
                };
                KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: *code_unit,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: *extra_info,
                }
            }
        };

        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki },
        }
    }

    /// Sends all `events` atomically in a single `SendInput` batch.
    pub fn send_injected_events(events: &[InjectedEvent]) -> Result<(), HookError> {
        if events.is_empty() {
            return Ok(());
        }

        let inputs: Vec<INPUT> = events.iter().map(to_win32_input).collect();
        let expected = inputs.len() as u32;
        let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };

        if sent != expected {
            return Err(HookError::InjectionFailed(format!(
                "SendInput dispatched {sent} of {expected} events"
            )));
        }
        Ok(())
    }

    /// Applies an incremental [`TextEditDelta`] in a single atomic `SendInput` call.
    pub fn apply_text_delta(delta: &arun_core::TextEditDelta) -> Result<(), HookError> {
        let plan = build_delta_plan(delta);
        send_injected_events(&plan)
    }

    /// Sends a virtual-key press + release tagged with [`crate::ARUN_INJECTED_TAG`].
    pub fn send_virtual_key(vk: u16) -> Result<(), HookError> {
        let tap = build_virtual_key_tap(vk);
        send_injected_events(&tap)
    }

    /// Sends `VK_SPACE` via `SendInput`.
    pub fn send_space() -> Result<(), HookError> {
        send_virtual_key(VK_SPACE_U16)
    }

    /// Sends `VK_RETURN` via `SendInput`.
    pub fn send_enter() -> Result<(), HookError> {
        send_virtual_key(VK_RETURN_U16)
    }

    /// Sends `count` `VK_BACK` taps atomically via `SendInput`.
    pub fn send_backspace(count: usize) -> Result<(), HookError> {
        if count == 0 {
            return Ok(());
        }
        let mut plan = Vec::with_capacity(count * 2);
        for _ in 0..count {
            plan.extend_from_slice(&build_virtual_key_tap(VK_BACK_U16));
        }
        send_injected_events(&plan)
    }

    /// Sends `text` as batched `KEYEVENTF_UNICODE` packets via `SendInput`.
    pub fn send_unicode_text(text: &str) -> Result<(), HookError> {
        let plan = build_text_plan(text);
        send_injected_events(&plan)
    }
}

#[cfg(windows)]
pub use win32::{
    apply_text_delta, send_backspace, send_enter, send_injected_events, send_space,
    send_unicode_text, send_virtual_key,
};
