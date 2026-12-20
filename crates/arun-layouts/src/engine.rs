//! Fixed Bangla keyboard layout engine supporting Avro `Modern` and `OldStyle` modes.

use arun_core::{
    compute_edit_delta, is_kar, is_pure_consonant, TextEditDelta, ANUSVARA, BISARGA, CHANDRA, DARI,
    HASANTA, KHANDATTA, LENGTH_MARK, TAKA, ZWJ, ZWNJ,
};

use crate::types::{KeyCode, LayoutDefinition, LayoutStyle, Modifiers};

/// Maximum trailing character history retained for layout reordering (`TrackL = 100`).
pub const HISTORY_CAPACITY: usize = 100;

const B_A: char = '\u{0985}';
const B_AA: char = '\u{0986}';
const B_I: char = '\u{0987}';
const B_II: char = '\u{0988}';
const B_U: char = '\u{0989}';
const B_UU: char = '\u{098A}';
const B_RRI: char = '\u{098B}';
const B_E: char = '\u{098F}';
const B_OI: char = '\u{0990}';
const B_O: char = '\u{0993}';
const B_OU: char = '\u{0994}';

const B_AAKAR: char = '\u{09BE}';
const B_IKAR: char = '\u{09BF}';
const B_EKAR: char = '\u{09C7}';
const B_OIKAR: char = '\u{09C8}';
const B_OKAR: char = '\u{09CB}';
const B_OUKAR: char = '\u{09CC}';

const B_R: char = '\u{09B0}';

/// Behavioral options for [`LayoutEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutOptions {
    /// Modern Unicode order vs. OldStyle pre-base kar buffering.
    pub style: LayoutStyle,
    /// Reorder `র + ্` (Ref) automatically before the preceding consonant cluster.
    pub old_style_reph: bool,
    /// Format a kar typed after a dead key / vowel into an independent vowel (Modern mode).
    pub vowel_formatting: bool,
    /// Keep Chandrabindu (`ঁ`) after vowel signs.
    pub fix_chandrabindu: bool,
    /// Map numeric keypad keys to Bangla digits/operators when unshifted.
    pub numpad_bangla: bool,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            style: LayoutStyle::Modern,
            old_style_reph: true,
            vowel_formatting: true,
            fix_chandrabindu: true,
            numpad_bangla: true,
        }
    }
}

/// Stateful fixed keyboard layout processor (`Modern` and `OldStyle`).
#[derive(Debug, Clone)]
pub struct LayoutEngine {
    definition: LayoutDefinition,
    options: LayoutOptions,
    history: Vec<char>,
    committed_text: String,
    // Modern mode dead-key state
    dead_key: bool,
    // OldStyle mode pre-base kar buffering flags
    e_kar_active: bool,
    i_kar_active: bool,
    oi_kar_active: bool,
}

impl LayoutEngine {
    /// Creates a new [`LayoutEngine`] from a [`LayoutDefinition`] and [`LayoutStyle`].
    pub fn new(definition: LayoutDefinition, style: LayoutStyle) -> Self {
        Self::with_options(
            definition,
            LayoutOptions {
                style,
                ..Default::default()
            },
        )
    }

    /// Creates a new [`LayoutEngine`] with full [`LayoutOptions`].
    pub fn with_options(definition: LayoutDefinition, options: LayoutOptions) -> Self {
        Self {
            definition,
            options,
            history: Vec::with_capacity(HISTORY_CAPACITY),
            committed_text: String::new(),
            dead_key: false,
            e_kar_active: false,
            i_kar_active: false,
            oi_kar_active: false,
        }
    }

    /// Returns the active [`LayoutDefinition`].
    pub fn definition(&self) -> &LayoutDefinition {
        &self.definition
    }

    /// Replaces the active [`LayoutDefinition`] and resets state.
    pub fn set_definition(&mut self, definition: LayoutDefinition) {
        self.definition = definition;
        self.reset();
    }

    /// Returns the active [`LayoutStyle`].
    pub fn style(&self) -> LayoutStyle {
        self.options.style
    }

    /// Returns the active [`LayoutOptions`].
    pub fn options(&self) -> &LayoutOptions {
        &self.options
    }

    /// Updates [`LayoutOptions`]; resets state if [`LayoutStyle`] changed.
    pub fn set_options(&mut self, options: LayoutOptions) {
        let style_changed = self.options.style != options.style;
        self.options = options;
        if style_changed {
            self.reset();
        }
    }

    /// Switches between [`LayoutStyle::Modern`] and [`LayoutStyle::OldStyle`], resetting state.
    pub fn set_style(&mut self, style: LayoutStyle) {
        self.options.style = style;
        self.reset();
    }

    /// Enables or disables Bangla output on the numeric keypad.
    pub fn set_numpad_bangla(&mut self, enabled: bool) {
        self.options.numpad_bangla = enabled;
    }

    /// Returns the rolling character history (most recent character last).
    pub fn history(&self) -> &[char] {
        &self.history
    }

    /// Returns the current tracked Bangla output string.
    pub fn committed_text(&self) -> &str {
        &self.committed_text
    }

    /// Processes a mapped key press and returns an edit delta if the key is handled.
    ///
    /// Returns `None` when the key has no mapping in the active layout (so the OS
    /// should handle it normally).
    pub fn process_key(&mut self, key: KeyCode, modifiers: Modifiers) -> Option<TextEditDelta> {
        let mapped = self
            .definition
            .lookup(key, modifiers, self.options.numpad_bangla)?
            .to_owned();

        let prev_text = self.committed_text.clone();
        let next_text = match self.options.style {
            LayoutStyle::Modern => self.process_modern(&mapped),
            LayoutStyle::OldStyle => self.process_old_style(&mapped),
        };

        let delta = compute_edit_delta(&prev_text, &next_text);
        self.committed_text = next_text;
        Some(delta)
    }

    /// Notifies the engine of a word boundary (`Space`, `Tab`, `Enter`), clearing rolling history
    /// and setting dead-key state for subsequent vowel formatting in Modern mode.
    pub fn on_word_boundary(&mut self) {
        self.history.clear();
        self.committed_text.clear();
        self.dead_key = self.options.vowel_formatting;
        self.reset_old_kars();
    }

    /// Removes the last Unicode character from the tracked composition context.
    pub fn backspace(&mut self) -> Option<TextEditDelta> {
        if self.committed_text.is_empty() {
            return None;
        }
        let mut next_text = self.committed_text.clone();
        next_text.pop();
        let delta = compute_edit_delta(&self.committed_text, &next_text);
        self.committed_text = next_text;
        self.history.pop();
        if self.committed_text.is_empty() {
            self.dead_key = false;
            self.reset_old_kars();
        }
        Some(delta)
    }

    /// Clears all dead-key, kar-buffer, and character-history state.
    pub fn reset(&mut self) {
        self.history.clear();
        self.committed_text.clear();
        self.dead_key = false;
        self.reset_old_kars();
        tracing::debug!(layout_id = %self.definition.id, "layout engine reset");
    }

    fn reset_old_kars(&mut self) {
        self.e_kar_active = false;
        self.i_kar_active = false;
        self.oi_kar_active = false;
    }

    fn last_char(&self) -> Option<char> {
        self.history.last().copied()
    }

    fn hist_back(&self, n: usize) -> Option<char> {
        if n == 0 || n > self.history.len() {
            return None;
        }
        Some(self.history[self.history.len() - n])
    }

    fn pop_n(&self, text: &mut String, count: usize) -> Vec<char> {
        let mut popped = Vec::with_capacity(count);
        for _ in 0..count {
            if let Some(ch) = text.pop() {
                popped.push(ch);
            }
        }
        popped.reverse();
        popped
    }

    fn push_history_str(&mut self, s: &str) {
        for ch in s.chars() {
            if self.history.len() == HISTORY_CAPACITY {
                self.history.remove(0);
            }
            self.history.push(ch);
        }
    }

    fn pop_history_n(&mut self, count: usize) {
        let drop_n = count.min(self.history.len());
        let new_len = self.history.len() - drop_n;
        self.history.truncate(new_len);
    }

    fn process_modern(&mut self, char_for_key: &str) -> String {
        let mut next = self.committed_text.clone();

        if !self.options.vowel_formatting {
            self.dead_key = false;
        }

        if self.dead_key {
            if let Some(indep) = kar_str_to_independent_vowel(char_for_key) {
                next.push(indep);
                self.push_history_str(&indep.to_string());
                self.dead_key = true;
                return next;
            }
            self.dead_key = false;
        }

        if self.last_char() == Some(HASANTA) {
            if let Some(indep) = kar_str_to_independent_vowel(char_for_key) {
                self.pop_n(&mut next, 1);
                self.pop_history_n(1);
                next.push(indep);
                self.push_history_str(&indep.to_string());
                self.dead_key = true;
                return next;
            }
            if char_for_key == "\u{09CD}" {
                next.push(ZWNJ);
                self.push_history_str(&ZWNJ.to_string());
                self.dead_key = true;
                return next;
            }
        }

        let reph_seq = "\u{09B0}\u{09CD}";
        let jofola_seq = "\u{09CD}\u{09AF}";

        if char_for_key == reph_seq {
            let emitted = self.insert_reph_modern(&mut next);
            self.push_history_str(&emitted);
            return next;
        }

        if char_for_key == jofola_seq {
            let emitted = if self.last_char() == Some(B_R) && self.hist_back(2) != Some(HASANTA) {
                format!("{ZWJ}{jofola_seq}")
            } else {
                jofola_seq.to_owned()
            };
            next.push_str(&emitted);
            self.push_history_str(&emitted);
            return next;
        }

        if is_dead_key_str(char_for_key) {
            self.dead_key = true;
            if is_kar_str(char_for_key)
                && self.options.fix_chandrabindu
                && self.last_char() == Some(CHANDRA)
            {
                self.pop_n(&mut next, 1);
                self.pop_history_n(1);
                let emitted = format!("{char_for_key}{CHANDRA}");
                next.push_str(&emitted);
                self.push_history_str(&emitted);
                return next;
            }
        }

        next.push_str(char_for_key);
        self.push_history_str(char_for_key);
        next
    }

    fn insert_reph_modern(&mut self, next: &mut String) -> String {
        if !self.options.old_style_reph {
            let s = "\u{09B0}\u{09CD}".to_owned();
            next.push_str(&s);
            return s;
        }
        self.insert_reph_common(next)
    }

    fn insert_reph_common(&mut self, next: &mut String) -> String {
        let last = self.last_char();
        let prev2 = self.hist_back(2);
        let prev3 = self.hist_back(3);

        let movable = match last {
            Some(c) if is_pure_consonant(c) => true,
            Some(c) if is_kar(c) => prev2.is_some_and(is_pure_consonant),
            Some(CHANDRA) => {
                prev2.is_some_and(is_pure_consonant)
                    || (prev2.is_some_and(is_kar) && prev3.is_some_and(is_pure_consonant))
            }
            _ => false,
        };

        if !movable {
            let s = "\u{09B0}\u{09CD}".to_owned();
            next.push_str(&s);
            return s;
        }

        let mut i = 1usize;
        if last.is_some_and(is_kar) && prev2.is_some_and(is_pure_consonant) {
            i += 1;
        } else if last == Some(CHANDRA) {
            if prev2.is_some_and(is_pure_consonant) {
                i += 1;
            } else if prev2.is_some_and(is_kar) && prev3.is_some_and(is_pure_consonant) {
                i += 2;
            }
        }

        while i < HISTORY_CAPACITY {
            if self.hist_back(i + 1) == Some(HASANTA)
                && self.hist_back(i + 2).is_some_and(is_pure_consonant)
            {
                i += 2;
            } else {
                break;
            }
        }

        let cluster: String = self.pop_n(next, i).into_iter().collect();
        self.pop_history_n(i);
        let emitted = format!("{B_R}{HASANTA}{cluster}");
        next.push_str(&emitted);
        emitted
    }

    fn process_old_style(&mut self, char_for_key: &str) -> String {
        let mut next = self.committed_text.clone();
        let reph_seq = "\u{09B0}\u{09CD}";
        let jofola_seq = "\u{09CD}\u{09AF}";

        if self.last_char() == Some(HASANTA) {
            let pending = if self.e_kar_active {
                Some(B_EKAR)
            } else if self.i_kar_active {
                Some(B_IKAR)
            } else if self.oi_kar_active {
                Some(B_OIKAR)
            } else {
                None
            };

            if let Some(indep) = kar_or_length_to_independent_vowel(char_for_key) {
                self.pop_n(&mut next, 1);
                self.pop_history_n(1);
                let mut emitted = String::new();
                if let Some(pk) = pending {
                    emitted.push_str(&self.insert_kar_old(&mut next, &pk.to_string()));
                }
                emitted.push(indep);
                next.push_str(&emitted);
                self.push_history_str(&emitted);
                self.reset_old_kars();
                return next;
            }

            if char_for_key == "\u{09CD}" {
                next.push(ZWNJ);
                self.push_history_str(&ZWNJ.to_string());
                self.reset_old_kars();
                return next;
            }
        }

        if char_for_key == "\u{09C7}" {
            if self.e_kar_active {
                self.e_kar_active = false;
                next.push(B_EKAR);
                self.push_history_str("\u{09C7}");
                return next;
            }
            self.reset_old_kars();
            self.e_kar_active = true;
            return next;
        }

        if char_for_key == "\u{09BF}" {
            if self.i_kar_active {
                self.i_kar_active = false;
                next.push(B_IKAR);
                self.push_history_str("\u{09BF}");
                return next;
            }
            self.reset_old_kars();
            self.i_kar_active = true;
            return next;
        }

        if char_for_key == "\u{09C8}" {
            if self.oi_kar_active {
                self.oi_kar_active = false;
                next.push(B_OIKAR);
                self.push_history_str("\u{09C8}");
                return next;
            }
            self.reset_old_kars();
            self.oi_kar_active = true;
            return next;
        }

        if char_for_key == "\u{09BE}" && self.last_char() == Some(B_EKAR) {
            self.reset_old_kars();
            self.pop_n(&mut next, 1);
            self.pop_history_n(1);
            let emitted = self.insert_kar_old(&mut next, "\u{09CB}");
            next.push_str(&emitted);
            self.push_history_str(&emitted);
            return next;
        }

        if char_for_key == "\u{09D7}" && self.last_char() == Some(B_EKAR) {
            self.reset_old_kars();
            self.pop_n(&mut next, 1);
            self.pop_history_n(1);
            let emitted = self.insert_kar_old(&mut next, "\u{09CC}");
            next.push_str(&emitted);
            self.push_history_str(&emitted);
            return next;
        }

        if char_for_key == "\u{09CD}" {
            if self.last_char() == Some(B_EKAR) {
                self.pop_n(&mut next, 1);
                self.pop_history_n(1);
                self.e_kar_active = true;
            } else if self.last_char() == Some(B_IKAR) {
                self.pop_n(&mut next, 1);
                self.pop_history_n(1);
                self.i_kar_active = true;
            } else if self.last_char() == Some(B_OIKAR) {
                self.pop_n(&mut next, 1);
                self.pop_history_n(1);
                self.oi_kar_active = true;
            }
            next.push(HASANTA);
            self.push_history_str("\u{09CD}");
            return next;
        }

        if self.e_kar_active {
            self.e_kar_active = false;
            if char_for_key == reph_seq {
                let reph = self.insert_reph_common(&mut next);
                self.push_history_str(&reph);
                let kar = self.insert_kar_old(&mut next, "\u{09C7}");
                next.push_str(&kar);
                self.push_history_str(&kar);
                return next;
            }
            if char_for_key == "\u{09BE}" {
                let kar = self.insert_kar_old(&mut next, "\u{09CB}");
                next.push_str(&kar);
                self.push_history_str(&kar);
                return next;
            }
            if char_for_key == "\u{09D7}" {
                let kar = self.insert_kar_old(&mut next, "\u{09CC}");
                next.push_str(&kar);
                self.push_history_str(&kar);
                return next;
            }
            next.push_str(char_for_key);
            self.push_history_str(char_for_key);
            let kar = self.insert_kar_old(&mut next, "\u{09C7}");
            next.push_str(&kar);
            self.push_history_str(&kar);
            return next;
        }

        if self.i_kar_active {
            self.i_kar_active = false;
            if char_for_key == reph_seq {
                let reph = self.insert_reph_common(&mut next);
                self.push_history_str(&reph);
                let kar = self.insert_kar_old(&mut next, "\u{09BF}");
                next.push_str(&kar);
                self.push_history_str(&kar);
                return next;
            }
            next.push_str(char_for_key);
            self.push_history_str(char_for_key);
            let kar = self.insert_kar_old(&mut next, "\u{09BF}");
            next.push_str(&kar);
            self.push_history_str(&kar);
            return next;
        }

        if self.oi_kar_active {
            self.oi_kar_active = false;
            if char_for_key == reph_seq {
                let reph = self.insert_reph_common(&mut next);
                self.push_history_str(&reph);
                let kar = self.insert_kar_old(&mut next, "\u{09C8}");
                next.push_str(&kar);
                self.push_history_str(&kar);
                return next;
            }
            next.push_str(char_for_key);
            self.push_history_str(char_for_key);
            let kar = self.insert_kar_old(&mut next, "\u{09C8}");
            next.push_str(&kar);
            self.push_history_str(&kar);
            return next;
        }

        if char_for_key == reph_seq {
            let reph = self.insert_reph_common(&mut next);
            self.push_history_str(&reph);
            return next;
        }

        if char_for_key == "\u{09BE}" {
            if self.last_char() == Some(B_A) {
                self.pop_n(&mut next, 1);
                self.pop_history_n(1);
                next.push(B_AA);
                self.push_history_str("\u{0986}");
            } else {
                next.push(B_AAKAR);
                self.push_history_str("\u{09BE}");
            }
            return next;
        }

        if char_for_key == jofola_seq {
            if self.last_char() == Some(B_R) && self.hist_back(2) != Some(HASANTA) {
                let emitted = format!("{ZWJ}{jofola_seq}");
                next.push_str(&emitted);
                self.push_history_str(&emitted);
                return next;
            }
            if let Some(last_k) = self.last_char().filter(|&c| is_kar(c)) {
                self.pop_n(&mut next, 1);
                self.pop_history_n(1);
                let emitted = if self.last_char() == Some(B_R) && self.hist_back(2) != Some(HASANTA)
                {
                    format!("{ZWJ}{jofola_seq}{last_k}")
                } else {
                    format!("{jofola_seq}{last_k}")
                };
                next.push_str(&emitted);
                self.push_history_str(&emitted);
                return next;
            }
            next.push_str(jofola_seq);
            self.push_history_str(jofola_seq);
            return next;
        }

        if char_for_key.chars().count() > 1 && char_for_key.starts_with(HASANTA) {
            if let Some(last_k) = self.last_char().filter(|&c| is_kar(c)) {
                self.pop_n(&mut next, 1);
                self.pop_history_n(1);
                let emitted = format!("{char_for_key}{last_k}");
                next.push_str(&emitted);
                self.push_history_str(&emitted);
                return next;
            }
        }

        if is_kar_str(char_for_key) {
            let emitted = self.insert_kar_old(&mut next, char_for_key);
            next.push_str(&emitted);
            self.push_history_str(&emitted);
            return next;
        }

        next.push_str(char_for_key);
        self.push_history_str(char_for_key);
        next
    }

    fn insert_kar_old(&mut self, next: &mut String, s_kar: &str) -> String {
        if self.last_char() == Some(CHANDRA) && self.hist_back(2) == Some(B_EKAR) {
            if s_kar == "\u{09BE}" {
                self.pop_n(next, 2);
                self.pop_history_n(2);
                return format!("{B_OKAR}{CHANDRA}");
            }
            if s_kar == "\u{09D7}" {
                self.pop_n(next, 2);
                self.pop_history_n(2);
                return format!("{B_OUKAR}{CHANDRA}");
            }
        }
        s_kar.to_owned()
    }
}

fn kar_str_to_independent_vowel(s: &str) -> Option<char> {
    match s {
        "\u{09BE}" => Some(B_AA),
        "\u{09BF}" => Some(B_I),
        "\u{09C0}" => Some(B_II),
        "\u{09C1}" => Some(B_U),
        "\u{09C2}" => Some(B_UU),
        "\u{09C3}" => Some(B_RRI),
        "\u{09C7}" => Some(B_E),
        "\u{09C8}" => Some(B_OI),
        "\u{09CB}" => Some(B_O),
        "\u{09CC}" => Some(B_OU),
        _ => None,
    }
}

fn kar_or_length_to_independent_vowel(s: &str) -> Option<char> {
    if s == "\u{09D7}" {
        Some(B_OU)
    } else {
        kar_str_to_independent_vowel(s)
    }
}

fn is_kar_str(s: &str) -> bool {
    let mut chars = s.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if is_kar(c))
}

fn is_dead_key_str(s: &str) -> bool {
    let Some(last) = s.chars().last() else {
        return false;
    };
    is_dead_key_char(last)
}

fn is_dead_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            '`' | '~'
                | '!'
                | '@'
                | '#'
                | '$'
                | '%'
                | '^'
                | '*'
                | '-'
                | '_'
                | '='
                | '+'
                | '\\'
                | '|'
                | '"'
                | '/'
                | ';'
                | ':'
                | ','
                | '.'
                | '?'
                | '>'
                | '<'
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '\''
        )
        || matches!(c, '\u{09E6}'..='\u{09EF}') // Bangla digits
        || matches!(
            c,
            '\u{0985}'..='\u{098C}'
                | '\u{098F}'..='\u{0990}'
                | '\u{0993}'..='\u{0994}'
                | '\u{09BE}'..='\u{09C4}'
                | '\u{09C7}'..='\u{09C8}'
                | '\u{09CB}'..='\u{09CC}'
                | '\u{09E0}'..='\u{09E3}'
        )
        || c == ANUSVARA
        || c == BISARGA
        || c == KHANDATTA
        || c == DARI
        || c == TAKA
        || c == LENGTH_MARK
        || matches!(c, '\u{09F2}' | '\u{09F4}'..='\u{09F9}')
}
