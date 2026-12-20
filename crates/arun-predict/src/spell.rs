//! Avro-compatible Bangla spell checker (`AvroSpell` architecture) with
//! Unicode denormalization, reverse-phonetic search, edit-distance-1 matching,
//! word-split suggestions, custom dictionary persistence, and weighted ranking.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use arun_core::{is_kar, is_vowel, ANUSVARA, HASANTA, KHANDATTA, NUKTA, ZWJ, ZWNJ};
use regex::{Regex, RegexBuilder};

use crate::dictionary::{WordBucket, WordDictionary};
use crate::error::PredictorError;
use crate::phonetic_search::levenshtein_chars;

const CUSTOM_DICT_HEADER: &str =
    "// Custom Bangla Dictionary for Avro Spell Checker (Do not remove this line)";
const MANUAL_WEIGHT: usize = 1;
const PHONETIC_WEIGHT: usize = 9;
const MAX_SPELL_SUGGEST_CHARS: usize = 64;
static CUSTOM_DICT_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Replaces decomposed Nukta sequences (`ব+়`, `ড+়`, `ঢ+়`, `য+়`) with their
/// canonical precomposed Unicode Bangla characters (`র`, `ড়`, `ঢ়`, `য়`).
pub fn unicode_denormalize(word: &str) -> String {
    if !word.contains(NUKTA) {
        return word.to_owned();
    }
    let mut out = String::with_capacity(word.len());
    let mut chars = word.chars().peekable();
    while let Some(ch) = chars.next() {
        if chars.peek() == Some(&NUKTA) {
            let mapped = match ch {
                '\u{09AC}' => Some('\u{09B0}'), // ব + ় -> র (Avro UnicodeDeNormalize)
                '\u{09A1}' => Some('\u{09DC}'), // ড + ় -> ড়
                '\u{09A2}' => Some('\u{09DD}'), // ঢ + ় -> ঢ়
                '\u{09AF}' => Some('\u{09DF}'), // য + ় -> য়
                _ => None,
            };
            if let Some(precomposed) = mapped {
                chars.next(); // consume NUKTA
                out.push(precomposed);
                continue;
            }
        }
        out.push(ch);
    }
    out
}

/// Converts a Bangla word into its approximate Roman phonetic skeleton
/// (`clsReversePhonetic`), ignoring B/M/Z-folas while preserving `ক্ষ` and `জ্ঞ`.
pub fn reverse_phonetic(bangla: &str) -> String {
    let norm = unicode_denormalize(bangla);
    let chars: Vec<char> = norm.chars().collect();
    let mut out = String::with_capacity(chars.len() * 2);
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];
        if ch == ZWJ || ch == ZWNJ {
            i += 1;
            continue;
        }

        // ক্‌ষ -> kh, জ্‌ঞ -> gg
        if i + 2 < chars.len() && chars[i + 1] == HASANTA {
            if ch == '\u{0995}' && chars[i + 2] == '\u{09B7}' {
                out.push_str("kh");
                i += 3;
                continue;
            }
            if ch == '\u{099C}' && chars[i + 2] == '\u{099E}' {
                out.push_str("gg");
                i += 3;
                continue;
            }
        }

        // Skip Hasanta + B/M/Z-fola (`্ব`, `্ম`, `্য`)
        if ch == HASANTA {
            if i + 1 < chars.len() && matches!(chars[i + 1], '\u{09AC}' | '\u{09AE}' | '\u{09AF}') {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }

        match ch {
            // Bangla digits
            '\u{09E6}'..='\u{09EF}' => {
                let digit = char::from_u32(('0' as u32) + (ch as u32 - 0x09E6)).unwrap_or('0');
                out.push(digit);
            }
            // Vowels and Kars
            '\u{0985}' | '\u{0986}' | '\u{09BE}' => out.push('a'),
            '\u{0987}' | '\u{0988}' | '\u{09BF}' | '\u{09C0}' => out.push('i'),
            '\u{0989}' | '\u{098A}' | '\u{09C1}' | '\u{09C2}' => out.push('u'),
            '\u{098B}' | '\u{09C3}' => out.push_str("ri"),
            '\u{098F}' | '\u{09C7}' => out.push('e'),
            '\u{0990}' | '\u{09C8}' => out.push_str("oi"),
            '\u{0993}' | '\u{09CB}' => out.push('o'),
            '\u{0994}' | '\u{09CC}' => out.push_str("ou"),
            // Consonants
            '\u{0995}' => out.push('k'),
            '\u{0996}' => out.push_str("kh"),
            '\u{0997}' => out.push('g'),
            '\u{0998}' => out.push_str("gh"),
            '\u{0999}' | ANUSVARA => out.push_str("ng"),
            '\u{099A}' => out.push('c'),
            '\u{099B}' => out.push_str("ch"),
            '\u{099C}' | '\u{09AF}' => out.push('j'),
            '\u{099D}' => out.push_str("jh"),
            '\u{099E}' | '\u{09A3}' | '\u{09A8}' => out.push('n'),
            '\u{099F}' | '\u{09A4}' | KHANDATTA => out.push('t'),
            '\u{09A0}' | '\u{09A5}' => out.push_str("th"),
            '\u{09A1}' | '\u{09A6}' => out.push('d'),
            '\u{09A2}' | '\u{09A7}' => out.push_str("dh"),
            '\u{09AA}' => out.push('p'),
            '\u{09AB}' => out.push('f'),
            '\u{09AC}' => out.push('b'),
            '\u{09AD}' => out.push('v'),
            '\u{09AE}' => out.push('m'),
            '\u{09B0}' | '\u{09DC}' | '\u{09DD}' => out.push('r'),
            '\u{09B2}' => out.push('l'),
            '\u{09B6}' | '\u{09B7}' | '\u{09B8}' => out.push('s'),
            '\u{09B9}' | '\u{0983}' => out.push('h'),
            '\u{09DF}' => out.push('y'),
            '\u{0981}' => out.push('n'),
            _ => {
                if ch.is_ascii_alphanumeric() {
                    out.push(ch.to_ascii_lowercase());
                }
            }
        }
        i += 1;
    }

    out
}

fn spell_atom_pattern(token: &str, is_first: bool) -> String {
    let h = "\u{09CD}";
    let zwj = "\u{200D}";
    let zwnj = "\u{200C}";

    let r_a = format!(
        "(?:[\u{0985}\u{098F}]{h}\u{09AF}\u{09BE}?|[\u{0985}\u{0986}\u{098F}]|[{zwj}{zwnj}]?(?:{h}\u{09AF})?\u{09BE}|\u{09DF}\u{09BE})"
    );
    let r_b = "\u{09AC}";
    let r_c = "[\u{099A}\u{099B}]";
    let r_d = "[\u{09A6}\u{09A1}\u{09A7}\u{09A2}]";
    let r_e = format!(
        "(?:\u{098F}{h}\u{09AF}\u{09BE}?|[\u{098F}\u{09C7}]|[{zwj}{zwnj}]?(?:{h}\u{09AF})\u{09BE}|\u{09DF}\u{09C7})"
    );
    let r_f = "\u{09AB}";
    let r_g = format!("(?:\u{0997}|\u{0998}|\u{099C}{h}\u{099E})");
    let r_h = format!("(?:\u{09B9}|\u{0983}|\u{09A5}|\u{09A0}|\u{09B9}{h}{zwnj}?)");
    let r_i = "(?:[\u{0987}\u{0988}\u{09BF}\u{09C0}]|\u{09DF}[\u{09BF}\u{09C0}])";
    let r_j = "(?:[\u{099C}\u{09AF}\u{099D}]|\u{099C}\u{09BC})";
    let r_k = "[\u{0995}\u{0996}]";
    let r_l = "\u{09B2}";
    let r_m = "\u{09AE}";
    let r_n = "[\u{09A8}\u{09A3}\u{0981}\u{0999}\u{099E}\u{0982}]";
    let r_o_first = format!("(?:[\u{0993}\u{09CB}\u{0985}]|\u{0985}{h}\u{09AF}|\u{09DF}\u{09CB}?)");
    let r_o = if is_first {
        r_o_first
    } else {
        format!("{r_o_first}?")
    };
    let r_p = "[\u{09AA}\u{09AB}]";
    let r_r = "(?:[\u{09B0}\u{09DC}\u{09DD}]|\u{09B9}\u{09CD}\u{09B0})?";
    let r_s = "[\u{09B8}\u{09B6}\u{09B7}]";
    let r_t = "[\u{09A4}\u{099F}\u{09CE}\u{09A5}\u{09A0}]";
    let r_u = "(?:[\u{0989}\u{098A}\u{09C1}\u{09C2}]|\u{09DF}[\u{09C1}\u{09C2}])";
    let r_v = "\u{09AD}";
    let r_y = format!("(?:\u{09DF}|\u{0987}\u{09DF}|[{zwj}{zwnj}]?{h}\u{09AF})");

    match token {
        "oi" => format!("(?:\u{0990}|\u{09C8}|{r_o}{r_i})"),
        "ou" => format!("(?:\u{0994}|\u{09CC}|{r_o}{r_u})"),
        "ri" => format!("(?:\u{098B}|\u{09C3}|{r_r}{r_i})"),
        "kh" => format!("(?:\u{0996}|\u{0995}{h}\u{09B7}|{r_k}{h}?{r_h})"),
        "gh" => format!("(?:\u{0998}|{r_g}{h}?{r_h})"),
        "gg" => format!("(?:\u{099C}{h}\u{099E}|{r_g}{h}?{r_g}?)"),
        "ng" => format!("(?:\u{0999}|\u{0982}|\u{099E}|{r_n}{h}?{r_g})"),
        "ch" => format!("(?:\u{099A}|\u{099B}|{r_c}{h}?{r_h})"),
        "jh" => format!("(?:\u{099D}|{r_j}{h}?{r_h})"),
        "th" => format!("(?:\u{09A5}|\u{09A0}|{r_t}{h}?{r_h})"),
        "dh" => format!("(?:\u{09A7}|\u{09A2}|{r_d}{h}?{r_h})"),
        "a" => r_a,
        "b" => format!("(?:{r_b}{h}?{r_b}?|[\u{09AC}\u{09AD}])"),
        "c" => format!("(?:{r_c}{h}?{r_c}?)"),
        "d" => format!("(?:{r_d}{h}?{r_d}?)"),
        "e" => r_e,
        "f" => format!("(?:{r_f}{h}?{r_f}?)"),
        "g" => format!("(?:{r_g}{h}?{r_g}?)"),
        "h" => format!("(?:{r_h}{h}?{r_h}?)"),
        "i" => r_i.to_owned(),
        "j" => format!("(?:{r_j}{h}?{r_j}?)"),
        "k" => format!("(?:{r_k}{h}?{r_k}?)"),
        "l" => format!("(?:{r_l}{h}?{r_l}?)"),
        "m" => format!("(?:{r_m}{h}?{r_m}?)"),
        "n" => format!("(?:{r_n}{h}?{r_n}?)"),
        "o" => r_o,
        "p" => format!("(?:{r_p}{h}?{r_p}?)"),
        "r" => r_r.to_owned(),
        "s" => format!("(?:{r_s}{h}?{r_s}?)"),
        "t" => format!("(?:{r_t}{h}?{r_t}?)"),
        "u" => r_u.to_owned(),
        "v" => format!("(?:{r_v}{h}?{r_v}?)"),
        "y" => r_y,
        other => regex::escape(other),
    }
}

/// Builds a spell-tolerant phonetic `Regex` from a reverse-phonetic ASCII skeleton
/// (`clsPhoneticRegExBuilder_Spell`).
pub fn build_spell_phonetic_regex(ascii_skeleton: &str) -> Option<Regex> {
    let cleaned: String = ascii_skeleton
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if cleaned.is_empty() {
        return None;
    }

    let inject_reph = "(?:\u{09B0}\u{09CD})?";
    let inject_hasanta = "(?:\u{09CD})?";
    let inject_fola = "(?:\u{09CD}[\u{09AF}\u{09AC}\u{09AE}\u{09B2}\u{09A8}\u{09A3}])?";
    let inject_vowel = "(?:\u{09CB})?";
    let inject_chandra = "(?:[\u{0983}\u{0981}])?";

    let bytes = cleaned.as_bytes();
    let mut pattern = String::from("^");
    let mut i = 0usize;

    while i < bytes.len() {
        let rem = &cleaned[i..];
        let matched_two = [
            "oi", "ou", "ri", "kh", "gh", "gg", "ng", "ch", "jh", "th", "dh",
        ]
        .into_iter()
        .find(|tok| rem.starts_with(tok));

        let (token, step) = if let Some(tok) = matched_two {
            (tok, 2)
        } else {
            (&cleaned[i..i + 1], 1)
        };

        let atom = spell_atom_pattern(token, i == 0);
        pattern.push_str(inject_reph);
        pattern.push_str(&atom);
        pattern.push_str(inject_hasanta);
        pattern.push_str(inject_fola);
        pattern.push_str(inject_vowel);
        pattern.push_str(inject_chandra);
        i += step;
    }

    pattern.push('$');

    RegexBuilder::new(&pattern)
        .size_limit(10 * 1024 * 1024)
        .build()
        .ok()
}

fn spell_partition_buckets_for_ascii(first: char) -> Vec<WordBucket> {
    use WordBucket::*;
    let mut buckets = match first.to_ascii_lowercase() {
        'a' => vec![A, AA, E],
        'b' => vec![B, BH],
        'c' => vec![C, CH],
        'd' => vec![D, Dd, Dh, Ddh],
        'e' => vec![E, I, II],
        'f' => vec![PH],
        'g' => vec![G, Gh, J],
        'h' => vec![H, T, TT],
        'i' => vec![I, II],
        'j' => vec![J, JH, Z],
        'k' => vec![K, KH],
        'l' => vec![L],
        'm' => vec![M],
        'n' => vec![N, NN, NYA, NGA],
        'o' => vec![A, O, OI, OU],
        'p' => vec![P, PH],
        'r' => vec![R, RR, RRH, RRI, H],
        's' => vec![S, SH, SS],
        't' => vec![T, TT, TH, TTH, Khandatta],
        'u' => vec![U, UU],
        'v' => vec![BH],
        'w' => vec![O],
        'y' => vec![Y, Z, I],
        _ => Vec::new(),
    };
    // Because r_RFirst is optional in spell regexes, include R/RR/RRH partitions cleanly.
    if !buckets.contains(&R) {
        buckets.push(R);
    }
    if !buckets.contains(&RR) {
        buckets.push(RR);
    }
    if !buckets.contains(&RRH) {
        buckets.push(RRH);
    }
    buckets
}

/// Ignorance policy for Bangla spell checking (`CanIgnoreByOption` in `AvroSpell.dpr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgnoreOptions {
    pub ignore_numbers: bool,
    pub ignore_ancient_bangla: bool,
    pub ignore_assamese: bool,
    pub ignore_single_char: bool,
}

impl Default for IgnoreOptions {
    fn default() -> Self {
        Self {
            ignore_numbers: true,
            ignore_ancient_bangla: true,
            ignore_assamese: true,
            ignore_single_char: true,
        }
    }
}

/// User custom spelling dictionary compatible with `CustomSpellingDictionary.dat`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomDictionary {
    words: BTreeSet<String>,
}

impl CustomDictionary {
    /// Creates an empty [`CustomDictionary`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses custom dictionary text, skipping blank lines and `//` comment lines.
    pub fn load_from_str(contents: &str) -> Self {
        let mut words = BTreeSet::new();
        for line in contents.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }
            words.insert(unicode_denormalize(trimmed));
        }
        Self { words }
    }

    /// Loads from `path` if present, or returns an empty [`CustomDictionary`] if missing.
    pub fn load_or_empty(path: impl AsRef<Path>) -> Result<Self, PredictorError> {
        let path = path.as_ref();
        if !path.exists() {
            return Ok(Self::new());
        }
        let text = fs::read_to_string(path).map_err(|err| {
            PredictorError::InvalidInput(format!("failed to read {}: {err}", path.display()))
        })?;
        Ok(Self::load_from_str(&text))
    }

    /// Serializes this dictionary with the Avro `CustomSpellingDictionary.dat` header.
    pub fn to_string_formatted(&self) -> String {
        let mut out = String::from(CUSTOM_DICT_HEADER);
        out.push('\n');
        for w in &self.words {
            out.push_str(w);
            out.push('\n');
        }
        out
    }

    /// Saves atomically using a temporary file and rename.
    pub fn save_atomic(&self, path: impl AsRef<Path>) -> Result<(), PredictorError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    PredictorError::InvalidInput(format!(
                        "failed to create dir {}: {err}",
                        parent.display()
                    ))
                })?;
            }
        }
        let seq = CUSTOM_DICT_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("custom-dict");
        let tmp_name = format!(".{file_name}.{}.{seq}.tmp", std::process::id());
        let tmp_path = match path.parent() {
            Some(parent) => parent.join(tmp_name),
            None => Path::new(&tmp_name).to_path_buf(),
        };

        let content = self.to_string_formatted();
        let write_res = (|| -> std::io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(err) = write_res {
            let _ = fs::remove_file(&tmp_path);
            return Err(PredictorError::InvalidInput(format!(
                "failed to write {}: {err}",
                tmp_path.display()
            )));
        }

        if let Err(err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(PredictorError::InvalidInput(format!(
                "failed to rename {}: {err}",
                path.display()
            )));
        }
        Ok(())
    }

    /// Inserts a word (denormalized) into the custom dictionary.
    pub fn add(&mut self, word: &str) -> bool {
        let norm = unicode_denormalize(word.trim());
        if norm.is_empty() {
            return false;
        }
        self.words.insert(norm)
    }

    /// Removes a word from the custom dictionary.
    pub fn remove(&mut self, word: &str) -> bool {
        let norm = unicode_denormalize(word.trim());
        self.words.remove(&norm)
    }

    /// Checks membership in the custom dictionary.
    pub fn contains(&self, word: &str) -> bool {
        let norm = unicode_denormalize(word);
        self.words.contains(&norm)
    }

    /// Iterates over all custom dictionary words in sorted order.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.words.iter().map(String::as_str)
    }
}

/// Avro-compatible Bangla spell checker with dictionary, suffix, custom-dict,
/// reverse-phonetic, edit-distance, and word-split support.
#[derive(Debug, Clone)]
pub struct SpellChecker {
    dict: Arc<WordDictionary>,
    custom_dict: CustomDictionary,
    ignore_options: IgnoreOptions,
    session_ignores: HashSet<String>,
    change_all_map: HashMap<String, String>,
}

impl SpellChecker {
    /// Creates a new [`SpellChecker`] backed by `dict` and default ignore options.
    pub fn new(dict: Arc<WordDictionary>) -> Self {
        Self {
            dict,
            custom_dict: CustomDictionary::new(),
            ignore_options: IgnoreOptions::default(),
            session_ignores: HashSet::new(),
            change_all_map: HashMap::new(),
        }
    }

    /// Creates a new [`SpellChecker`] with an initial [`CustomDictionary`].
    pub fn with_custom_dict(dict: Arc<WordDictionary>, custom_dict: CustomDictionary) -> Self {
        Self {
            dict,
            custom_dict,
            ignore_options: IgnoreOptions::default(),
            session_ignores: HashSet::new(),
            change_all_map: HashMap::new(),
        }
    }

    /// Returns the active [`IgnoreOptions`].
    pub fn ignore_options(&self) -> &IgnoreOptions {
        &self.ignore_options
    }

    /// Replaces the active [`IgnoreOptions`].
    pub fn set_ignore_options(&mut self, options: IgnoreOptions) {
        self.ignore_options = options;
    }

    /// Returns an immutable reference to the [`CustomDictionary`].
    pub fn custom_dict(&self) -> &CustomDictionary {
        &self.custom_dict
    }

    /// Returns a mutable reference to the [`CustomDictionary`].
    pub fn custom_dict_mut(&mut self) -> &mut CustomDictionary {
        &mut self.custom_dict
    }

    /// Ignores `word` for the remainder of the session.
    pub fn ignore_word(&mut self, word: &str) {
        let norm = unicode_denormalize(word.trim());
        if !norm.is_empty() {
            self.session_ignores.insert(norm);
        }
    }

    /// Clears all session-ignored words and "Change All" mappings.
    pub fn forget_session_ignores(&mut self) {
        self.session_ignores.clear();
        self.change_all_map.clear();
    }

    /// Registers a "Change All" replacement for `wrong`.
    pub fn set_change_all(&mut self, wrong: impl AsRef<str>, replacement: impl Into<String>) {
        let norm = unicode_denormalize(wrong.as_ref());
        self.change_all_map.insert(norm, replacement.into());
    }

    /// Looks up a registered "Change All" replacement for `wrong`.
    pub fn get_change_all(&self, wrong: &str) -> Option<&str> {
        let norm = unicode_denormalize(wrong);
        self.change_all_map.get(&norm).map(String::as_str)
    }

    /// Validates whether `raw_word` is considered correctly spelled.
    pub fn is_word_correct(&self, raw_word: &str) -> bool {
        let word = unicode_denormalize(raw_word.trim());
        if word.is_empty() {
            return true;
        }
        if self.can_ignore(&word)
            || self.session_ignores.contains(&word)
            || self.custom_dict.contains(&word)
        {
            return true;
        }
        self.is_in_dictionary_or_inflected(&word)
    }

    fn can_ignore(&self, word: &str) -> bool {
        let char_count = word.chars().count();
        if self.ignore_options.ignore_single_char && char_count <= 1 {
            return true;
        }
        if self.ignore_options.ignore_numbers
            && word
                .chars()
                .all(|c| c.is_ascii_digit() || ('\u{09E6}'..='\u{09EF}').contains(&c))
        {
            return true;
        }
        if self.ignore_options.ignore_assamese
            && word.chars().any(|c| matches!(c, '\u{09F0}' | '\u{09F1}'))
        {
            return true;
        }
        if self.ignore_options.ignore_ancient_bangla && word.chars().any(is_ancient_bangla_char) {
            return true;
        }
        false
    }

    fn is_in_dictionary_or_inflected(&self, word: &str) -> bool {
        if self.dict.contains_word(word) {
            return true;
        }

        let splits: Vec<usize> = word.char_indices().map(|(idx, _)| idx).collect();
        for &split_byte in splits.iter().skip(1) {
            let stem = &word[..split_byte];
            let suffix = &word[split_byte..];
            if !self.dict.contains_bangla_suffix(suffix) {
                continue;
            }
            if self.stem_exists(stem, suffix) {
                return true;
            }
        }
        false
    }

    fn stem_exists(&self, stem: &str, suffix: &str) -> bool {
        if self.dict.contains_word(stem) {
            return true;
        }
        if stem.ends_with('\u{09A4}') {
            let mut alt = stem[..stem.len() - '\u{09A4}'.len_utf8()].to_owned();
            alt.push(KHANDATTA);
            if self.dict.contains_word(&alt) {
                return true;
            }
        }
        if stem.ends_with('\u{0999}') {
            let mut alt = stem[..stem.len() - '\u{0999}'.len_utf8()].to_owned();
            alt.push(ANUSVARA);
            if self.dict.contains_word(&alt) {
                return true;
            }
        }
        if stem.ends_with('\u{09DF}') && suffix.chars().next().is_some_and(is_kar) {
            let alt = &stem[..stem.len() - '\u{09DF}'.len_utf8()];
            if alt.chars().last().is_some_and(is_vowel) && self.dict.contains_word(alt) {
                return true;
            }
        }
        false
    }

    /// Generates ranked spelling correction suggestions combining:
    /// 1. Reverse-phonetic regex search (with suffix decomposition),
    /// 2. Edit-distance <= 1 search across partitioned dictionary & custom dictionary,
    /// 3. Valid two-word split suggestions,
    ///
    /// Ranked by `ManualWeight * EditDist(word, cand) + PhoneticWeight * EditDist(rev(word), rev(cand))`.
    pub fn suggest_corrections(&self, raw_word: &str) -> Vec<String> {
        let word = unicode_denormalize(raw_word.trim());
        if word.is_empty() || word.chars().count() > MAX_SPELL_SUGGEST_CHARS {
            return Vec::new();
        }

        let mut candidates = BTreeSet::new();

        // 1. Reverse-phonetic regex search on full word + stem/suffix splits.
        self.collect_phonetic_suggestions(&word, &mut candidates);

        // 2. Edit-distance <= 1 search on word, suffix-stripped stem, and custom dictionary.
        self.collect_edit_distance_suggestions(&word, &mut candidates);

        // 3. Two-word split suggestions (`SplitSuggestion`).
        self.collect_split_suggestions(&word, &mut candidates);

        candidates.remove(&word);

        let rev_word = reverse_phonetic(&word);
        let mut ranked: Vec<(usize, usize, String)> = candidates
            .into_iter()
            .map(|cand| {
                let manual_dist = levenshtein_chars(&word, &cand);
                let phonetic_dist = levenshtein_chars(&rev_word, &reverse_phonetic(&cand));
                let score = manual_dist * MANUAL_WEIGHT + phonetic_dist * PHONETIC_WEIGHT;
                (score, manual_dist, cand)
            })
            .collect();

        ranked.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        ranked.into_iter().map(|(_, _, cand)| cand).collect()
    }

    fn collect_phonetic_suggestions(&self, word: &str, out: &mut BTreeSet<String>) {
        for cand in self.phonetic_search_base(word) {
            out.insert(cand);
        }

        let splits: Vec<usize> = word.char_indices().map(|(idx, _)| idx).collect();
        for &split_byte in splits.iter().skip(1) {
            let suffix = &word[split_byte..];
            if !self.dict.contains_bangla_suffix(suffix) {
                continue;
            }
            let stem = &word[..split_byte];
            let effective_stem = if stem.ends_with('\u{09DF}')
                && suffix.chars().next().is_some_and(is_kar)
                && stem[..stem.len() - '\u{09DF}'.len_utf8()]
                    .chars()
                    .last()
                    .is_some_and(is_vowel)
            {
                &stem[..stem.len() - '\u{09DF}'.len_utf8()]
            } else {
                stem
            };

            let suffix_starts_kar = suffix.chars().next().is_some_and(is_kar);
            for matched_stem in self.phonetic_search_base(effective_stem) {
                attach_bangla_suffix(&matched_stem, suffix, suffix_starts_kar, out);
            }
        }
    }

    fn phonetic_search_base(&self, bangla_stem: &str) -> Vec<String> {
        let rev = reverse_phonetic(bangla_stem);
        let Some(first) = rev.chars().next() else {
            return Vec::new();
        };
        let Some(re) = build_spell_phonetic_regex(&rev) else {
            return Vec::new();
        };

        let mut matches = Vec::new();
        for bucket in spell_partition_buckets_for_ascii(first) {
            for candidate in self.dict.bucket_words(bucket) {
                if re.is_match(candidate) {
                    matches.push(candidate.as_ref().to_owned());
                }
            }
        }
        for custom_word in self.custom_dict.words() {
            if re.is_match(custom_word) {
                matches.push(custom_word.to_owned());
            }
        }
        matches
    }

    fn collect_edit_distance_suggestions(&self, word: &str, out: &mut BTreeSet<String>) {
        if let Some(first) = word.chars().next() {
            if let Some(bucket) = WordBucket::from_first_char(first) {
                for cand in self.dict.bucket_words(bucket) {
                    if levenshtein_chars(word, cand) <= 1 {
                        out.insert(cand.as_ref().to_owned());
                    }
                }
            }
        }

        // Fixed Avro bug (`uSpellEditDistanceSearch.pas` line 209 added `StringData` instead of `SpellCustomDict[I]`):
        // insert the matching custom dictionary word itself.
        for custom_word in self.custom_dict.words() {
            if levenshtein_chars(word, custom_word) <= 1 {
                out.insert(custom_word.to_owned());
            }
        }

        let splits: Vec<usize> = word.char_indices().map(|(idx, _)| idx).collect();
        for &split_byte in splits.iter().skip(1) {
            let suffix = &word[split_byte..];
            if !self.dict.contains_bangla_suffix(suffix) {
                continue;
            }
            let stem = &word[..split_byte];
            let suffix_starts_kar = suffix.chars().next().is_some_and(is_kar);
            if let Some(first) = stem.chars().next() {
                if let Some(bucket) = WordBucket::from_first_char(first) {
                    for cand_stem in self.dict.bucket_words(bucket) {
                        if levenshtein_chars(stem, cand_stem) <= 1 {
                            attach_bangla_suffix(cand_stem, suffix, suffix_starts_kar, out);
                        }
                    }
                }
            }
        }
    }

    fn collect_split_suggestions(&self, word: &str, out: &mut BTreeSet<String>) {
        let splits: Vec<usize> = word.char_indices().map(|(idx, _)| idx).collect();
        for &split_byte in splits.iter().skip(1) {
            let left = &word[..split_byte];
            let right = &word[split_byte..];
            if left.chars().count() < 2 || right.chars().count() < 2 {
                continue;
            }
            if self.is_in_dictionary_or_inflected(left) && self.is_in_dictionary_or_inflected(right)
            {
                out.insert(format!("{left} {right}"));
            }
        }
    }
}

fn attach_bangla_suffix(
    stem: &str,
    suffix: &str,
    suffix_starts_kar: bool,
    out: &mut BTreeSet<String>,
) {
    let last_char = stem.chars().last();
    if last_char.is_some_and(is_vowel) && suffix_starts_kar {
        out.insert(format!("{stem}\u{09DF}{suffix}"));
    } else if last_char == Some(KHANDATTA) {
        let mut trimmed = stem.to_owned();
        trimmed.pop();
        trimmed.push('\u{09A4}');
        trimmed.push_str(suffix);
        out.insert(trimmed);
    } else if last_char == Some(ANUSVARA) {
        let mut trimmed = stem.to_owned();
        trimmed.pop();
        trimmed.push('\u{0999}');
        trimmed.push_str(suffix);
        out.insert(trimmed);
    } else {
        out.insert(format!("{stem}{suffix}"));
    }
}

fn is_ancient_bangla_char(c: char) -> bool {
    matches!(
        c,
        '\u{0980}'
            | '\u{098C}'
            | '\u{09BD}'
            | '\u{09E0}'..='\u{09E3}'
            | '\u{09F2}'..='\u{09F9}'
            | '\u{09FB}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggest_corrections_returns_empty_for_oversized_token() {
        let long_dict_word = "ক".repeat(MAX_SPELL_SUGGEST_CHARS + 1);
        let dict = Arc::new(WordDictionary::from_words_and_suffixes(
            &["বাংলাদেশ", "অরুণ", &long_dict_word],
            &[],
        ));
        let checker = SpellChecker::new(dict);

        let huge_token = "অ".repeat(4096);
        assert!(checker.suggest_corrections(&huge_token).is_empty());

        let just_over_limit = "ক".repeat(MAX_SPELL_SUGGEST_CHARS + 1);
        assert!(checker.suggest_corrections(&just_over_limit).is_empty());

        // Sanity check: normal short misspelled word still produces suggestions.
        assert!(!checker.suggest_corrections("অরুন").is_empty());
    }
}
