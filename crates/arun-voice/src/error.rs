//! Error types for the voice capture and speech-to-text subsystem.

use arun_core::VoiceState;
use thiserror::Error;

/// Errors raised by [`crate::VoiceController`] and speech-to-text providers.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum VoiceError {
    /// Voice typing is disabled in configuration.
    #[error("voice typing is disabled in configuration")]
    Disabled,

    /// Attempted to register a provider with an invalid or empty identifier.
    #[error("invalid STT provider: {0}")]
    InvalidProvider(String),

    /// Configured STT provider is missing or unavailable on this system.
    #[error("STT provider '{0}' is unavailable")]
    ProviderUnavailable(String),

    /// Attempted an invalid [`VoiceState`] lifecycle transition.
    #[error("invalid voice state transition from {from:?} to {to:?}")]
    InvalidStateTransition {
        /// Current state before the transition attempt.
        from: VoiceState,
        /// Requested target state.
        to: VoiceState,
    },

    /// Audio capture or device initialization failure.
    #[error("audio capture error: {0}")]
    AudioCapture(String),
}
