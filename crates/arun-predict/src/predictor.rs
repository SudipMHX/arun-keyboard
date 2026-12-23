//! Context-aware privacy-first Bangla next-word and prefix predictor.

use std::collections::HashMap;
use std::mem::{size_of, size_of_val};

type WeightedWordList = Box<[(&'static str, u32)]>;
type BigramTable = HashMap<&'static str, WeightedWordList>;
type TrigramTable = HashMap<(&'static str, &'static str), WeightedWordList>;

use serde::{Deserialize, Serialize};

use crate::error::PredictorError;
use crate::ngram_seed::{STARTER_BIGRAMS, STARTER_TRIGRAMS, STARTER_UNIGRAMS};
use crate::privacy::PrivacyGuard;
use crate::spell::CustomDictionary;
use crate::store::{LearningStore, PredictionItem};
use crate::trie::RadixTrie;

/// Typing context passed to [`NextWordPredictor::predict`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PredictionContext<'a> {
    /// Two words before the current cursor position (if available).
    pub prev2: Option<&'a str>,
    /// Immediately preceding committed word (if available).
    pub prev1: Option<&'a str>,
    /// Current uncommitted Bangla word prefix (empty string after space/commit).
    pub prefix: &'a str,
}

/// Measured memory footprint of the in-memory prediction engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredictorMemoryStats {
    /// Memory used by the compressed unigram [`RadixTrie`].
    pub trie_bytes: usize,
    /// Memory used by the starter bigram lookup index.
    pub bigram_bytes: usize,
    /// Memory used by the starter trigram lookup index.
    pub trigram_bytes: usize,
    /// Sum of `trie_bytes + bigram_bytes + trigram_bytes`.
    pub total_bytes: usize,
}

/// Privacy-first Bangla next-word and prefix completion engine combining:
/// - Compact starter unigram [`RadixTrie`] + bigram/trigram tables
/// - Optional [`CustomDictionary`] / user words
/// - Optional personal SQLite [`LearningStore`] with trigram -> bigram -> unigram backoff
#[derive(Debug, Clone)]
pub struct NextWordPredictor {
    trie: RadixTrie,
    bigrams: BigramTable,
    trigrams: TrigramTable,
    top_starter_unigrams: WeightedWordList,
}

impl Default for NextWordPredictor {
    fn default() -> Self {
        Self::new()
    }
}

impl NextWordPredictor {
    /// Creates a [`NextWordPredictor`] loaded with the compact Bangla starter corpus.
    pub fn new() -> Self {
        let trie = Self::build_starter_trie();
        let bigrams = Self::build_bigram_table();
        let trigrams = Self::build_trigram_table();
        let top_starter_unigrams = Self::build_top_starter_unigrams();
        Self {
            trie,
            bigrams,
            trigrams,
            top_starter_unigrams,
        }
    }

    /// Creates a [`NextWordPredictor`] pre-seeded with a [`CustomDictionary`] and `personal_words`.
    pub fn with_user_dictionary(custom_dict: &CustomDictionary, personal_words: &[String]) -> Self {
        let mut predictor = Self::new();
        for word in custom_dict.words() {
            predictor.add_user_word(word);
        }
        for word in personal_words {
            predictor.add_user_word(word);
        }
        predictor
    }

    /// Synchronizes user-word frequencies into the in-memory [`RadixTrie`].
    pub fn sync_user_words(&mut self, words: &[(String, u32)]) {
        for (word, freq) in words {
            let w = word.trim();
            if w.is_empty() {
                continue;
            }
            let weight = (*freq).max(1);
            if let Some((existing_freq, is_user)) = self.trie.get(w) {
                let merged = if is_user {
                    existing_freq.max(weight)
                } else {
                    existing_freq.saturating_add(weight)
                };
                self.trie.insert(w, merged, true);
            } else {
                self.trie.insert(w, weight, true);
            }
        }
    }

    /// Adds or boosts a single user word in the in-memory [`RadixTrie`].
    pub fn add_user_word(&mut self, word: &str) {
        self.trie.boost(word, 1, true);
    }

    /// Removes a word from the in-memory [`RadixTrie`].
    pub fn remove_user_word(&mut self, word: &str) {
        self.trie.remove(word);
    }

    /// Returns `true` if `word` is present in the in-memory [`RadixTrie`].
    pub fn contains_word(&self, word: &str) -> bool {
        self.trie.contains(word)
    }

    /// Predicts up to `max_suggestions.min(5)` ranked Bangla words for `ctx`.
    ///
    /// Privacy rules:
    /// - Returns empty immediately when `max_suggestions == 0`, `is_password_field == true`,
    ///   or `guard.is_app_excluded(active_app) == true` (no SQLite reads occur).
    /// - When `guard.is_learning_paused()` is `true` (and context is not password/excluded),
    ///   read-only predictions still operate normally.
    pub fn predict(
        &self,
        ctx: &PredictionContext<'_>,
        store: Option<&LearningStore>,
        guard: &PrivacyGuard,
        is_password_field: bool,
        active_app: Option<&str>,
        max_suggestions: usize,
    ) -> Vec<PredictionItem> {
        if max_suggestions == 0 {
            return Vec::new();
        }
        if is_password_field || guard.is_app_excluded(active_app) {
            return Vec::new();
        }

        let cap = max_suggestions.min(5);
        let prev2 = ctx.prev2.map(str::trim).filter(|s| !s.is_empty());
        let prev1 = ctx.prev1.map(str::trim).filter(|s| !s.is_empty());
        let prefix = ctx.prefix.trim();

        let mut candidates: HashMap<String, (u64, f64)> = HashMap::with_capacity(32);

        if prefix.is_empty() {
            self.collect_next_word_candidates(prev2, prev1, store, cap, &mut candidates);
            if let Some(p1) = prev1 {
                if candidates.len() > 1 {
                    candidates.remove(p1);
                }
            }
        } else {
            self.collect_prefix_candidates(prev2, prev1, prefix, store, &mut candidates);
        }

        let mut ranked: Vec<PredictionItem> = candidates
            .into_iter()
            .map(|(word, (frequency, score))| PredictionItem {
                word,
                frequency,
                score,
            })
            .collect();

        ranked.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| b.frequency.cmp(&a.frequency))
                .then_with(|| a.word.cmp(&b.word))
        });
        ranked.truncate(cap);
        ranked
    }

    /// Atomically records `(prev2, prev1, word)` into `store` (when permitted by `guard`)
    /// and boosts `word` in the in-memory [`RadixTrie`].
    ///
    /// Returns `Ok(true)` if recorded, or `Ok(false)` if suppressed by `guard`.
    #[allow(clippy::too_many_arguments)]
    pub fn record_committed_sequence(
        &mut self,
        store: &LearningStore,
        guard: &PrivacyGuard,
        is_password_field: bool,
        active_app: Option<&str>,
        prev2: Option<&str>,
        prev1: Option<&str>,
        word: &str,
        timestamp_unix: i64,
    ) -> Result<bool, PredictorError> {
        if guard.should_suppress(is_password_field, active_app) {
            return Ok(false);
        }
        let word = word.trim();
        if word.is_empty() {
            return Err(PredictorError::InvalidInput(
                "word must not be empty".into(),
            ));
        }

        store.record_sequence(prev2, prev1, word, timestamp_unix)?;
        self.trie.boost(word, 1, true);
        Ok(true)
    }

    /// Clears all learned entries from `store` and resets the in-memory [`RadixTrie`]
    /// back to the starter baseline.
    pub fn clear_learned(&mut self, store: &LearningStore) -> Result<(), PredictorError> {
        store.clear_all()?;
        self.trie = Self::build_starter_trie();
        Ok(())
    }

    /// Seeds the built-in curated Bangla starter corpus (`unigrams`, `bigrams`, `trigrams`)
    /// into SQLite `store` and syncs all entries into the in-memory [`RadixTrie`].
    pub fn seed_starter_into_store(
        &mut self,
        store: &LearningStore,
        timestamp_unix: i64,
    ) -> Result<crate::store::LearnedStats, PredictorError> {
        let stats = store.seed_starter_corpus(
            STARTER_UNIGRAMS,
            STARTER_BIGRAMS,
            STARTER_TRIGRAMS,
            timestamp_unix,
        )?;
        if let Ok(all) = store.all_user_words() {
            let synced: Vec<(String, u32)> = all
                .into_iter()
                .map(|(w, f)| (w, f.min(u64::from(u32::MAX)) as u32))
                .collect();
            self.sync_user_words(&synced);
        }
        Ok(stats)
    }

    /// Trains `store` and the in-memory [`RadixTrie`] from free-form Bangla sentences/text.
    pub fn train_text_into_store(
        &mut self,
        store: &LearningStore,
        text: &str,
        timestamp_unix: i64,
    ) -> Result<(crate::store::LearnedStats, usize), PredictorError> {
        let (stats, count) = store.train_from_text(text, timestamp_unix)?;
        if let Ok(all) = store.all_user_words() {
            let synced: Vec<(String, u32)> = all
                .into_iter()
                .map(|(w, f)| (w, f.min(u64::from(u32::MAX)) as u32))
                .collect();
            self.sync_user_words(&synced);
        }
        Ok((stats, count))
    }

    /// Adds a custom `(context -> next_word)` prediction rule into SQLite `store` and syncs `self.trie`.
    pub fn add_custom_next_word(
        &mut self,
        store: &LearningStore,
        context: &str,
        next_word: &str,
        timestamp_unix: i64,
    ) -> Result<(), PredictorError> {
        store.add_custom_phrase(context, next_word, timestamp_unix)?;
        let clean = next_word.trim();
        if !clean.is_empty() {
            self.trie.boost(clean, 1, true);
        }
        Ok(())
    }

    /// Measures the in-memory byte footprint of the predictor's trie and n-gram tables.
    pub fn memory_usage_bytes(&self) -> PredictorMemoryStats {
        let trie_bytes =
            self.trie.estimated_memory_bytes() + size_of_val(&*self.top_starter_unigrams);

        let bigram_buckets =
            self.bigrams.capacity() * (size_of::<(&'static str, WeightedWordList)>() + 1);
        let bigram_slices: usize = self
            .bigrams
            .values()
            .map(|slice| size_of_val(&**slice))
            .sum();
        let bigram_bytes = size_of::<BigramTable>() + bigram_buckets + bigram_slices;

        let trigram_buckets = self.trigrams.capacity()
            * (size_of::<((&'static str, &'static str), WeightedWordList)>() + 1);
        let trigram_slices: usize = self
            .trigrams
            .values()
            .map(|slice| size_of_val(&**slice))
            .sum();
        let trigram_bytes = size_of::<TrigramTable>() + trigram_buckets + trigram_slices;

        let total_bytes = trie_bytes + bigram_bytes + trigram_bytes;
        PredictorMemoryStats {
            trie_bytes,
            bigram_bytes,
            trigram_bytes,
            total_bytes,
        }
    }

    fn collect_next_word_candidates(
        &self,
        prev2: Option<&str>,
        prev1: Option<&str>,
        store: Option<&LearningStore>,
        cap: usize,
        candidates: &mut HashMap<String, (u64, f64)>,
    ) {
        // 1. Trigram context (prev2, prev1)
        if let (Some(w1), Some(w2)) = (prev2, prev1) {
            if let Some(store) = store {
                if let Ok(items) = store.suggest_trigrams(w1, w2, 16) {
                    for item in items {
                        let score = 10_000_000.0 + 1000.0 * (item.frequency as f64);
                        add_candidate(candidates, item.word, item.frequency, score);
                    }
                }
            }
            if let Some(entries) = self.trigrams.get(&(w1, w2)) {
                for &(word, weight) in entries.iter() {
                    let score = 1_000_000.0 + 1000.0 * (weight as f64);
                    add_candidate(candidates, word.to_owned(), weight as u64, score);
                }
            }
        }

        // 2. Bigram context (prev1)
        if let Some(w1) = prev1 {
            if let Some(store) = store {
                if let Ok(items) = store.suggest_next_words(w1, 16) {
                    for item in items {
                        let score = 100_000.0 + 100.0 * (item.frequency as f64);
                        add_candidate(candidates, item.word, item.frequency, score);
                    }
                }
            }
            if let Some(entries) = self.bigrams.get(w1) {
                for &(word, weight) in entries.iter() {
                    let score = 10_000.0 + 100.0 * (weight as f64);
                    add_candidate(candidates, word.to_owned(), weight as u64, score);
                }
            }
        }

        // 3. Personal SQLite / user-dict unigrams
        if let Some(store) = store {
            if let Ok(items) = store.top_user_words(16) {
                for item in items {
                    let score = 1_000.0 + 10.0 * (item.frequency as f64);
                    add_candidate(candidates, item.word, item.frequency, score);
                }
            }
        }
        if candidates.len() < cap {
            for entry in self.trie.prefix_matches("", 16) {
                if entry.is_user_word {
                    let score = 1_000.0 + 10.0 * (entry.frequency as f64);
                    add_candidate(candidates, entry.word, entry.frequency as u64, score);
                }
            }
        }

        // 4. Starter unigram fallback
        if candidates.len() < cap + 1 {
            for &(word, weight) in self.top_starter_unigrams.iter() {
                let score = 10.0 + (weight as f64) * 0.1;
                add_candidate(candidates, word.to_owned(), weight as u64, score);
            }
        }
    }

    fn collect_prefix_candidates(
        &self,
        prev2: Option<&str>,
        prev1: Option<&str>,
        prefix: &str,
        store: Option<&LearningStore>,
        candidates: &mut HashMap<String, (u64, f64)>,
    ) {
        // 1. In-memory RadixTrie prefix matches
        for entry in self.trie.prefix_matches(prefix, 64) {
            let score = if entry.is_user_word {
                1_000.0 + 10.0 * (entry.frequency as f64)
            } else {
                10.0 + (entry.frequency as f64) * 0.1
            };
            add_candidate(candidates, entry.word, entry.frequency as u64, score);
        }

        // 2. Personal SQLite prefix matches
        if let Some(store) = store {
            if let Ok(items) = store.prefix_user_words(prefix, 32) {
                for item in items {
                    let score = 2_000.0 + 10.0 * (item.frequency as f64);
                    add_candidate(candidates, item.word, item.frequency, score);
                }
            }
        }

        // 3. Context boost for trigram (prev2, prev1) matching prefix
        if let (Some(w1), Some(w2)) = (prev2, prev1) {
            if let Some(store) = store {
                if let Ok(items) = store.suggest_trigrams(w1, w2, 16) {
                    for item in items {
                        if item.word.starts_with(prefix) {
                            let score = 10_000_000.0 + 1000.0 * (item.frequency as f64);
                            add_candidate(candidates, item.word, item.frequency, score);
                        }
                    }
                }
            }
            if let Some(entries) = self.trigrams.get(&(w1, w2)) {
                for &(word, weight) in entries.iter() {
                    if word.starts_with(prefix) {
                        let score = 1_000_000.0 + 1000.0 * (weight as f64);
                        add_candidate(candidates, word.to_owned(), weight as u64, score);
                    }
                }
            }
        }

        // 4. Context boost for bigram (prev1) matching prefix
        if let Some(w1) = prev1 {
            if let Some(store) = store {
                if let Ok(items) = store.suggest_next_words(w1, 16) {
                    for item in items {
                        if item.word.starts_with(prefix) {
                            let score = 100_000.0 + 100.0 * (item.frequency as f64);
                            add_candidate(candidates, item.word, item.frequency, score);
                        }
                    }
                }
            }
            if let Some(entries) = self.bigrams.get(w1) {
                for &(word, weight) in entries.iter() {
                    if word.starts_with(prefix) {
                        let score = 10_000.0 + 100.0 * (weight as f64);
                        add_candidate(candidates, word.to_owned(), weight as u64, score);
                    }
                }
            }
        }
    }

    fn build_starter_trie() -> RadixTrie {
        let mut trie = RadixTrie::new();
        for &(word, freq) in STARTER_UNIGRAMS {
            trie.insert(word, freq, false);
        }
        // Ensure all words referenced in starter n-grams are also searchable by prefix.
        for &(w1, w2, _) in STARTER_BIGRAMS {
            if !trie.contains(w1) {
                trie.insert(w1, 20, false);
            }
            if !trie.contains(w2) {
                trie.insert(w2, 20, false);
            }
        }
        for &(w1, w2, w3, _) in STARTER_TRIGRAMS {
            for w in [w1, w2, w3] {
                if !trie.contains(w) {
                    trie.insert(w, 20, false);
                }
            }
        }
        trie
    }

    fn build_bigram_table() -> BigramTable {
        let mut grouped: HashMap<&'static str, Vec<(&'static str, u32)>> = HashMap::new();
        for &(prev, next, weight) in STARTER_BIGRAMS {
            grouped.entry(prev).or_default().push((next, weight));
        }
        grouped
            .into_iter()
            .map(|(k, mut v)| {
                v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
                (k, v.into_boxed_slice())
            })
            .collect()
    }

    fn build_trigram_table() -> TrigramTable {
        let mut grouped: HashMap<(&'static str, &'static str), Vec<(&'static str, u32)>> =
            HashMap::new();
        for &(w1, w2, next, weight) in STARTER_TRIGRAMS {
            grouped.entry((w1, w2)).or_default().push((next, weight));
        }
        grouped
            .into_iter()
            .map(|(k, mut v)| {
                v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
                (k, v.into_boxed_slice())
            })
            .collect()
    }

    fn build_top_starter_unigrams() -> WeightedWordList {
        let mut all: Vec<(&'static str, u32)> = STARTER_UNIGRAMS.to_vec();
        all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        all.truncate(16);
        all.into_boxed_slice()
    }
}

fn add_candidate(map: &mut HashMap<String, (u64, f64)>, word: String, frequency: u64, score: f64) {
    let entry = map.entry(word).or_insert((0, 0.0));
    entry.0 = entry.0.max(frequency);
    entry.1 += score;
}
