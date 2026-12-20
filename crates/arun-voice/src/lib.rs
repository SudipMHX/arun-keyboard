//! Voice capture, spoken commands, and pluggable speech-to-text foundation for অরুণ : ARUN.

pub mod commands;
pub mod controller;
pub mod error;
pub mod provider;

pub use commands::{parse_spoken_command, SpokenCommand};
pub use controller::VoiceController;
pub use error::VoiceError;
pub use provider::{SttProvider, SttProviderInfo};

/// Returns the crate identifier.
pub fn crate_name() -> &'static str {
    "arun-voice"
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arun_core::{VoiceConfig, VoiceState};

    use super::*;

    struct MockProvider {
        info: SttProviderInfo,
        available: bool,
    }

    impl SttProvider for MockProvider {
        fn info(&self) -> &SttProviderInfo {
            &self.info
        }

        fn is_available(&self) -> bool {
            self.available
        }
    }

    fn mock_provider(id: &str, available: bool) -> Arc<dyn SttProvider> {
        Arc::new(MockProvider {
            info: SttProviderInfo {
                id: id.into(),
                name: format!("Mock ({id})"),
                is_offline: true,
                supports_bangla: true,
                supports_english: true,
            },
            available,
        })
    }

    #[test]
    fn spoken_commands_normalize_nfc_and_nukta_variants() {
        // NFC precomposed র + ় (U+09DC)
        assert_eq!(parse_spoken_command("দাঁ\u{09DC}ি"), Some("।"));
        // NFD decomposed ড + ় (U+09A1 U+09BC)
        assert_eq!(parse_spoken_command("দাঁ\u{09A1}\u{09BC}ি"), Some("।"));
        assert_eq!(parse_spoken_command("  দাঁড়ি  "), Some("।"));

        assert_eq!(parse_spoken_command("কমা"), Some(","));
        assert_eq!(parse_spoken_command("প্রশ্নবোধক"), Some("?"));
        assert_eq!(parse_spoken_command("নতুন লাইন"), Some("\n"));
        assert_eq!(parse_spoken_command("অজানা"), None);
    }

    #[test]
    fn voice_controller_enforces_config_provider_and_state_transitions() {
        let mut controller = VoiceController::default();
        assert_eq!(controller.state(), VoiceState::Idle);
        assert_eq!(controller.start_listening(), Err(VoiceError::Disabled));

        controller.update_config(VoiceConfig {
            enabled: true,
            provider: "local-whisper".into(),
            ..VoiceConfig::default()
        });
        assert_eq!(
            controller.start_listening(),
            Err(VoiceError::ProviderUnavailable("local-whisper".into()))
        );

        controller
            .register_provider(mock_provider("local-whisper", false))
            .unwrap();
        assert!(!controller.has_available_provider());
        assert_eq!(
            controller.start_listening(),
            Err(VoiceError::ProviderUnavailable("local-whisper".into()))
        );

        controller
            .register_provider(mock_provider("local-whisper", true))
            .unwrap();
        assert!(controller.has_available_provider());
        assert_eq!(
            controller.active_provider_info().unwrap().id,
            "local-whisper"
        );

        assert_eq!(controller.start_listening(), Ok(VoiceState::Listening));
        assert_eq!(
            controller.start_listening(),
            Err(VoiceError::InvalidStateTransition {
                from: VoiceState::Listening,
                to: VoiceState::Listening,
            })
        );

        assert_eq!(controller.stop_listening(), Ok(VoiceState::Idle));
        assert_eq!(
            controller.stop_listening(),
            Err(VoiceError::InvalidStateTransition {
                from: VoiceState::Idle,
                to: VoiceState::Idle,
            })
        );

        assert_eq!(controller.start_listening(), Ok(VoiceState::Listening));
        controller.reset();
        assert_eq!(controller.state(), VoiceState::Idle);
    }
}
