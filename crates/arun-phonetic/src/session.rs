//! Stateful phonetic composition session foundation.
//!
//! Phase 1 provides the buffer, preview tracking, candidate API, and reset
//! contract ready for the full Avro rule engine in Phase 2.

use arun_core::{compute_edit_delta, CandidateItem, CandidateSource, TextEditDelta};

use crate::error::PhoneticError;
use crate::types::PhoneticOptions;

/// Maximum phonetic raw input buffer length (matching Avro's `Max_EnglishLength = 50`).
pub const MAX_RAW_BUFFER_CHARS: usize = 50;

/// Stateful phonetic typing session for a single word in progress.
#[derive(Debug, Clone)]
pub struct PhoneticSession {
    options: PhoneticOptions,
    raw_buffer: String,
    committed_preview: String,
    selected_candidate: Option<String>,
}

impl PhoneticSession {
    /// Creates a new [`PhoneticSession`] with the given options.
    pub fn new(options: PhoneticOptions) -> Self {
        Self {
            options,
            raw_buffer: String::new(),
            committed_preview: String::new(),
            selected_candidate: None,
        }
    }

    /// Returns the active phonetic options.
    pub fn options(&self) -> &PhoneticOptions {
        &self.options
    }

    /// Updates phonetic options for subsequent keystrokes.
    pub fn set_options(&mut self, options: PhoneticOptions) {
        self.options = options;
    }

    /// Returns the raw ASCII buffer typed so far for the current word.
    pub fn raw_buffer(&self) -> &str {
        &self.raw_buffer
    }

    /// Returns the current rendered preview text sent to the target window.
    pub fn committed_preview(&self) -> &str {
        &self.committed_preview
    }

    /// Appends a character to the composition buffer and returns the incremental edit delta.
    ///
    /// In Phase 1, this acts as a passthrough composition preview; Phase 2 plugs in
    /// Avro phonetic transliteration, autocorrect, and dictionary ranking here.
    pub fn push_char(&mut self, ch: char) -> Result<TextEditDelta, PhoneticError> {
        if self.raw_buffer.chars().count() >= MAX_RAW_BUFFER_CHARS {
            return Err(PhoneticError::InvalidInput(format!(
                "phonetic buffer exceeded {MAX_RAW_BUFFER_CHARS} characters"
            )));
        }

        self.raw_buffer.push(ch);
        self.selected_candidate = None;

        let next_preview = self.raw_buffer.clone();
        let delta = compute_edit_delta(&self.committed_preview, &next_preview);
        self.committed_preview = next_preview;
        Ok(delta)
    }

    /// Removes the last character from the composition buffer and returns the edit delta.
    pub fn pop_char(&mut self) -> TextEditDelta {
        if self.raw_buffer.pop().is_none() {
            return TextEditDelta::default();
        }
        self.selected_candidate = None;

        let next_preview = self.raw_buffer.clone();
        let delta = compute_edit_delta(&self.committed_preview, &next_preview);
        self.committed_preview = next_preview;
        delta
    }

    /// Selects a specific candidate string for the active composition and returns the edit delta.
    pub fn select_candidate(&mut self, candidate: &str) -> TextEditDelta {
        self.selected_candidate = Some(candidate.to_owned());
        let delta = compute_edit_delta(&self.committed_preview, candidate);
        self.committed_preview = candidate.to_owned();
        delta
    }

    /// Returns the current candidate list for the active composition buffer.
    pub fn candidates(&self) -> Vec<CandidateItem> {
        if self.raw_buffer.is_empty() {
            return Vec::new();
        }

        let mut items = Vec::new();
        if let Some(selected) = &self.selected_candidate {
            if selected != &self.raw_buffer {
                items.push(CandidateItem {
                    text: selected.clone(),
                    source: CandidateSource::Phonetic,
                    score: 100,
                });
            }
        }

        items.push(CandidateItem {
            text: self.raw_buffer.clone(),
            source: CandidateSource::Raw,
            score: 0,
        });
        items
    }

    /// Resets composition state (e.g., on Space, Enter, navigation key, or focus loss).
    pub fn reset(&mut self) {
        self.raw_buffer.clear();
        self.committed_preview.clear();
        self.selected_candidate = None;
        tracing::debug!("phonetic session reset");
    }
}

impl Default for PhoneticSession {
    fn default() -> Self {
        Self::new(PhoneticOptions::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_push_pop_select_and_reset_produce_expected_deltas() {
        let mut session = PhoneticSession::default();
        assert_eq!(session.raw_buffer(), "");
        assert!(session.candidates().is_empty());

        let d1 = session.push_char('a').unwrap();
        assert_eq!(
            d1,
            TextEditDelta {
                backspaces: 0,
                insert: "a".into(),
            }
        );
        let d2 = session.push_char('m').unwrap();
        assert_eq!(
            d2,
            TextEditDelta {
                backspaces: 0,
                insert: "m".into(),
            }
        );
        assert_eq!(session.raw_buffer(), "am");
        assert_eq!(session.committed_preview(), "am");

        let select_delta = session.select_candidate("আম");
        assert_eq!(
            select_delta,
            TextEditDelta {
                backspaces: 2,
                insert: "আম".into(),
            }
        );
        assert_eq!(session.committed_preview(), "আম");
        assert_eq!(session.candidates().len(), 2);

        let pop_delta = session.pop_char();
        assert_eq!(
            pop_delta,
            TextEditDelta {
                backspaces: 2,
                insert: "a".into(),
            }
        );

        session.reset();
        assert_eq!(session.raw_buffer(), "");
        assert_eq!(session.committed_preview(), "");
        assert!(session.candidates().is_empty());
    }

    #[test]
    fn session_enforces_max_buffer_length() {
        let mut session = PhoneticSession::default();
        for _ in 0..MAX_RAW_BUFFER_CHARS {
            session.push_char('a').unwrap();
        }
        let err = session.push_char('a').unwrap_err();
        assert!(matches!(err, PhoneticError::InvalidInput(_)));
    }
}
