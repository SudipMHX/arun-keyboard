//! Stateful Avro-compatible phonetic composition session.

use std::collections::{BTreeMap, BTreeSet};

use arun_core::{compute_edit_delta, CandidateItem, CandidateSource, TextEditDelta, DARI, TAKA};

use crate::abbreviation::AbbreviationConverter;
use crate::autocorrect::AutoCorrectDict;
use crate::error::PhoneticError;
use crate::parser::{cut_text_session, PhoneticParser};
use crate::personal_dict::PersonalDictionary;
use crate::types::{PhoneticMode, PhoneticOptions};

/// Maximum phonetic raw input buffer length (matching Avro's `Max_EnglishLength = 50`).
pub const MAX_RAW_BUFFER_CHARS: usize = 50;

/// Hook interface allowing external dictionary/prediction engines (e.g. `arun-predict`)
/// to supply ranked Bangla candidates for the current word without creating circular crate deps.
pub trait PhoneticSuggestionProvider: Send + Sync {
    /// Returns ranked Bangla word suggestions for `raw_middle` (with punctuation stripped)
    /// and its rule-based transliteration `phonetic_bangla`.
    fn suggest(&self, raw_middle: &str, phonetic_bangla: &str) -> Vec<String>;
}

/// Stateful phonetic typing session for a single word in progress.
pub struct PhoneticSession {
    options: PhoneticOptions,
    parser: PhoneticParser,
    autocorrect: AutoCorrectDict,
    personal_dict: PersonalDictionary,
    candidate_prefs: BTreeMap<String, String>,
    suggestion_provider: Option<Box<dyn PhoneticSuggestionProvider>>,
    raw_buffer: String,
    committed_preview: String,
    selected_candidate: Option<String>,
}

impl std::fmt::Debug for PhoneticSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhoneticSession")
            .field("options", &self.options)
            .field("autocorrect_len", &self.autocorrect.len())
            .field("personal_dict_len", &self.personal_dict.len())
            .field("candidate_prefs_len", &self.candidate_prefs.len())
            .field("has_provider", &self.suggestion_provider.is_some())
            .finish()
    }
}

impl PhoneticSession {
    /// Creates a new [`PhoneticSession`] with the given options.
    pub fn new(options: PhoneticOptions) -> Self {
        let parser = PhoneticParser::new(options.clone());
        Self {
            options,
            parser,
            autocorrect: AutoCorrectDict::new(),
            personal_dict: PersonalDictionary::new(),
            candidate_prefs: BTreeMap::new(),
            suggestion_provider: None,
            raw_buffer: String::new(),
            committed_preview: String::new(),
            selected_candidate: None,
        }
    }

    /// Creates a session preloaded with an [`AutoCorrectDict`] and [`PersonalDictionary`].
    pub fn with_dictionaries(
        options: PhoneticOptions,
        autocorrect: AutoCorrectDict,
        personal_dict: PersonalDictionary,
    ) -> Self {
        let mut session = Self::new(options);
        session.autocorrect = autocorrect;
        session.personal_dict = personal_dict;
        session
    }

    /// Attaches an external dictionary suggestion provider (e.g. `arun-predict`).
    pub fn set_suggestion_provider(
        &mut self,
        provider: Option<Box<dyn PhoneticSuggestionProvider>>,
    ) {
        self.suggestion_provider = provider;
    }

    /// Returns the active phonetic options.
    pub fn options(&self) -> &PhoneticOptions {
        &self.options
    }

    /// Updates phonetic options for subsequent keystrokes.
    pub fn set_options(&mut self, options: PhoneticOptions) {
        self.options = options.clone();
        self.parser.set_options(options);
    }

    /// Returns a reference to the autocorrect dictionary.
    pub fn autocorrect(&self) -> &AutoCorrectDict {
        &self.autocorrect
    }

    /// Returns a mutable reference to the autocorrect dictionary.
    pub fn autocorrect_mut(&mut self) -> &mut AutoCorrectDict {
        &mut self.autocorrect
    }

    /// Returns a reference to the personal dictionary.
    pub fn personal_dict(&self) -> &PersonalDictionary {
        &self.personal_dict
    }

    /// Returns a mutable reference to the personal dictionary.
    pub fn personal_dict_mut(&mut self) -> &mut PersonalDictionary {
        &mut self.personal_dict
    }

    /// Returns the raw ASCII buffer typed so far for the current word.
    pub fn raw_buffer(&self) -> &str {
        &self.raw_buffer
    }

    /// Returns the current rendered preview text sent to the target window.
    pub fn committed_preview(&self) -> &str {
        &self.committed_preview
    }

    /// Converts an arbitrary input string using the session's parser and autocorrect rules
    /// without mutating active composition state.
    pub fn convert_text(&self, input: &str) -> String {
        if self.options.autocorrect_enabled {
            self.autocorrect.convert_with_parser(input, &self.parser)
        } else {
            self.parser.convert(input)
        }
    }

    /// Loads saved candidate preferences (`CandidateOptions.dat` format).
    pub fn load_candidate_options_str(&mut self, content: &str) {
        let cleaned = content.strip_prefix('\u{FEFF}').unwrap_or(content);
        for line in cleaned.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('/') {
                continue;
            }
            if let Some((first, second)) = trimmed.split_once(' ') {
                self.candidate_prefs
                    .insert(first.to_owned(), second.to_owned());
            }
        }
    }

    /// Serializes saved candidate preferences to `CandidateOptions.dat` format.
    pub fn save_candidate_options_str(&self) -> String {
        let mut out = String::from(
            "// Avro Phonetic Candidate Selection Options (Do not remove this line)\n",
        );
        for (k, v) in &self.candidate_prefs {
            out.push_str(k);
            out.push(' ');
            out.push_str(v);
            out.push('\n');
        }
        out
    }

    /// Returns the remembered candidate preference for `raw_middle`, if any.
    pub fn candidate_pref(&self, raw_middle: &str) -> Option<&str> {
        self.candidate_prefs.get(raw_middle).map(String::as_str)
    }

    /// Appends a character to the composition buffer and returns the incremental edit delta.
    pub fn push_char(&mut self, ch: char) -> Result<TextEditDelta, PhoneticError> {
        self.push_char_with_candidates(ch).map(|(delta, _)| delta)
    }

    /// Appends a character to the composition buffer and returns both the incremental edit delta
    /// and the ranked candidate list computed for the updated buffer.
    pub fn push_char_with_candidates(
        &mut self,
        ch: char,
    ) -> Result<(TextEditDelta, Vec<CandidateItem>), PhoneticError> {
        if self.raw_buffer.chars().count() >= MAX_RAW_BUFFER_CHARS {
            return Err(PhoneticError::InvalidInput(format!(
                "phonetic buffer exceeded {MAX_RAW_BUFFER_CHARS} characters"
            )));
        }

        self.raw_buffer.push(ch);
        self.selected_candidate = None;

        let candidates = self.candidates_with_extra(&[]);
        let next_preview = self.select_default_candidate_text(&candidates);
        let delta = compute_edit_delta(&self.committed_preview, &next_preview);
        self.committed_preview = next_preview;
        Ok((delta, candidates))
    }

    /// Removes the last character from the composition buffer and returns the edit delta.
    pub fn pop_char(&mut self) -> TextEditDelta {
        self.pop_char_with_candidates().0
    }

    /// Removes the last character from the composition buffer and returns both the edit delta
    /// and the ranked candidate list for the remaining buffer.
    pub fn pop_char_with_candidates(&mut self) -> (TextEditDelta, Vec<CandidateItem>) {
        if self.raw_buffer.pop().is_none() {
            return (TextEditDelta::default(), Vec::new());
        }
        self.selected_candidate = None;

        let candidates = if self.raw_buffer.is_empty() {
            Vec::new()
        } else {
            self.candidates_with_extra(&[])
        };
        let next_preview = self.select_default_candidate_text(&candidates);
        let delta = compute_edit_delta(&self.committed_preview, &next_preview);
        self.committed_preview = next_preview;
        (delta, candidates)
    }

    /// Manually selects a candidate for the active composition, returns the edit delta,
    /// and records the choice in `candidate_prefs` when `save_candidates` is enabled.
    pub fn select_candidate(&mut self, candidate: &str) -> TextEditDelta {
        self.selected_candidate = Some(candidate.to_owned());
        if self.options.save_candidates {
            let (_, mid_main, _) = cut_text_session(&self.raw_buffer);
            let trimmed = mid_main.trim();
            if !trimmed.is_empty() {
                self.candidate_prefs
                    .insert(trimmed.to_owned(), candidate.to_owned());
            }
        }
        let delta = compute_edit_delta(&self.committed_preview, candidate);
        self.committed_preview = candidate.to_owned();
        delta
    }

    /// Builds the ordered candidate list for the current composition buffer,
    /// merging autocorrect, phonetic rule output, provider/personal dictionary hits,
    /// abbreviations, and raw fallback.
    pub fn candidates(&self) -> Vec<CandidateItem> {
        self.candidates_with_extra(&[])
    }

    /// Builds the ordered candidate list, injecting externally fetched dictionary suggestions.
    pub fn candidates_with_extra(&self, extra_suggestions: &[String]) -> Vec<CandidateItem> {
        if self.raw_buffer.is_empty() {
            return Vec::new();
        }

        let autocorrect_text = self
            .autocorrect
            .convert_with_parser(&self.raw_buffer, &self.parser);
        let rule_text = self.parser.convert(&self.raw_buffer);

        let mut items = Vec::new();
        let mut seen = BTreeSet::new();

        if autocorrect_text != rule_text {
            if seen.insert(autocorrect_text.clone()) {
                items.push(CandidateItem {
                    text: autocorrect_text.clone(),
                    source: CandidateSource::AutoCorrect,
                    score: 1000,
                });
            }
            if seen.insert(rule_text.clone()) {
                items.push(CandidateItem {
                    text: rule_text.clone(),
                    source: CandidateSource::Phonetic,
                    score: 900,
                });
            }
        } else if seen.insert(rule_text.clone()) {
            items.push(CandidateItem {
                text: rule_text.clone(),
                source: CandidateSource::Phonetic,
                score: 950,
            });
        }

        if self.options.mode != PhoneticMode::OnlyChar {
            let (s_ignore, mid_main, e_ignore) = cut_text_session(&self.raw_buffer);
            if !mid_main.is_empty() && mid_main.chars().count() <= MAX_RAW_BUFFER_CHARS {
                let prefix_bangla = self.parser.convert(s_ignore);
                let suffix_bangla = self.parser.convert(e_ignore);
                let mid_bangla = self.parser.convert(mid_main);

                let mut dict_hits = Vec::new();
                if let Some(provider) = &self.suggestion_provider {
                    dict_hits.extend(provider.suggest(mid_main, &mid_bangla));
                }
                dict_hits.extend(extra_suggestions.iter().cloned());

                // Include matching personal dictionary words
                if !mid_bangla.is_empty() {
                    for personal_word in self.personal_dict.prefix_matches(&mid_bangla, 5) {
                        dict_hits.push(personal_word);
                    }
                }

                let mut dict_score = 850u32;
                for hit in dict_hits {
                    let padded = format!("{prefix_bangla}{hit}{suffix_bangla}");
                    if seen.insert(padded.clone()) {
                        items.push(CandidateItem {
                            text: padded,
                            source: CandidateSource::Dictionary,
                            score: dict_score,
                        });
                        dict_score = dict_score.saturating_sub(1);
                    }
                }

                if let Some(abb) = AbbreviationConverter::convert(mid_main) {
                    let padded_abb = format!("{prefix_bangla}{abb}{suffix_bangla}");
                    if seen.insert(padded_abb.clone()) {
                        items.push(CandidateItem {
                            text: padded_abb,
                            source: CandidateSource::Dictionary,
                            score: 200,
                        });
                    }
                }
            }
        }

        if seen.insert(self.raw_buffer.clone()) {
            items.push(CandidateItem {
                text: self.raw_buffer.clone(),
                source: CandidateSource::Raw,
                score: 0,
            });
        }

        items
    }

    /// Commits the current preview text and clears composition buffers.
    pub fn commit_word(&mut self) -> String {
        let committed = self.committed_preview.clone();
        self.reset();
        committed
    }

    /// Resets composition state (e.g., on Space, Enter, navigation key, or focus loss).
    pub fn reset(&mut self) {
        self.raw_buffer.clear();
        self.committed_preview.clear();
        self.selected_candidate = None;
        tracing::debug!("phonetic session reset");
    }

    fn select_default_candidate_text(&self, candidates: &[CandidateItem]) -> String {
        if candidates.is_empty() {
            return String::new();
        }

        let (_, mid_main, _) = cut_text_session(&self.raw_buffer);

        if self.options.save_candidates {
            if let Some(pref) = self.candidate_prefs.get(mid_main) {
                let target = escape_special_chars(pref);
                if let Some(found) = candidates
                    .iter()
                    .find(|c| escape_special_chars(&c.text) == target)
                {
                    return found.text.clone();
                }
            }
        }

        let autocorrect_item = candidates
            .iter()
            .find(|c| c.source == CandidateSource::AutoCorrect);
        let phonetic_item = candidates
            .iter()
            .find(|c| c.source == CandidateSource::Phonetic);
        let first_dict = candidates
            .iter()
            .find(|c| c.source == CandidateSource::Dictionary);

        if self.options.mode == PhoneticMode::OnlyChar {
            if self.options.autocorrect_enabled {
                if let Some(ac) = autocorrect_item {
                    return ac.text.clone();
                }
            }
            if let Some(ph) = phonetic_item {
                return ph.text.clone();
            }
            return candidates[0].text.clone();
        }

        if self.options.autocorrect_enabled {
            if let Some(ac) = autocorrect_item {
                return ac.text.clone();
            }
        }

        if self.options.mode == PhoneticMode::Dictionary && mid_main.chars().count() > 1 {
            if let Some(dict) = first_dict {
                return dict.text.clone();
            }
        }

        phonetic_item
            .map(|p| p.text.clone())
            .unwrap_or_else(|| candidates[0].text.clone())
    }
}

impl Default for PhoneticSession {
    fn default() -> Self {
        Self::new(PhoneticOptions::default())
    }
}

/// Strips punctuation characters when matching saved candidate selections,
/// mirroring `TE2BCharBased.EscapeSpecialCharacters`.
pub fn escape_special_chars(input: &str) -> String {
    input
        .chars()
        .filter(|&c| {
            !matches!(
                c,
                '\\' | '|'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '^'
                    | '$'
                    | '*'
                    | '+'
                    | '?'
                    | '.'
                    | '~'
                    | '!'
                    | '@'
                    | '#'
                    | '%'
                    | '&'
                    | '-'
                    | '_'
                    | '='
                    | '\''
                    | '"'
                    | ';'
                    | '<'
                    | '>'
                    | '/'
                    | ','
                    | ':'
                    | '`'
            ) && c != TAKA
                && c != DARI
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use super::*;

    struct CountingMockProvider {
        calls: Arc<AtomicUsize>,
    }

    impl PhoneticSuggestionProvider for CountingMockProvider {
        fn suggest(&self, raw_middle: &str, _phonetic_bangla: &str) -> Vec<String> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            match raw_middle {
                "a" => vec!["আ".into()],
                "am" => vec!["আম".into(), "আমার".into()],
                "ami" => vec!["আমি".into(), "আমির".into()],
                _ => Vec::new(),
            }
        }
    }

    #[test]
    fn push_and_pop_with_candidates_match_legacy_methods_and_call_provider_once() {
        let calls_combined = Arc::new(AtomicUsize::new(0));
        let calls_legacy = Arc::new(AtomicUsize::new(0));

        let mut combined = PhoneticSession::new(PhoneticOptions {
            mode: PhoneticMode::Dictionary,
            ..PhoneticOptions::default()
        });
        combined.set_suggestion_provider(Some(Box::new(CountingMockProvider {
            calls: Arc::clone(&calls_combined),
        })));

        let mut legacy = PhoneticSession::new(PhoneticOptions {
            mode: PhoneticMode::Dictionary,
            ..PhoneticOptions::default()
        });
        legacy.set_suggestion_provider(Some(Box::new(CountingMockProvider {
            calls: Arc::clone(&calls_legacy),
        })));

        for ch in ['a', 'm', 'i'] {
            let (delta_combined, cands_combined) = combined
                .push_char_with_candidates(ch)
                .expect("push_char_with_candidates should succeed");
            let delta_legacy = legacy.push_char(ch).expect("push_char should succeed");
            let cands_legacy = legacy.candidates();

            assert_eq!(delta_combined, delta_legacy);
            assert_eq!(cands_combined, cands_legacy);
            assert_eq!(combined.committed_preview(), legacy.committed_preview());
            assert_eq!(combined.raw_buffer(), legacy.raw_buffer());
        }

        // Single search per keystroke in combined path vs two per keystroke in legacy + candidates().
        assert_eq!(calls_combined.load(Ordering::Relaxed), 3);
        assert_eq!(calls_legacy.load(Ordering::Relaxed), 6);

        // Pop step-by-step all the way to empty, plus one extra pop on empty.
        for _ in 0..4 {
            let (delta_combined, cands_combined) = combined.pop_char_with_candidates();
            let delta_legacy = legacy.pop_char();
            let cands_legacy = legacy.candidates();

            assert_eq!(delta_combined, delta_legacy);
            assert_eq!(cands_combined, cands_legacy);
            assert_eq!(combined.committed_preview(), legacy.committed_preview());
            assert_eq!(combined.raw_buffer(), legacy.raw_buffer());
        }

        assert!(combined.raw_buffer().is_empty());
        assert!(combined.committed_preview().is_empty());
        assert_eq!(calls_combined.load(Ordering::Relaxed), 5);
        assert_eq!(calls_legacy.load(Ordering::Relaxed), 10);
    }

    #[test]
    fn push_and_pop_with_candidates_respect_saved_preferences_and_autocorrect() {
        let mut combined = PhoneticSession::new(PhoneticOptions::default());
        combined.autocorrect_mut().add_entry("ami", "আমি!");

        let mut legacy = PhoneticSession::new(PhoneticOptions::default());
        legacy.autocorrect_mut().add_entry("ami", "আমি!");

        for ch in ['a', 'm', 'i'] {
            let (dc, cc) = combined.push_char_with_candidates(ch).unwrap();
            let dl = legacy.push_char(ch).unwrap();
            let cl = legacy.candidates();
            assert_eq!(dc, dl);
            assert_eq!(cc, cl);
        }

        assert_eq!(combined.committed_preview(), "আমি!");
        let (dc_pop, cc_pop) = combined.pop_char_with_candidates();
        let dl_pop = legacy.pop_char();
        let cl_pop = legacy.candidates();
        assert_eq!(dc_pop, dl_pop);
        assert_eq!(cc_pop, cl_pop);
    }
}
