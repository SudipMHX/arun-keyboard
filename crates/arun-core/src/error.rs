//! Error types for অরুণ : ARUN core and downstream crates.

use thiserror::Error;

/// Unified error type across ARUN core subsystems.
#[derive(Debug, Error)]
pub enum ArunError {
    /// Configuration loading, parsing, or semantic error.
    #[error("configuration error: {0}")]
    Config(String),

    /// Filesystem or OS I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization or deserialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Input or configuration bounds validation error.
    #[error("validation error: {0}")]
    Validation(String),

    /// Dictionary or local learning database error.
    #[error("database error: {0}")]
    Database(String),

    /// Phonetic, layout, or conversion engine error.
    #[error("engine error: {0}")]
    Engine(String),

    /// Windows keyboard hook or key-injection error.
    #[error("hook error: {0}")]
    Hook(String),

    /// Voice typing subsystem error.
    #[error("voice error: {0}")]
    Voice(String),
}

/// Convenience result alias using [`ArunError`].
pub type Result<T> = std::result::Result<T, ArunError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_display_messages_are_clear() {
        let err = ArunError::Validation("max_suggestions exceeds 5".into());
        assert_eq!(
            err.to_string(),
            "validation error: max_suggestions exceeds 5"
        );

        let io_err: ArunError = std::io::Error::new(std::io::ErrorKind::NotFound, "missing").into();
        assert!(matches!(io_err, ArunError::Io(_)));
    }
}
