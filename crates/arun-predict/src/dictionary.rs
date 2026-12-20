//! Partitioned Bangla dictionary and suffix loader (`Database.db3`).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use rusqlite::{Connection, OpenFlags};

use crate::error::PredictorError;

/// The 47 initial-character word tables in Avro's `Database.db3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(usize)]
pub enum WordBucket {
    A = 0,
    AA,
    I,
    II,
    U,
    UU,
    RRI,
    E,
    OI,
    O,
    OU,
    B,
    BH,
    C,
    CH,
    D,
    Dd,
    Dh,
    Ddh,
    G,
    Gh,
    H,
    J,
    JH,
    K,
    KH,
    L,
    M,
    N,
    NYA,
    NGA,
    NN,
    P,
    PH,
    R,
    RR,
    RRH,
    S,
    SH,
    SS,
    T,
    TT,
    TH,
    TTH,
    Y,
    Z,
    Khandatta,
}

impl WordBucket {
    /// Total number of partitioned word buckets in `Database.db3`.
    pub const COUNT: usize = 47;

    /// Ordered slice of all 47 [`WordBucket`] variants.
    pub const ALL: [Self; Self::COUNT] = [
        Self::A,
        Self::AA,
        Self::I,
        Self::II,
        Self::U,
        Self::UU,
        Self::RRI,
        Self::E,
        Self::OI,
        Self::O,
        Self::OU,
        Self::B,
        Self::BH,
        Self::C,
        Self::CH,
        Self::D,
        Self::Dd,
        Self::Dh,
        Self::Ddh,
        Self::G,
        Self::Gh,
        Self::H,
        Self::J,
        Self::JH,
        Self::K,
        Self::KH,
        Self::L,
        Self::M,
        Self::N,
        Self::NYA,
        Self::NGA,
        Self::NN,
        Self::P,
        Self::PH,
        Self::R,
        Self::RR,
        Self::RRH,
        Self::S,
        Self::SH,
        Self::SS,
        Self::T,
        Self::TT,
        Self::TH,
        Self::TTH,
        Self::Y,
        Self::Z,
        Self::Khandatta,
    ];

    /// Exact SQLite table name in `Database.db3`.
    pub fn table_name(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::AA => "AA",
            Self::I => "I",
            Self::II => "II",
            Self::U => "U",
            Self::UU => "UU",
            Self::RRI => "RRI",
            Self::E => "E",
            Self::OI => "OI",
            Self::O => "O",
            Self::OU => "OU",
            Self::B => "B",
            Self::BH => "BH",
            Self::C => "C",
            Self::CH => "CH",
            Self::D => "D",
            Self::Dd => "Dd",
            Self::Dh => "Dh",
            Self::Ddh => "Ddh",
            Self::G => "G",
            Self::Gh => "Gh",
            Self::H => "H",
            Self::J => "J",
            Self::JH => "JH",
            Self::K => "K",
            Self::KH => "KH",
            Self::L => "L",
            Self::M => "M",
            Self::N => "N",
            Self::NYA => "NYA",
            Self::NGA => "NGA",
            Self::NN => "NN",
            Self::P => "P",
            Self::PH => "PH",
            Self::R => "R",
            Self::RR => "RR",
            Self::RRH => "RRH",
            Self::S => "S",
            Self::SH => "SH",
            Self::SS => "SS",
            Self::T => "T",
            Self::TT => "TT",
            Self::TH => "TH",
            Self::TTH => "TTH",
            Self::Y => "Y",
            Self::Z => "Z",
            Self::Khandatta => "Khandatta",
        }
    }

    /// Maps the leading Unicode character of a Bangla word to its [`WordBucket`].
    pub fn from_first_char(c: char) -> Option<Self> {
        match c {
            'অ' => Some(Self::A),
            'আ' | 'া' => Some(Self::AA),
            'ই' | 'ি' => Some(Self::I),
            'ঈ' | 'ী' => Some(Self::II),
            'উ' | 'ু' => Some(Self::U),
            'ঊ' | 'ূ' => Some(Self::UU),
            'ঋ' | 'ৃ' => Some(Self::RRI),
            'এ' | 'ে' => Some(Self::E),
            'ঐ' | 'ৈ' => Some(Self::OI),
            'ও' | 'ো' => Some(Self::O),
            'ঔ' | 'ৌ' => Some(Self::OU),
            'ব' => Some(Self::B),
            'ভ' => Some(Self::BH),
            'চ' => Some(Self::C),
            'ছ' => Some(Self::CH),
            'দ' => Some(Self::D),
            'ড' => Some(Self::Dd),
            'ধ' => Some(Self::Dh),
            'ঢ' => Some(Self::Ddh),
            'গ' => Some(Self::G),
            'ঘ' => Some(Self::Gh),
            'হ' => Some(Self::H),
            'জ' => Some(Self::J),
            'ঝ' => Some(Self::JH),
            'ক' => Some(Self::K),
            'খ' => Some(Self::KH),
            'ল' => Some(Self::L),
            'ম' => Some(Self::M),
            'ন' => Some(Self::N),
            'ঞ' => Some(Self::NYA),
            'ঙ' => Some(Self::NGA),
            'ণ' => Some(Self::NN),
            'প' => Some(Self::P),
            'ফ' => Some(Self::PH),
            'র' => Some(Self::R),
            'ড়' => Some(Self::RR),
            'ঢ়' => Some(Self::RRH),
            'স' => Some(Self::S),
            'শ' => Some(Self::SH),
            'ষ' => Some(Self::SS),
            'ত' => Some(Self::T),
            'ট' => Some(Self::TT),
            'থ' => Some(Self::TH),
            'ঠ' => Some(Self::TTH),
            'য়' => Some(Self::Y),
            'য' => Some(Self::Z),
            'ৎ' => Some(Self::Khandatta),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
struct BucketData {
    words: Vec<Arc<str>>,
    set: HashSet<Arc<str>>,
}

/// Summary statistics of a loaded [`WordDictionary`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DictionaryStats {
    /// Total number of words loaded across all 47 buckets.
    pub total_words: usize,
    /// Number of word tables (`47`).
    pub table_count: usize,
    /// Total suffix rows read from SQLite (or input slice).
    pub suffix_row_count: usize,
    /// Number of unique English suffix keys.
    pub unique_english_suffixes: usize,
    /// Number of unique Bangla suffix strings.
    pub unique_bangla_suffixes: usize,
}

/// Partitioned in-memory Bangla word and suffix dictionary.
///
/// Each word string is allocated once as `Arc<str>` and shared between the
/// sequential scan `Vec` and the O(1) `HashSet`.
#[derive(Debug)]
pub struct WordDictionary {
    buckets: [BucketData; WordBucket::COUNT],
    suffixes_by_english: HashMap<Box<str>, Box<str>>,
    bangla_suffixes: HashSet<Box<str>>,
    total_words: usize,
    suffix_row_count: usize,
}

impl WordDictionary {
    /// Loads all 47 word tables and the `Suffix` table from Avro's SQLite `Database.db3`.
    pub fn load_from_sqlite(path: impl AsRef<Path>) -> Result<Self, PredictorError> {
        let conn = Connection::open_with_flags(path.as_ref(), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut buckets: [BucketData; WordBucket::COUNT] =
            std::array::from_fn(|_| BucketData::default());
        let mut total_words = 0usize;

        for bucket in WordBucket::ALL {
            let table = bucket.table_name();
            let sql = format!("SELECT Words FROM [{table}]");
            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query([])?;

            let data = &mut buckets[bucket as usize];
            while let Some(row) = rows.next()? {
                let word_str: String = row.get(0)?;
                if word_str.is_empty() {
                    continue;
                }
                let shared: Arc<str> = Arc::from(word_str.into_boxed_str());
                data.words.push(Arc::clone(&shared));
                data.set.insert(shared);
                total_words += 1;
            }
        }

        let mut suffixes_by_english = HashMap::new();
        let mut bangla_suffixes = HashSet::new();
        let mut suffix_row_count = 0usize;

        {
            let mut stmt = conn.prepare("SELECT English, Bangla FROM Suffix")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                let eng: String = row.get(0)?;
                let bng: String = row.get(1)?;
                suffix_row_count += 1;
                suffixes_by_english.insert(eng.into_boxed_str(), bng.clone().into_boxed_str());
                bangla_suffixes.insert(bng.into_boxed_str());
            }
        }

        tracing::debug!(
            total_words,
            suffix_row_count,
            "loaded Bangla dictionary database"
        );

        Ok(Self {
            buckets,
            suffixes_by_english,
            bangla_suffixes,
            total_words,
            suffix_row_count,
        })
    }

    /// Builds a compact [`WordDictionary`] from in-memory word and suffix slices (for unit tests).
    pub fn from_words_and_suffixes(words: &[&str], suffixes: &[(&str, &str)]) -> Self {
        let mut buckets: [BucketData; WordBucket::COUNT] =
            std::array::from_fn(|_| BucketData::default());
        let mut total_words = 0usize;

        for &w in words {
            if let Some(first) = w.chars().next() {
                if let Some(bucket) = WordBucket::from_first_char(first) {
                    let shared: Arc<str> = Arc::from(w);
                    let data = &mut buckets[bucket as usize];
                    if data.set.insert(Arc::clone(&shared)) {
                        data.words.push(shared);
                        total_words += 1;
                    }
                }
            }
        }

        let mut suffixes_by_english = HashMap::new();
        let mut bangla_suffixes = HashSet::new();
        for &(eng, bng) in suffixes {
            suffixes_by_english.insert(Box::from(eng), Box::from(bng));
            bangla_suffixes.insert(Box::from(bng));
        }

        Self {
            buckets,
            suffixes_by_english,
            bangla_suffixes,
            total_words,
            suffix_row_count: suffixes.len(),
        }
    }

    /// Returns O(1) membership for a bare (non-inflected) Bangla word in its initial-char bucket.
    pub fn contains_word(&self, word: &str) -> bool {
        let Some(first) = word.chars().next() else {
            return false;
        };
        let Some(bucket) = WordBucket::from_first_char(first) else {
            return false;
        };
        self.buckets[bucket as usize].set.contains(word)
    }

    /// Returns the slice of words stored in `bucket`.
    pub fn bucket_words(&self, bucket: WordBucket) -> &[Arc<str>] {
        &self.buckets[bucket as usize].words
    }

    /// Looks up the Bangla suffix mapped to an English phonetic suffix (e.g. `"er" -> "ের"`).
    pub fn suffix_bangla(&self, english_suffix: &str) -> Option<&str> {
        self.suffixes_by_english
            .get(english_suffix)
            .map(Box::as_ref)
    }

    /// Returns `true` if `bangla_suffix` exists in the `Suffix` table.
    pub fn contains_bangla_suffix(&self, bangla_suffix: &str) -> bool {
        self.bangla_suffixes.contains(bangla_suffix)
    }

    /// Returns summary counts of loaded words and suffixes.
    pub fn stats(&self) -> DictionaryStats {
        DictionaryStats {
            total_words: self.total_words,
            table_count: WordBucket::COUNT,
            suffix_row_count: self.suffix_row_count,
            unique_english_suffixes: self.suffixes_by_english.len(),
            unique_bangla_suffixes: self.bangla_suffixes.len(),
        }
    }
}
