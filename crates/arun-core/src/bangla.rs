//! Bangla Unicode scalar constants and character classification predicates.
//!
//! Matches `Avro-Keyboard`'s `BanglaChars.pas` definitions while operating on
//! Rust `char` (Unicode scalar values) instead of UTF-16 code units.

/// Zero Width Joiner (`U+200D`), used for `র‍্য` (Ra-Jofola) conjunct rendering.
pub const ZWJ: char = '\u{200D}';
/// Zero Width Non-Joiner (`U+200C`), used to suppress conjunct formation (explicit Hasanta).
pub const ZWNJ: char = '\u{200C}';
/// Bangla Virama / Hasanta (`U+09CD`, `্`).
pub const HASANTA: char = '\u{09CD}';
/// Bangla Chandrabindu (`U+0981`, `ঁ`).
pub const CHANDRA: char = '\u{0981}';
/// Bangla Anusvara (`U+0982`, `ং`).
pub const ANUSVARA: char = '\u{0982}';
/// Bangla Visarga (`U+0983`, `ঃ`).
pub const BISARGA: char = '\u{0983}';
/// Bangla Khanda Ta (`U+09CE`, `ৎ`).
pub const KHANDATTA: char = '\u{09CE}';
/// Devanagari/Bangla Danda / Dari (`U+0964`, `।`).
pub const DARI: char = '\u{0964}';
/// Double Danda (`U+0965`, `॥`).
pub const DOUBLE_DARI: char = '\u{0965}';
/// Bengali Rupee Sign / Taka (`U+09F3`, `৳`).
pub const TAKA: char = '\u{09F3}';
/// Bengali Sign Nukta (`U+09BC`, `়`).
pub const NUKTA: char = '\u{09BC}';
/// Bengali Sign Avagraha (`U+09BD`, `ঽ`).
pub const AVAGRAHA: char = '\u{09BD}';
/// Bengali AU Length Mark (`U+09D7`, `ৗ`).
pub const LENGTH_MARK: char = '\u{09D7}';

/// Returns `true` if `c` belongs to the Bengali Unicode block (`U+0980..=U+09FF`)
/// or is a Bangla Danda (`।` / `॥`).
pub fn is_bangla_char(c: char) -> bool {
    ('\u{0980}'..='\u{09FF}').contains(&c) || c == DARI || c == DOUBLE_DARI
}

/// Returns `true` if `c` is a Bangla independent vowel or dependent vowel sign (kar/matra).
///
/// Matches `BanglaChars.IsVowel` in Avro Keyboard.
pub fn is_vowel(c: char) -> bool {
    matches!(
        c,
        '\u{0985}' // অ
        | '\u{0986}' // আ
        | '\u{0987}' // ই
        | '\u{0988}' // ঈ
        | '\u{0989}' // উ
        | '\u{098A}' // ঊ
        | '\u{098B}' // ঋ
        | '\u{098C}' // ঌ
        | '\u{098F}' // এ
        | '\u{0990}' // ঐ
        | '\u{0993}' // ও
        | '\u{0994}' // ঔ
        | '\u{09E0}' // ৠ
        | '\u{09E1}' // ৡ
    ) || is_kar(c)
}

/// Returns `true` if `c` is a Bangla dependent vowel sign (kar/matra).
///
/// Matches `BanglaChars.IsKar` in Avro Keyboard.
pub fn is_kar(c: char) -> bool {
    matches!(
        c,
        '\u{09BE}' // া
        | '\u{09BF}' // ি
        | '\u{09C0}' // ী
        | '\u{09C1}' // ু
        | '\u{09C2}' // ূ
        | '\u{09C3}' // ৃ
        | '\u{09C4}' // ৄ
        | '\u{09C7}' // ে
        | '\u{09C8}' // ৈ
        | '\u{09CB}' // ো
        | '\u{09CC}' // ৌ
        | '\u{09E2}' // ৢ
        | '\u{09E3}' // ৣ
    )
}

/// Returns `true` if `c` is a pure Bangla consonant (including `ড়`, `ঢ়`, `য়`, `ৎ`,
/// and Assamese `ৰ`/`ৱ`, excluding `ং`, `ঃ`, `ঁ`, and `্`).
///
/// Matches `BanglaChars.IsPureConsonent` in Avro Keyboard.
pub fn is_pure_consonant(c: char) -> bool {
    matches!(
        c,
        '\u{0995}'..='\u{09A8}' // ক..ন
        | '\u{09AA}'..='\u{09B0}' // প..র
        | '\u{09B2}' // ল
        | '\u{09B6}'..='\u{09B9}' // শ..হ
        | '\u{09CE}' // ৎ
        | '\u{09DC}' // ড়
        | '\u{09DD}' // ঢ়
        | '\u{09DF}' // য়
        | '\u{09F0}' // ৰ (Assamese Ra)
        | '\u{09F1}' // ৱ (Assamese Va)
    )
}

/// Returns `true` if `c` is a Bangla numeral (`০`..`৯`, `U+09E6..=U+09EF`).
pub fn is_bangla_digit(c: char) -> bool {
    ('\u{09E6}'..='\u{09EF}').contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bangla_constants_match_unicode_codepoints() {
        assert_eq!(ZWJ, '\u{200D}');
        assert_eq!(ZWNJ, '\u{200C}');
        assert_eq!(HASANTA, '্');
        assert_eq!(CHANDRA, 'ঁ');
        assert_eq!(ANUSVARA, 'ং');
        assert_eq!(BISARGA, 'ঃ');
        assert_eq!(KHANDATTA, 'ৎ');
        assert_eq!(DARI, '।');
        assert_eq!(DOUBLE_DARI, '॥');
        assert_eq!(TAKA, '৳');
    }

    #[test]
    fn predicates_classify_vowels_kars_consonants_and_digits() {
        assert!(is_vowel('অ'));
        assert!(is_vowel('া'));
        assert!(!is_vowel('ক'));

        assert!(is_kar('ি'));
        assert!(is_kar('ৌ'));
        assert!(!is_kar('অ'));
        assert!(!is_kar(LENGTH_MARK));

        assert!(is_pure_consonant('ক'));
        assert!(is_pure_consonant('ড়'));
        assert!(is_pure_consonant('য়'));
        assert!(is_pure_consonant(KHANDATTA));
        assert!(!is_pure_consonant(ANUSVARA));
        assert!(!is_pure_consonant(HASANTA));

        assert!(is_bangla_digit('০'));
        assert!(is_bangla_digit('৯'));
        assert!(!is_bangla_digit('0'));

        assert!(is_bangla_char('ব'));
        assert!(is_bangla_char(DARI));
        assert!(!is_bangla_char('A'));
    }
}
