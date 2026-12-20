//! Avro-compatible Bangla phonetic transliteration and autocorrect engine for অরুণ : ARUN.

pub mod abbreviation;
pub mod autocorrect;
pub mod error;
pub mod parser;
pub mod personal_dict;
pub mod session;
pub mod types;

pub use abbreviation::AbbreviationConverter;
pub use autocorrect::AutoCorrectDict;
pub use error::PhoneticError;
pub use parser::{cut_text_autocorrect, cut_text_session, PhoneticParser};
pub use personal_dict::PersonalDictionary;
pub use session::{
    escape_special_chars, PhoneticSession, PhoneticSuggestionProvider, MAX_RAW_BUFFER_CHARS,
};
pub use types::{AutoCorrectEntry, PhoneticMode, PhoneticOptions};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-phonetic"
}
