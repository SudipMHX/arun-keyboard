//! Core primitives, configuration, Bangla Unicode utilities, errors, and logging for অরুণ : ARUN.

pub mod bangla;
pub mod bijoy;
pub mod config;
pub mod diff;
pub mod error;
pub mod logging;
pub mod types;

pub use bangla::{
    is_bangla_char, is_bangla_digit, is_kar, is_pure_consonant, is_vowel, ANUSVARA, AVAGRAHA,
    BISARGA, CHANDRA, DARI, DOUBLE_DARI, HASANTA, KHANDATTA, LENGTH_MARK, NUKTA, TAKA, ZWJ, ZWNJ,
};
pub use bijoy::{bijoy_to_unicode, unicode_to_bijoy};
pub use config::{
    AppearanceConfig, ArunConfig, ConfigStore, GeneralConfig, LayoutsConfig, PhoneticConfig,
    PredictionConfig, ShortcutsConfig, VoiceConfig, WindowAppearanceOverride, BUILTIN_THEME_IDS,
};
pub use diff::compute_edit_delta;
pub use error::{ArunError, Result};
pub use logging::init_logging;
pub use types::{
    CandidateItem, CandidateSource, InputMethodMode, OutputEncoding, TextEditDelta, TypingLanguage,
    TypingPreviewMode, VoiceEvent, VoiceState, WindowKind,
};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-core"
}
