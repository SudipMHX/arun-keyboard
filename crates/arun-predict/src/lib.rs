//! Bangla dictionary search, spell checker, and privacy-first prediction foundation for অরুণ : ARUN.

pub mod error;
pub mod privacy;
pub mod store;

pub use error::PredictorError;
pub use privacy::PrivacyGuard;
pub use store::{LearningStore, PredictionItem};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-predict"
}
