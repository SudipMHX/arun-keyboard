//! Bangla dictionary search, spell checker, and privacy-first prediction foundation for অরুণ : ARUN.

pub mod dictionary;
pub mod error;
pub mod ngram_seed;
pub mod phonetic_search;
pub mod predictor;
pub mod privacy;
pub mod spell;
pub mod store;
pub mod trie;

pub use dictionary::{DictionaryStats, WordBucket, WordDictionary};
pub use error::PredictorError;
pub use ngram_seed::{
    memory_usage_bytes as starter_corpus_memory_bytes, STARTER_BIGRAMS, STARTER_TRIGRAMS,
    STARTER_UNIGRAMS,
};
pub use phonetic_search::{build_phonetic_regex, levenshtein_chars, PhoneticSearchEngine};
pub use predictor::{NextWordPredictor, PredictionContext, PredictorMemoryStats};
pub use privacy::PrivacyGuard;
pub use spell::{
    build_spell_phonetic_regex, reverse_phonetic, unicode_denormalize, CustomDictionary,
    IgnoreOptions, SpellChecker,
};
pub use store::{
    LearnedBigramEntry, LearnedDbEntries, LearnedStats, LearnedTrigramEntry, LearningStore,
    PredictionItem,
};
pub use trie::{RadixTrie, TrieEntry};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-predict"
}
