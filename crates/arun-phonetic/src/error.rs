//! Error types for the Bangla phonetic transliteration crate.

use thiserror::Error;

/// Errors produced by `arun-phonetic`.
#[derive(Debug, Error)]
pub enum PhoneticError {
    /// Invalid phonetic input or buffer limit exceeded.
    #[error("invalid phonetic input: {0}")]
    InvalidInput(String),

    /// Failed to parse or load autocorrect dictionary entries.
    #[error("autocorrect dictionary error: {0}")]
    DictionaryLoad(String),

    /// Propagated core error.
    #[error(transparent)]
    Core(#[from] arun_core::ArunError),
}
