//! Fixed Bangla keyboard layouts, `.avrolayout` XML parser, and bundled presets for অরুণ : ARUN.

pub mod engine;
pub mod error;
pub mod presets;
pub mod types;
pub mod xml;

pub use engine::{LayoutEngine, LayoutOptions, HISTORY_CAPACITY};
pub use error::LayoutError;
pub use presets::{list_builtins, load_builtin, load_builtin_by_id, BuiltInLayout};
pub use types::{
    KeyCode, KeySlot, LayoutDefinition, LayoutMetadata, LayoutStyle, Modifiers, SlotKind,
};
pub use xml::{decode_html_entities, parse_avrolayout_xml, MAX_LAYOUT_XML_BYTES};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-layouts"
}
