//! Compressed Radix Trie for fast, low-memory Bangla word and prefix lookup.

use std::mem::{self, size_of};

use serde::{Deserialize, Serialize};

/// Entry returned by [`RadixTrie::prefix_matches`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrieEntry {
    /// Matched Bangla word.
    pub word: String,
    /// Frequency weight associated with this word.
    pub frequency: u32,
    /// Whether this entry originated from or was boosted by user history/dictionary.
    pub is_user_word: bool,
}

#[derive(Debug, Clone)]
struct RadixNode {
    label: Box<str>,
    frequency: u32,
    is_terminal: bool,
    is_user_word: bool,
    children: Vec<RadixNode>,
}

impl RadixNode {
    fn empty_root() -> Self {
        Self {
            label: Box::from(""),
            frequency: 0,
            is_terminal: false,
            is_user_word: false,
            children: Vec::new(),
        }
    }

    fn new_terminal(label: &str, frequency: u32, is_user_word: bool) -> Self {
        Self {
            label: Box::from(label),
            frequency,
            is_terminal: true,
            is_user_word,
            children: Vec::new(),
        }
    }

    fn heap_bytes(&self) -> usize {
        let label_heap = if self.label.is_empty() {
            0
        } else {
            self.label.len()
        };
        let children_heap = self.children.capacity() * size_of::<RadixNode>();
        let nested_heap: usize = self.children.iter().map(RadixNode::heap_bytes).sum();
        label_heap + children_heap + nested_heap
    }
}

/// Compressed Radix Trie mapping UTF-8 Bangla words to compact frequency and user-word metadata.
///
/// Single-child non-terminal chains are compressed along UTF-8 character boundaries so memory
/// stays small while prefix queries remain fast.
#[derive(Debug, Clone)]
pub struct RadixTrie {
    root: RadixNode,
    len: usize,
}

impl Default for RadixTrie {
    fn default() -> Self {
        Self::new()
    }
}

impl RadixTrie {
    /// Creates an empty [`RadixTrie`].
    pub fn new() -> Self {
        Self {
            root: RadixNode::empty_root(),
            len: 0,
        }
    }

    /// Returns the number of stored words.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if no words are stored.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Inserts or updates `word` with `frequency` and `is_user_word`.
    ///
    /// Empty or whitespace-only inputs are ignored.
    pub fn insert(&mut self, word: &str, frequency: u32, is_user_word: bool) {
        let word = word.trim();
        if word.is_empty() {
            return;
        }
        if Self::insert_at(&mut self.root, word, frequency, is_user_word) {
            self.len += 1;
        }
    }

    /// Increments `word`'s frequency by `delta` and marks `is_user_word` if requested.
    ///
    /// If `word` is not present, it is inserted with `frequency = delta` and `is_user_word`.
    pub fn boost(&mut self, word: &str, delta: u32, is_user_word: bool) {
        let word = word.trim();
        if word.is_empty() {
            return;
        }
        if let Some(node) = Self::find_terminal_mut(&mut self.root, word) {
            node.frequency = node.frequency.saturating_add(delta);
            node.is_user_word |= is_user_word;
        } else {
            self.insert(word, delta, is_user_word);
        }
    }

    /// Removes `word` from the trie, re-compressing single-child chains if applicable.
    ///
    /// Returns `true` if the word existed and was removed.
    pub fn remove(&mut self, word: &str) -> bool {
        let word = word.trim();
        if word.is_empty() {
            return false;
        }
        if Self::remove_at(&mut self.root, word) {
            self.len -= 1;
            true
        } else {
            false
        }
    }

    /// Returns `true` if `word` exists in the trie.
    pub fn contains(&self, word: &str) -> bool {
        self.get(word).is_some()
    }

    /// Returns `(frequency, is_user_word)` if `word` exists in the trie.
    pub fn get(&self, word: &str) -> Option<(u32, bool)> {
        let word = word.trim();
        if word.is_empty() {
            return None;
        }
        let mut node = &self.root;
        let mut rem = word;
        while !rem.is_empty() {
            let child = node
                .children
                .iter()
                .find(|c| rem.starts_with(c.label.as_ref()))?;
            rem = &rem[child.label.len()..];
            node = child;
        }
        if node.is_terminal {
            Some((node.frequency, node.is_user_word))
        } else {
            None
        }
    }

    /// Returns up to `limit` words beginning with `prefix`, ranked by `is_user_word`
    /// (user words first), then descending `frequency`, then ascending `word`.
    pub fn prefix_matches(&self, prefix: &str, limit: usize) -> Vec<TrieEntry> {
        if limit == 0 {
            return Vec::new();
        }
        let prefix = prefix.trim();

        let mut node = &self.root;
        let mut rem = prefix;
        let mut base = String::with_capacity(prefix.len() + 16);

        while !rem.is_empty() {
            let mut matched: Option<&RadixNode> = None;
            let mut matched_lcp = 0usize;
            for child in &node.children {
                let lcp = common_prefix_bytes(&child.label, rem);
                if lcp > 0 {
                    matched = Some(child);
                    matched_lcp = lcp;
                    break;
                }
            }

            let Some(child) = matched else {
                return Vec::new();
            };

            if matched_lcp == rem.len() {
                // `prefix` terminates inside or exactly at `child.label`.
                base.push_str(&child.label);
                node = child;
                break;
            } else if matched_lcp == child.label.len() {
                base.push_str(&child.label);
                rem = &rem[matched_lcp..];
                node = child;
            } else {
                // Diverged mid-edge.
                return Vec::new();
            }
        }

        let mut results = Vec::new();
        Self::collect_subtree(node, &mut base, &mut results);

        results.sort_by(|a, b| {
            b.is_user_word
                .cmp(&a.is_user_word)
                .then_with(|| b.frequency.cmp(&a.frequency))
                .then_with(|| a.word.cmp(&b.word))
        });
        results.truncate(limit);
        results
    }

    /// Estimates the total memory footprint (struct + heap nodes + compressed edge labels) in bytes.
    pub fn estimated_memory_bytes(&self) -> usize {
        size_of::<Self>() + self.root.heap_bytes()
    }

    /// Returns the number of internal/leaf nodes in the trie (useful for compression tests).
    pub fn node_count(&self) -> usize {
        fn count_nodes(node: &RadixNode) -> usize {
            1 + node.children.iter().map(count_nodes).sum::<usize>()
        }
        count_nodes(&self.root)
    }

    fn insert_at(node: &mut RadixNode, rem: &str, frequency: u32, is_user_word: bool) -> bool {
        if rem.is_empty() {
            let is_new = !node.is_terminal;
            node.is_terminal = true;
            node.frequency = frequency;
            node.is_user_word = is_user_word;
            return is_new;
        }

        for idx in 0..node.children.len() {
            let lcp = common_prefix_bytes(&node.children[idx].label, rem);
            if lcp == 0 {
                continue;
            }

            let child_len = node.children[idx].label.len();
            if lcp == child_len {
                return Self::insert_at(
                    &mut node.children[idx],
                    &rem[lcp..],
                    frequency,
                    is_user_word,
                );
            }

            // Split edge at `lcp`.
            let placeholder = RadixNode::empty_root();
            let mut old_child = mem::replace(&mut node.children[idx], placeholder);
            let prefix = old_child.label[..lcp].to_owned();
            let suffix = old_child.label[lcp..].to_owned();
            old_child.label = suffix.into_boxed_str();

            let mut split = if lcp == rem.len() {
                RadixNode {
                    label: prefix.into_boxed_str(),
                    frequency,
                    is_terminal: true,
                    is_user_word,
                    children: vec![old_child],
                }
            } else {
                let new_leaf = RadixNode::new_terminal(&rem[lcp..], frequency, is_user_word);
                RadixNode {
                    label: prefix.into_boxed_str(),
                    frequency: 0,
                    is_terminal: false,
                    is_user_word: false,
                    children: vec![old_child, new_leaf],
                }
            };
            mem::swap(&mut node.children[idx], &mut split);
            return true;
        }

        node.children
            .push(RadixNode::new_terminal(rem, frequency, is_user_word));
        true
    }

    fn find_terminal_mut<'a>(node: &'a mut RadixNode, mut rem: &str) -> Option<&'a mut RadixNode> {
        let mut cur = node;
        while !rem.is_empty() {
            let idx = cur
                .children
                .iter()
                .position(|c| rem.starts_with(c.label.as_ref()))?;
            let label_len = cur.children[idx].label.len();
            rem = &rem[label_len..];
            cur = &mut cur.children[idx];
        }
        if cur.is_terminal {
            Some(cur)
        } else {
            None
        }
    }

    fn remove_at(node: &mut RadixNode, rem: &str) -> bool {
        if rem.is_empty() {
            if !node.is_terminal {
                return false;
            }
            node.is_terminal = false;
            node.frequency = 0;
            node.is_user_word = false;
            return true;
        }

        let Some(idx) = node
            .children
            .iter()
            .position(|c| rem.starts_with(c.label.as_ref()))
        else {
            return false;
        };

        let child_len = node.children[idx].label.len();
        if !Self::remove_at(&mut node.children[idx], &rem[child_len..]) {
            return false;
        }

        // Re-compress child if it became redundant.
        if !node.children[idx].is_terminal && node.children[idx].children.is_empty() {
            node.children.remove(idx);
        } else if !node.children[idx].is_terminal && node.children[idx].children.len() == 1 {
            if let Some(mut grandchild) = node.children[idx].children.pop() {
                let mut merged =
                    String::with_capacity(node.children[idx].label.len() + grandchild.label.len());
                merged.push_str(&node.children[idx].label);
                merged.push_str(&grandchild.label);
                grandchild.label = merged.into_boxed_str();
                node.children[idx] = grandchild;
            }
        }

        true
    }

    fn collect_subtree(node: &RadixNode, buf: &mut String, out: &mut Vec<TrieEntry>) {
        if node.is_terminal {
            out.push(TrieEntry {
                word: buf.clone(),
                frequency: node.frequency,
                is_user_word: node.is_user_word,
            });
        }
        for child in &node.children {
            let prev_len = buf.len();
            buf.push_str(&child.label);
            Self::collect_subtree(child, buf, out);
            buf.truncate(prev_len);
        }
    }
}

/// Returns the byte length of the longest common UTF-8 character prefix of `a` and `b`.
fn common_prefix_bytes(a: &str, b: &str) -> usize {
    let mut bytes = 0usize;
    for (ca, cb) in a.chars().zip(b.chars()) {
        if ca != cb {
            break;
        }
        bytes += ca.len_utf8();
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compresses_single_child_chains_and_splits_on_divergence() {
        let mut trie = RadixTrie::new();
        trie.insert("বাংলাদেশ", 100, false);
        // Single word should use only root + 1 compressed leaf node.
        assert_eq!(trie.len(), 1);
        assert_eq!(trie.node_count(), 2);

        trie.insert("বাংলা", 200, false);
        // Split into root -> "বাংলা" (terminal) -> "দেশ" (terminal).
        assert_eq!(trie.len(), 2);
        assert_eq!(trie.node_count(), 3);

        trie.insert("বাংলাদেশের", 50, false);
        assert_eq!(trie.len(), 3);
        assert_eq!(trie.node_count(), 4);

        assert!(trie.contains("বাংলা"));
        assert!(trie.contains("বাংলাদেশ"));
        assert!(trie.contains("বাংলাদেশের"));
        assert!(!trie.contains("বাং"));
    }

    #[test]
    fn prefix_matches_ranks_user_words_then_frequency() {
        let mut trie = RadixTrie::new();
        trie.insert("বাংলা", 500, false);
        trie.insert("বাংলাদেশ", 300, false);
        trie.insert("বাংলাভাষা", 20, true);
        trie.insert("বাংলার", 100, false);

        // Mid-edge prefix ("বাং") still matches all 4 words.
        let matches = trie.prefix_matches("বাং", 3);
        assert_eq!(matches.len(), 3);
        // User word ranks ahead of higher-frequency non-user words.
        assert_eq!(matches[0].word, "বাংলাভাষা");
        assert!(matches[0].is_user_word);
        assert_eq!(matches[1].word, "বাংলা");
        assert_eq!(matches[2].word, "বাংলাদেশ");
    }

    #[test]
    fn boost_remove_and_recompression_work_cleanly() {
        let mut trie = RadixTrie::new();
        trie.insert("আমার", 100, false);
        trie.insert("আমাদের", 80, false);
        assert_eq!(trie.len(), 2);

        trie.boost("আমাদের", 50, true);
        assert_eq!(trie.get("আমাদের"), Some((130, true)));

        trie.boost("আকাশ", 10, true);
        assert_eq!(trie.len(), 3);
        assert_eq!(trie.get("আকাশ"), Some((10, true)));

        assert!(trie.remove("আমার"));
        assert!(!trie.contains("আমার"));
        assert!(trie.contains("আমাদের"));
        assert_eq!(trie.len(), 2);

        assert!(!trie.remove("অস্তিত্বহীন"));
        assert!(trie.estimated_memory_bytes() > size_of::<RadixTrie>());
    }
}
