//! SQLite-backed local unigram and bigram learning store for next-word prediction.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::PredictorError;
use crate::privacy::PrivacyGuard;

/// Next-word prediction suggestion returned by [`LearningStore`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PredictionItem {
    /// Suggested Bangla word.
    pub word: String,
    /// Observed usage frequency in the local store.
    pub frequency: u64,
    /// Normalized ranking score.
    pub score: f64,
}

/// Aggregated counts of learned entries in [`LearningStore`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LearnedStats {
    /// Distinct unigram words in `user_words`.
    pub word_count: u64,
    /// Distinct bigrams in `learned_bigrams`.
    pub bigram_count: u64,
    /// Distinct trigrams in `learned_trigrams`.
    pub trigram_count: u64,
}

/// Stored bigram rule `(prev_word -> next_word)` from `learned_bigrams`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnedBigramEntry {
    pub prev_word: String,
    pub next_word: String,
    pub frequency: u64,
}

/// Stored trigram rule `(w1 w2 -> next_word)` from `learned_trigrams`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnedTrigramEntry {
    pub w1: String,
    pub w2: String,
    pub next_word: String,
    pub frequency: u64,
}

/// Snapshot of top unigram, bigram, and trigram entries inside [`LearningStore`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LearnedDbEntries {
    pub top_words: Vec<PredictionItem>,
    pub top_bigrams: Vec<LearnedBigramEntry>,
    pub top_trigrams: Vec<LearnedTrigramEntry>,
}

/// Local privacy-respecting SQLite store for user unigrams (`user_words`),
/// bigrams (`learned_bigrams`), and trigrams (`learned_trigrams`).
#[derive(Debug)]
pub struct LearningStore {
    conn: Connection,
}

impl LearningStore {
    /// Opens an ephemeral in-memory [`LearningStore`] and initializes its schema.
    pub fn open_in_memory() -> Result<Self, PredictorError> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init_schema()?;
        tracing::debug!("in-memory learning store initialized");
        Ok(store)
    }

    /// Opens or creates a persistent file-backed [`LearningStore`] at `path`.
    pub fn open_file(path: impl AsRef<Path>) -> Result<Self, PredictorError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(arun_core::ArunError::from)?;
            }
        }
        let conn = Connection::open(path)?;
        let store = Self { conn };
        store.init_schema()?;
        tracing::debug!("file-backed learning store initialized");
        Ok(store)
    }

    fn init_schema(&self) -> Result<(), PredictorError> {
        self.conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS user_words (
                word TEXT PRIMARY KEY,
                frequency INTEGER NOT NULL DEFAULT 1,
                last_used_unix INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS learned_bigrams (
                prev_word TEXT NOT NULL,
                next_word TEXT NOT NULL,
                frequency INTEGER NOT NULL DEFAULT 1,
                last_used_unix INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (prev_word, next_word)
            );
            CREATE INDEX IF NOT EXISTS idx_learned_bigrams_prev_freq
                ON learned_bigrams (prev_word, frequency DESC, last_used_unix DESC);
            CREATE TABLE IF NOT EXISTS learned_trigrams (
                w1 TEXT NOT NULL,
                w2 TEXT NOT NULL,
                next_word TEXT NOT NULL,
                frequency INTEGER NOT NULL DEFAULT 1,
                last_used_unix INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (w1, w2, next_word)
            );
            CREATE INDEX IF NOT EXISTS idx_learned_trigrams_ctx
                ON learned_trigrams (w1, w2, frequency DESC, last_used_unix DESC);
            ",
        )?;
        Ok(())
    }

    /// Records or increments a unigram in `user_words` using parameterized SQL.
    pub fn record_word(&self, word: &str, timestamp_unix: i64) -> Result<(), PredictorError> {
        let word = word.trim();
        if word.is_empty() {
            return Err(PredictorError::InvalidInput(
                "word must not be empty".into(),
            ));
        }

        self.conn.execute(
            "INSERT INTO user_words (word, frequency, last_used_unix)
             VALUES (?1, 1, ?2)
             ON CONFLICT(word) DO UPDATE SET
                 frequency = frequency + 1,
                 last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
            params![word, timestamp_unix],
        )?;
        Ok(())
    }

    /// Records a unigram only if `guard` permits learning in the current context.
    ///
    /// Returns `Ok(true)` if recorded, or `Ok(false)` if suppressed by privacy controls.
    pub fn record_word_guarded(
        &self,
        guard: &PrivacyGuard,
        is_password_field: bool,
        active_app: Option<&str>,
        word: &str,
        timestamp_unix: i64,
    ) -> Result<bool, PredictorError> {
        if guard.should_suppress(is_password_field, active_app) {
            return Ok(false);
        }
        self.record_word(word, timestamp_unix)?;
        Ok(true)
    }

    /// Records or increments a bigram `(prev_word -> next_word)` in `learned_bigrams`.
    pub fn record_bigram(
        &self,
        prev_word: &str,
        next_word: &str,
        timestamp_unix: i64,
    ) -> Result<(), PredictorError> {
        let prev_word = prev_word.trim();
        let next_word = next_word.trim();
        if prev_word.is_empty() || next_word.is_empty() {
            return Err(PredictorError::InvalidInput(
                "bigram words must not be empty".into(),
            ));
        }

        self.conn.execute(
            "INSERT INTO learned_bigrams (prev_word, next_word, frequency, last_used_unix)
             VALUES (?1, ?2, 1, ?3)
             ON CONFLICT(prev_word, next_word) DO UPDATE SET
                 frequency = frequency + 1,
                 last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
            params![prev_word, next_word, timestamp_unix],
        )?;
        Ok(())
    }

    /// Records a bigram only if `guard` permits learning in the current context.
    pub fn record_bigram_guarded(
        &self,
        guard: &PrivacyGuard,
        is_password_field: bool,
        active_app: Option<&str>,
        prev_word: &str,
        next_word: &str,
        timestamp_unix: i64,
    ) -> Result<bool, PredictorError> {
        if guard.should_suppress(is_password_field, active_app) {
            return Ok(false);
        }
        self.record_bigram(prev_word, next_word, timestamp_unix)?;
        Ok(true)
    }

    /// Records or increments a trigram `(w1, w2 -> next_word)` in `learned_trigrams`.
    pub fn record_trigram(
        &self,
        w1: &str,
        w2: &str,
        next_word: &str,
        timestamp_unix: i64,
    ) -> Result<(), PredictorError> {
        let w1 = w1.trim();
        let w2 = w2.trim();
        let next_word = next_word.trim();
        if w1.is_empty() || w2.is_empty() || next_word.is_empty() {
            return Err(PredictorError::InvalidInput(
                "trigram words must not be empty".into(),
            ));
        }

        self.conn.execute(
            "INSERT INTO learned_trigrams (w1, w2, next_word, frequency, last_used_unix)
             VALUES (?1, ?2, ?3, 1, ?4)
             ON CONFLICT(w1, w2, next_word) DO UPDATE SET
                 frequency = frequency + 1,
                 last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
            params![w1, w2, next_word, timestamp_unix],
        )?;
        Ok(())
    }

    /// Records a trigram only if `guard` permits learning in the current context.
    #[allow(clippy::too_many_arguments)]
    pub fn record_trigram_guarded(
        &self,
        guard: &PrivacyGuard,
        is_password_field: bool,
        active_app: Option<&str>,
        w1: &str,
        w2: &str,
        next_word: &str,
        timestamp_unix: i64,
    ) -> Result<bool, PredictorError> {
        if guard.should_suppress(is_password_field, active_app) {
            return Ok(false);
        }
        self.record_trigram(w1, w2, next_word, timestamp_unix)?;
        Ok(true)
    }

    /// Atomically records unigram `word`, optional bigram `(prev1, word)`, and optional
    /// trigram `(prev2, prev1, word)` inside a single SQLite transaction.
    pub fn record_sequence(
        &self,
        prev2: Option<&str>,
        prev1: Option<&str>,
        word: &str,
        timestamp_unix: i64,
    ) -> Result<(), PredictorError> {
        let word = word.trim();
        if word.is_empty() {
            return Err(PredictorError::InvalidInput(
                "word must not be empty".into(),
            ));
        }
        let prev1 = prev1.map(str::trim).filter(|s| !s.is_empty());
        let prev2 = prev2.map(str::trim).filter(|s| !s.is_empty());

        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO user_words (word, frequency, last_used_unix)
             VALUES (?1, 1, ?2)
             ON CONFLICT(word) DO UPDATE SET
                 frequency = frequency + 1,
                 last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
            params![word, timestamp_unix],
        )?;

        if let Some(p1) = prev1 {
            tx.execute(
                "INSERT INTO learned_bigrams (prev_word, next_word, frequency, last_used_unix)
                 VALUES (?1, ?2, 1, ?3)
                 ON CONFLICT(prev_word, next_word) DO UPDATE SET
                     frequency = frequency + 1,
                     last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
                params![p1, word, timestamp_unix],
            )?;

            if let Some(p2) = prev2 {
                tx.execute(
                    "INSERT INTO learned_trigrams (w1, w2, next_word, frequency, last_used_unix)
                     VALUES (?1, ?2, ?3, 1, ?4)
                     ON CONFLICT(w1, w2, next_word) DO UPDATE SET
                         frequency = frequency + 1,
                         last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
                    params![p2, p1, word, timestamp_unix],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Queries the frequency of a word in `user_words`.
    pub fn word_frequency(&self, word: &str) -> Result<u64, PredictorError> {
        let freq: Option<i64> = self
            .conn
            .query_row(
                "SELECT frequency FROM user_words WHERE word = ?1",
                params![word.trim()],
                |row| row.get(0),
            )
            .optional()?;
        Ok(freq.unwrap_or(0).max(0) as u64)
    }

    /// Returns up to `limit` predicted next words following `prev_word`, ordered by frequency.
    pub fn suggest_next_words(
        &self,
        prev_word: &str,
        limit: usize,
    ) -> Result<Vec<PredictionItem>, PredictorError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let prev_word = prev_word.trim();
        if prev_word.is_empty() {
            return Ok(Vec::new());
        }

        let mut stmt = self.conn.prepare(
            "SELECT next_word, frequency
             FROM learned_bigrams
             WHERE prev_word = ?1
             ORDER BY frequency DESC, last_used_unix DESC, next_word ASC
             LIMIT ?2",
        )?;

        let rows = stmt.query_map(params![prev_word, limit as i64], |row| {
            let word: String = row.get(0)?;
            let freq_raw: i64 = row.get(1)?;
            let frequency = freq_raw.max(0) as u64;
            Ok(PredictionItem {
                word,
                frequency,
                score: frequency as f64,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Returns up to `limit` predicted next words following `(w1, w2)`, ordered by frequency.
    pub fn suggest_trigrams(
        &self,
        w1: &str,
        w2: &str,
        limit: usize,
    ) -> Result<Vec<PredictionItem>, PredictorError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let w1 = w1.trim();
        let w2 = w2.trim();
        if w1.is_empty() || w2.is_empty() {
            return Ok(Vec::new());
        }

        let mut stmt = self.conn.prepare(
            "SELECT next_word, frequency
             FROM learned_trigrams
             WHERE w1 = ?1 AND w2 = ?2
             ORDER BY frequency DESC, last_used_unix DESC, next_word ASC
             LIMIT ?3",
        )?;

        let rows = stmt.query_map(params![w1, w2, limit as i64], |row| {
            let word: String = row.get(0)?;
            let freq_raw: i64 = row.get(1)?;
            let frequency = freq_raw.max(0) as u64;
            Ok(PredictionItem {
                word,
                frequency,
                score: frequency as f64,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Returns up to `limit` highest-frequency words in `user_words`.
    pub fn top_user_words(&self, limit: usize) -> Result<Vec<PredictionItem>, PredictorError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT word, frequency
             FROM user_words
             ORDER BY frequency DESC, last_used_unix DESC, word ASC
             LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit as i64], |row| {
            let word: String = row.get(0)?;
            let freq_raw: i64 = row.get(1)?;
            let frequency = freq_raw.max(0) as u64;
            Ok(PredictionItem {
                word,
                frequency,
                score: frequency as f64,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Returns up to `limit` words in `user_words` starting with `prefix`, ordered by frequency.
    pub fn prefix_user_words(
        &self,
        prefix: &str,
        limit: usize,
    ) -> Result<Vec<PredictionItem>, PredictorError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let prefix = prefix.trim();
        if prefix.is_empty() {
            return self.top_user_words(limit);
        }

        let char_len = prefix.chars().count() as i64;
        let mut stmt = self.conn.prepare(
            "SELECT word, frequency
             FROM user_words
             WHERE substr(word, 1, ?2) = ?1
             ORDER BY frequency DESC, last_used_unix DESC, word ASC
             LIMIT ?3",
        )?;

        let rows = stmt.query_map(params![prefix, char_len, limit as i64], |row| {
            let word: String = row.get(0)?;
            let freq_raw: i64 = row.get(1)?;
            let frequency = freq_raw.max(0) as u64;
            Ok(PredictionItem {
                word,
                frequency,
                score: frequency as f64,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Returns all `(word, frequency)` entries in `user_words` ordered by descending frequency.
    pub fn all_user_words(&self) -> Result<Vec<(String, u64)>, PredictorError> {
        let mut stmt = self.conn.prepare(
            "SELECT word, frequency
             FROM user_words
             ORDER BY frequency DESC, word ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let word: String = row.get(0)?;
            let freq_raw: i64 = row.get(1)?;
            Ok((word, freq_raw.max(0) as u64))
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Returns aggregated counts of learned unigrams, bigrams, and trigrams.
    pub fn learned_stats(&self) -> Result<LearnedStats, PredictorError> {
        let (word_count, bigram_count, trigram_count): (i64, i64, i64) = self.conn.query_row(
            "SELECT
                (SELECT COUNT(*) FROM user_words),
                (SELECT COUNT(*) FROM learned_bigrams),
                (SELECT COUNT(*) FROM learned_trigrams)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(LearnedStats {
            word_count: word_count.max(0) as u64,
            bigram_count: bigram_count.max(0) as u64,
            trigram_count: trigram_count.max(0) as u64,
        })
    }

    /// Clears all learned unigram, bigram, and trigram history atomically.
    pub fn clear_all(&self) -> Result<(), PredictorError> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM user_words", [])?;
        tx.execute("DELETE FROM learned_bigrams", [])?;
        tx.execute("DELETE FROM learned_trigrams", [])?;
        tx.commit()?;
        Ok(())
    }

    /// Seeds the SQLite database with starter unigrams, bigrams, and trigrams inside a single
    /// transaction without shrinking existing higher user frequencies.
    pub fn seed_starter_corpus(
        &self,
        unigrams: &[(&str, u32)],
        bigrams: &[(&str, &str, u32)],
        trigrams: &[(&str, &str, &str, u32)],
        timestamp_unix: i64,
    ) -> Result<LearnedStats, PredictorError> {
        {
            let tx = self.conn.unchecked_transaction()?;
            {
                let mut stmt_u = tx.prepare(
                    "INSERT INTO user_words (word, frequency, last_used_unix)
                     VALUES (?1, ?2, ?3)
                     ON CONFLICT(word) DO UPDATE SET
                         frequency = MAX(frequency, excluded.frequency),
                         last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
                )?;
                for &(word, freq) in unigrams {
                    let w = word.trim();
                    if !w.is_empty() {
                        stmt_u.execute(params![w, i64::from(freq.max(1)), timestamp_unix])?;
                    }
                }
            }
            {
                let mut stmt_b = tx.prepare(
                    "INSERT INTO learned_bigrams (prev_word, next_word, frequency, last_used_unix)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(prev_word, next_word) DO UPDATE SET
                         frequency = MAX(frequency, excluded.frequency),
                         last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
                )?;
                for &(prev, next, freq) in bigrams {
                    let p = prev.trim();
                    let n = next.trim();
                    if !p.is_empty() && !n.is_empty() {
                        stmt_b.execute(params![p, n, i64::from(freq.max(1)), timestamp_unix])?;
                    }
                }
            }
            {
                let mut stmt_t = tx.prepare(
                    "INSERT INTO learned_trigrams (w1, w2, next_word, frequency, last_used_unix)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(w1, w2, next_word) DO UPDATE SET
                         frequency = MAX(frequency, excluded.frequency),
                         last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
                )?;
                for &(w1, w2, next, freq) in trigrams {
                    let a = w1.trim();
                    let b = w2.trim();
                    let n = next.trim();
                    if !a.is_empty() && !b.is_empty() && !n.is_empty() {
                        stmt_t.execute(params![a, b, n, i64::from(freq.max(1)), timestamp_unix])?;
                    }
                }
            }
            tx.commit()?;
        }
        self.learned_stats()
    }

    /// Tokenizes raw Bangla sentences/text into unigrams, bigrams, and trigrams and records
    /// them atomically into SQLite, returning `(updated_stats, tokens_learned)`.
    pub fn train_from_text(
        &self,
        text: &str,
        timestamp_unix: i64,
    ) -> Result<(LearnedStats, usize), PredictorError> {
        let mut learned_tokens = 0usize;
        {
            let tx = self.conn.unchecked_transaction()?;
            let mut stmt_u = tx.prepare(
                "INSERT INTO user_words (word, frequency, last_used_unix)
                 VALUES (?1, 1, ?2)
                 ON CONFLICT(word) DO UPDATE SET
                     frequency = frequency + 1,
                     last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
            )?;
            let mut stmt_b = tx.prepare(
                "INSERT INTO learned_bigrams (prev_word, next_word, frequency, last_used_unix)
                 VALUES (?1, ?2, 1, ?3)
                 ON CONFLICT(prev_word, next_word) DO UPDATE SET
                     frequency = frequency + 1,
                     last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
            )?;
            let mut stmt_t = tx.prepare(
                "INSERT INTO learned_trigrams (w1, w2, next_word, frequency, last_used_unix)
                 VALUES (?1, ?2, ?3, 1, ?4)
                 ON CONFLICT(w1, w2, next_word) DO UPDATE SET
                     frequency = frequency + 1,
                     last_used_unix = MAX(last_used_unix, excluded.last_used_unix)",
            )?;

            for sentence in text.split(['।', '?', '!', '.', '\n', '\r', ';']) {
                let mut prev2: Option<String> = None;
                let mut prev1: Option<String> = None;

                for raw_tok in sentence.split_whitespace() {
                    let clean = clean_corpus_token(raw_tok);
                    if clean.is_empty()
                        || !clean
                            .chars()
                            .any(|ch| ('\u{0980}'..='\u{09FF}').contains(&ch))
                    {
                        continue;
                    }

                    stmt_u.execute(params![clean, timestamp_unix])?;
                    if let Some(p1) = prev1.as_deref() {
                        stmt_b.execute(params![p1, clean, timestamp_unix])?;
                        if let Some(p2) = prev2.as_deref() {
                            stmt_t.execute(params![p2, p1, clean, timestamp_unix])?;
                        }
                    }

                    learned_tokens += 1;
                    prev2 = prev1.take();
                    prev1 = Some(clean.to_owned());
                }
            }

            drop(stmt_u);
            drop(stmt_b);
            drop(stmt_t);
            tx.commit()?;
        }

        let stats = self.learned_stats()?;
        Ok((stats, learned_tokens))
    }

    /// Adds a custom user next-word rule from 0–2 previous context words (`"আমি"` or `"আমি বাংলায়"` -> `"লিখি"`).
    pub fn add_custom_phrase(
        &self,
        context: &str,
        next_word: &str,
        timestamp_unix: i64,
    ) -> Result<(), PredictorError> {
        let next_clean = clean_corpus_token(next_word);
        if next_clean.is_empty() {
            return Err(PredictorError::InvalidInput(
                "next word must not be empty".into(),
            ));
        }
        let ctx_tokens: Vec<&str> = context
            .split_whitespace()
            .map(clean_corpus_token)
            .filter(|t| !t.is_empty())
            .collect();
        let (prev2, prev1) = match ctx_tokens.len() {
            0 => (None, None),
            1 => (None, Some(ctx_tokens[0])),
            n => (Some(ctx_tokens[n - 2]), Some(ctx_tokens[n - 1])),
        };
        self.record_sequence(prev2, prev1, next_clean, timestamp_unix)
    }

    /// Lists top unigrams, bigrams, and trigrams stored in `learning.db` ordered by frequency.
    pub fn list_entries(&self, limit: usize) -> Result<LearnedDbEntries, PredictorError> {
        if limit == 0 {
            return Ok(LearnedDbEntries::default());
        }
        let top_words = self.top_user_words(limit)?;

        let mut stmt_b = self.conn.prepare(
            "SELECT prev_word, next_word, frequency
             FROM learned_bigrams
             ORDER BY frequency DESC, last_used_unix DESC, prev_word ASC
             LIMIT ?1",
        )?;
        let bigram_rows = stmt_b.query_map(params![limit as i64], |row| {
            let prev_word: String = row.get(0)?;
            let next_word: String = row.get(1)?;
            let freq_raw: i64 = row.get(2)?;
            Ok(LearnedBigramEntry {
                prev_word,
                next_word,
                frequency: freq_raw.max(0) as u64,
            })
        })?;
        let mut top_bigrams = Vec::new();
        for row in bigram_rows {
            top_bigrams.push(row?);
        }

        let mut stmt_t = self.conn.prepare(
            "SELECT w1, w2, next_word, frequency
             FROM learned_trigrams
             ORDER BY frequency DESC, last_used_unix DESC, w1 ASC
             LIMIT ?1",
        )?;
        let trigram_rows = stmt_t.query_map(params![limit as i64], |row| {
            let w1: String = row.get(0)?;
            let w2: String = row.get(1)?;
            let next_word: String = row.get(2)?;
            let freq_raw: i64 = row.get(3)?;
            Ok(LearnedTrigramEntry {
                w1,
                w2,
                next_word,
                frequency: freq_raw.max(0) as u64,
            })
        })?;
        let mut top_trigrams = Vec::new();
        for row in trigram_rows {
            top_trigrams.push(row?);
        }

        Ok(LearnedDbEntries {
            top_words,
            top_bigrams,
            top_trigrams,
        })
    }

    /// Removes one unigram from `user_words`.
    pub fn delete_word(&self, word: &str) -> Result<(), PredictorError> {
        self.conn.execute(
            "DELETE FROM user_words WHERE word = ?1",
            params![word.trim()],
        )?;
        Ok(())
    }

    /// Removes one bigram rule `(prev_word -> next_word)` from `learned_bigrams`.
    pub fn delete_bigram(&self, prev_word: &str, next_word: &str) -> Result<(), PredictorError> {
        self.conn.execute(
            "DELETE FROM learned_bigrams WHERE prev_word = ?1 AND next_word = ?2",
            params![prev_word.trim(), next_word.trim()],
        )?;
        Ok(())
    }

    /// Removes one trigram rule `(w1, w2 -> next_word)` from `learned_trigrams`.
    pub fn delete_trigram(
        &self,
        w1: &str,
        w2: &str,
        next_word: &str,
    ) -> Result<(), PredictorError> {
        self.conn.execute(
            "DELETE FROM learned_trigrams WHERE w1 = ?1 AND w2 = ?2 AND next_word = ?3",
            params![w1.trim(), w2.trim(), next_word.trim()],
        )?;
        Ok(())
    }

    /// Returns the list of schema tables created in the database (useful for diagnostics/tests).
    pub fn table_names(&self) -> Result<Vec<String>, PredictorError> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name ASC")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        let mut names = Vec::new();
        for row in rows {
            names.push(row?);
        }
        Ok(names)
    }
}

fn clean_corpus_token(raw: &str) -> &str {
    raw.trim_matches(|ch: char| {
        matches!(
            ch,
            '"' | '\''
                | '‘'
                | '’'
                | '“'
                | '”'
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | ','
                | ';'
                | ':'
                | '—'
                | '-'
                | '…'
                | '।'
                | '?'
                | '!'
                | '.'
        ) || ch.is_whitespace()
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEST_DB_COUNTER: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn schema_is_created_for_in_memory_and_file_stores() {
        let mem = LearningStore::open_in_memory().unwrap();
        let tables = mem.table_names().unwrap();
        assert!(tables.contains(&"user_words".to_string()));
        assert!(tables.contains(&"learned_bigrams".to_string()));

        let seq = TEST_DB_COUNTER.fetch_add(1, Ordering::Relaxed);
        let db_path = std::env::temp_dir().join(format!(
            "arun_predict_test_{}_{}.sqlite3",
            std::process::id(),
            seq
        ));
        let file_store = LearningStore::open_file(&db_path).unwrap();
        assert!(file_store
            .table_names()
            .unwrap()
            .contains(&"user_words".to_string()));
        drop(file_store);
        let _ = std::fs::remove_file(&db_path);
    }

    #[test]
    fn parameterized_insert_increment_and_bigram_ranking_work() {
        let store = LearningStore::open_in_memory().unwrap();

        // Parameterized SQL safely handles quotes / injection payloads.
        let tricky = "'; DROP TABLE user_words; --";
        store.record_word(tricky, 100).unwrap();
        assert_eq!(store.word_frequency(tricky).unwrap(), 1);
        assert!(store
            .table_names()
            .unwrap()
            .contains(&"user_words".to_string()));

        store.record_word("বাংলা", 101).unwrap();
        store.record_word("বাংলা", 102).unwrap();
        assert_eq!(store.word_frequency("বাংলা").unwrap(), 2);

        store.record_bigram("আমার", "সোনার", 101).unwrap();
        store.record_bigram("আমার", "দেশ", 102).unwrap();
        store.record_bigram("আমার", "দেশ", 103).unwrap();

        let suggestions = store.suggest_next_words("আমার", 5).unwrap();
        assert_eq!(suggestions.len(), 2);
        assert_eq!(suggestions[0].word, "দেশ");
        assert_eq!(suggestions[0].frequency, 2);
        assert_eq!(suggestions[1].word, "সোনার");
        assert_eq!(suggestions[1].frequency, 1);

        store.clear_all().unwrap();
        assert_eq!(store.word_frequency("বাংলা").unwrap(), 0);
        assert!(store.suggest_next_words("আমার", 5).unwrap().is_empty());
    }

    #[test]
    fn guarded_learning_suppresses_on_password_fields_and_excluded_apps() {
        let store = LearningStore::open_in_memory().unwrap();
        let guard = PrivacyGuard::new(false, vec!["KeePass.exe".into()]);

        // Suppressed in password field.
        assert!(!store
            .record_word_guarded(&guard, true, Some("notepad.exe"), "গোপন", 10)
            .unwrap());
        assert_eq!(store.word_frequency("গোপন").unwrap(), 0);

        // Suppressed in excluded app (case-insensitive).
        assert!(!store
            .record_bigram_guarded(&guard, false, Some("keepass.exe"), "আমার", "পাসওয়ার্ড", 11)
            .unwrap());
        assert!(store.suggest_next_words("আমার", 5).unwrap().is_empty());

        // Allowed in normal app.
        assert!(store
            .record_bigram_guarded(&guard, false, Some("winword.exe"), "আমার", "বাংলা", 12)
            .unwrap());
        assert_eq!(store.suggest_next_words("আমার", 5).unwrap().len(), 1);
    }

    #[test]
    fn trigrams_prefix_queries_stats_and_atomic_clear_work() {
        let store = LearningStore::open_in_memory().unwrap();
        let tables = store.table_names().unwrap();
        assert!(tables.contains(&"learned_trigrams".to_string()));

        store
            .record_sequence(Some("আমার"), Some("সোনার"), "বাংলা", 10)
            .unwrap();
        store
            .record_sequence(Some("আমার"), Some("সোনার"), "বাংলা", 11)
            .unwrap();
        store.record_trigram("আমার", "সোনার", "দেশ", 12).unwrap();
        store.record_word("বাংলাদেশ", 13).unwrap();
        store.record_word("বাংলা%টেস্ট", 14).unwrap();

        let trigrams = store.suggest_trigrams("আমার", "সোনার", 5).unwrap();
        assert_eq!(trigrams.len(), 2);
        assert_eq!(trigrams[0].word, "বাংলা");
        assert_eq!(trigrams[0].frequency, 2);
        assert_eq!(trigrams[1].word, "দেশ");

        let prefixes = store.prefix_user_words("বাংলা%", 5).unwrap();
        assert_eq!(prefixes.len(), 1);
        assert_eq!(prefixes[0].word, "বাংলা%টেস্ট");

        let top = store.top_user_words(2).unwrap();
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].word, "বাংলা");

        assert_eq!(store.all_user_words().unwrap().len(), 3);

        let stats = store.learned_stats().unwrap();
        assert_eq!(
            stats,
            LearnedStats {
                word_count: 3,
                bigram_count: 1,
                trigram_count: 2,
            }
        );

        let guard = PrivacyGuard::new(true, vec![]);
        assert!(!store
            .record_trigram_guarded(&guard, false, None, "ক", "খ", "গ", 20)
            .unwrap());

        store.clear_all().unwrap();
        assert_eq!(store.learned_stats().unwrap(), LearnedStats::default());
    }

    #[test]
    fn seed_train_custom_phrase_list_and_delete_entries_work() {
        let store = LearningStore::open_in_memory().unwrap();
        let seeded = store
            .seed_starter_corpus(
                &[("আমি", 500), ("বাংলায়", 300)],
                &[("আমি", "বাংলায়", 120)],
                &[("আমি", "বাংলায়", "লিখি", 80)],
                100,
            )
            .unwrap();
        assert_eq!(seeded.word_count, 2);
        assert_eq!(seeded.bigram_count, 1);
        assert_eq!(seeded.trigram_count, 1);

        let (after_train, tokens) = store
            .train_from_text("তুমি কেমন আছ? আমি ভালো আছি। hello world", 101)
            .unwrap();
        assert_eq!(tokens, 6);
        assert!(after_train.bigram_count >= 5);
        assert!(after_train.trigram_count >= 3);

        store.add_custom_phrase("সুপ্রভাত প্রিয়", "বন্ধু", 102).unwrap();
        let tri = store.suggest_trigrams("সুপ্রভাত", "প্রিয়", 5).unwrap();
        assert_eq!(tri.len(), 1);
        assert_eq!(tri[0].word, "বন্ধু");

        let entries = store.list_entries(20).unwrap();
        assert!(!entries.top_words.is_empty());
        assert!(!entries.top_bigrams.is_empty());
        assert!(!entries.top_trigrams.is_empty());

        store.delete_trigram("সুপ্রভাত", "প্রিয়", "বন্ধু").unwrap();
        assert!(store
            .suggest_trigrams("সুপ্রভাত", "প্রিয়", 5)
            .unwrap()
            .is_empty());
        store.delete_bigram("আমি", "বাংলায়").unwrap();
        store.delete_word("বন্ধু").unwrap();
        assert_eq!(store.word_frequency("বন্ধু").unwrap(), 0);
    }
}
