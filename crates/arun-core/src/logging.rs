//! Privacy-respecting tracing subscriber initialization for অরুণ : ARUN.
//!
//! **Privacy Invariant:** ARUN must NEVER log user keystrokes, raw phonetic
//! typing buffers, or committed user text at any log level.

use tracing_subscriber::EnvFilter;

use crate::error::{ArunError, Result};

/// Initializes the global `tracing` subscriber.
///
/// Safe to call multiple times (e.g., across unit tests); if a global
/// subscriber is already registered, this returns `Ok(())`.
///
/// # Privacy Invariant
/// Callers must never emit user keystrokes or typed/committed text into logs.
pub fn init_logging(debug: bool) -> Result<()> {
    let default_level = if debug { "debug" } else { "info" };
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));

    match tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init()
    {
        Ok(()) => Ok(()),
        Err(err) => {
            let msg = err.to_string();
            if msg.contains("global default trace dispatcher has already been set") {
                Ok(())
            } else {
                Err(ArunError::Config(format!(
                    "failed to initialize logging subscriber: {msg}"
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_init_logging_is_idempotent() {
        assert!(init_logging(false).is_ok());
        assert!(init_logging(true).is_ok());
    }
}
