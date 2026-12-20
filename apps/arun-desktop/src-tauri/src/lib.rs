//! Tauri 2 host library for অরুণ : ARUN.

pub mod commands;
pub mod ime_worker;
pub mod state;
pub mod tray;

use anyhow::Context;
pub use state::{
    AppInfo, AppState, CandidatePopupState, HookEnvironmentStatus, TypingStatus,
    EVENT_CANDIDATES_UPDATED, EVENT_CONFIG_UPDATED, EVENT_HOOK_ENVIRONMENT_CHANGED,
    EVENT_TYPING_STATUS_CHANGED,
};
use tauri::{Manager, RunEvent, WindowEvent};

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
            app.state::<AppState>()
                .start_live_hooks(app.handle().clone())
                .map_err(anyhow::Error::msg)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::get_config,
            commands::update_config,
            commands::reset_config,
            commands::get_typing_status,
            commands::toggle_typing_language,
            commands::set_input_mode,
            commands::toggle_output_encoding,
            commands::set_preview_mode,
            commands::get_candidate_state,
            commands::select_candidate,
            commands::commit_candidate,
            commands::dismiss_candidate,
            commands::get_hook_status,
        ])
        .build(tauri::generate_context!())
        .expect("error while building অরুণ : ARUN");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            app_handle.state::<AppState>().shutdown_live_hooks();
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

    #[test]
    fn builtin_fixed_layout_loads_and_processes_modern_and_old_style_bijoy() {
        let dir = temp_test_dir("fixed_layout");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        let status = state.set_input_mode(InputMethodMode::FixedLayout {
            id: "probhat".into(),
        });
        assert_eq!(
            status.input_mode,
            InputMethodMode::FixedLayout {
                id: "probhat".into()
            }
        );

        // Probhat maps 'k' (0x4B) to 'ক'
        let mut ime = state.ime_composition.lock().unwrap();
        let mut phonetic = state.phonetic.lock().unwrap();
        let mut layout = state.layout_engine.lock().unwrap();
        let learning = state.learning_store.lock().unwrap();
        let cfg = state.get_config();

        let key_k = arun_hook::KeyEvent {
            vk_code: 0x4B,
            key_down: true,
            ..Default::default()
        };
        let actions = ime.process_key(&key_k, &mut phonetic, &mut layout, &learning, &status, &cfg);
        assert_eq!(
            actions,
            vec![crate::ime_worker::ImeOutputAction::ApplyDelta(
                arun_core::TextEditDelta {
                    backspaces: 0,
                    insert: "ক".into(),
                }
            )]
        );

        // Type 'i' (0x49) in Probhat ('ি') then switch to BijoyAnsi on next word
        let key_i = arun_hook::KeyEvent {
            vk_code: 0x49,
            key_down: true,
            ..Default::default()
        };
        let actions_i =
            ime.process_key(&key_i, &mut phonetic, &mut layout, &learning, &status, &cfg);
        assert_eq!(
            actions_i,
            vec![crate::ime_worker::ImeOutputAction::ApplyDelta(
                arun_core::TextEditDelta {
                    backspaces: 0,
                    insert: "ি".into(),
                }
            )]
        );

        // Space commits and emits VK_SPACE
        let key_space = arun_hook::KeyEvent {
            vk_code: 0x20,
            key_down: true,
            ..Default::default()
        };
        let actions_space = ime.process_key(
            &key_space,
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &cfg,
        );
        assert_eq!(
            actions_space,
            vec![crate::ime_worker::ImeOutputAction::SendVirtualKey(0x20)]
        );
        drop((ime, phonetic, layout, learning));

        // Now test BijoyAnsi output delta in FixedLayout OldStyle mode
        let mut old_cfg = state.get_config();
        old_cfg.layouts.active_layout_id = "probhat".into();
        old_cfg.layouts.full_old_style = true;
        state.update_config(old_cfg.clone()).unwrap();
        let bijoy_status = state.toggle_output_encoding();
        assert_eq!(bijoy_status.output_encoding, OutputEncoding::BijoyAnsi);

        let mut ime = state.ime_composition.lock().unwrap();
        let mut phonetic = state.phonetic.lock().unwrap();
        let mut layout = state.layout_engine.lock().unwrap();
        let learning = state.learning_store.lock().unwrap();
        let a1 = ime.process_key(
            &key_k,
            &mut phonetic,
            &mut layout,
            &learning,
            &bijoy_status,
            &old_cfg,
        );
        assert_eq!(
            a1,
            vec![crate::ime_worker::ImeOutputAction::ApplyDelta(
                arun_core::TextEditDelta {
                    backspaces: 0,
                    insert: arun_core::unicode_to_bijoy("ক"),
                }
            )]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phonetic_classic_vs_live_inline_candidate_navigation_and_mouse_commit() {
        let dir = temp_test_dir("phonetic_modes");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        let status_classic = state.get_typing_status();
        assert_eq!(
            status_classic.preview_mode,
            TypingPreviewMode::ClassicPreview
        );

        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let cfg = state.get_config();

            // Type 'a', 'm', 'i' -> "আমি"
            for vk in [0x41u32, 0x4D, 0x49] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let actions = ime.process_key(
                    &ev,
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status_classic,
                    &cfg,
                );
                assert!(actions
                    .iter()
                    .any(|a| matches!(a, crate::ime_worker::ImeOutputAction::CandidatesChanged(p) if p.visible)));
            }
            assert_eq!(phonetic.committed_preview(), "আমি");

            // Down cycles candidate selection (to raw fallback or other candidates)
            let down = arun_hook::KeyEvent {
                vk_code: 0x28,
                key_down: true,
                ..Default::default()
            };
            let down_actions = ime.process_key(
                &down,
                &mut phonetic,
                &mut layout,
                &learning,
                &status_classic,
                &cfg,
            );
            assert!(down_actions
                .iter()
                .any(|a| matches!(a, crate::ime_worker::ImeOutputAction::ApplyDelta(_))));

            // MouseCommit closes popup & resets buffer without sending VK_SPACE
            let mouse_actions = ime.process_mouse_commit(
                &mut phonetic,
                &mut layout,
                &learning,
                &status_classic,
                &cfg,
            );
            assert!(phonetic.raw_buffer().is_empty());
            assert_eq!(
                mouse_actions,
                vec![crate::ime_worker::ImeOutputAction::CandidatesChanged(
                    CandidatePopupState {
                        visible: false,
                        raw_input: String::new(),
                        selected_index: 0,
                        candidates: Vec::new(),
                        caret_available: false,
                        target_elevated: false,
                        target_process: None,
                    }
                )]
            );
        }

        // Switch to LiveInline: still emits inline delta, but popup stays hidden (`visible: false`).
        let status_inline = state.set_preview_mode(TypingPreviewMode::LiveInline);
        assert_eq!(status_inline.preview_mode, TypingPreviewMode::LiveInline);
        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let cfg = state.get_config();

            let ev_a = arun_hook::KeyEvent {
                vk_code: 0x41,
                key_down: true,
                ..Default::default()
            };
            let actions = ime.process_key(
                &ev_a,
                &mut phonetic,
                &mut layout,
                &learning,
                &status_inline,
                &cfg,
            );
            assert!(actions.iter().any(|a| matches!(
                a,
                crate::ime_worker::ImeOutputAction::ApplyDelta(d) if d.insert == "আ"
            )));
            assert!(actions.iter().any(|a| matches!(
                a,
                crate::ime_worker::ImeOutputAction::CandidatesChanged(p) if !p.visible && !p.candidates.is_empty()
            )));
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn privacy_suppression_blocks_learning_on_password_field_and_excluded_apps() {
        let dir = temp_test_dir("privacy_hook");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        let mut cfg = state.get_config();
        cfg.prediction.excluded_apps = vec!["keepass.exe".into()];
        state.update_config(cfg.clone()).unwrap();
        let status = state.get_typing_status();

        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();

            ime.is_password_field = true;
            ime.target_process = Some("notepad.exe".into());

            for vk in [0x41u32, 0x4D, 0x49, 0x20] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let _ = ime.process_key(&ev, &mut phonetic, &mut layout, &learning, &status, &cfg);
            }
            assert_eq!(learning.word_frequency("আমি").unwrap(), 0);

            // Now non-password field, but excluded app
            ime.is_password_field = false;
            ime.target_process = Some("KeePass.exe".into());
            for vk in [0x41u32, 0x4D, 0x49, 0x20] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let _ = ime.process_key(&ev, &mut phonetic, &mut layout, &learning, &status, &cfg);
            }
            assert_eq!(learning.word_frequency("আমি").unwrap(), 0);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bijoy_phonetic_delta_and_candidate_commands_work_without_os_hooks() {
        let dir = temp_test_dir("bijoy_phonetic");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        let status = state.toggle_output_encoding();
        assert_eq!(status.output_encoding, OutputEncoding::BijoyAnsi);
        assert!(!state.get_hook_status().hook_installed);

        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let cfg = state.get_config();

            let ev_a = arun_hook::KeyEvent {
                vk_code: 0x41,
                key_down: true,
                ..Default::default()
            };
            let actions =
                ime.process_key(&ev_a, &mut phonetic, &mut layout, &learning, &status, &cfg);
            assert!(actions.iter().any(|a| matches!(
                a,
                crate::ime_worker::ImeOutputAction::ApplyDelta(d)
                    if d.insert == arun_core::unicode_to_bijoy("আ")
            )));
        }

        state.select_candidate(0).unwrap();
        state.commit_candidate().unwrap();
        assert!(!state.get_candidate_state().visible);
        state.dismiss_candidate().unwrap();
        assert!(!state.get_candidate_state().visible);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
