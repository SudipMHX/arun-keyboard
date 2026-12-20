//! Pluggable speech-to-text provider abstraction.

use serde::{Deserialize, Serialize};

/// Metadata describing an [`SttProvider`] implementation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SttProviderInfo {
    /// Canonical provider identifier (e.g., `"local-whisper"`, `"sherpa-onnx"`).
    pub id: String,
    /// Human-readable provider name.
    pub name: String,
    /// Whether recognition executes fully offline on-device.
    pub is_offline: bool,
    /// Whether Bangla (`bn-BD`/`bn-IN`) recognition is supported.
    pub supports_bangla: bool,
    /// Whether English recognition is supported.
    pub supports_english: bool,
}

/// Pluggable speech-to-text backend contract.
pub trait SttProvider: Send + Sync {
    /// Returns static capability metadata for this provider.
    fn info(&self) -> &SttProviderInfo;

    /// Returns `true` if required models, devices, or credentials are ready.
    fn is_available(&self) -> bool;
}
