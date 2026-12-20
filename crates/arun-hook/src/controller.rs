//! Lifecycle controller, anti-recursion filter, and shortcut guard for ARUN's hook layer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use crate::error::HookError;
use crate::types::{HookConfig, HookDecision, KeyEvent, ARUN_INJECTED_TAG};

/// Manages the lifecycle and safety invariants of the Windows keyboard/mouse hook.
///
/// # Privacy & Safety Invariants
/// - Never logs keystroke virtual-key codes, scan codes, or typed characters.
/// - Guarantees teardown via [`Drop`] by clearing the atomic running state.
#[derive(Debug)]
pub struct HookController {
    config: RwLock<HookConfig>,
    is_running: Arc<AtomicBool>,
}

impl HookController {
    /// Creates a new [`HookController`] in the stopped state with `config`.
    pub fn new(config: HookConfig) -> Self {
        Self {
            config: RwLock::new(config),
            is_running: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Marks the hook controller active. Returns [`HookError::AlreadyRunning`] if already active.
    pub fn start(&self) -> Result<(), HookError> {
        if self
            .is_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(HookError::AlreadyRunning);
        }

        tracing::info!("hook controller started");
        Ok(())
    }

    /// Stops the hook controller idempotently.
    pub fn shutdown(&self) {
        if self.is_running.swap(false, Ordering::SeqCst) {
            tracing::info!("hook controller stopped");
        }
    }

    /// Returns `true` if the hook controller is currently active.
    pub fn is_running(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }

    /// Returns a shared handle to the atomic running flag for lifecycle observation.
    pub fn running_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.is_running)
    }

    /// Returns a snapshot of the active [`HookConfig`].
    pub fn config(&self) -> HookConfig {
        self.config
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Replaces the active [`HookConfig`].
    pub fn update_config(&self, config: HookConfig) {
        let mut guard = self
            .config
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = config;
        tracing::debug!("hook configuration updated");
    }

    /// Returns `true` when `event` was injected (either `injected == true` or
    /// `extra_info == ARUN_INJECTED_TAG`) and must be passed through to prevent recursion.
    pub fn should_ignore_injected(&self, event: &KeyEvent) -> bool {
        event.injected || event.extra_info == ARUN_INJECTED_TAG
    }

    /// Returns `true` when `event` represents a system or application shortcut chord
    /// (`Win`, `Ctrl`, or left `Alt` without `AltGr`) that must pass through untouched.
    pub fn is_shortcut_chord(&self, event: &KeyEvent) -> bool {
        event.win || ((event.ctrl || event.alt) && !event.alt_gr)
    }

    /// Runs hook preflight safety checks (`intercept_enabled`, anti-recursion, shortcut chords).
    ///
    /// Returns `Some(HookDecision::PassThrough)` if the event must bypass Bangla processing,
    /// or `None` when the event is eligible for engine dispatch.
    pub fn preflight_key(&self, event: &KeyEvent) -> Option<HookDecision> {
        let cfg = self.config();
        if !cfg.intercept_enabled {
            return Some(HookDecision::PassThrough);
        }
        if self.should_ignore_injected(event) || self.is_shortcut_chord(event) {
            return Some(HookDecision::PassThrough);
        }
        None
    }
}

impl Default for HookController {
    fn default() -> Self {
        Self::new(HookConfig::default())
    }
}

impl Drop for HookController {
    fn drop(&mut self) {
        self.shutdown();
    }
}
