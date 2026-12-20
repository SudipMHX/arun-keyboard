//! Phonetic mode, options, and autocorrect entry types.

use serde::{Deserialize, Serialize};

/// Candidate selection behavior for phonetic typing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PhoneticMode {
    /// Prefer dictionary matches over raw rule transliteration (`DICT`).
    Dictionary,
    /// Combine rule-based transliteration and dictionary suggestions (`CHAR`).
    #[default]
    CharAndDict,
    /// Use purely character-by-character phonetic rules without dictionary search (`ONLYCHAR`).
    OnlyChar,
}

/// Runtime options controlling Avro-compatible phonetic transliteration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhoneticOptions {
    /// Candidate ranking/selection mode.
    pub mode: PhoneticMode,
    /// Apply `autodict.dct` autocorrect replacements.
    pub autocorrect_enabled: bool,
    /// Map uppercase `J` to `জ়` (`জ + nukta`).
    pub enable_jo_nukta: bool,
    /// Convert `|` (`Shift+\`) to `.` / Dari.
    pub pipe_to_dot: bool,
    /// Convert straight quotes to smart Bangla/typographic quotes.
    pub smart_quotes: bool,
    /// Persist per-word candidate selections.
    pub save_candidates: bool,
}

impl Default for PhoneticOptions {
    fn default() -> Self {
        Self {
            mode: PhoneticMode::CharAndDict,
            autocorrect_enabled: true,
            enable_jo_nukta: false,
            pipe_to_dot: true,
            smart_quotes: false,
            save_candidates: true,
        }
    }
}

/// Single replacement entry from `autodict.dct` or custom user autocorrect.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AutoCorrectEntry {
    /// Trigger ASCII/phonetic key.
    pub key: String,
    /// Replacement phonetic/literal string (when `key == replacement`, acts as as-is bypass).
    pub replacement: String,
}

impl AutoCorrectEntry {
    /// Returns `true` if this entry bypasses Bangla transliteration (e.g., emoticons).
    pub fn is_as_is(&self) -> bool {
        self.key == self.replacement
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phonetic_options_default_and_autocorrect_entry_work() {
        let opts = PhoneticOptions::default();
        assert_eq!(opts.mode, PhoneticMode::CharAndDict);
        assert!(opts.autocorrect_enabled);
        assert!(!opts.enable_jo_nukta);

        let as_is = AutoCorrectEntry {
            key: ":-)".into(),
            replacement: ":-)".into(),
        };
        assert!(as_is.is_as_is());

        let mapped = AutoCorrectEntry {
            key: "zia".into(),
            replacement: "jia".into(),
        };
        assert!(!mapped.is_as_is());
    }
}
