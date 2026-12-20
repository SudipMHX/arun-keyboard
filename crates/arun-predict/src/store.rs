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

/// Local privacy-respecting SQLite store for user unigrams (`user_words`)
/// and bigrams (`learned_bigrams`).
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

    /// Clears all learned unigram and bigram history.
    pub fn clear_all(&self) -> Result<(), PredictorError> {
        self.conn.execute_batch(
            "DELETE FROM user_words;
             DELETE FROM learned_bigrams;",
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
}
