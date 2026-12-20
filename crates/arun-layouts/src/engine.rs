//! Stateful fixed-layout engine foundation.
//!
//! Phase 1 establishes key lookup, rolling character history, and incremental
//! [`TextEditDelta`] tracking; Phase 2 adds Modern dead-key/Reph/Chandrabindu
//! formatting and OldStyle pre-base kar buffering.

use arun_core::{compute_edit_delta, TextEditDelta};

use crate::types::{KeyCode, LayoutDefinition, LayoutStyle, Modifiers};

/// Maximum trailing character history retained for layout reordering (`TrackL = 100`).
pub const HISTORY_CAPACITY: usize = 100;

/// Stateful fixed keyboard layout processor.
#[derive(Debug, Clone)]
pub struct LayoutEngine {
    definition: LayoutDefinition,
    style: LayoutStyle,
    numpad_bangla: bool,
    history: Vec<char>,
    committed_text: String,
}

impl LayoutEngine {
    /// Creates a new [`LayoutEngine`] from a [`LayoutDefinition`] and [`LayoutStyle`].
    pub fn new(definition: LayoutDefinition, style: LayoutStyle) -> Self {
        Self {
            definition,
            style,
            numpad_bangla: true,
            history: Vec::with_capacity(HISTORY_CAPACITY),
            committed_text: String::new(),
        }
    }

    /// Returns the active [`LayoutDefinition`].
    pub fn definition(&self) -> &LayoutDefinition {
        &self.definition
    }

    /// Returns the active [`LayoutStyle`].
    pub fn style(&self) -> LayoutStyle {
        self.style
    }

    /// Switches between [`LayoutStyle::Modern`] and [`LayoutStyle::OldStyle`], resetting state.
    pub fn set_style(&mut self, style: LayoutStyle) {
        self.style = style;
        self.reset();
    }

    /// Enables or disables Bangla output on the numeric keypad.
    pub fn set_numpad_bangla(&mut self, enabled: bool) {
        self.numpad_bangla = enabled;
    }

    /// Returns the rolling character history (most recent character last).
    pub fn history(&self) -> &[char] {
        &self.history
    }

    /// Processes a mapped key press and returns an edit delta if the key is handled.
    ///
    /// Returns `None` when the key has no mapping in the active layout (so the OS
    /// should handle it normally).
    pub fn process_key(&mut self, key: KeyCode, modifiers: Modifiers) -> Option<TextEditDelta> {
        let mapped = self
            .definition
            .lookup(key, modifiers, self.numpad_bangla)?
            .to_owned();

        let mut next_text = self.committed_text.clone();
        next_text.push_str(&mapped);
        let delta = compute_edit_delta(&self.committed_text, &next_text);
        self.committed_text = next_text;
        self.push_history(&mapped);
        Some(delta)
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
        Some(delta)
    }

    /// Clears all dead-key, kar-buffer, and character-history state.
    pub fn reset(&mut self) {
        self.history.clear();
        self.committed_text.clear();
        tracing::debug!(layout_id = %self.definition.id, "layout engine reset");
    }

    fn push_history(&mut self, text: &str) {
        for ch in text.chars() {
            if self.history.len() == HISTORY_CAPACITY {
                self.history.remove(0);
            }
            self.history.push(ch);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::types::{KeySlot, LayoutMetadata};

    fn sample_layout() -> LayoutDefinition {
        let mut keys = BTreeMap::new();
        keys.insert(
            KeyCode::K,
            KeySlot {
                normal: Some("ক".into()),
                shift: Some("খ".into()),
                ..Default::default()
            },
        );
        keys.insert(
            KeyCode::A,
            KeySlot {
                normal: Some("া".into()),
                shift: Some("অ".into()),
                ..Default::default()
            },
        );
        LayoutDefinition {
            id: "probhat".into(),
            metadata: LayoutMetadata {
                name: "Probhat".into(),
                avro_version: 5,
                ..Default::default()
            },
            keys,
        }
    }

    #[test]
    fn engine_processes_keys_tracks_history_and_resets() {
        let mut engine = LayoutEngine::new(sample_layout(), LayoutStyle::Modern);

        let d1 = engine
            .process_key(KeyCode::K, Modifiers::default())
            .unwrap();
        assert_eq!(
            d1,
            TextEditDelta {
                backspaces: 0,
                insert: "ক".into(),
            }
        );

        let d2 = engine
            .process_key(KeyCode::A, Modifiers::default())
            .unwrap();
        assert_eq!(
            d2,
            TextEditDelta {
                backspaces: 0,
                insert: "া".into(),
            }
        );
        assert_eq!(engine.history(), &['ক', 'া']);

        // Unmapped key returns None so caller passes it through.
        assert_eq!(engine.process_key(KeyCode::Z, Modifiers::default()), None);

        let bs = engine.backspace().unwrap();
        assert_eq!(
            bs,
            TextEditDelta {
                backspaces: 1,
                insert: String::new(),
            }
        );
        assert_eq!(engine.history(), &['ক']);

        engine.reset();
        assert!(engine.history().is_empty());
        assert_eq!(engine.backspace(), None);
    }
}
