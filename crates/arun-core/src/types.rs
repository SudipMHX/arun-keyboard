//! Shared serializable domain types for অরুণ : ARUN.

use serde::{Deserialize, Serialize};

/// Active typing language mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum TypingLanguage {
    /// Bangla input mode (phonetic or fixed layout).
    #[default]
    Bangla,
    /// System / English passthrough mode.
    English,
}

/// Active Bangla input method.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum InputMethodMode {
    /// Avro-compatible phonetic transliteration.
    #[default]
    Phonetic,
    /// Fixed keyboard layout identified by its layout ID (e.g. `"probhat"`).
    FixedLayout { id: String },
}

/// How phonetic typing feedback is presented to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum TypingPreviewMode {
    /// Floating candidate/preview popup near the caret (Avro-compatible).
    #[default]
    ClassicPreview,
    /// Direct inline composition updates in the target application.
    LiveInline,
}

/// Target character encoding for committed Bangla output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum OutputEncoding {
    /// Standard UTF-8 / UTF-16 Unicode Bangla.
    #[default]
    Unicode,
    /// Legacy Bijoy 2000 ANSI font encoding.
    BijoyAnsi,
}

/// Incremental text replacement delta measured strictly in Unicode scalar `char`s.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TextEditDelta {
    /// Number of Unicode scalar `char`s (not UTF-8 bytes) to backspace before inserting.
    pub backspaces: usize,
    /// Unicode text to insert after applying `backspaces`.
    pub insert: String,
}

/// Origin of a candidate suggestion shown in the candidate window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CandidateSource {
    /// Rule-based phonetic transliteration.
    Phonetic,
    /// Dictionary regex/fuzzy match.
    Dictionary,
    /// Autocorrect entry from `autodict.dct` or user rules.
    AutoCorrect,
    /// Next-word or prefix prediction from `arun-predict`.
    Prediction,
    /// Unmodified raw ASCII input fallback.
    Raw,
}

/// Single candidate entry with provenance and ranking score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateItem {
    /// Candidate text to display and commit.
    pub text: String,
    /// Subsystem that produced this candidate.
    pub source: CandidateSource,
    /// Relative ranking score (lower or higher is subsystem-specific; higher = preferred).
    pub score: u32,
}

/// Named UI windows in the ARUN desktop shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WindowKind {
    /// Main settings & hub window.
    Main,
    /// Floating top toolbar.
    TopBar,
    /// Floating phonetic/prediction candidate popup.
    Candidate,
    /// Voice typing overlay.
    Voice,
    /// Visual on-screen keyboard viewer.
    OnScreenKeyboard,
}

/// Lifecycle state of the voice typing engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum VoiceState {
    /// Voice capture is inactive.
    #[default]
    Idle,
    /// Microphone is actively recording speech.
    Listening,
    /// Audio is being transcribed.
    Processing,
    /// Voice subsystem encountered an error.
    Error,
}

/// Event emitted by the voice typing engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VoiceEvent {
    /// Voice state transition.
    StateChanged { state: VoiceState },
    /// Real-time microphone audio level (`0.0..=1.0`) and VAD speech activity flag.
    AudioLevel { level: f32, speech_active: bool },
    /// Partial in-progress transcript hypothesis.
    TranscriptInterim { text: String },
    /// Finalized transcript ready to commit.
    TranscriptFinal { text: String },
    /// Recoverable or fatal error description.
    Error { message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_types_roundtrip_through_json() {
        let mode = InputMethodMode::FixedLayout {
            id: "probhat".into(),
        };
        let encoded = serde_json::to_string(&mode).unwrap();
        let decoded: InputMethodMode = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, mode);

        let item = CandidateItem {
            text: "বাংলা".into(),
            source: CandidateSource::Dictionary,
            score: 100,
        };
        let item_json = serde_json::to_string(&item).unwrap();
        let item_decoded: CandidateItem = serde_json::from_str(&item_json).unwrap();
        assert_eq!(item_decoded, item);

        let event = VoiceEvent::TranscriptFinal {
            text: "আমার সোনার বাংলা".into(),
        };
        let event_json = serde_json::to_string(&event).unwrap();
        let event_decoded: VoiceEvent = serde_json::from_str(&event_json).unwrap();
        assert_eq!(event_decoded, event);
    }
}
