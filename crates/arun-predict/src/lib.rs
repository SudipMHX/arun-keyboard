//! Bangla dictionary search, spell checker, and privacy-first prediction foundation for অরুণ : ARUN.

pub mod dictionary;
pub mod error;
pub mod phonetic_search;
pub mod privacy;
pub mod spell;
pub mod store;

pub use dictionary::{DictionaryStats, WordBucket, WordDictionary};
pub use error::PredictorError;
pub use phonetic_search::{build_phonetic_regex, levenshtein_chars, PhoneticSearchEngine};
pub use privacy::PrivacyGuard;
pub use spell::{
    build_spell_phonetic_regex, reverse_phonetic, unicode_denormalize, CustomDictionary,
    IgnoreOptions, SpellChecker,
};
pub use store::{LearningStore, PredictionItem};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-predict"
}
