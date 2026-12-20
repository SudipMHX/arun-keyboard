//! Bundled fixed Bangla keyboard layouts parsed from `assets/layouts/*.avrolayout`.

use crate::error::LayoutError;
use crate::types::LayoutDefinition;
use crate::xml::parse_avrolayout_xml;

const PROBHAT_XML: &str = include_str!("../../../assets/layouts/probhat.avrolayout");
const NATIONAL_XML: &str = include_str!("../../../assets/layouts/national.avrolayout");
const MUNIR_OPTIMA_XML: &str = include_str!("../../../assets/layouts/munir_optima.avrolayout");
const AVRO_EASY_XML: &str = include_str!("../../../assets/layouts/avro_easy.avrolayout");
const BORNONA_XML: &str = include_str!("../../../assets/layouts/bornona.avrolayout");

/// Built-in fixed keyboard layouts shipped with ARUN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltInLayout {
    Probhat,
    National,
    MunirOptima,
    AvroEasy,
    Bornona,
}

impl BuiltInLayout {
    /// Canonical layout identifier string.
    pub fn id(self) -> &'static str {
        match self {
            Self::Probhat => "probhat",
            Self::National => "national",
            Self::MunirOptima => "munir_optima",
            Self::AvroEasy => "avro_easy",
            Self::Bornona => "bornona",
        }
    }

    /// Parses a layout ID or Avro display/file alias into [`BuiltInLayout`].
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "probhat" => Some(Self::Probhat),
            "national" | "national (jatiya)" | "jatiya" => Some(Self::National),
            "munir_optima" | "munir_optima__uni_" | "munir optima (uni)" | "munir optima" => {
                Some(Self::MunirOptima)
            }
            "avro_easy" | "avro easy" => Some(Self::AvroEasy),
            "bornona" => Some(Self::Bornona),
            _ => None,
        }
    }

    /// Returns the raw embedded `.avrolayout` XML source.
    pub fn xml_source(self) -> &'static str {
        match self {
            Self::Probhat => PROBHAT_XML,
            Self::National => NATIONAL_XML,
            Self::MunirOptima => MUNIR_OPTIMA_XML,
            Self::AvroEasy => AVRO_EASY_XML,
            Self::Bornona => BORNONA_XML,
        }
    }
}

/// Lists all built-in fixed keyboard layouts.
pub fn list_builtins() -> &'static [BuiltInLayout] {
    &[
        BuiltInLayout::Probhat,
        BuiltInLayout::National,
        BuiltInLayout::MunirOptima,
        BuiltInLayout::AvroEasy,
        BuiltInLayout::Bornona,
    ]
}

/// Loads and parses a bundled [`BuiltInLayout`].
pub fn load_builtin(layout: BuiltInLayout) -> Result<LayoutDefinition, LayoutError> {
    parse_avrolayout_xml(layout.id(), layout.xml_source())
}

/// Loads a bundled layout by canonical ID or Avro display name alias.
pub fn load_builtin_by_id(id: &str) -> Result<LayoutDefinition, LayoutError> {
    let builtin = BuiltInLayout::from_id(id).ok_or_else(|| LayoutError::NotFound(id.to_owned()))?;
    load_builtin(builtin)
}
