//! Exact port of Avro Keyboard's `TAbbreviation` (`clsAbbreviation.pas`).

/// Converts all-uppercase English abbreviations and digits into Bangla pronunciations.
pub struct AbbreviationConverter;

impl AbbreviationConverter {
    /// Converts `input` if it is non-empty and all ASCII letters are uppercase;
    /// otherwise returns `None`.
    pub fn convert(input: &str) -> Option<String> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return None;
        }

        // Matches Delphi `Uppercase(EnglishT) <> EnglishT` (ASCII uppercase check)
        if trimmed.chars().any(|c| c.is_ascii_lowercase()) {
            return None;
        }

        let mut out = String::with_capacity(trimmed.len() * 6);
        for ch in trimmed.chars() {
            match ch {
                'A' => out.push('এ'),
                'B' => out.push_str("বি"),
                'C' => out.push_str("সি"),
                'D' => out.push_str("ডি"),
                'E' => out.push('ই'),
                'F' => out.push_str("এফ"),
                'G' => out.push_str("জি"),
                'H' => out.push_str("এইচ"),
                'I' => out.push_str("আই"),
                'J' => out.push_str("জে"),
                'K' => out.push_str("কে"),
                'L' => out.push_str("এল"),
                'M' => out.push_str("এম"),
                'N' => out.push_str("এন"),
                'O' => out.push('ও'),
                'P' => out.push_str("পি"),
                'Q' => out.push_str("কিউ"),
                'R' => out.push_str("আর"),
                'S' => out.push_str("এস"),
                'T' => out.push_str("টি"),
                'U' => out.push_str("ইউ"),
                'V' => out.push_str("ভি"),
                'W' => out.push_str("ডব্লিউ"),
                'X' => out.push_str("এক্স"),
                'Y' => out.push_str("ওয়াই"),
                'Z' => out.push_str("জেড"),
                '0' => out.push('০'),
                '1' => out.push('১'),
                '2' => out.push('২'),
                '3' => out.push('৩'),
                '4' => out.push('৪'),
                '5' => out.push('৫'),
                '6' => out.push('৬'),
                '7' => out.push('৭'),
                '8' => out.push('৮'),
                '9' => out.push('৯'),
                other => out.push(other),
            }
        }
        Some(out)
    }
}
