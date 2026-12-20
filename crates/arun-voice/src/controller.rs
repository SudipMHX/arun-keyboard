//! Stateful voice typing controller and provider registry.

use std::collections::BTreeMap;
use std::sync::Arc;

use arun_core::{VoiceConfig, VoiceState};

use crate::error::VoiceError;
use crate::provider::{SttProvider, SttProviderDetails, SttProviderInfo};

/// Coordinates voice capture configuration, STT provider selection, and [`VoiceState`] transitions.
pub struct VoiceController {
    config: VoiceConfig,
    state: VoiceState,
    providers: BTreeMap<String, Arc<dyn SttProvider>>,
}

impl std::fmt::Debug for VoiceController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceController")
            .field("config", &self.config)
            .field("state", &self.state)
            .field("provider_ids", &self.providers.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl VoiceController {
    /// Creates a new [`VoiceController`] in [`VoiceState::Idle`] with the given `config`.
    pub fn new(config: VoiceConfig) -> Self {
        Self {
            config,
            state: VoiceState::Idle,
            providers: BTreeMap::new(),
        }
    }

    /// Registers an [`SttProvider`] by its `info().id`, replacing any prior registration with the same ID.
    pub fn register_provider(&mut self, provider: Arc<dyn SttProvider>) -> Result<(), VoiceError> {
        let id = provider.info().id.trim().to_owned();
        if id.is_empty() {
            return Err(VoiceError::InvalidProvider(
                "provider id must not be empty".into(),
            ));
        }
        self.providers.insert(id, provider);
        tracing::debug!("registered STT provider");
        Ok(())
    }

    /// Returns metadata for all registered STT providers.
    pub fn providers(&self) -> Vec<&SttProviderInfo> {
        self.providers.values().map(|p| p.info()).collect()
    }

    /// Returns metadata, availability, and extended details for all registered STT providers.
    pub fn provider_summaries(&self) -> Vec<(&SttProviderInfo, bool, SttProviderDetails)> {
        self.providers
            .values()
            .map(|p| (p.info(), p.is_available(), p.details()))
            .collect()
    }

    /// Returns the registered provider matching `id`, if any.
    pub fn provider(&self, id: &str) -> Option<Arc<dyn SttProvider>> {
        self.providers.get(id).cloned()
    }

    /// Returns the currently configured active provider, if registered.
    pub fn active_provider(&self) -> Option<Arc<dyn SttProvider>> {
        self.providers.get(&self.config.provider).cloned()
    }

    /// Returns metadata for the configured active provider, if registered.
    pub fn active_provider_info(&self) -> Option<&SttProviderInfo> {
        self.providers
            .get(&self.config.provider)
            .map(|provider| provider.info())
    }

    /// Returns `true` if the configured provider is registered and available.
    pub fn has_available_provider(&self) -> bool {
        self.providers
            .get(&self.config.provider)
            .is_some_and(|provider| provider.is_available())
    }

    /// Returns the current [`VoiceState`].
    pub fn state(&self) -> VoiceState {
        self.state
    }

    /// Returns the active [`VoiceConfig`].
    pub fn config(&self) -> &VoiceConfig {
        &self.config
    }

    /// Replaces the active [`VoiceConfig`], resetting active listening if voice is disabled.
    pub fn update_config(&mut self, config: VoiceConfig) {
        self.config = config;
        if !self.config.enabled && self.state != VoiceState::Idle {
            self.reset();
        }
    }

    /// Transitions from [`VoiceState::Idle`] to [`VoiceState::Listening`].
    pub fn start_listening(&mut self) -> Result<VoiceState, VoiceError> {
        if !self.config.enabled {
            return Err(VoiceError::Disabled);
        }

        if self.state != VoiceState::Idle {
            return Err(VoiceError::InvalidStateTransition {
                from: self.state,
                to: VoiceState::Listening,
            });
        }

        let Some(provider) = self.providers.get(&self.config.provider) else {
            return Err(VoiceError::ProviderUnavailable(
                self.config.provider.clone(),
            ));
        };

        if !provider.is_available() {
            return Err(VoiceError::ProviderUnavailable(
                self.config.provider.clone(),
            ));
        }

        self.state = VoiceState::Listening;
        tracing::info!(provider = %self.config.provider, "voice capture started");
        Ok(self.state)
    }

    /// Transitions from [`VoiceState::Listening`] or [`VoiceState::Processing`] to [`VoiceState::Idle`].
    pub fn stop_listening(&mut self) -> Result<VoiceState, VoiceError> {
        match self.state {
            VoiceState::Listening | VoiceState::Processing => {
                self.state = VoiceState::Idle;
                tracing::info!("voice capture stopped");
                Ok(self.state)
            }
            from => Err(VoiceError::InvalidStateTransition {
                from,
                to: VoiceState::Idle,
            }),
        }
    }

    /// Forces the voice controller back into [`VoiceState::Idle`].
    pub fn reset(&mut self) {
        if self.state != VoiceState::Idle {
            self.state = VoiceState::Idle;
            tracing::debug!("voice controller reset to idle");
        }
    }

    /// Updates the tracked [`VoiceState`] (e.g., when transitioning to `Processing` or `Error`).
    pub fn set_state(&mut self, next: VoiceState) {
        self.state = next;
    }
}

impl Default for VoiceController {
    fn default() -> Self {
        Self::new(VoiceConfig::default())
    }
}
