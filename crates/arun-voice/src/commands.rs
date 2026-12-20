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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Word(&'a str),
    Newline,
}

/// Converts standalone and inline spoken Bangla punctuation commands into symbols when `enabled` is `true`.
///
/// Normalizes decomposed Bangla nukta sequences (`দাঁড়ি` / `দাঁড়ি` -> `।`), attaches `।`, `,`,
/// and `?` without a preceding space, and formats `\n` cleanly without surrounding spaces.
pub fn apply_spoken_punctuation(text: &str, enabled: bool) -> String {
    if !enabled {
        return text.to_owned();
    }

    let normalized = normalize_bangla_nukta(text);
    let tokens = tokenize_with_newlines(normalized.as_ref());
    if tokens.is_empty() {
        return String::new();
    }

    let mut out = String::with_capacity(normalized.len());
    let mut suppress_leading_space = true;
    let mut i = 0usize;

    while i < tokens.len() {
        match tokens[i] {
            Token::Newline => {
                trim_trailing_horizontal_space(&mut out);
                out.push('\n');
                suppress_leading_space = true;
                i += 1;
            }
            Token::Word("নতুন") if matches!(tokens.get(i + 1), Some(Token::Word("লাইন"))) =>
            {
                trim_trailing_horizontal_space(&mut out);
                out.push('\n');
                suppress_leading_space = true;
                i += 2;
            }
            Token::Word(word) => {
                if let Some(cmd) = SpokenCommand::parse(word) {
                    trim_trailing_horizontal_space(&mut out);
                    out.push_str(cmd.as_str());
                    suppress_leading_space = cmd == SpokenCommand::NewLine;
                } else {
                    if !out.is_empty() && !suppress_leading_space {
                        out.push(' ');
                    }
                    out.push_str(word);
                    suppress_leading_space = false;
                }
                i += 1;
            }
        }
    }

    out
}

fn tokenize_with_newlines(input: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut word_start: Option<usize> = None;

    for (idx, ch) in input.char_indices() {
        if ch == '\n' || ch == '\r' {
            if let Some(start) = word_start.take() {
                tokens.push(Token::Word(&input[start..idx]));
            }
            if ch == '\n' {
                tokens.push(Token::Newline);
            }
        } else if ch.is_whitespace() {
            if let Some(start) = word_start.take() {
                tokens.push(Token::Word(&input[start..idx]));
            }
        } else if word_start.is_none() {
            word_start = Some(idx);
        }
    }

    if let Some(start) = word_start {
        tokens.push(Token::Word(&input[start..]));
    }

    tokens
}

fn trim_trailing_horizontal_space(s: &mut String) {
    while s.ends_with([' ', '\t']) {
        s.pop();
    }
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
