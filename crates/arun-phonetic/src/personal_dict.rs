//! Personal user dictionary for custom Bangla phonetic words.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::PhoneticError;

static PERSONAL_DICT_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Personal Bangla word list persisted as UTF-8 line-delimited text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonalDictionary {
    words: BTreeSet<String>,
}

impl PersonalDictionary {
    /// Creates an empty personal dictionary.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses words from UTF-8 text (skipping blank lines and `//` or `/` comments).
    pub fn from_str_list(content: &str) -> Self {
        let mut dict = Self::new();
        let cleaned = content.strip_prefix('\u{FEFF}').unwrap_or(content);
        for line in cleaned.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('/') {
                continue;
            }
            dict.words.insert(trimmed.to_owned());
        }
        dict
    }

    /// Loads a personal dictionary from `path`, returning an empty dictionary if missing.
    pub fn load_or_empty(path: impl AsRef<Path>) -> Result<Self, PhoneticError> {
        let path = path.as_ref();
        if !path.exists() {
            return Ok(Self::new());
        }
        let raw = fs::read_to_string(path).map_err(arun_core::ArunError::from)?;
        Ok(Self::from_str_list(&raw))
    }

    /// Serializes the personal dictionary to UTF-8 text.
    pub fn save_to_string(&self) -> String {
        let mut out = String::from("// ARUN Personal Bangla Dictionary\n");
        for word in &self.words {
            out.push_str(word);
            out.push('\n');
        }
        out
    }

    /// Atomically saves the personal dictionary to `path`.
    pub fn save_atomic(&self, path: impl AsRef<Path>) -> Result<(), PhoneticError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(arun_core::ArunError::from)?;
            }
        }
        let seq = PERSONAL_DICT_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("personal-dict");
        let tmp_name = format!(".{file_name}.{}.{seq}.tmp", std::process::id());
        let tmp_path = match path.parent() {
            Some(parent) => parent.join(tmp_name),
            None => Path::new(&tmp_name).to_path_buf(),
        };

        let content = self.save_to_string();
        let write_res = (|| -> std::io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(err) = write_res {
            let _ = fs::remove_file(&tmp_path);
            return Err(arun_core::ArunError::from(err).into());
        }

        if let Err(err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(arun_core::ArunError::from(err).into());
        }

        Ok(())
    }

    /// Adds a Bangla word to the personal dictionary. Returns `true` if newly inserted.
    pub fn add(&mut self, word: impl Into<String>) -> Result<bool, PhoneticError> {
        let word = word.into().trim().to_owned();
        if word.is_empty() {
            return Err(PhoneticError::InvalidInput(
                "personal dictionary word must not be empty".into(),
            ));
        }
        if word.starts_with('/') {
            return Err(PhoneticError::InvalidInput(
                "personal dictionary word must not start with '/'".into(),
            ));
        }
        if word
            .chars()
            .any(|ch| ch == '\n' || ch == '\r' || ch == '\0' || ch.is_control())
        {
            return Err(PhoneticError::InvalidInput(
                "personal dictionary word must not contain control or newline characters".into(),
            ));
        }
        Ok(self.words.insert(word))
    }

    /// Removes a word from the personal dictionary.
    pub fn remove(&mut self, word: &str) -> bool {
        self.words.remove(word.trim())
    }

    /// Returns `true` if `word` is present.
    pub fn contains(&self, word: &str) -> bool {
        self.words.contains(word.trim())
    }

    /// Returns up to `limit` personal words starting with `prefix`.
    pub fn prefix_matches(&self, prefix: &str, limit: usize) -> Vec<String> {
        if prefix.is_empty() || limit == 0 {
            return Vec::new();
        }
        self.words
            .range(prefix.to_owned()..)
            .take_while(|w| w.starts_with(prefix))
            .take(limit)
            .cloned()
            .collect()
    }

    /// Number of stored words.
    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// Returns `true` if empty.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Iterates over stored words in sorted order.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.words.iter().map(String::as_str)
    }
}
