//! Unicode `char`-granular incremental edit delta computation.

use crate::types::TextEditDelta;

/// Computes the minimal [`TextEditDelta`] to transform `prev` into `next`
/// by sharing their longest common prefix of Unicode scalar values (`char`s).
///
/// Crucially, `backspaces` counts Unicode `char`s—never UTF-8 byte lengths—so
/// multi-byte Bangla characters and conjuncts are erased cleanly one code point
/// per backspace.
pub fn compute_edit_delta(prev: &str, next: &str) -> TextEditDelta {
    let mut matched_chars = 0usize;
    let mut prev_chars = prev.chars();
    let mut next_chars = next.chars();

    loop {
        match (prev_chars.next(), next_chars.next()) {
            (Some(p), Some(n)) if p == n => {
                matched_chars += 1;
            }
            (Some(_), _) => {
                let remaining_prev = 1 + prev_chars.count();
                let insert: String = next.chars().skip(matched_chars).collect();
                return TextEditDelta {
                    backspaces: remaining_prev,
                    insert,
                };
            }
            (None, Some(n)) => {
                let mut insert = String::new();
                insert.push(n);
                insert.extend(next_chars);
                return TextEditDelta {
                    backspaces: 0,
                    insert,
                };
            }
            (None, None) => {
                return TextEditDelta {
                    backspaces: 0,
                    insert: String::new(),
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_strings_produce_empty_delta() {
        assert_eq!(
            compute_edit_delta("বাংলা", "বাংলা"),
            TextEditDelta {
                backspaces: 0,
                insert: String::new(),
            }
        );
    }

    #[test]
    fn appending_to_bangla_prefix_requires_zero_backspaces() {
        assert_eq!(
            compute_edit_delta("বাং", "বাংলা"),
            TextEditDelta {
                backspaces: 0,
                insert: "লা".into(),
            }
        );
    }

    #[test]
    fn conjunct_transformation_counts_unicode_chars_not_utf8_bytes() {
        // "ক" (1 char, 3 bytes) + "্ষ" (2 chars, 6 bytes) vs "খ" (1 char, 3 bytes)
        let prev = "ক্"; // 2 chars (ক + ্), 6 UTF-8 bytes
        let next = "খ"; // 1 char, 3 UTF-8 bytes
        assert_eq!(
            compute_edit_delta(prev, next),
            TextEditDelta {
                backspaces: 2,
                insert: "খ".into(),
            }
        );

        // Shared prefix with ZWJ conjunct: "র\u{200D}্য" (3 chars) -> "র\u{200D}্যা" (4 chars)
        let delta = compute_edit_delta("র\u{200D}্য", "র\u{200D}্যা");
        assert_eq!(
            delta,
            TextEditDelta {
                backspaces: 0,
                insert: "া".into(),
            }
        );

        // Diverging after shared multi-byte prefix: "আমর" (4 chars) -> "আমার" (4 chars)
        // Common prefix is "আম" (2 chars); remaining "র" is 2 chars ("র" vs "ার").
        let delta2 = compute_edit_delta("আমর", "আমার");
        assert_eq!(
            delta2,
            TextEditDelta {
                backspaces: 1,
                insert: "ার".into(),
            }
        );
    }
}
