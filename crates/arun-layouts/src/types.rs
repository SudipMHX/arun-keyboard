//! Fixed keyboard layout schema, key code abstraction, and modifier types.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Fixed keyboard typing style matching Avro Keyboard modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum LayoutStyle {
    /// Modern Unicode order typing (optional vowel formatting & old-style Reph).
    #[default]
    Modern,
    /// Full old-style Bijoy/typewriter typing with pre-base kar buffering (`ে`, `ি`, `ৈ`).
    OldStyle,
}

/// Descriptive metadata from an `.avrolayout` definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LayoutMetadata {
    /// Human-readable layout name (e.g., `"Probhat"`).
    pub name: String,
    /// Layout version string (e.g., `"1.0"`).
    pub version: String,
    /// Layout author or organization.
    pub developer: String,
    /// Optional developer notes/commentary.
    pub comment: String,
    /// Avro layout format version (typically `5`).
    pub avro_version: u8,
}

/// Output strings mapped to a single physical key across modifier states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct KeySlot {
    /// Unshifted output.
    pub normal: Option<String>,
    /// Shifted output.
    pub shift: Option<String>,
    /// `AltGr` (`Ctrl+Alt` or `Right Alt`) output.
    pub alt_gr: Option<String>,
    /// `Shift + AltGr` output.
    pub shift_alt_gr: Option<String>,
}

impl KeySlot {
    /// Resolves the mapped string for the given `shift` and `alt_gr` flags.
    pub fn resolve(&self, shift: bool, alt_gr: bool) -> Option<&str> {
        let raw = match (shift, alt_gr) {
            (false, false) => self.normal.as_deref(),
            (true, false) => self.shift.as_deref(),
            (false, true) => self.alt_gr.as_deref(),
            (true, true) => self.shift_alt_gr.as_deref(),
        };
        raw.filter(|s| !s.is_empty())
    }
}

/// Active modifier state for resolving fixed-layout key presses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Modifiers {
    /// Physical `Shift` key is held down.
    pub true_shift: bool,
    /// `CapsLock` toggle is currently active.
    pub caps_lock: bool,
    /// `AltGr` (`Right Alt` or `Left Ctrl + Left Alt`) is held down.
    pub alt_gr: bool,
}

impl Modifiers {
    /// Returns the effective shift state for alphabetic keys (`true_shift ^ caps_lock`).
    pub fn logical_shift(self) -> bool {
        self.true_shift ^ self.caps_lock
    }
}

/// Hardware-independent key identifier covering all 62 `.avrolayout` keys
/// (47 main keyboard keys + 15 numeric keypad keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum KeyCode {
    Oem3,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Digit0,
    Minus,
    Plus,
    Q,
    W,
    E,
    R,
    T,
    Y,
    U,
    I,
    O,
    P,
    Oem4,
    Oem6,
    Oem5,
    A,
    S,
    D,
    F,
    G,
    H,
    J,
    K,
    L,
    Oem1,
    Oem7,
    Z,
    X,
    C,
    V,
    B,
    N,
    M,
    Comma,
    Period,
    Oem2,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    NumAdd,
    NumDecimal,
    NumDivide,
    NumMultiply,
    NumSubtract,
}

/// Selector for one of the four modifier slots in [`KeySlot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotKind {
    Normal,
    Shift,
    AltGr,
    ShiftAltGr,
}

impl KeyCode {
    /// Parses an `.avrolayout` v5 `<KeyData>` child tag name (e.g. `"Key_OEM3_Normal"`, `"Num1"`)
    /// into `(KeyCode, SlotKind)`.
    pub fn from_xml_tag(tag: &str) -> Option<(Self, SlotKind)> {
        if let Some(key) = match tag {
            "Num0" => Some(Self::Num0),
            "Num1" => Some(Self::Num1),
            "Num2" => Some(Self::Num2),
            "Num3" => Some(Self::Num3),
            "Num4" => Some(Self::Num4),
            "Num5" => Some(Self::Num5),
            "Num6" => Some(Self::Num6),
            "Num7" => Some(Self::Num7),
            "Num8" => Some(Self::Num8),
            "Num9" => Some(Self::Num9),
            "NumAdd" => Some(Self::NumAdd),
            "NumDecimal" => Some(Self::NumDecimal),
            "NumDivide" => Some(Self::NumDivide),
            "NumMultiply" => Some(Self::NumMultiply),
            "NumSubtract" => Some(Self::NumSubtract),
            _ => None,
        } {
            return Some((key, SlotKind::Normal));
        }

        let (stem, slot) = if let Some(s) = tag.strip_suffix("_ShiftAltGr") {
            (s, SlotKind::ShiftAltGr)
        } else if let Some(s) = tag.strip_suffix("_AltGr") {
            (s, SlotKind::AltGr)
        } else if let Some(s) = tag.strip_suffix("_Shift") {
            (s, SlotKind::Shift)
        } else {
            let s = tag.strip_suffix("_Normal")?;
            (s, SlotKind::Normal)
        };

        let key = match stem {
            "Key_OEM3" => Self::Oem3,
            "Key_1" => Self::Digit1,
            "Key_2" => Self::Digit2,
            "Key_3" => Self::Digit3,
            "Key_4" => Self::Digit4,
            "Key_5" => Self::Digit5,
            "Key_6" => Self::Digit6,
            "Key_7" => Self::Digit7,
            "Key_8" => Self::Digit8,
            "Key_9" => Self::Digit9,
            "Key_0" => Self::Digit0,
            "Key_MINUS" => Self::Minus,
            "Key_PLUS" => Self::Plus,
            "Key_Q" => Self::Q,
            "Key_W" => Self::W,
            "Key_E" => Self::E,
            "Key_R" => Self::R,
            "Key_T" => Self::T,
            "Key_Y" => Self::Y,
            "Key_U" => Self::U,
            "Key_I" => Self::I,
            "Key_O" => Self::O,
            "Key_P" => Self::P,
            "Key_OEM4" => Self::Oem4,
            "Key_OEM6" => Self::Oem6,
            "Key_OEM5" => Self::Oem5,
            "Key_A" => Self::A,
            "Key_S" => Self::S,
            "Key_D" => Self::D,
            "Key_F" => Self::F,
            "Key_G" => Self::G,
            "Key_H" => Self::H,
            "Key_J" => Self::J,
            "Key_K" => Self::K,
            "Key_L" => Self::L,
            "Key_OEM1" => Self::Oem1,
            "Key_OEM7" => Self::Oem7,
            "Key_Z" => Self::Z,
            "Key_X" => Self::X,
            "Key_C" => Self::C,
            "Key_V" => Self::V,
            "Key_B" => Self::B,
            "Key_N" => Self::N,
            "Key_M" => Self::M,
            "Key_COMMA" => Self::Comma,
            "Key_PERIOD" => Self::Period,
            "Key_OEM2" => Self::Oem2,
            _ => return None,
        };

        Some((key, slot))
    }

    /// Returns `true` if this key belongs to the numeric keypad.
    pub fn is_numpad(self) -> bool {
        matches!(
            self,
            Self::Num0
                | Self::Num1
                | Self::Num2
                | Self::Num3
                | Self::Num4
                | Self::Num5
                | Self::Num6
                | Self::Num7
                | Self::Num8
                | Self::Num9
                | Self::NumAdd
                | Self::NumDecimal
                | Self::NumDivide
                | Self::NumMultiply
                | Self::NumSubtract
        )
    }

    /// Returns `true` if this key is an alphabetic key (`A..=Z`), which respects `CapsLock`.
    pub fn is_alpha(self) -> bool {
        matches!(
            self,
            Self::Q
                | Self::W
                | Self::E
                | Self::R
                | Self::T
                | Self::Y
                | Self::U
                | Self::I
                | Self::O
                | Self::P
                | Self::A
                | Self::S
                | Self::D
                | Self::F
                | Self::G
                | Self::H
                | Self::J
                | Self::K
                | Self::L
                | Self::Z
                | Self::X
                | Self::C
                | Self::V
                | Self::B
                | Self::N
                | Self::M
        )
    }

    /// Returns the XML tag stem used inside `<KeyData>` of `.avrolayout` v5 files.
    pub fn xml_tag_stem(self) -> &'static str {
        match self {
            Self::Oem3 => "Key_OEM3",
            Self::Digit1 => "Key_1",
            Self::Digit2 => "Key_2",
            Self::Digit3 => "Key_3",
            Self::Digit4 => "Key_4",
            Self::Digit5 => "Key_5",
            Self::Digit6 => "Key_6",
            Self::Digit7 => "Key_7",
            Self::Digit8 => "Key_8",
            Self::Digit9 => "Key_9",
            Self::Digit0 => "Key_0",
            Self::Minus => "Key_MINUS",
            Self::Plus => "Key_PLUS",
            Self::Q => "Key_Q",
            Self::W => "Key_W",
            Self::E => "Key_E",
            Self::R => "Key_R",
            Self::T => "Key_T",
            Self::Y => "Key_Y",
            Self::U => "Key_U",
            Self::I => "Key_I",
            Self::O => "Key_O",
            Self::P => "Key_P",
            Self::Oem4 => "Key_OEM4",
            Self::Oem6 => "Key_OEM6",
            Self::Oem5 => "Key_OEM5",
            Self::A => "Key_A",
            Self::S => "Key_S",
            Self::D => "Key_D",
            Self::F => "Key_F",
            Self::G => "Key_G",
            Self::H => "Key_H",
            Self::J => "Key_J",
            Self::K => "Key_K",
            Self::L => "Key_L",
            Self::Oem1 => "Key_OEM1",
            Self::Oem7 => "Key_OEM7",
            Self::Z => "Key_Z",
            Self::X => "Key_X",
            Self::C => "Key_C",
            Self::V => "Key_V",
            Self::B => "Key_B",
            Self::N => "Key_N",
            Self::M => "Key_M",
            Self::Comma => "Key_COMMA",
            Self::Period => "Key_PERIOD",
            Self::Oem2 => "Key_OEM2",
            Self::Num0 => "Num0",
            Self::Num1 => "Num1",
            Self::Num2 => "Num2",
            Self::Num3 => "Num3",
            Self::Num4 => "Num4",
            Self::Num5 => "Num5",
            Self::Num6 => "Num6",
            Self::Num7 => "Num7",
            Self::Num8 => "Num8",
            Self::Num9 => "Num9",
            Self::NumAdd => "NumAdd",
            Self::NumDecimal => "NumDecimal",
            Self::NumDivide => "NumDivide",
            Self::NumMultiply => "NumMultiply",
            Self::NumSubtract => "NumSubtract",
        }
    }
}

/// Complete fixed keyboard layout definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LayoutDefinition {
    /// Canonical layout identifier (e.g. `"probhat"`).
    pub id: String,
    /// Metadata parsed from `.avrolayout`.
    pub metadata: LayoutMetadata,
    /// Key mappings indexed by [`KeyCode`].
    pub keys: BTreeMap<KeyCode, KeySlot>,
}

impl LayoutDefinition {
    /// Looks up the mapped Bangla string for `key` under `modifiers`.
    ///
    /// - Numpad keys are active only when `numpad_bangla` is `true` and no modifiers are held.
    /// - Alphabetic keys (`A..=Z`) use [`Modifiers::logical_shift`] (`true_shift ^ caps_lock`).
    /// - Digit and OEM/punctuation keys use [`Modifiers::true_shift`] (ignoring `CapsLock`).
    pub fn lookup(&self, key: KeyCode, modifiers: Modifiers, numpad_bangla: bool) -> Option<&str> {
        let slot = self.keys.get(&key)?;

        if key.is_numpad() {
            if !numpad_bangla || modifiers.true_shift || modifiers.caps_lock || modifiers.alt_gr {
                return None;
            }
            return slot.resolve(false, false);
        }

        let shift = if key.is_alpha() {
            modifiers.logical_shift()
        } else {
            modifiers.true_shift
        };
        slot.resolve(shift, modifiers.alt_gr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_handles_alpha_capslock_oem_and_numpad_modifiers() {
        let mut def = LayoutDefinition {
            id: "probhat".into(),
            metadata: LayoutMetadata {
                name: "Probhat".into(),
                version: "1.0".into(),
                developer: "Shabab Mustafa".into(),
                comment: String::new(),
                avro_version: 5,
            },
            keys: BTreeMap::new(),
        };

        def.keys.insert(
            KeyCode::A,
            KeySlot {
                normal: Some("া".into()),
                shift: Some("অ".into()),
                alt_gr: Some("ঌ".into()),
                shift_alt_gr: Some("ৠ".into()),
            },
        );
        def.keys.insert(
            KeyCode::Digit1,
            KeySlot {
                normal: Some("১".into()),
                shift: Some("!".into()),
                alt_gr: Some("৴".into()),
                shift_alt_gr: None,
            },
        );
        def.keys.insert(
            KeyCode::Num1,
            KeySlot {
                normal: Some("১".into()),
                ..Default::default()
            },
        );

        // Alpha respects CapsLock XOR Shift.
        assert_eq!(
            def.lookup(
                KeyCode::A,
                Modifiers {
                    true_shift: false,
                    caps_lock: true,
                    alt_gr: false
                },
                true
            ),
            Some("অ")
        );
        assert_eq!(
            def.lookup(
                KeyCode::A,
                Modifiers {
                    true_shift: true,
                    caps_lock: true,
                    alt_gr: false
                },
                true
            ),
            Some("া")
        );

        // Digits ignore CapsLock.
        assert_eq!(
            def.lookup(
                KeyCode::Digit1,
                Modifiers {
                    true_shift: false,
                    caps_lock: true,
                    alt_gr: false
                },
                true
            ),
            Some("১")
        );

        // Numpad disabled when numpad_bangla=false or modifiers held.
        assert_eq!(
            def.lookup(KeyCode::Num1, Modifiers::default(), true),
            Some("১")
        );
        assert_eq!(def.lookup(KeyCode::Num1, Modifiers::default(), false), None);
        assert_eq!(
            def.lookup(
                KeyCode::Num1,
                Modifiers {
                    true_shift: true,
                    ..Default::default()
                },
                true
            ),
            None
        );
    }
}
