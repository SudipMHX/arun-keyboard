//! Tauri 2 host library for অরুণ : ARUN.

pub mod commands;
pub mod state;
pub mod tray;

use anyhow::Context;
pub use state::{
    AppInfo, AppState, TypingStatus, EVENT_CONFIG_UPDATED, EVENT_TYPING_STATUS_CHANGED,
};
use tauri::{Manager, RunEvent};

/// Boots the Tauri 2 desktop runtime, initializes logging, config, tray, and shutdown hooks.
pub fn run() {
    if let Err(err) = arun_core::init_logging(cfg!(debug_assertions)) {
        eprintln!("failed to initialize ARUN logging: {err}");
    }

    let app = tauri::Builder::default()
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .context("failed to resolve app_config_dir")?;
            let config_path = config_dir.join("config.json");

            let learning_db_path = app
                .path()
                .app_data_dir()
                .ok()
                .map(|dir| dir.join("learning.db"));

            let app_state = AppState::initialize(config_path, learning_db_path.as_deref())
                .map_err(anyhow::Error::msg)?;
            let initial_status = app_state.get_typing_status();

            app.manage(app_state);
            tray::setup_tray(app, &initial_status)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::get_config,
            commands::update_config,
            commands::reset_config,
            commands::get_typing_status,
            commands::toggle_typing_language,
            commands::set_input_mode,
        ])
        .build(tauri::generate_context!())
        .expect("error while building অরুণ : ARUN");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            app_handle.state::<AppState>().hook.shutdown();
        }
    });
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use arun_core::{
        ArunConfig, ConfigStore, InputMethodMode, OutputEncoding, TypingLanguage,
        TypingPreviewMode, VoiceState,
    };

    use super::*;

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_test_dir(name: &str) -> PathBuf {
        let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "arun_desktop_test_{name}_{}_{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn app_state_initializes_all_subsystems_cleanly() {
        let dir = temp_test_dir("init");
        let config_path = dir.join("config.json");

        let state = AppState::initialize(config_path, None).unwrap();
        let info = state.app_info();
        assert_eq!(info.name, "ARUN");
        assert_eq!(info.bangla_name, "অরুণ");
        assert_eq!(info.platform, std::env::consts::OS);
        assert!(info.hook_ready);
        assert!(!info.voice_ready);
        let tables = state.learning_table_names().unwrap();
        assert!(tables.contains(&"user_words".to_string()));
        assert!(tables.contains(&"learned_bigrams".to_string()));

        let status = state.get_typing_status();
        assert_eq!(status.language, TypingLanguage::Bangla);
        assert_eq!(status.input_mode, InputMethodMode::Phonetic);
        assert_eq!(status.preview_mode, TypingPreviewMode::ClassicPreview);
        assert_eq!(status.output_encoding, OutputEncoding::Unicode);
        assert_eq!(status.voice_state, VoiceState::Idle);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_update_and_reset_persist_to_temp_dir() {
        let dir = temp_test_dir("config");
        let config_path = dir.join("config.json");
        let state = AppState::initialize(config_path.clone(), None).unwrap();

        let mut custom = state.get_config();
        custom.appearance.color_mode = "dark".into();
        custom.appearance.transparency = 195;
        custom.phonetic.show_preview_window = false;
        custom.prediction.max_suggestions = 3;

        let saved = state.update_config(custom.clone()).unwrap();
        assert_eq!(saved, custom);
        assert!(config_path.exists());

        let reloaded = ConfigStore::load_or_default(&config_path).unwrap();
        assert_eq!(reloaded, custom);
        assert_eq!(
            state.get_typing_status().preview_mode,
            TypingPreviewMode::LiveInline
        );

        let reset = state.reset_config().unwrap();
        assert_eq!(reset, ArunConfig::default());
        assert_eq!(
            ConfigStore::load_or_default(&config_path).unwrap(),
            ArunConfig::default()
        );
        assert_eq!(
            state.get_typing_status().preview_mode,
            TypingPreviewMode::ClassicPreview
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggle_typing_language_and_set_input_mode_update_status_and_hook() {
        let dir = temp_test_dir("toggle");
        let config_path = dir.join("config.json");
        let state = AppState::initialize(config_path, None).unwrap();

        assert_eq!(state.get_typing_status().language, TypingLanguage::Bangla);
        assert!(state.hook.config().intercept_enabled);

        let toggled_to_en = state.toggle_typing_language();
        assert_eq!(toggled_to_en.language, TypingLanguage::English);
        assert!(!state.hook.config().intercept_enabled);

        let toggled_back_to_bn = state.toggle_typing_language();
        assert_eq!(toggled_back_to_bn.language, TypingLanguage::Bangla);
        assert!(state.hook.config().intercept_enabled);

        let fixed = state.set_input_mode(InputMethodMode::FixedLayout {
            id: "probhat".into(),
        });
        assert_eq!(
            fixed.input_mode,
            InputMethodMode::FixedLayout {
                id: "probhat".into()
            }
        );

        let phonetic = state.set_input_mode(InputMethodMode::Phonetic);
        assert_eq!(phonetic.input_mode, InputMethodMode::Phonetic);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_info_and_typing_status_serialize_to_expected_json_fields() {
        let dir = temp_test_dir("json");
        let config_path = dir.join("config.json");
        let state = AppState::initialize(config_path, None).unwrap();

        let info_json = serde_json::to_value(state.app_info()).unwrap();
        assert_eq!(info_json["name"], "ARUN");
        assert_eq!(info_json["bangla_name"], "অরুণ");
        assert!(info_json["version"].is_string());
        assert!(info_json["platform"].is_string());
        assert_eq!(info_json["hook_ready"], true);
        assert_eq!(info_json["voice_ready"], false);

        let status_json = serde_json::to_value(state.get_typing_status()).unwrap();
        assert_eq!(status_json["language"], "Bangla");
        assert_eq!(status_json["input_mode"], "Phonetic");
        assert_eq!(status_json["preview_mode"], "ClassicPreview");
        assert_eq!(status_json["output_encoding"], "Unicode");
        assert_eq!(status_json["voice_state"], "Idle");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
