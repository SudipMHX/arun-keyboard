//! Avro-compatible Bangla phonetic transliteration and autocorrect foundation for অরুণ : ARUN.

pub mod error;
pub mod session;
pub mod types;

pub use error::PhoneticError;
pub use session::{PhoneticSession, MAX_RAW_BUFFER_CHARS};
pub use types::{AutoCorrectEntry, PhoneticMode, PhoneticOptions};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-phonetic"
}
