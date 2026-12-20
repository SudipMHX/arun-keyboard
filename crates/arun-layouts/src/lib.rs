//! Fixed Bangla keyboard layouts and `.avrolayout` schema foundation for অরুণ : ARUN.

pub mod engine;
pub mod error;
pub mod types;

pub use engine::{LayoutEngine, HISTORY_CAPACITY};
pub use error::LayoutError;
pub use types::{KeyCode, KeySlot, LayoutDefinition, LayoutMetadata, LayoutStyle, Modifiers};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-layouts"
}
