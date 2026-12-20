//! Autocorrect dictionary (`autodict.dct`) loader, editor, and lookup engine.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::error::PhoneticError;
use crate::parser::{cut_text_autocorrect, PhoneticParser};

/// Avro-compatible phonetic autocorrect dictionary (`autodict.dct`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoCorrectDict {
    entries: BTreeMap<String, String>,
}

impl AutoCorrectDict {
    /// Creates an empty autocorrect dictionary.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses `autodict.dct` text content (`/` comments, `<key> <replacement>` lines).
    pub fn from_str_dct(content: &str) -> Result<Self, PhoneticError> {
        let mut dict = Self::new();
        let cleaned = content.strip_prefix('\u{FEFF}').unwrap_or(content);

        for raw_line in cleaned.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('/') {
                continue;
            }
            let Some((first, second)) = trimmed.split_once(' ') else {
                return Err(PhoneticError::DictionaryLoad(format!(
                    "malformed autodict line (missing space separator): {trimmed:?}"
                )));
            };
            dict.entries.insert(first.to_owned(), second.to_owned());
        }

        Ok(dict)
    }

    /// Loads an `autodict.dct` file from disk.
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self, PhoneticError> {
        let content = fs::read_to_string(path.as_ref()).map_err(arun_core::ArunError::from)?;
        Self::from_str_dct(&content)
    }

    /// Serializes the dictionary back to `autodict.dct` format.
    pub fn save_to_string(&self) -> String {
        let mut out = String::from(
            "/ **************************************\n\
             / Avro Phonetic Autocorrect dictionary\n\
             / **************************************\n",
        );
        for (key, replacement) in &self.entries {
            out.push_str(key);
            out.push(' ');
            out.push_str(replacement);
            out.push('\n');
        }
        out
    }

    /// Adds or updates an autocorrect entry.
    pub fn add_entry(&mut self, key: impl Into<String>, replacement: impl Into<String>) {
        self.entries.insert(key.into(), replacement.into());
    }

    /// Removes an autocorrect entry by key, returning `true` if it existed.
    pub fn remove_entry(&mut self, key: &str) -> bool {
        self.entries.remove(key).is_some()
    }

    /// Looks up a replacement by exact key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Number of entries in the dictionary.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the dictionary has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates over `(key, replacement)` pairs.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Converts `raw_input` using Avro's exact autocorrect + punctuation-stripping pipeline
    /// (`TEnglishToBangla.Convert`).
    pub fn convert_with_parser(&self, raw_input: &str, parser: &PhoneticParser) -> String {
        if raw_input.is_empty() {
            return String::new();
        }

        // Exact "as-is" bypass (e.g. emoticons `:-)`, `#:-S`)
        if let Some(dict_item) = self.entries.get(raw_input) {
            if raw_input == dict_item {
                return raw_input.to_owned();
            }
        }

        let eng_str = parser.correct_case(raw_input);

        if let Some(dict_item) = self.entries.get(&eng_str) {
            return parser.convert_normalized(dict_item);
        }

        let (start_ignore, mid_main, end_ignore) = cut_text_autocorrect(&eng_str);
        if let Some(dict_item) = self.entries.get(mid_main) {
            let mut out = String::new();
            if !start_ignore.is_empty() {
                out.push_str(&parser.convert_normalized(start_ignore));
            }
            if !mid_main.is_empty() {
                out.push_str(&parser.convert_normalized(dict_item));
            }
            if !end_ignore.is_empty() {
                out.push_str(&parser.convert_normalized(end_ignore));
            }
            return out;
        }

        parser.convert_normalized(&eng_str)
    }
}
