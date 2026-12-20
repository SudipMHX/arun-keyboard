//! Exact port of Avro Keyboard's `TEnglishToBangla` phonetic transliteration parser.

use arun_core::{ANUSVARA, BISARGA, CHANDRA, DARI, HASANTA, KHANDATTA, NUKTA, TAKA, ZWJ, ZWNJ};

use crate::types::PhoneticOptions;

// Bangla character constants matching BanglaChars.pas
const B_0: char = '\u{09E6}';
const B_1: char = '\u{09E7}';
const B_2: char = '\u{09E8}';
const B_3: char = '\u{09E9}';
const B_4: char = '\u{09EA}';
const B_5: char = '\u{09EB}';
const B_6: char = '\u{09EC}';
const B_7: char = '\u{09ED}';
const B_8: char = '\u{09EE}';
const B_9: char = '\u{09EF}';

const B_A: char = '\u{0985}';
const B_AA: char = '\u{0986}';
const B_AAKAR: char = '\u{09BE}';
const B_I: char = '\u{0987}';
const B_II: char = '\u{0988}';
const B_IKAR: char = '\u{09BF}';
const B_IIKAR: char = '\u{09C0}';
const B_U: char = '\u{0989}';
const B_UU: char = '\u{098A}';
const B_UKAR: char = '\u{09C1}';
const B_UUKAR: char = '\u{09C2}';
const B_RRI: char = '\u{098B}';
const B_RRIKAR: char = '\u{09C3}';
const B_E: char = '\u{098F}';
const B_EKAR: char = '\u{09C7}';
const B_OI: char = '\u{0990}';
const B_OIKAR: char = '\u{09C8}';
const B_O: char = '\u{0993}';
const B_OKAR: char = '\u{09CB}';
const B_OU: char = '\u{0994}';
const B_OUKAR: char = '\u{09CC}';

const B_K: char = '\u{0995}';
const B_KH: char = '\u{0996}';
const B_G: char = '\u{0997}';
const B_GH: char = '\u{0998}';
const B_NGA: char = '\u{0999}';
const B_C: char = '\u{099A}';
const B_CH: char = '\u{099B}';
const B_J: char = '\u{099C}';
const B_JH: char = '\u{099D}';
const B_NYA: char = '\u{099E}';
const B_TT: char = '\u{099F}';
const B_TTH: char = '\u{09A0}';
const B_DD: char = '\u{09A1}';
const B_DDH: char = '\u{09A2}';
const B_NN: char = '\u{09A3}';
const B_T: char = '\u{09A4}';
const B_TH: char = '\u{09A5}';
const B_D: char = '\u{09A6}';
const B_DH: char = '\u{09A7}';
const B_N: char = '\u{09A8}';
const B_P: char = '\u{09AA}';
const B_PH: char = '\u{09AB}';
const B_B: char = '\u{09AC}';
const B_BH: char = '\u{09AD}';
const B_M: char = '\u{09AE}';
const B_Z: char = '\u{09AF}';
const B_R: char = '\u{09B0}';
const B_L: char = '\u{09B2}';
const B_SH: char = '\u{09B6}';
const B_SS: char = '\u{09B7}';
const B_S: char = '\u{09B8}';
const B_H: char = '\u{09B9}';
const B_RR: char = '\u{09DC}';
const B_RRH: char = '\u{09DD}';
const B_Y: char = '\u{09DF}';

/// Rule-based Avro Phonetic parser (`TEnglishToBangla`).
#[derive(Debug, Clone)]
pub struct PhoneticParser {
    options: PhoneticOptions,
}

impl PhoneticParser {
    /// Creates a new [`PhoneticParser`] with the supplied options.
    pub fn new(options: PhoneticOptions) -> Self {
        Self { options }
    }

    /// Returns a reference to the active parser options.
    pub fn options(&self) -> &PhoneticOptions {
        &self.options
    }

    /// Updates the parser options.
    pub fn set_options(&mut self, options: PhoneticOptions) {
        self.options = options;
    }

    /// Normalizes ASCII case identically to `TEnglishToBangla.CorrectCase`.
    ///
    /// Preserves case only for characters whose case is phonetically significant
    /// (`o/O, i/I, u/U, d/D, g/G, j, n/N, r/R, s/S, t/T, y/Y, z/Z`, and `J` when
    /// `enable_jo_nukta` is enabled); all other letters are lowercased.
    pub fn correct_case(&self, input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        for ch in input.chars() {
            match ch {
                'o' | 'O' | 'i' | 'I' | 'u' | 'U' | 'd' | 'D' | 'g' | 'G' | 'j' | 'n' | 'N'
                | 'r' | 'R' | 's' | 'S' | 't' | 'T' | 'y' | 'Y' | 'z' | 'Z' => out.push(ch),
                'J' => {
                    if self.options.enable_jo_nukta {
                        out.push('J');
                    } else {
                        out.push('j');
                    }
                }
                _ => out.push(ch.to_ascii_lowercase()),
            }
        }
        out
    }

    /// Converts an English/Romanized input string into Unicode Bangla using Avro rules.
    pub fn convert(&self, input: &str) -> String {
        if input.is_empty() {
            return String::new();
        }
        let normalized = self.correct_case(input);
        self.convert_normalized(&normalized)
    }

    /// Converts a string that has already passed through [`Self::correct_case`]
    /// (used when applying `AutoCorrectDict` replacements).
    pub fn convert_normalized(&self, normalized: &str) -> String {
        if normalized.is_empty() {
            return String::new();
        }
        let chars: Vec<char> = normalized.chars().collect();
        let mut state = ParserState {
            chars: &chars,
            pos: 0,
            out: String::with_capacity(normalized.len() * 3),
            enable_jo_nukta: self.options.enable_jo_nukta,
            pipe_to_dot: self.options.pipe_to_dot,
            smart_quotes: self.options.smart_quotes,
        };
        state.run();
        state.out
    }
}

impl Default for PhoneticParser {
    fn default() -> Self {
        Self::new(PhoneticOptions::default())
    }
}

/// Splits leading and trailing punctuation around the main phonetic word,
/// matching `TEnglishToBangla.CutText` (for autocorrect dictionary lookup).
pub fn cut_text_autocorrect(input: &str) -> (&str, &str, &str) {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut start_end = 0usize;

    // Cut leading ignorable punctuation
    let mut i = 0usize;
    while i < len {
        let ch = bytes[i];
        if matches!(
            ch,
            b'~' | b'!'
                | b'@'
                | b'#'
                | b'%'
                | b'&'
                | b'*'
                | b'('
                | b')'
                | b'-'
                | b'_'
                | b'='
                | b'+'
                | b'['
                | b']'
                | b'{'
                | b'}'
                | b'\''
                | b'"'
                | b';'
                | b'<'
                | b'>'
                | b'/'
                | b'?'
                | b'|'
                | b'\\'
                | b'.'
        ) {
            i += 1;
            start_end = i;
        } else if ch == b',' {
            if i + 1 < len && bytes[i + 1] == b',' {
                break;
            }
            i += 1;
            start_end = i;
        } else if ch == b':' {
            if i + 1 < len && bytes[i + 1] == b'`' {
                i += 1;
                start_end = i;
            } else {
                break;
            }
        } else if ch == b'`' {
            if i >= 1 && (bytes[i - 1] == b'.' || bytes[i - 1] == b':') {
                i += 1;
                start_end = i;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    // Cut trailing ignorable punctuation (only from remaining slice)
    let mut end_len = 0usize;
    let mut j = 0usize;
    while j < len - start_end {
        let idx = len - 1 - j;
        let ch = bytes[idx];
        if matches!(
            ch,
            b'~' | b'!'
                | b'@'
                | b'#'
                | b'%'
                | b'&'
                | b'*'
                | b'('
                | b')'
                | b'-'
                | b'_'
                | b'='
                | b'+'
                | b'['
                | b']'
                | b'{'
                | b'}'
                | b'\''
                | b'"'
                | b';'
                | b'<'
                | b'>'
                | b'/'
                | b'.'
                | b'?'
                | b'|'
                | b'\\'
        ) {
            j += 1;
            end_len = j;
        } else if ch == b',' {
            if idx > 0 && bytes[idx - 1] == b',' {
                break;
            }
            j += 1;
            end_len = j;
        } else if ch == b'`' {
            if idx > 0 && (bytes[idx - 1] == b':' || bytes[idx - 1] == b'.') {
                j += 1;
                end_len = j;
            } else {
                break;
            }
        } else if ch == b':' {
            // In Delphi: `if i - 1 >= 1` on `reverse_inputEStr`, meaning next char in original was '`'
            if idx + 1 < len && bytes[idx + 1] == b'`' {
                j += 1;
                end_len = j;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    if !input.is_char_boundary(start_end) || !input.is_char_boundary(len - end_len) {
        return ("", input, "");
    }

    let mid_end = len - end_len;
    (
        &input[..start_end],
        &input[start_end..mid_end],
        &input[mid_end..],
    )
}

/// Splits leading and trailing punctuation around the main phonetic word,
/// matching `TE2BCharBased.CutText` (for candidate dictionary/abbreviation lookup).
pub fn cut_text_session(input: &str) -> (&str, &str, &str) {
    let char_indices: Vec<(usize, char)> = input.char_indices().collect();
    let n = char_indices.len();

    let mut p = 0usize;
    while p < n {
        let ch = char_indices[p].1;
        let is_leading_ignorable = matches!(
            ch,
            '~' | '!'
                | '@'
                | '#'
                | '%'
                | '&'
                | '*'
                | '('
                | ')'
                | '-'
                | '_'
                | '='
                | '+'
                | '['
                | ']'
                | '{'
                | '}'
                | '\''
                | '"'
                | ';'
                | '<'
                | '>'
                | '/'
                | '?'
                | '|'
                | '\\'
                | '.'
                | ','
                | '`'
        );
        if is_leading_ignorable {
            p += 1;
        } else {
            break;
        }
    }

    let mut q = 0usize;
    while q < n - p {
        let ch = char_indices[n - 1 - q].1;
        let is_trailing_ignorable = matches!(
            ch,
            '~' | '!'
                | '@'
                | '#'
                | '%'
                | '&'
                | '*'
                | '('
                | ')'
                | '-'
                | '_'
                | '='
                | '+'
                | '['
                | ']'
                | '{'
                | '}'
                | '\''
                | '"'
                | ';'
                | '<'
                | '>'
                | '/'
                | '.'
                | '?'
                | '|'
                | '\\'
                | ','
                | '`'
                | ':'
        );
        if is_trailing_ignorable {
            q += 1;
        } else {
            break;
        }
    }

    let start_byte = if p < n {
        char_indices[p].0
    } else {
        input.len()
    };
    let end_byte = if q == 0 {
        input.len()
    } else {
        char_indices[n - q].0
    };

    (
        &input[..start_byte],
        &input[start_byte..end_byte],
        &input[end_byte..],
    )
}

struct ParserState<'a> {
    chars: &'a [char],
    pos: usize,
    out: String,
    enable_jo_nukta: bool,
    pipe_to_dot: bool,
    smart_quotes: bool,
}

impl<'a> ParserState<'a> {
    fn run(&mut self) {
        while self.pos < self.chars.len() {
            let tt = self.chars[self.pos];
            match tt {
                '0' => self.add_char(B_0),
                '1' => self.add_char(B_1),
                '2' => self.add_char(B_2),
                '3' => self.add_char(B_3),
                '4' => self.add_char(B_4),
                '5' => self.add_char(B_5),
                '6' => self.add_char(B_6),
                '7' => self.add_char(B_7),
                '8' => self.add_char(B_8),
                '9' => self.add_char(B_9),

                'o' => self.small_o(),
                'a' | 'A' => self.letter_a(),
                'i' => self.letter_i(B_I, B_IKAR),
                'I' => self.letter_i(B_II, B_IIKAR),
                'u' => self.letter_i(B_U, B_UKAR),
                'U' => self.letter_i(B_UU, B_UUKAR),
                'e' | 'E' => self.letter_e(),
                'O' => self.capital_o(),

                'k' => self.k(),
                'G' | 'g' => self.g(),
                'N' | 'n' => self.n(),
                'c' => self.c(),
                'J' | 'j' => self.j(),
                'T' | 't' => self.t(),
                'D' | 'd' => self.d(),
                'p' | 'f' => self.p(),
                'b' | 'v' => self.b(),
                'm' => self.m(),
                'z' => self.add_char(B_Z),
                'Z' => self.capital_z(),
                'R' | 'r' => self.r(),
                'l' => self.l(),
                'S' | 's' => self.s(),
                'h' => self.h(),
                'y' => self.small_y(),
                'Y' => self.add_char(B_Y),
                'w' => self.w(),
                'q' => self.add_char(B_K),
                'x' => self.x(),

                '.' => self.dot(),
                ':' => {
                    if self.next_t() != Some('`') {
                        self.add_char(BISARGA);
                    } else {
                        self.add_str_ex(":", 2);
                    }
                }
                '^' => {
                    if self.next_t() != Some('`') {
                        self.add_char(CHANDRA);
                    } else {
                        self.add_str_ex("^", 2);
                    }
                }
                ',' => {
                    if self.next_t() == Some(',') {
                        self.out.push(HASANTA);
                        self.out.push(ZWNJ);
                        self.pos += 2;
                    } else {
                        self.add_char(',');
                    }
                }
                '$' => self.add_char(TAKA),
                '|' => {
                    if self.pipe_to_dot {
                        self.add_char('.');
                    } else {
                        self.add_char('|');
                    }
                }
                '"' if self.smart_quotes => {
                    let quote = if self.is_opening_quote_context() {
                        '\u{201C}'
                    } else {
                        '\u{201D}'
                    };
                    self.add_char(quote);
                }
                '\'' if self.smart_quotes => {
                    let quote = if self.is_opening_quote_context() {
                        '\u{2018}'
                    } else {
                        '\u{2019}'
                    };
                    self.add_char(quote);
                }
                '`' => {
                    self.pos += 1;
                }
                other => self.add_char(other),
            }
        }
    }

    fn is_opening_quote_context(&self) -> bool {
        match self.prev_t() {
            None => true,
            Some(c) => {
                c.is_whitespace()
                    || matches!(c, '(' | '[' | '{' | '-' | '/' | '\u{201C}' | '\u{2018}')
            }
        }
    }

    fn prev_t(&self) -> Option<char> {
        self.prev_t_ex(1)
    }

    fn prev_t_ex(&self, offset: usize) -> Option<char> {
        self.pos.checked_sub(offset).map(|idx| self.chars[idx])
    }

    fn next_t(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn next_t_ex(&self, skip_start: usize) -> Option<char> {
        self.chars.get(self.pos + skip_start + 1).copied()
    }

    fn is_beginning(&self) -> bool {
        match self.prev_t() {
            Some(c) => !c.is_ascii_alphanumeric(),
            None => true,
        }
    }

    fn is_vowel(c: Option<char>) -> bool {
        matches!(
            c.map(|ch| ch.to_ascii_lowercase()),
            Some('a' | 'e' | 'i' | 'o' | 'u')
        )
    }

    fn is_consonant(c: Option<char>) -> bool {
        matches!(
            c.map(|ch| ch.to_ascii_lowercase()),
            Some(
                'b' | 'c'
                    | 'd'
                    | 'f'
                    | 'g'
                    | 'h'
                    | 'j'
                    | 'k'
                    | 'l'
                    | 'm'
                    | 'n'
                    | 'p'
                    | 'q'
                    | 'r'
                    | 's'
                    | 't'
                    | 'v'
                    | 'w'
                    | 'x'
                    | 'y'
                    | 'z'
            )
        )
    }

    fn is_number(c: Option<char>) -> bool {
        matches!(c, Some('0'..='9'))
    }

    fn add_char(&mut self, c: char) {
        self.out.push(c);
        self.pos += 1;
    }

    fn add_str_ex(&mut self, s: &str, advance: usize) {
        self.out.push_str(s);
        self.pos += advance;
    }

    fn add_chars_ex(&mut self, chars: &[char], advance: usize) {
        for &c in chars {
            self.out.push(c);
        }
        self.pos += advance;
    }

    fn cnv(&mut self, pattern: &str, replacement: &[char]) -> bool {
        let pat_len = pattern.chars().count();
        if self.pos + pat_len > self.chars.len() {
            return false;
        }
        for (idx, p_ch) in pattern.chars().enumerate() {
            if self.chars[self.pos + idx] != p_ch {
                return false;
            }
        }
        for &c in replacement {
            self.out.push(c);
        }
        self.pos += pat_len;
        true
    }

    fn cnv_str(&mut self, pattern: &str, replacement: &str) -> bool {
        let pat_len = pattern.chars().count();
        if self.pos + pat_len > self.chars.len() {
            return false;
        }
        for (idx, p_ch) in pattern.chars().enumerate() {
            if self.chars[self.pos + idx] != p_ch {
                return false;
            }
        }
        self.out.push_str(replacement);
        self.pos += pat_len;
        true
    }

    fn small_o(&mut self) {
        if (!Self::is_consonant(self.prev_t()) || self.is_beginning()) && self.next_t() != Some('`')
        {
            if self.cnv("oo", &[B_U]) {
                return;
            }
            if self.cnv("oZ", &[B_A, HASANTA, B_Z]) {
                return;
            }
            if Self::is_vowel(self.prev_t()) && self.prev_t() != Some('o') {
                if self.cnv("o", &[B_O]) {
                    return;
                }
            } else if self.cnv("o", &[B_A]) {
                return;
            }
        }

        if self.cnv("oo", &[B_UKAR]) {
            return;
        }
        if self.cnv("o`", &[]) {
            return;
        }
        let _ = self.cnv("o", &[]);
    }

    fn letter_a(&mut self) {
        if self.next_t() == Some('Z') {
            self.add_chars_ex(&[B_A, HASANTA, B_Z, B_AAKAR], 2);
        } else if self.is_beginning() && self.next_t() != Some('`') {
            self.add_char(B_AA);
        } else if !Self::is_consonant(self.prev_t())
            && self.prev_t() != Some('a')
            && self.next_t() != Some('`')
        {
            self.add_chars_ex(&[B_Y, B_AAKAR], 1);
        } else if self.next_t() == Some('`') {
            self.add_chars_ex(&[B_AAKAR], 2);
        } else if self.prev_t() == Some('a') && self.next_t() != Some('`') {
            self.add_char(B_AA);
        } else {
            self.add_char(B_AAKAR);
        }
    }

    fn letter_i(&mut self, indep: char, kar: char) {
        if (!Self::is_consonant(self.prev_t()) || self.is_beginning()) && self.next_t() != Some('`')
        {
            self.add_char(indep);
        } else if self.next_t() == Some('`') {
            self.add_chars_ex(&[kar], 2);
        } else {
            self.add_char(kar);
        }
    }

    fn letter_e(&mut self) {
        if (!Self::is_consonant(self.prev_t()) || self.is_beginning()) && self.next_t() != Some('`')
        {
            if self.next_t() == Some('e') {
                self.add_chars_ex(&[B_II], 2);
            } else {
                self.add_char(B_E);
            }
        } else if self.next_t() == Some('`') {
            self.add_chars_ex(&[B_EKAR], 2);
        } else if self.next_t() == Some('e') {
            self.add_chars_ex(&[B_IIKAR], 2);
        } else {
            self.add_char(B_EKAR);
        }
    }

    fn capital_o(&mut self) {
        if self.cnv("OI`", &[B_OIKAR]) || self.cnv("OU`", &[B_OUKAR]) || self.cnv("O`", &[B_OKAR]) {
            return;
        }

        if !Self::is_consonant(self.prev_t()) || self.is_beginning() {
            let _ = self.cnv("OI", &[B_OI]) || self.cnv("OU", &[B_OU]) || self.cnv("O", &[B_O]);
        } else {
            let _ = self.cnv("OI", &[B_OIKAR])
                || self.cnv("OU", &[B_OUKAR])
                || self.cnv("O", &[B_OKAR]);
        }
    }

    fn capital_z(&mut self) {
        if self.prev_t() == Some('r') {
            let p2 = self.prev_t_ex(2);
            if Self::is_consonant(p2) && !matches!(p2, Some('r' | 'y' | 'w' | 'x')) {
                self.add_chars_ex(&[HASANTA, B_Z], 1);
            } else {
                self.add_chars_ex(&[ZWJ, HASANTA, B_Z], 1);
            }
        } else {
            self.add_chars_ex(&[HASANTA, B_Z], 1);
        }
    }

    fn small_y(&mut self) {
        if !Self::is_consonant(self.prev_t()) && !self.is_beginning() {
            self.add_char(B_Y);
        } else if self.is_beginning() {
            self.add_chars_ex(&[B_I, B_Y], 1);
        } else if self.prev_t() == Some('r') {
            let p2 = self.prev_t_ex(2);
            if Self::is_consonant(p2) && !matches!(p2, Some('r' | 'y' | 'w' | 'x')) {
                self.add_chars_ex(&[HASANTA, B_Z], 1);
            } else {
                self.add_chars_ex(&[ZWJ, HASANTA, B_Z], 1);
            }
        } else {
            self.add_chars_ex(&[HASANTA, B_Z], 1);
        }
    }

    fn w(&mut self) {
        if self.is_beginning() && Self::is_vowel(self.next_t()) {
            self.add_chars_ex(&[B_O, B_Y], 1);
        } else if Self::is_consonant(self.prev_t()) {
            self.add_chars_ex(&[HASANTA, B_B], 1);
        } else {
            self.add_char(B_O);
        }
    }

    fn x(&mut self) {
        if self.is_beginning() {
            self.add_chars_ex(&[B_E, B_K, HASANTA, B_S], 1);
        } else {
            self.add_chars_ex(&[B_K, HASANTA, B_S], 1);
        }
    }

    fn dot(&mut self) {
        if self.cnv_str("...", "...") || self.cnv_str(".`", ".") || self.cnv("..", &[DARI, DARI]) {
            return;
        }
        if Self::is_number(self.next_t()) {
            let _ = self.cnv_str(".", ".");
        } else {
            let _ = self.cnv(".", &[DARI]);
        }
    }

    fn k(&mut self) {
        let _ = self.cnv("kkhN", &[B_K, HASANTA, B_SS, HASANTA, B_NN])
            || self.cnv("kShN", &[B_K, HASANTA, B_SS, HASANTA, B_NN])
            || self.cnv("kkhm", &[B_K, HASANTA, B_SS, HASANTA, B_M])
            || self.cnv("kShm", &[B_K, HASANTA, B_SS, HASANTA, B_M])
            || self.cnv("kxN", &[B_K, HASANTA, B_SS, HASANTA, B_NN])
            || self.cnv("kxm", &[B_K, HASANTA, B_SS, HASANTA, B_M])
            || self.cnv("kkh", &[B_K, HASANTA, B_SS])
            || self.cnv("kSh", &[B_K, HASANTA, B_SS])
            || self.cnv("ksh", &[B_K, B_SH])
            || self.cnv("kx", &[B_K, HASANTA, B_SS])
            || self.cnv("kk", &[B_K, HASANTA, B_K])
            || self.cnv("kT", &[B_K, HASANTA, B_TT])
            || self.cnv("kt", &[B_K, HASANTA, B_T])
            || self.cnv("km", &[B_K, HASANTA, B_M])
            || self.cnv("kl", &[B_K, HASANTA, B_L])
            || self.cnv("ks", &[B_K, HASANTA, B_S])
            || self.cnv("kh", &[B_KH])
            || self.cnv("k", &[B_K]);
    }

    fn g(&mut self) {
        let _ = self.cnv("ghn", &[B_GH, HASANTA, B_N])
            || self.cnv("Ghn", &[B_GH, HASANTA, B_N])
            || self.cnv("gdh", &[B_G, HASANTA, B_DH])
            || self.cnv("Gdh", &[B_G, HASANTA, B_DH])
            || self.cnv("gN", &[B_G, HASANTA, B_NN])
            || self.cnv("GN", &[B_G, HASANTA, B_NN])
            || self.cnv("gn", &[B_G, HASANTA, B_N])
            || self.cnv("Gn", &[B_G, HASANTA, B_N])
            || self.cnv("gm", &[B_G, HASANTA, B_M])
            || self.cnv("Gm", &[B_G, HASANTA, B_M])
            || self.cnv("gl", &[B_G, HASANTA, B_L])
            || self.cnv("Gl", &[B_G, HASANTA, B_L])
            || self.cnv("gg", &[B_J, HASANTA, B_NYA])
            || self.cnv("GG", &[B_J, HASANTA, B_NYA])
            || self.cnv("Gg", &[B_J, HASANTA, B_NYA])
            || self.cnv("gG", &[B_J, HASANTA, B_NYA])
            || self.cnv("gh", &[B_GH])
            || self.cnv("Gh", &[B_GH])
            || self.cnv("g", &[B_G])
            || self.cnv("G", &[B_G]);
    }

    fn n(&mut self) {
        let _ = self.cnv("NgkSh", &[B_NGA, HASANTA, B_K, HASANTA, B_SS])
            || self.cnv("Ngkkh", &[B_NGA, HASANTA, B_K, HASANTA, B_SS])
            || self.cnv("NGch", &[B_NYA, HASANTA, B_CH])
            || self.cnv("Nggh", &[B_NGA, HASANTA, B_GH])
            || self.cnv("Ngkh", &[B_NGA, HASANTA, B_KH])
            || self.cnv("NGjh", &[B_NYA, HASANTA, B_JH])
            || self.cnv("ngOU", &[B_NGA, HASANTA, B_G, B_OUKAR])
            || self.cnv("ngOI", &[B_NGA, HASANTA, B_G, B_OIKAR])
            || self.cnv("Ngkx", &[B_NGA, HASANTA, B_K, HASANTA, B_SS])
            || self.cnv("NGc", &[B_NYA, HASANTA, B_C])
            || self.cnv("nch", &[B_NYA, HASANTA, B_CH])
            || self.cnv("njh", &[B_NYA, HASANTA, B_JH])
            || self.cnv("ngh", &[B_NGA, HASANTA, B_GH])
            || self.cnv("Ngk", &[B_NGA, HASANTA, B_K])
            || self.cnv("Ngx", &[B_NGA, HASANTA, B_SS])
            || self.cnv("Ngg", &[B_NGA, HASANTA, B_G])
            || self.cnv("Ngm", &[B_NGA, HASANTA, B_M])
            || self.cnv("NGj", &[B_NYA, HASANTA, B_J])
            || self.cnv("ndh", &[B_N, HASANTA, B_DH])
            || self.cnv("nTh", &[B_N, HASANTA, B_TTH])
            || self.cnv("NTh", &[B_NN, HASANTA, B_TTH])
            || self.cnv("nth", &[B_N, HASANTA, B_TH])
            || self.cnv("nkh", &[B_NGA, HASANTA, B_KH])
            || self.cnv("ngo", &[B_NGA, HASANTA, B_G])
            || self.cnv("nga", &[B_NGA, HASANTA, B_G, B_AAKAR])
            || self.cnv("ngi", &[B_NGA, HASANTA, B_G, B_IKAR])
            || self.cnv("ngI", &[B_NGA, HASANTA, B_G, B_IIKAR])
            || self.cnv("ngu", &[B_NGA, HASANTA, B_G, B_UKAR])
            || self.cnv("ngU", &[B_NGA, HASANTA, B_G, B_UUKAR])
            || self.cnv("nge", &[B_NGA, HASANTA, B_G, B_EKAR])
            || self.cnv("ngO", &[B_NGA, HASANTA, B_G, B_OKAR])
            || self.cnv("NDh", &[B_NN, HASANTA, B_DDH])
            || self.cnv("nsh", &[B_N, B_SH])
            || self.cnv("Ngr", &[B_NGA, B_R])
            || self.cnv("NGr", &[B_NYA, B_R])
            || self.cnv("ngr", &[ANUSVARA, B_R])
            || self.cnv("nj", &[B_NYA, HASANTA, B_J])
            || self.cnv("Ng", &[B_NGA])
            || self.cnv("NG", &[B_NYA])
            || self.cnv("nk", &[B_NGA, HASANTA, B_K])
            || self.cnv("ng", &[ANUSVARA])
            || self.cnv("nn", &[B_N, HASANTA, B_N])
            || self.cnv("NN", &[B_NN, HASANTA, B_NN])
            || self.cnv("Nn", &[B_NN, HASANTA, B_N])
            || self.cnv("nm", &[B_N, HASANTA, B_M])
            || self.cnv("Nm", &[B_NN, HASANTA, B_M])
            || self.cnv("nd", &[B_N, HASANTA, B_D])
            || self.cnv("nT", &[B_N, HASANTA, B_TT])
            || self.cnv("NT", &[B_NN, HASANTA, B_TT])
            || self.cnv("nD", &[B_N, HASANTA, B_DD])
            || self.cnv("ND", &[B_NN, HASANTA, B_DD])
            || self.cnv("nt", &[B_N, HASANTA, B_T])
            || self.cnv("ns", &[B_N, HASANTA, B_S])
            || self.cnv("nc", &[B_NYA, HASANTA, B_C])
            || self.cnv("n", &[B_N])
            || self.cnv("N", &[B_NN]);
    }

    fn c(&mut self) {
        let _ = self.cnv("cNG", &[B_C, HASANTA, B_NYA])
            || self.cnv("cch", &[B_C, HASANTA, B_CH])
            || self.cnv("cc", &[B_C, HASANTA, B_C])
            || self.cnv("ch", &[B_CH])
            || self.cnv("c", &[B_C]);
    }

    fn j(&mut self) {
        if self.cnv("jjh", &[B_J, HASANTA, B_JH])
            || self.cnv("jNG", &[B_J, HASANTA, B_NYA])
            || self.cnv("jh", &[B_JH])
            || self.cnv("jj", &[B_J, HASANTA, B_J])
            || self.cnv("j", &[B_J])
        {
            return;
        }
        if self.enable_jo_nukta {
            let _ = self.cnv("J", &[B_J, NUKTA]);
        } else {
            let _ = self.cnv("J", &[B_J]);
        }
    }

    fn t(&mut self) {
        let _ = self.cnv("tth", &[B_T, HASANTA, B_TH])
            || self.cnv("t``", &[KHANDATTA])
            || self.cnv("TT", &[B_TT, HASANTA, B_TT])
            || self.cnv("Tm", &[B_TT, HASANTA, B_M])
            || self.cnv("Th", &[B_TTH])
            || self.cnv("tn", &[B_T, HASANTA, B_N])
            || self.cnv("tm", &[B_T, HASANTA, B_M])
            || self.cnv("th", &[B_TH])
            || self.cnv("tt", &[B_T, HASANTA, B_T])
            || self.cnv("T", &[B_TT])
            || self.cnv("t", &[B_T]);
    }

    fn d(&mut self) {
        let _ = self.cnv("dhn", &[B_DH, HASANTA, B_N])
            || self.cnv("dhm", &[B_DH, HASANTA, B_M])
            || self.cnv("dgh", &[B_D, HASANTA, B_GH])
            || self.cnv("ddh", &[B_D, HASANTA, B_DH])
            || self.cnv("dbh", &[B_D, HASANTA, B_BH])
            || self.cnv("dv", &[B_D, HASANTA, B_BH])
            || self.cnv("dm", &[B_D, HASANTA, B_M])
            || self.cnv("DD", &[B_DD, HASANTA, B_DD])
            || self.cnv("Dh", &[B_DDH])
            || self.cnv("dh", &[B_DH])
            || self.cnv("dg", &[B_D, HASANTA, B_G])
            || self.cnv("dd", &[B_D, HASANTA, B_D])
            || self.cnv("D", &[B_DD])
            || self.cnv("d", &[B_D]);
    }

    fn p(&mut self) {
        let _ = self.cnv("phl", &[B_PH, HASANTA, B_L])
            || self.cnv("pT", &[B_P, HASANTA, B_TT])
            || self.cnv("pt", &[B_P, HASANTA, B_T])
            || self.cnv("pn", &[B_P, HASANTA, B_N])
            || self.cnv("pp", &[B_P, HASANTA, B_P])
            || self.cnv("pl", &[B_P, HASANTA, B_L])
            || self.cnv("ps", &[B_P, HASANTA, B_S])
            || self.cnv("ph", &[B_PH])
            || self.cnv("fl", &[B_PH, HASANTA, B_L])
            || self.cnv("f", &[B_PH])
            || self.cnv("p", &[B_P]);
    }

    fn b(&mut self) {
        let _ = self.cnv("bdh", &[B_B, HASANTA, B_DH])
            || self.cnv("bhl", &[B_BH, HASANTA, B_L])
            || self.cnv("bj", &[B_B, HASANTA, B_J])
            || self.cnv("bd", &[B_B, HASANTA, B_D])
            || self.cnv("bb", &[B_B, HASANTA, B_B])
            || self.cnv("bl", &[B_B, HASANTA, B_L])
            || self.cnv("bh", &[B_BH])
            || self.cnv("vl", &[B_BH, HASANTA, B_L])
            || self.cnv("b", &[B_B])
            || self.cnv("v", &[B_BH]);
    }

    fn m(&mut self) {
        let _ = self.cnv("mth", &[B_M, HASANTA, B_TH])
            || self.cnv("mph", &[B_M, HASANTA, B_PH])
            || self.cnv("mbh", &[B_M, HASANTA, B_BH])
            || self.cnv("mpl", &[B_M, B_P, HASANTA, B_L])
            || self.cnv("mn", &[B_M, HASANTA, B_N])
            || self.cnv("mp", &[B_M, HASANTA, B_P])
            || self.cnv("mv", &[B_M, HASANTA, B_BH])
            || self.cnv("mm", &[B_M, HASANTA, B_M])
            || self.cnv("ml", &[B_M, HASANTA, B_L])
            || self.cnv("mb", &[B_M, HASANTA, B_B])
            || self.cnv("mf", &[B_M, HASANTA, B_PH])
            || self.cnv("m", &[B_M]);
    }

    fn r(&mut self) {
        if self.next_t_ex(2) == Some('`') && self.cnv("rri", &[B_RRIKAR]) {
            return;
        }

        if !Self::is_consonant(self.prev_t()) || self.is_beginning() {
            if self.cnv("rri", &[B_RRI]) {
                return;
            }
        } else if self.cnv("rri", &[B_RRIKAR]) {
            return;
        }

        let after_rr = self.next_t_ex(1);
        if !Self::is_consonant(self.prev_t())
            && !Self::is_vowel(after_rr)
            && after_rr != Some('r')
            && after_rr.is_some()
            && self.cnv("rr", &[B_R, HASANTA])
        {
            return;
        }

        if self.cnv("Rg", &[B_RR, HASANTA, B_G]) || self.cnv("Rh", &[B_RRH]) {
            return;
        }

        let prev = self.prev_t();
        if Self::is_consonant(prev) && !matches!(prev, Some('r' | 'y' | 'w' | 'x' | 'Z')) {
            if self.cnv("r", &[HASANTA, B_R]) {
                return;
            }
        } else if self.cnv("r", &[B_R]) {
            return;
        }

        let _ = self.cnv("R", &[B_RR]);
    }

    fn l(&mut self) {
        let _ = self.cnv("lbh", &[B_L, HASANTA, B_BH])
            || self.cnv("ldh", &[B_L, HASANTA, B_DH])
            || self.cnv("lkh", &[B_L, B_KH])
            || self.cnv("lgh", &[B_L, B_GH])
            || self.cnv("lph", &[B_L, B_PH])
            || self.cnv("lk", &[B_L, HASANTA, B_K])
            || self.cnv("lg", &[B_L, HASANTA, B_G])
            || self.cnv("lT", &[B_L, HASANTA, B_TT])
            || self.cnv("lD", &[B_L, HASANTA, B_DD])
            || self.cnv("lp", &[B_L, HASANTA, B_P])
            || self.cnv("lv", &[B_L, HASANTA, B_BH])
            || self.cnv("lm", &[B_L, HASANTA, B_M])
            || self.cnv("ll", &[B_L, HASANTA, B_L])
            || self.cnv("lb", &[B_L, HASANTA, B_B])
            || self.cnv("l", &[B_L]);
    }

    fn s(&mut self) {
        let _ = self.cnv("shch", &[B_SH, HASANTA, B_CH])
            || self.cnv("ShTh", &[B_SS, HASANTA, B_TTH])
            || self.cnv("Shph", &[B_SS, HASANTA, B_PH])
            || self.cnv("Sch", &[B_SH, HASANTA, B_CH])
            || self.cnv("skl", &[B_S, HASANTA, B_K, HASANTA, B_L])
            || self.cnv("skh", &[B_S, HASANTA, B_KH])
            || self.cnv("sth", &[B_S, HASANTA, B_TH])
            || self.cnv("sph", &[B_S, HASANTA, B_PH])
            || self.cnv("shc", &[B_SH, HASANTA, B_C])
            || self.cnv("sht", &[B_SH, HASANTA, B_T])
            || self.cnv("shn", &[B_SH, HASANTA, B_N])
            || self.cnv("shm", &[B_SH, HASANTA, B_M])
            || self.cnv("shl", &[B_SH, HASANTA, B_L])
            || self.cnv("Shk", &[B_SS, HASANTA, B_K])
            || self.cnv("ShT", &[B_SS, HASANTA, B_TT])
            || self.cnv("ShN", &[B_SS, HASANTA, B_NN])
            || self.cnv("Shp", &[B_SS, HASANTA, B_P])
            || self.cnv("Shf", &[B_SS, HASANTA, B_PH])
            || self.cnv("Shm", &[B_SS, HASANTA, B_M])
            || self.cnv("spl", &[B_S, HASANTA, B_P, HASANTA, B_L])
            || self.cnv("sk", &[B_S, HASANTA, B_K])
            || self.cnv("Sc", &[B_SH, HASANTA, B_C])
            || self.cnv("sT", &[B_S, HASANTA, B_TT])
            || self.cnv("st", &[B_S, HASANTA, B_T])
            || self.cnv("sn", &[B_S, HASANTA, B_N])
            || self.cnv("sp", &[B_S, HASANTA, B_P])
            || self.cnv("sf", &[B_S, HASANTA, B_PH])
            || self.cnv("sm", &[B_S, HASANTA, B_M])
            || self.cnv("sl", &[B_S, HASANTA, B_L])
            || self.cnv("sh", &[B_SH])
            || self.cnv("St", &[B_SH, HASANTA, B_T])
            || self.cnv("Sn", &[B_SH, HASANTA, B_N])
            || self.cnv("Sm", &[B_SH, HASANTA, B_M])
            || self.cnv("Sl", &[B_SH, HASANTA, B_L])
            || self.cnv("Sh", &[B_SS])
            || self.cnv("s", &[B_S])
            || self.cnv("S", &[B_SH]);
    }

    fn h(&mut self) {
        let _ = self.cnv("hN", &[B_H, HASANTA, B_NN])
            || self.cnv("hn", &[B_H, HASANTA, B_N])
            || self.cnv("hm", &[B_H, HASANTA, B_M])
            || self.cnv("hl", &[B_H, HASANTA, B_L])
            || self.cnv("h", &[B_H]);
    }
}
