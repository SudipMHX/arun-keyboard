//! Error types for the dictionary, spell-check, and prediction crate.

use thiserror::Error;

/// Errors produced by `arun-predict`.
#[derive(Debug, Error)]
pub enum PredictorError {
    /// SQLite database error from `rusqlite`.
    #[error("prediction database error: {0}")]
    Database(#[from] rusqlite::Error),

    /// Invalid word, bigram, or query argument.
    #[error("invalid predictor input: {0}")]
    InvalidInput(String),

    /// Propagated core error.
    #[error(transparent)]
    Core(#[from] arun_core::ArunError),
}
