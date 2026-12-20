//! Error types for the Windows hook and input-injection subsystem.

use thiserror::Error;

/// Errors raised by [`crate::HookController`] and platform hook operations.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum HookError {
    /// Attempted to start a hook controller that is already running.
    #[error("keyboard hook is already running")]
    AlreadyRunning,

    /// Attempted an operation requiring an active hook while stopped.
    #[error("keyboard hook is not running")]
    NotRunning,

    /// Failed to register a Win32 low-level hook.
    #[error("failed to install hook: {0}")]
    InstallFailed(String),

    /// Failed to remove an installed Win32 hook.
    #[error("failed to remove hook: {0}")]
    RemoveFailed(String),

    /// Failed to inject synthesized input events.
    #[error("input injection failed: {0}")]
    InjectionFailed(String),

    /// Failed to resolve caret coordinates in the foreground window.
    #[error("caret lookup failed: {0}")]
    CaretLookupFailed(String),
}
