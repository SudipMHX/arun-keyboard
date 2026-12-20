//! Bangla spoken punctuation and formatting commands.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

/// Supported spoken punctuation/formatting commands recognized during dictation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpokenCommand {
    /// Bangla Dari (`।`).
    Dari,
    /// Comma (`,`).
    Comma,
    /// Question mark (`?`).
    QuestionMark,
    /// Line break (`\n`).
    NewLine,
}

impl SpokenCommand {
    /// Returns the replacement punctuation or control string for this command.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dari => "।",
            Self::Comma => ",",
            Self::QuestionMark => "?",
            Self::NewLine => "\n",
        }
    }

    /// Parses a spoken Bangla command phrase, normalizing decomposed Bangla nukta sequences.
    pub fn parse(text: &str) -> Option<Self> {
        const DARI_NFC: &str = "\u{09A6}\u{09BE}\u{0981}\u{09DC}\u{09BF}";

        let normalized = normalize_bangla_nukta(text.trim());
        match normalized.as_ref() {
            DARI_NFC => Some(Self::Dari),
            "কমা" => Some(Self::Comma),
            "প্রশ্নবোধক" => Some(Self::QuestionMark),
            "নতুন লাইন" => Some(Self::NewLine),
            _ => None,
        }
    }
}

/// Maps a recognized spoken command phrase (e.g., `"দাঁড়ি"` / `"দাঁড়ি"`) to its output symbol.
pub fn parse_spoken_command(text: &str) -> Option<&'static str> {
    SpokenCommand::parse(text).map(SpokenCommand::as_str)
}

fn normalize_bangla_nukta(input: &str) -> Cow<'_, str> {
    const NUKTA_DECOMPOSED_RRA: &str = "\u{09A1}\u{09BC}";
    const NUKTA_DECOMPOSED_RHA: &str = "\u{09A2}\u{09BC}";
    const NUKTA_DECOMPOSED_YYA: &str = "\u{09AF}\u{09BC}";

    if !(input.contains(NUKTA_DECOMPOSED_RRA)
        || input.contains(NUKTA_DECOMPOSED_RHA)
        || input.contains(NUKTA_DECOMPOSED_YYA))
    {
        return Cow::Borrowed(input);
    }

    let normalized = input
        .replace(NUKTA_DECOMPOSED_RRA, "\u{09DC}")
        .replace(NUKTA_DECOMPOSED_RHA, "\u{09DD}")
        .replace(NUKTA_DECOMPOSED_YYA, "\u{09DF}");
    Cow::Owned(normalized)
}
