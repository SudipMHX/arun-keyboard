//! Error types for the fixed keyboard layouts crate.

use thiserror::Error;

/// Errors produced by `arun-layouts`.
#[derive(Debug, Error)]
pub enum LayoutError {
    /// Failed to parse an `.avrolayout` XML file.
    #[error("layout XML parse error: {0}")]
    XmlParse(String),

    /// Layout format version is unsupported or invalid.
    #[error("unsupported layout version: {0}")]
    UnsupportedVersion(String),

    /// Requested layout identifier was not found.
    #[error("layout not found: {0}")]
    NotFound(String),

    /// Propagated core error.
    #[error(transparent)]
    Core(#[from] arun_core::ArunError),
}
