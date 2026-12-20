//! Pluggable speech-to-text provider abstraction.

use serde::{Deserialize, Serialize};

use crate::error::VoiceError;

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

/// Extended licensing, privacy, limitations, and readiness metadata for an [`SttProvider`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SttProviderDetails {
    /// License of the underlying speech engine / model runtime.
    pub license: String,
    /// Honest privacy description (offline vs cloud / WebView2 service).
    pub privacy_note: String,
    /// Known operational requirements or platform limitations.
    pub limitations: String,
    /// Whether ARUN's native `cpal` audio capture + VAD pipeline is used.
    pub requires_audio_capture: bool,
    /// Whether an API key is required (for cloud providers).
    pub requires_api_key: bool,
    /// Whether required local binaries/models or endpoint configuration are ready.
    pub model_ready: bool,
}

/// Pluggable speech-to-text backend contract.
pub trait SttProvider: Send + Sync {
    /// Returns static capability metadata for this provider.
    fn info(&self) -> &SttProviderInfo;

    /// Returns `true` if required models, devices, or credentials are ready.
    fn is_available(&self) -> bool;

    /// Returns detailed licensing, privacy, and readiness metadata.
    fn details(&self) -> SttProviderDetails {
        let info = self.info();
        SttProviderDetails {
            license: "Unknown".into(),
            privacy_note: if info.is_offline {
                "Runs locally on your device without sending audio to external servers.".into()
            } else {
                "Sends speech audio to an external recognition service.".into()
            },
            limitations: String::new(),
            requires_audio_capture: true,
            requires_api_key: false,
            model_ready: self.is_available(),
        }
    }

    /// Transcribes mono 16 kHz PCM `f32` samples for the given BCP-47 `language` tag.
    fn transcribe_pcm_16khz(
        &self,
        _pcm_16khz: &[f32],
        _language: &str,
        _api_key: Option<&str>,
    ) -> Result<String, VoiceError> {
        Err(VoiceError::ProviderUnavailable(self.info().id.clone()))
    }
}
