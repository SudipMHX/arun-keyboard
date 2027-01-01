//! UI-independent runtime orchestration, IME worker, voice runtime, services, and paths for অরুণ : ARUN.

pub mod autostart;
pub mod cli;
pub mod events;
pub mod ime_worker;
pub mod paths;
pub mod services;
pub mod state;
pub mod updater;
pub mod voice_runtime;
pub mod web_speech_bridge;

pub use cli::{
    is_portable_mode, parse_launch_flags, resolve_portable_paths, version_banner, LaunchFlags,
};
pub use events::{NoopEventSink, OverlayCommand, RuntimeEvent, RuntimeEventSink, WindowHandles};
pub use paths::{resolve_app_paths, AppPaths, APP_IDENTIFIER};
pub use services::{
    AutoCorrectEntryDto, DiagnosticInfo, LayoutSummary, MisspelledTokenDto, SpellCheckReport,
    ThemePresetPackage,
};
pub use state::{
    AppInfo, AppState, CandidatePopupState, HookEnvironmentStatus, PopupMode, PredictionDbOverview,
    PredictionStats, TypingStatus, EVENT_CANDIDATES_UPDATED, EVENT_CONFIG_UPDATED,
    EVENT_HOOK_ENVIRONMENT_CHANGED, EVENT_TYPING_STATUS_CHANGED,
};
pub use updater::{
    check_for_github_update, download_and_verify_installer, is_allowed_release_download_url,
    is_newer_version, launch_downloaded_installer, parse_semver, parse_sha256_for_file,
    sanitize_installer_filename, AvailableUpdate, UpdateCheckOutcome, UpdateStatus,
    CURRENT_APP_VERSION, GITHUB_RELEASES_URL, GITHUB_REPO_SLUG,
};
pub use voice_runtime::{
    VoicePillState, VoiceProviderSummary, EVENT_VOICE_EVENT, EVENT_VOICE_STATUS_CHANGED,
};

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    use arun_core::{
        ArunConfig, ConfigStore, InputMethodMode, OutputEncoding, TypingLanguage,
        TypingPreviewMode, VoiceState,
    };

    use super::*;

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_test_dir(name: &str) -> PathBuf {
        let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "arun_runtime_test_{name}_{}_{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[derive(Default)]
    struct RecordingEventSink {
        events: Mutex<Vec<RuntimeEvent>>,
        overlays: Mutex<Vec<OverlayCommand>>,
    }

    impl RuntimeEventSink for RecordingEventSink {
        fn emit(&self, event: RuntimeEvent) {
            self.events.lock().unwrap().push(event);
        }

        fn dispatch_overlay(&self, cmd: OverlayCommand) {
            self.overlays.lock().unwrap().push(cmd);
        }
    }

    #[test]
    fn app_state_initializes_all_subsystems_cleanly() {
        let dir = temp_test_dir("init");
        let config_path = dir.join("config.json");

        let state = AppState::initialize(config_path, None).unwrap();
        let info = state.app_info();
        assert_eq!(info.name, "Arun");
        assert_eq!(info.bangla_name, "অরুণ");
        assert_eq!(info.platform, std::env::consts::OS);
        assert!(info.hook_ready);
        // Default provider is `"local-whisper"`, whose readiness reflects whether model/CLI files exist in `%LOCALAPPDATA%\Arun\models\whisper`.
        let expected_voice_ready =
            arun_voice::SttProvider::is_available(&arun_voice::LocalWhisperProvider::default());
        assert_eq!(info.voice_ready, expected_voice_ready);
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
        assert_eq!(info_json["name"], "Arun");
        assert_eq!(info_json["bangla_name"], "অরুণ");
        assert!(info_json["version"].is_string());
        assert!(info_json["platform"].is_string());
        assert_eq!(info_json["hook_ready"], true);
        assert!(info_json["voice_ready"].is_boolean());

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
        let mut predictor = state.predictor.lock().unwrap();
        let cfg = state.get_config();

        let key_k = arun_hook::KeyEvent {
            vk_code: 0x4B,
            key_down: true,
            ..Default::default()
        };
        let actions = ime.process_key(
            &key_k,
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &cfg,
            &mut predictor,
        );
        assert_eq!(
            actions,
            vec![ime_worker::ImeOutputAction::ApplyDelta(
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
        let actions_i = ime.process_key(
            &key_i,
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &cfg,
            &mut predictor,
        );
        assert_eq!(
            actions_i,
            vec![ime_worker::ImeOutputAction::ApplyDelta(
                arun_core::TextEditDelta {
                    backspaces: 0,
                    insert: "ি".into(),
                }
            )]
        );

        // Space commits, emits VK_SPACE, and enters Prediction mode with post-commit suggestions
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
            &mut predictor,
        );
        assert_eq!(actions_space.len(), 2);
        assert_eq!(
            actions_space[0],
            ime_worker::ImeOutputAction::SendVirtualKey(0x20)
        );
        assert!(matches!(
            &actions_space[1],
            ime_worker::ImeOutputAction::CandidatesChanged(popup)
                if popup.visible
                    && popup.popup_mode == PopupMode::Prediction
                    && !popup.predictions.is_empty()
                    && popup.predictions.len() <= 5
        ));
        drop((ime, phonetic, layout, learning, predictor));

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
        let mut predictor = state.predictor.lock().unwrap();
        let a1 = ime.process_key(
            &key_k,
            &mut phonetic,
            &mut layout,
            &learning,
            &bijoy_status,
            &old_cfg,
            &mut predictor,
        );
        assert_eq!(a1.len(), 2);
        assert_eq!(
            a1[0],
            ime_worker::ImeOutputAction::ApplyDelta(arun_core::TextEditDelta {
                backspaces: 0,
                insert: arun_core::unicode_to_bijoy("ক"),
            })
        );
        assert!(matches!(
            &a1[1],
            ime_worker::ImeOutputAction::CandidatesChanged(popup)
                if !popup.visible && popup.popup_mode == PopupMode::Composition
        ));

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
            let mut predictor = state.predictor.lock().unwrap();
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
                    &mut predictor,
                );
                assert!(actions.iter().any(|a| matches!(
                    a,
                    ime_worker::ImeOutputAction::CandidatesChanged(p) if p.visible
                )));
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
                &mut predictor,
            );
            assert!(down_actions
                .iter()
                .any(|a| matches!(a, ime_worker::ImeOutputAction::ApplyDelta(_))));

            // MouseCommit closes popup & resets buffer without sending VK_SPACE
            let mouse_actions = ime.process_mouse_commit(
                &mut phonetic,
                &mut layout,
                &learning,
                &status_classic,
                &cfg,
                &mut predictor,
            );
            assert!(phonetic.raw_buffer().is_empty());
            assert_eq!(
                mouse_actions,
                vec![ime_worker::ImeOutputAction::CandidatesChanged(
                    CandidatePopupState {
                        visible: false,
                        raw_input: String::new(),
                        selected_index: 0,
                        candidates: Vec::new(),
                        popup_mode: PopupMode::Composition,
                        predictions: Vec::new(),
                        context_word: None,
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
            let mut predictor = state.predictor.lock().unwrap();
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
                &mut predictor,
            );
            assert!(actions.iter().any(|a| matches!(
                a,
                ime_worker::ImeOutputAction::ApplyDelta(d) if d.insert == "আ"
            )));
            assert!(actions.iter().any(|a| matches!(
                a,
                ime_worker::ImeOutputAction::CandidatesChanged(p)
                    if !p.visible && !p.candidates.is_empty()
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
            let mut predictor = state.predictor.lock().unwrap();

            ime.is_password_field = true;
            ime.target_process = Some("notepad.exe".into());

            for vk in [0x41u32, 0x4D, 0x49, 0x20] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let _ = ime.process_key(
                    &ev,
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &cfg,
                    &mut predictor,
                );
            }
            assert_eq!(learning.word_frequency("আমি").unwrap(), 0);
            assert!(ime.predictions.is_empty());

            // Now non-password field, but excluded app
            ime.is_password_field = false;
            ime.target_process = Some("KeePass.exe".into());
            for vk in [0x41u32, 0x4D, 0x49, 0x20] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let _ = ime.process_key(
                    &ev,
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &cfg,
                    &mut predictor,
                );
            }
            assert_eq!(learning.word_frequency("আমি").unwrap(), 0);
            assert!(ime.predictions.is_empty());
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
            let mut predictor = state.predictor.lock().unwrap();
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
                &status,
                &cfg,
                &mut predictor,
            );
            assert!(actions.iter().any(|a| matches!(
                a,
                ime_worker::ImeOutputAction::ApplyDelta(d)
                    if d.insert == arun_core::unicode_to_bijoy("আ")
            )));
        }

        state.select_candidate(0).unwrap();
        state.commit_candidate().unwrap();
        let after_commit = state.get_candidate_state();
        assert_eq!(after_commit.popup_mode, PopupMode::Prediction);
        assert!(after_commit.visible);
        state.dismiss_candidate().unwrap();
        assert!(!state.get_candidate_state().visible);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase4_post_commit_prediction_navigation_selection_and_chaining() {
        let dir = temp_test_dir("pred_flow");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();
        let status = state.get_typing_status();
        let cfg = state.get_config();

        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let mut predictor = state.predictor.lock().unwrap();

            // Type "amar" -> "আমার"
            for vk in [0x41u32, 0x4D, 0x41, 0x52] {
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
                    &status,
                    &cfg,
                    &mut predictor,
                );
                assert!(actions.iter().any(|a| matches!(
                    a,
                    ime_worker::ImeOutputAction::CandidatesChanged(p)
                        if p.popup_mode == PopupMode::Composition && !p.predictions.is_empty()
                )));
            }

            // Space commits "আমার" and presents up to 5 next-word predictions
            let space = arun_hook::KeyEvent {
                vk_code: 0x20,
                key_down: true,
                ..Default::default()
            };
            let space_actions = ime.process_key(
                &space,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert!(space_actions.iter().any(|a| matches!(
                a,
                ime_worker::ImeOutputAction::CandidatesChanged(p)
                    if p.visible
                        && p.popup_mode == PopupMode::Prediction
                        && !p.predictions.is_empty()
                        && p.predictions.len() <= 5
                        && p.context_word.as_deref() == Some("আমার")
            )));

            let initial_len = ime.predictions.len();
            assert!(initial_len >= 2);

            // Down cycles forward, Up cycles backward, Right/Left cycle too
            let down = arun_hook::KeyEvent {
                vk_code: 0x28,
                key_down: true,
                ..Default::default()
            };
            let _ = ime.process_key(
                &down,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert_eq!(ime.prediction_selected_index, 1);

            let up = arun_hook::KeyEvent {
                vk_code: 0x26,
                key_down: true,
                ..Default::default()
            };
            let _ = ime.process_key(
                &up,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert_eq!(ime.prediction_selected_index, 0);

            let left = arun_hook::KeyEvent {
                vk_code: 0x25,
                key_down: true,
                ..Default::default()
            };
            let _ = ime.process_key(
                &left,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert_eq!(ime.prediction_selected_index, initial_len - 1);

            let right = arun_hook::KeyEvent {
                vk_code: 0x27,
                key_down: true,
                ..Default::default()
            };
            let _ = ime.process_key(
                &right,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert_eq!(ime.prediction_selected_index, 0);

            // Shift+Tab cycles backward, Tab commits selected prediction (+ space) and chains!
            let shift_tab = arun_hook::KeyEvent {
                vk_code: 0x09,
                shift: true,
                key_down: true,
                ..Default::default()
            };
            let _ = ime.process_key(
                &shift_tab,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert_eq!(ime.prediction_selected_index, initial_len - 1);

            let tab = arun_hook::KeyEvent {
                vk_code: 0x09,
                key_down: true,
                ..Default::default()
            };
            let expected_word = ime.predictions[ime.prediction_selected_index].text.clone();
            let tab_actions = ime.process_key(
                &tab,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert!(tab_actions.iter().any(|a| matches!(
                a,
                ime_worker::ImeOutputAction::ApplyDelta(d)
                    if d.backspaces == 0 && d.insert == format!("{expected_word} ")
            )));
            // Chained prediction refreshed for newly committed word!
            assert_eq!(ime.prev1_word.as_deref(), Some(expected_word.as_str()));
            assert_eq!(ime.popup_mode, PopupMode::Prediction);
            assert!(!ime.predictions.is_empty());

            // Digit '1' commits first chained prediction (+ space)
            let first_chained = ime.predictions[0].text.clone();
            let key_1 = arun_hook::KeyEvent {
                vk_code: 0x31,
                key_down: true,
                ..Default::default()
            };
            let d1_actions = ime.process_key(
                &key_1,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert!(d1_actions.iter().any(|a| matches!(
                a,
                ime_worker::ImeOutputAction::ApplyDelta(d)
                    if d.insert == format!("{first_chained} ")
            )));
        }

        // Mouse selection via AppState::select_prediction works and updates candidate_state
        state.select_prediction(0).unwrap();
        let popup_after_mouse = state.get_candidate_state();
        assert_eq!(popup_after_mouse.popup_mode, PopupMode::Prediction);
        assert!(popup_after_mouse.visible);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase4_dismissal_focus_reset_sentence_boundary_and_bijoy_prediction() {
        let dir = temp_test_dir("pred_dismiss");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        let status_bijoy = state.toggle_output_encoding();
        assert_eq!(status_bijoy.output_encoding, OutputEncoding::BijoyAnsi);
        let cfg = state.get_config();

        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let mut predictor = state.predictor.lock().unwrap();

            // Type "amar" + Enter -> commits and shows predictions
            for vk in [0x41u32, 0x4D, 0x41, 0x52, 0x0D] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let _ = ime.process_key(
                    &ev,
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status_bijoy,
                    &cfg,
                    &mut predictor,
                );
            }
            assert_eq!(ime.popup_mode, PopupMode::Prediction);
            let first_unicode = ime.predictions[0].text.clone();

            // Enter in Prediction mode emits BijoyAnsi encoded prediction + trailing space
            let enter = arun_hook::KeyEvent {
                vk_code: 0x0D,
                key_down: true,
                ..Default::default()
            };
            let enter_actions = ime.process_key(
                &enter,
                &mut phonetic,
                &mut layout,
                &learning,
                &status_bijoy,
                &cfg,
                &mut predictor,
            );
            assert!(enter_actions.iter().any(|a| matches!(
                a,
                ime_worker::ImeOutputAction::ApplyDelta(d)
                    if d.insert == format!("{} ", arun_core::unicode_to_bijoy(&first_unicode))
            )));

            // Escape dismisses predictions
            let esc = arun_hook::KeyEvent {
                vk_code: 0x1B,
                key_down: true,
                ..Default::default()
            };
            let esc_actions = ime.process_key(
                &esc,
                &mut phonetic,
                &mut layout,
                &learning,
                &status_bijoy,
                &cfg,
                &mut predictor,
            );
            assert!(ime.predictions.is_empty());
            assert_eq!(ime.popup_mode, PopupMode::Composition);
            assert!(esc_actions.iter().any(|a| matches!(
                a,
                ime_worker::ImeOutputAction::CandidatesChanged(p) if !p.visible
            )));

            // Re-trigger prediction then test Backspace / Space dismissal
            for vk in [0x41u32, 0x4D, 0x41, 0x52, 0x20] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let _ = ime.process_key(
                    &ev,
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status_bijoy,
                    &cfg,
                    &mut predictor,
                );
            }
            assert_eq!(ime.popup_mode, PopupMode::Prediction);
            let back = arun_hook::KeyEvent {
                vk_code: 0x08,
                key_down: true,
                ..Default::default()
            };
            let back_actions = ime.process_key(
                &back,
                &mut phonetic,
                &mut layout,
                &learning,
                &status_bijoy,
                &cfg,
                &mut predictor,
            );
            assert_eq!(
                back_actions[0],
                ime_worker::ImeOutputAction::SendVirtualKey(0x08)
            );
            assert!(ime.predictions.is_empty());

            // FocusChanged resets prev1_word and prev2_word
            assert!(ime.prev1_word.is_some());
            let _ = ime.process_focus_changed(
                &mut phonetic,
                &mut layout,
                &learning,
                &status_bijoy,
                &cfg,
                &mut predictor,
            );
            assert!(ime.prev1_word.is_none());
            assert!(ime.prev2_word.is_none());

            // Sentence-ending punctuation ('।' via '.') clears prev1_word and prev2_word
            for vk in [0x41u32, 0x4D, 0x41, 0x52, 0xBE, 0x20] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let _ = ime.process_key(
                    &ev,
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status_bijoy,
                    &cfg,
                    &mut predictor,
                );
            }
            assert!(ime.prev1_word.is_none());
            assert!(ime.prev2_word.is_none());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase4_learning_paused_clear_history_and_stats_persistence() {
        let dir = temp_test_dir("pred_stats");
        let config_path = dir.join("config.json");
        let db_path = dir.join("learning.db");
        let state = AppState::initialize(config_path.clone(), Some(&db_path)).unwrap();
        let status = state.get_typing_status();

        // Commit "আমি" while learning is active
        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let mut predictor = state.predictor.lock().unwrap();
            let cfg = state.get_config();

            for vk in [0x41u32, 0x4D, 0x49, 0x20] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let _ = ime.process_key(
                    &ev,
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &cfg,
                    &mut predictor,
                );
            }
            assert_eq!(learning.word_frequency("আমি").unwrap(), 1);
        }

        let stats_before = state.get_prediction_stats().unwrap();
        assert_eq!(stats_before.word_count, 1);
        assert!(stats_before.memory_bytes > 0);
        assert!(!stats_before.learning_paused);

        // Pause learning: new commits are NOT recorded, but read-only predictions still appear!
        let paused_cfg = state.set_learning_paused(true).unwrap();
        assert!(paused_cfg.prediction.learning_paused);
        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let mut predictor = state.predictor.lock().unwrap();

            for vk in [0x41u32, 0x4D, 0x41, 0x52, 0x20] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                let _ = ime.process_key(
                    &ev,
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &paused_cfg,
                    &mut predictor,
                );
            }
            assert_eq!(learning.word_frequency("আমার").unwrap(), 0);
            assert_eq!(ime.popup_mode, PopupMode::Prediction);
            assert!(!ime.predictions.is_empty());
        }

        // Clear learned history wipes SQLite and resets predictor
        let cleared_stats = state.clear_learned_history().unwrap();
        assert_eq!(cleared_stats.word_count, 0);
        assert_eq!(cleared_stats.bigram_count, 0);
        assert_eq!(cleared_stats.trigram_count, 0);
        assert!(cleared_stats.learning_paused);

        // Resume learning, record a custom word, and verify AppState::initialize reloads it from SQLite
        let _ = state.set_learning_paused(false).unwrap();
        {
            let learning = state.learning_store.lock().unwrap();
            learning.record_word("অরুণপ্রেডিক্ট", 42).unwrap();
        }
        drop(state);

        let reloaded = AppState::initialize(config_path, Some(&db_path)).unwrap();
        assert!(reloaded
            .predictor
            .lock()
            .unwrap()
            .contains_word("অরুণপ্রেডিক্ট"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase5_voice_state_commands_and_provider_registry() {
        let dir = temp_test_dir("voice_state");
        let state = Arc::new(AppState::initialize(dir.join("config.json"), None).unwrap());

        let providers = voice_runtime::list_voice_providers(&state);
        assert_eq!(providers.len(), 4);
        assert!(providers
            .iter()
            .any(|p| p.id == "web-speech" && p.available && !p.requires_audio_capture));
        assert!(providers
            .iter()
            .any(|p| p.id == "local-whisper" && p.is_offline && p.requires_audio_capture));
        assert!(providers
            .iter()
            .any(|p| p.id == "sherpa-onnx" && p.is_offline && p.requires_audio_capture));
        assert!(providers
            .iter()
            .any(|p| p.id == "cloud-whisper" && !p.is_offline && p.requires_audio_capture));

        // Disabled by default -> start_voice_typing returns error
        let err = voice_runtime::start_voice_typing(&state).unwrap_err();
        assert!(err.contains("disabled"));

        // Enable voice with web-speech -> start/toggle/error/dismiss transitions cleanly
        let mut cfg = state.get_config();
        cfg.voice.enabled = true;
        cfg.voice.provider = "web-speech".into();
        state.update_config(cfg).unwrap();

        let started = voice_runtime::start_voice_typing(&state).unwrap();
        assert_eq!(started.state, VoiceState::Listening);
        assert!(started.visible);
        assert_eq!(state.get_typing_status().voice_state, VoiceState::Listening);

        let toggled_off = voice_runtime::toggle_voice_typing(&state).unwrap();
        assert_eq!(toggled_off.state, VoiceState::Idle);
        assert!(!toggled_off.visible);
        assert_eq!(state.get_typing_status().voice_state, VoiceState::Idle);

        let toggled_on = voice_runtime::toggle_voice_typing(&state).unwrap();
        assert_eq!(toggled_on.state, VoiceState::Listening);

        let errored = voice_runtime::report_voice_error(&state, "network error".into());
        assert_eq!(errored.state, VoiceState::Error);
        assert!(errored.visible);
        assert_eq!(errored.error_message.as_deref(), Some("network error"));

        let dismissed = voice_runtime::dismiss_voice_error(&state);
        assert_eq!(dismissed.state, VoiceState::Idle);
        assert!(!dismissed.visible);
        assert!(dismissed.error_message.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase5_web_speech_transcript_spoken_punctuation_password_guard_and_bijoy() {
        let dir = temp_test_dir("voice_inject");
        let state = Arc::new(AppState::initialize(dir.join("config.json"), None).unwrap());

        let mut cfg = state.get_config();
        cfg.voice.enabled = true;
        cfg.voice.provider = "web-speech".into();
        cfg.voice.spoken_punctuation = true;
        state.update_config(cfg.clone()).unwrap();

        voice_runtime::start_voice_typing(&state).unwrap();

        // Interim transcript updates pill interim_text without committing
        let interim =
            voice_runtime::submit_voice_transcript(&state, "আমি বাংলায়".into(), false).unwrap();
        assert_eq!(interim.interim_text, "আমি বাংলায়");

        // Active keyboard composition gets committed cleanly before voice injection
        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let mut predictor = state.predictor.lock().unwrap();
            let status = state.get_typing_status();
            let ev = arun_hook::KeyEvent {
                vk_code: 0x41, // 'a' -> 'আ'
                key_down: true,
                ..Default::default()
            };
            let _ = ime.process_key(
                &ev,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert!(!phonetic.raw_buffer().is_empty());
        }

        // Finalized transcript applies spoken punctuation and records Bangla words
        let outcome =
            voice_runtime::process_final_voice_transcript(&state, "আমি ভাত খাই দাঁ\u{09A1}\u{09BC}ি")
                .unwrap();
        assert_eq!(outcome.punctuated_unicode, "আমি ভাত খাই।");
        assert_eq!(outcome.encoded_output, "আমি ভাত খাই।");
        assert_eq!(outcome.delta.backspaces, 0);
        assert_eq!(outcome.delta.insert, "আমি ভাত খাই।");
        assert!(state.phonetic.lock().unwrap().raw_buffer().is_empty());
        assert_eq!(
            state
                .learning_store
                .lock()
                .unwrap()
                .word_frequency("ভাত")
                .unwrap(),
            1
        );

        // BijoyAnsi encoding converts voice output to Bijoy ANSI
        let bijoy_status = state.toggle_output_encoding();
        assert_eq!(bijoy_status.output_encoding, OutputEncoding::BijoyAnsi);
        let bijoy_outcome =
            voice_runtime::process_final_voice_transcript(&state, "বাংলা কমা অরুণ দাঁড়ি").unwrap();
        assert_eq!(bijoy_outcome.punctuated_unicode, "বাংলা, অরুণ।");
        assert_eq!(
            bijoy_outcome.encoded_output,
            arun_core::unicode_to_bijoy("বাংলা, অরুণ।")
        );

        // Password field blocks voice injection completely
        {
            let mut ime = state.ime_composition.lock().unwrap();
            ime.is_password_field = true;
        }
        let blocked = voice_runtime::submit_voice_transcript(&state, "গোপন পাসওয়ার্ড".into(), true);
        assert!(blocked.is_err());
        assert_eq!(state.voice_runtime.get_status().state, VoiceState::Error);
        assert_eq!(
            state
                .learning_store
                .lock()
                .unwrap()
                .word_frequency("গোপন")
                .unwrap(),
            0
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase5_runtime_api_key_is_never_persisted_to_config_json() {
        let dir = temp_test_dir("voice_apikey");
        let config_path = dir.join("config.json");
        let state = AppState::initialize(config_path.clone(), None).unwrap();

        let secret = "sk-test-never-persist-12345";
        let pill = state.voice_runtime.set_api_key(Some(secret.into()));
        assert!(pill.has_api_key);
        assert_eq!(state.voice_runtime.api_key().as_deref(), Some(secret));

        let mut cfg = state.get_config();
        cfg.voice.enabled = true;
        cfg.voice.provider = "cloud-whisper".into();
        cfg.voice.cloud_endpoint = "https://api.openai.com/v1/audio/transcriptions".into();
        state.update_config(cfg).unwrap();

        let disk_json = std::fs::read_to_string(&config_path).unwrap();
        assert!(!disk_json.contains(secret));

        // Clearing key clears RAM state
        let cleared = state.voice_runtime.set_api_key(Some("   ".into()));
        assert!(!cleared.has_api_key);
        assert!(state.voice_runtime.api_key().is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase5_push_to_talk_vs_toggle_hotkey_logic() {
        use voice_runtime::{decide_voice_hotkey, VoiceHotkeyDecision};

        // Push-to-Talk: key_down starts, key-repeat while Listening is NoOp, key_up stops & flushes
        assert_eq!(
            decide_voice_hotkey(true, true, VoiceState::Idle),
            VoiceHotkeyDecision::Start
        );
        assert_eq!(
            decide_voice_hotkey(true, true, VoiceState::Error),
            VoiceHotkeyDecision::Start
        );
        assert_eq!(
            decide_voice_hotkey(true, true, VoiceState::Listening),
            VoiceHotkeyDecision::NoOp
        );
        assert_eq!(
            decide_voice_hotkey(true, true, VoiceState::Processing),
            VoiceHotkeyDecision::NoOp
        );
        assert_eq!(
            decide_voice_hotkey(true, false, VoiceState::Listening),
            VoiceHotkeyDecision::StopAndFlush
        );
        assert_eq!(
            decide_voice_hotkey(true, false, VoiceState::Processing),
            VoiceHotkeyDecision::StopAndFlush
        );
        assert_eq!(
            decide_voice_hotkey(true, false, VoiceState::Idle),
            VoiceHotkeyDecision::NoOp
        );

        // Toggle: key_down alternates Start / StopAndFlush; key_up is always NoOp
        assert_eq!(
            decide_voice_hotkey(false, true, VoiceState::Idle),
            VoiceHotkeyDecision::Start
        );
        assert_eq!(
            decide_voice_hotkey(false, true, VoiceState::Listening),
            VoiceHotkeyDecision::StopAndFlush
        );
        assert_eq!(
            decide_voice_hotkey(false, false, VoiceState::Listening),
            VoiceHotkeyDecision::NoOp
        );
        assert_eq!(
            decide_voice_hotkey(false, false, VoiceState::Idle),
            VoiceHotkeyDecision::NoOp
        );
    }

    #[test]
    fn phase6_layouts_listing_definition_and_secure_avrolayout_import() {
        let dir = temp_test_dir("phase6_layouts");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        let layouts = services::list_layouts(&state);
        assert_eq!(layouts.len(), 6);
        assert!(layouts[0].is_phonetic);
        assert_eq!(layouts[0].id, "avrophonetic");
        for id in [
            "probhat",
            "national",
            "munir_optima",
            "avro_easy",
            "bornona",
        ] {
            assert!(
                layouts
                    .iter()
                    .any(|l| l.id == id && l.is_builtin && !l.is_phonetic),
                "missing builtin layout {id}"
            );
        }

        let probhat = services::get_layout_definition(&state, "probhat").unwrap();
        assert_eq!(probhat.id, "probhat");
        assert!(!probhat.keys.is_empty());

        // Reject path traversal & XXE DTD payloads BEFORE writing anything
        let traversal = services::import_avrolayout_xml(
            &state,
            "../evil.avrolayout",
            "<Layout><AvroKeyboardVersion>5</AvroKeyboardVersion><LayoutName>Evil</LayoutName><KeyData></KeyData></Layout>",
        );
        assert!(traversal.is_err());

        let xxe_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE Layout [ <!ENTITY xxe SYSTEM "file:///etc/passwd"> ]>
<Layout><AvroKeyboardVersion>5</AvroKeyboardVersion><LayoutName>&xxe;</LayoutName><KeyData></KeyData></Layout>"#;
        let xxe_res = services::import_avrolayout_xml(&state, "xxe_test.avrolayout", xxe_xml);
        assert!(xxe_res.is_err());
        assert!(!state.layouts_dir.join("xxe_test.avrolayout").exists());

        // Reject overwriting built-in layout
        let builtin_collision = services::import_avrolayout_xml(
            &state,
            "probhat.avrolayout",
            "<Layout><AvroKeyboardVersion>5</AvroKeyboardVersion><LayoutName>Fake</LayoutName><KeyData></KeyData></Layout>",
        );
        assert!(builtin_collision.is_err());

        // Valid custom layout import persists and loads into list_layouts + build_layout_engine
        let custom_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<Layout>
  <AvroKeyboardVersion>5</AvroKeyboardVersion>
  <LayoutName><![CDATA[My Custom Bangla]]></LayoutName>
  <LayoutVersion><![CDATA[1.2]]></LayoutVersion>
  <DeveloperName><![CDATA[ARUN Tester]]></DeveloperName>
  <DeveloperComment><![CDATA[Phase 6 custom layout]]></DeveloperComment>
  <KeyData>
    <Key_K_Normal><![CDATA[ক]]></Key_K_Normal>
  </KeyData>
</Layout>"#;
        let imported =
            services::import_avrolayout_xml(&state, "My Custom!.avrolayout", custom_xml).unwrap();
        assert_eq!(imported.id, "my_custom");
        assert_eq!(imported.name, "My Custom Bangla");
        assert!(!imported.is_builtin);
        assert!(!imported.is_phonetic);
        assert!(state.layouts_dir.join("my_custom.avrolayout").is_file());

        let updated_layouts = services::list_layouts(&state);
        assert_eq!(updated_layouts.len(), 7);
        assert!(updated_layouts
            .iter()
            .any(|l| l.id == "my_custom" && !l.is_builtin));

        let loaded_custom = services::get_layout_definition(&state, "my_custom").unwrap();
        assert_eq!(loaded_custom.metadata.name, "My Custom Bangla");

        let status = state.set_input_mode(InputMethodMode::FixedLayout {
            id: "my_custom".into(),
        });
        assert_eq!(
            status.input_mode,
            InputMethodMode::FixedLayout {
                id: "my_custom".into()
            }
        );
        let mapped = state
            .layout_engine
            .lock()
            .unwrap()
            .process_key(arun_layouts::KeyCode::K, arun_layouts::Modifiers::default());
        assert_eq!(
            mapped,
            Some(arun_core::TextEditDelta {
                backspaces: 0,
                insert: "ক".into(),
            })
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase6_phonetic_preview_is_non_mutating_and_validate_hotkey_canonicalizes() {
        let dir = temp_test_dir("phase6_preview_hotkey");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        // Start active composition in live session to verify preview_phonetic never mutates it
        {
            let mut phonetic = state.phonetic.lock().unwrap();
            phonetic.push_char('k').unwrap();
            assert_eq!(phonetic.raw_buffer(), "k");
        }

        let candidates = services::preview_phonetic(&state, "amar");
        assert!(!candidates.is_empty());
        assert!(candidates.iter().any(|c| c.text == "আমার"));
        assert!(services::preview_phonetic(&state, "").is_empty());

        // Live composition buffer remained untouched
        assert_eq!(state.phonetic.lock().unwrap().raw_buffer(), "k");

        assert_eq!(
            services::validate_hotkey(" ctrl + shift + k ").unwrap(),
            "Ctrl+Shift+K"
        );
        assert_eq!(services::validate_hotkey("f12").unwrap(), "F12");
        assert_eq!(services::validate_hotkey("shift+f12").unwrap(), "Shift+F12");
        assert!(services::validate_hotkey("").is_err());
        assert!(services::validate_hotkey("Ctrl+").is_err());
        assert!(services::validate_hotkey("Ctrl+InvalidKey").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase6_autocorrect_and_personal_dictionary_persist_and_sync() {
        let dir = temp_test_dir("phase6_dicts");
        let config_path = dir.join("config.json");
        let db_path = dir.join("data").join("learning.db");
        let state = AppState::initialize(config_path.clone(), Some(&db_path)).unwrap();

        // AutoCorrect bundled autodict.dct loaded if workspace asset exists; upsert custom entry
        services::upsert_autocorrect_entry(&state, "aruntest", "arun").unwrap();
        let search_hits = services::search_autocorrect(&state, "aruntest", 10);
        assert!(search_hits
            .iter()
            .any(|e| e.key == "aruntest" && e.replacement == "arun"));
        assert!(state.autocorrect_custom_path.is_file());

        // Reject invalid autocorrect key with whitespace
        assert!(services::upsert_autocorrect_entry(&state, "bad key", "ok").is_err());

        // Personal dictionary add/remove persists to data_dir/personal_dict.txt and syncs
        let inserted = services::add_personal_word(&state, "অরুণবাংলা").unwrap();
        assert!(inserted);
        assert!(!services::add_personal_word(&state, "অরুণবাংলা").unwrap());
        assert_eq!(
            services::list_personal_words(&state),
            vec!["অরুণবাংলা".to_string()]
        );
        assert!(state.predictor.lock().unwrap().contains_word("অরুণবাংলা"));
        assert!(state.custom_spell_dict.lock().unwrap().contains("অরুণবাংলা"));
        assert!(dir.join("data").join("personal_dict.txt").is_file());

        // Reload AppState from disk to verify persistence of custom autocorrect & personal dict
        drop(state);
        let reloaded = AppState::initialize(config_path, Some(&db_path)).unwrap();
        assert!(services::search_autocorrect(&reloaded, "aruntest", 10)
            .iter()
            .any(|e| e.key == "aruntest"));
        assert_eq!(
            services::list_personal_words(&reloaded),
            vec!["অরুণবাংলা".to_string()]
        );
        assert!(reloaded.predictor.lock().unwrap().contains_word("অরুণবাংলা"));
        assert!(reloaded
            .custom_spell_dict
            .lock()
            .unwrap()
            .contains("অরুণবাংলা"));

        // Remove entries and verify cleanup
        assert!(services::remove_autocorrect_entry(&reloaded, "aruntest").unwrap());
        assert!(!services::remove_autocorrect_entry(&reloaded, "aruntest").unwrap());
        assert!(services::remove_personal_word(&reloaded, "অরুণবাংলা").unwrap());
        assert!(services::list_personal_words(&reloaded).is_empty());
        assert!(!reloaded
            .custom_spell_dict
            .lock()
            .unwrap()
            .contains("অরুণবাংলা"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase6_tools_bijoy_conversion_and_spell_check_work() {
        let dir = temp_test_dir("phase6_tools");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        let bijoy = services::convert_unicode_to_bijoy("বাংলা");
        assert!(!bijoy.is_empty());
        assert_eq!(services::convert_bijoy_to_unicode(&bijoy), "বাংলা");

        let sample_dict =
            std::sync::Arc::new(arun_predict::WordDictionary::from_words_and_suffixes(
                &["আমি", "বাংলা", "ভালোবাসি"],
                &[("er", "ের")],
            ));
        state.set_word_dictionary(sample_dict);

        // Add custom word via personal dictionary and verify spell checker respects it
        services::add_personal_word(&state, "অরুণকি").unwrap();

        let report = services::check_spelling(&state, "আমি বাংলা ভালোবাসি ভূল অরুণকি।").unwrap();
        assert_eq!(report.total_tokens, 5);
        assert_eq!(report.misspelled.len(), 1);
        assert_eq!(report.misspelled[0].word, "ভূল");
        assert_eq!(report.misspelled[0].start_char, 19);
        assert_eq!(report.misspelled[0].end_char, 22);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase6_osk_injection_tray_labels_and_diagnostic_info() {
        let dir = temp_test_dir("phase6_osk_diag");
        let db_path = dir.join("data").join("learning.db");
        let state = AppState::initialize(dir.join("config.json"), Some(&db_path)).unwrap();

        // Tray tooltip & active status label reflect active language
        let status_bn = state.get_typing_status();
        assert_eq!(services::format_tray_tooltip(&status_bn), "Arun — বাংলা Mode");
        assert_eq!(
            services::format_tray_status_label(&status_bn),
            "● বাংলা Active"
        );

        let status_en = state.toggle_typing_language();
        assert_eq!(
            services::format_tray_tooltip(&status_en),
            "Arun — English Mode"
        );
        assert_eq!(
            services::format_tray_status_label(&status_en),
            "● English Active"
        );
        let _ = state.toggle_typing_language();

        // OSK injection commits active phonetic composition and encodes Unicode / Bijoy
        {
            let mut ime = state.ime_composition.lock().unwrap();
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let mut predictor = state.predictor.lock().unwrap();
            let status = state.get_typing_status();
            let cfg = state.get_config();
            let ev = arun_hook::KeyEvent {
                vk_code: 0x4B, // 'k' -> 'ক'
                key_down: true,
                ..Default::default()
            };
            let _ = ime.process_key(
                &ev,
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &cfg,
                &mut predictor,
            );
            assert!(!phonetic.raw_buffer().is_empty());
        }

        let delta_unicode = services::process_osk_inject_text(&state, "বাংলা").unwrap();
        assert_eq!(delta_unicode.insert, "বাংলা");
        assert!(state.phonetic.lock().unwrap().raw_buffer().is_empty());

        let _ = state.toggle_output_encoding();
        let delta_bijoy = services::process_osk_inject_text(&state, "বাংলা").unwrap();
        assert_eq!(delta_bijoy.insert, arun_core::unicode_to_bijoy("বাংলা"));

        // OSK key mapping validation
        assert_eq!(
            services::process_osk_send_key(&state, "backspace").unwrap(),
            0x08
        );
        assert_eq!(
            services::process_osk_send_key(&state, "space").unwrap(),
            0x20
        );
        assert_eq!(
            services::process_osk_send_key(&state, "enter").unwrap(),
            0x0D
        );
        assert_eq!(services::process_osk_send_key(&state, "tab").unwrap(), 0x09);
        assert!(services::process_osk_send_key(&state, "escape").is_err());

        // Password-field guard blocks OSK text injection
        state.ime_composition.lock().unwrap().is_password_field = true;
        assert!(services::process_osk_inject_text(&state, "অ").is_err());

        // Dock position helper clamps cleanly to work area
        assert_eq!(
            services::compute_dock_position("top-center", 560, 56, (0, 0, 1920, 1040), 12),
            (680, 12)
        );
        assert_eq!(
            services::compute_dock_position("top-left", 560, 56, (0, 0, 1920, 1040), 12),
            (12, 12)
        );
        assert_eq!(
            services::compute_dock_position("top-right", 560, 56, (0, 0, 1920, 1040), 12),
            (1348, 12)
        );
        assert_eq!(
            services::compute_dock_position("bottom-center", 560, 56, (0, 0, 1920, 1040), 12),
            (680, 972)
        );

        // Diagnostic info reports all paths and dictionary count
        let sample_dict = std::sync::Arc::new(
            arun_predict::WordDictionary::from_words_and_suffixes(&["অরুণ", "বাংলা"], &[]),
        );
        state.set_word_dictionary(sample_dict);
        let diag = services::get_diagnostic_info(&state);
        assert_eq!(diag.platform, std::env::consts::OS);
        assert!(diag.config_path.ends_with("config.json"));
        assert!(diag
            .learning_db_path
            .as_deref()
            .unwrap()
            .ends_with("learning.db"));
        assert!(diag
            .personal_dict_path
            .as_deref()
            .unwrap()
            .ends_with("personal_dict.txt"));
        assert!(diag.layouts_dir.ends_with("layouts"));
        assert!(!diag.models_dir.is_empty());
        assert_eq!(diag.dictionary_word_count, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase7_corrupt_files_quarantined_and_recovered_at_startup() {
        let dir = temp_test_dir("phase7_corrupt_recovery");
        let config_path = dir.join("config.json");
        let db_dir = dir.join("data");
        std::fs::create_dir_all(&db_dir).unwrap();
        let db_path = db_dir.join("learning.db");
        let wal_path = db_dir.join("learning.db-wal");
        let shm_path = db_dir.join("learning.db-shm");
        let personal_dict_path = db_dir.join("personal_dict.txt");

        std::fs::write(&config_path, b"{ not valid json !!!").unwrap();
        std::fs::write(&personal_dict_path, [0xFF, 0xFE, 0x00, 0x80]).unwrap();
        std::fs::write(&db_path, b"not a sqlite database at all").unwrap();
        std::fs::write(&wal_path, b"corrupt wal").unwrap();
        std::fs::write(&shm_path, b"corrupt shm").unwrap();

        let state = AppState::initialize(config_path.clone(), Some(&db_path)).unwrap();
        assert_eq!(state.get_config(), ArunConfig::default());
        assert!(services::list_personal_words(&state).is_empty());
        assert!(state
            .learning_table_names()
            .unwrap()
            .contains(&"user_words".to_string()));

        assert!(!config_path.exists());
        assert!(!personal_dict_path.exists());
        assert!(db_path.is_file());

        let has_quarantined = |parent: &std::path::Path, prefix: &str| -> bool {
            std::fs::read_dir(parent).unwrap().flatten().any(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|name| name.starts_with(prefix))
            })
        };
        assert!(has_quarantined(&dir, "config.json.corrupt."));
        assert!(has_quarantined(&db_dir, "personal_dict.txt.corrupt."));
        assert!(has_quarantined(&db_dir, "learning.db.corrupt."));
        if wal_path.exists() {
            assert_ne!(std::fs::read(&wal_path).unwrap(), b"corrupt wal");
        }
        if shm_path.exists() {
            assert_ne!(std::fs::read(&shm_path).unwrap(), b"corrupt shm");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase7_check_spelling_rejects_oversized_input_and_resource_dir_resolves_assets() {
        let dir = temp_test_dir("phase7_spell_cap_and_res");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        let oversized = "অ".repeat(services::MAX_SPELL_CHECK_INPUT_CHARS + 1);
        let err = services::check_spelling(&state, &oversized).unwrap_err();
        assert!(err.contains("exceeds maximum length"));

        let res_dir = dir.join("resources");
        let nested_dict = res_dir
            .join("assets")
            .join("dictionaries")
            .join("autodict.dct");
        std::fs::create_dir_all(nested_dict.parent().unwrap()).unwrap();
        std::fs::write(&nested_dict, "aruntest অরুণ\n").unwrap();

        let resolved_direct = services::resolve_asset_with_resource_dir(
            Some(&res_dir),
            "assets/dictionaries/autodict.dct",
        )
        .unwrap();
        assert_eq!(resolved_direct, nested_dict);

        // Also verify stripped `assets/` lookup path under resource_dir
        let res_dir_stripped = dir.join("resources_stripped");
        let stripped_dict = res_dir_stripped.join("dictionaries").join("autodict.dct");
        std::fs::create_dir_all(stripped_dict.parent().unwrap()).unwrap();
        std::fs::write(&stripped_dict, "aruntest অরুণ\n").unwrap();

        let resolved_stripped = services::resolve_asset_with_resource_dir(
            Some(&res_dir_stripped),
            "assets/dictionaries/autodict.dct",
        )
        .unwrap();
        assert_eq!(resolved_stripped, stripped_dict);

        state.set_resource_dir(Some(res_dir));
        state.reload_autocorrect_from_resource_dir();
        let hits = services::search_autocorrect(&state, "aruntest", 5);
        assert!(hits
            .iter()
            .any(|e| e.key == "aruntest" && e.replacement == "অরুণ"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase8_portable_paths_and_launch_flags_integrate_with_app_state() {
        let exe_dir = temp_test_dir("phase8_portable");
        std::fs::write(exe_dir.join(cli::PORTABLE_MARKER_FILE), b"").unwrap();

        let flags = parse_launch_flags(&["--autostart".into()]);
        assert!(flags.autostart);
        assert!(!flags.portable);
        assert!(!flags.show_version);
        assert!(is_portable_mode(Some(&exe_dir), flags.portable));

        let (config_dir, data_dir) = resolve_portable_paths(&exe_dir);
        let config_path = config_dir.join("config.json");
        let learning_db_path = data_dir.join("learning.db");

        let state = AppState::initialize(config_path.clone(), Some(&learning_db_path)).unwrap();
        state.set_portable(true);
        assert!(state.is_portable());

        let mut cfg = state.get_config();
        cfg.general.default_ui_mode = "tray".into();
        state.update_config(cfg).unwrap();

        assert!(config_path.is_file());
        assert!(learning_db_path.is_file());
        assert_eq!(state.config_dir, config_dir);
        assert_eq!(state.data_dir.as_deref(), Some(data_dir.as_path()));
        assert!(version_banner().contains("Arun"));

        let _ = std::fs::remove_dir_all(&exe_dir);
    }

    #[test]
    fn overlay_visibility_and_sink_events_emit_without_hwnds() {
        let dir = temp_test_dir("sink_overlays");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();
        let sink = Arc::new(RecordingEventSink::default());
        state.set_event_sink(sink.clone());

        assert!(!state.is_topbar_visible());
        assert!(!state.is_osk_visible());

        assert!(services::toggle_topbar_window(&state));
        assert!(state.is_topbar_visible());
        assert!(!services::toggle_topbar_window(&state));
        assert!(!state.is_topbar_visible());

        assert!(services::toggle_osk_window(&state));
        assert!(state.is_osk_visible());
        assert!(!services::toggle_osk_window(&state));
        assert!(!state.is_osk_visible());

        services::show_main_window(&state);
        services::hide_main_window(&state);

        let events = sink.events.lock().unwrap();
        let vis_events: Vec<(bool, bool)> = events
            .iter()
            .filter_map(|e| match e {
                RuntimeEvent::OverlayVisibilityChanged {
                    topbar_visible,
                    osk_visible,
                } => Some((*topbar_visible, *osk_visible)),
                _ => None,
            })
            .collect();
        assert_eq!(
            vis_events,
            vec![(true, false), (false, false), (false, true), (false, false)]
        );
        assert!(events
            .iter()
            .any(|e| matches!(e, RuntimeEvent::ShowMainWindow)));
        assert!(events
            .iter()
            .any(|e| matches!(e, RuntimeEvent::HideMainWindow)));

        let overlays = sink.overlays.lock().unwrap();
        assert!(overlays
            .iter()
            .any(|cmd| matches!(cmd, OverlayCommand::PositionTopBar { show: true, .. })));
        assert!(overlays
            .iter()
            .any(|cmd| matches!(cmd, OverlayCommand::HideTopBar)));
        assert!(overlays
            .iter()
            .any(|cmd| matches!(cmd, OverlayCommand::PositionOsk { show: true, .. })));
        assert!(overlays
            .iter()
            .any(|cmd| matches!(cmd, OverlayCommand::HideOsk)));
        assert!(overlays
            .iter()
            .any(|cmd| matches!(cmd, OverlayCommand::ShowMainWindow)));
        assert!(overlays
            .iter()
            .any(|cmd| matches!(cmd, OverlayCommand::HideMainWindow)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn voice_web_speech_respects_webview_available_flag() {
        let dir = temp_test_dir("web_speech_flag");
        let state = Arc::new(AppState::initialize(dir.join("config.json"), None).unwrap());

        let mut cfg = state.get_config();
        cfg.voice.enabled = true;
        cfg.voice.provider = "web-speech".into();
        state.update_config(cfg).unwrap();

        assert!(state.voice_runtime.is_webview_available());
        assert!(voice_runtime::list_voice_providers(&state)
            .iter()
            .any(|p| p.id == "web-speech" && p.available));

        state.voice_runtime.set_webview_available(false);
        assert!(
            !voice_runtime::list_voice_providers(&state)
                .iter()
                .find(|p| p.id == "web-speech")
                .unwrap()
                .available
        );

        let err = voice_runtime::start_voice_typing(&state).unwrap_err();
        assert!(err.contains("WebView2"));
        assert_eq!(state.voice_runtime.get_status().state, VoiceState::Error);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn language_switch_auto_syncs_voice_language() {
        let dir = temp_test_dir("lang_voice_sync");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        assert_eq!(state.get_typing_status().language, TypingLanguage::Bangla);
        assert_eq!(state.get_config().voice.language, "bn-BD");
        assert_eq!(state.voice_runtime.get_status().language, "bn-BD");

        let status = state.toggle_typing_language();
        assert_eq!(status.language, TypingLanguage::English);
        assert_eq!(state.get_config().voice.language, "en-US");
        assert_eq!(state.voice_runtime.get_status().language, "en-US");

        let status = state.set_typing_language(TypingLanguage::Bangla);
        assert_eq!(status.language, TypingLanguage::Bangla);
        assert_eq!(state.get_config().voice.language, "bn-BD");
        assert_eq!(state.voice_runtime.get_status().language, "bn-BD");

        let status = state.set_typing_language(TypingLanguage::English);
        assert_eq!(status.language, TypingLanguage::English);
        assert_eq!(state.get_config().voice.language, "en-US");
        assert_eq!(state.voice_runtime.get_status().language, "en-US");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seed_train_and_manage_prediction_db_end_to_end() {
        let dir = temp_test_dir("pred_db_builder");
        let db_path = dir.join("learning.db");
        let state = AppState::initialize(dir.join("config.json"), Some(&db_path)).unwrap();

        assert_eq!(state.get_prediction_stats().unwrap().word_count, 0);

        let seeded = state.seed_starter_prediction_db().unwrap();
        assert!(seeded.word_count >= 500);
        assert!(seeded.bigram_count >= 300);
        assert!(seeded.trigram_count >= 100);

        let (trained, count) = state
            .train_prediction_db_text("সুপ্রভাত সবাই কেমন আছ।")
            .unwrap();
        assert_eq!(count, 4);
        assert!(trained.bigram_count > seeded.bigram_count);

        let after_rule = state
            .add_custom_prediction_rule("ধন্যবাদ আমার", "বন্ধু")
            .unwrap();
        assert!(after_rule.trigram_count > trained.trigram_count);

        let overview = state.list_prediction_db_entries(10).unwrap();
        assert!(overview.db_path.is_some());
        assert!(!overview.entries.top_bigrams.is_empty());

        state
            .remove_prediction_db_entry("trigram", "ধন্যবাদ", "আমার", "বন্ধু")
            .unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn current_active_spelling_shows_at_top_of_candidates_in_dictionary_mode() {
        let dir = temp_test_dir("top_spelling");
        let state = AppState::initialize(dir.join("config.json"), None).unwrap();

        let mut cfg = state.get_config();
        cfg.phonetic.mode = "dictionary".into();
        state.update_config(cfg.clone()).unwrap();

        {
            let mut phonetic = state.phonetic.lock().unwrap();
            let mut ime = state.ime_composition.lock().unwrap();
            let mut layout = state.layout_engine.lock().unwrap();
            let learning = state.learning_store.lock().unwrap();
            let mut predictor = state.predictor.lock().unwrap();

            struct FixedDictProvider;
            impl arun_phonetic::PhoneticSuggestionProvider for FixedDictProvider {
                fn suggest(&self, raw_middle: &str, _phonetic_bangla: &str) -> Vec<String> {
                    if raw_middle == "omor" {
                        vec!["আমার".into(), "অমর".into()]
                    } else {
                        Vec::new()
                    }
                }
            }
            phonetic.set_suggestion_provider(Some(Box::new(FixedDictProvider)));

            let status = state.get_typing_status();
            let mut last_popup = None;
            for vk in [0x4Fu32, 0x4D, 0x4F, 0x52] {
                let ev = arun_hook::KeyEvent {
                    vk_code: vk,
                    key_down: true,
                    ..Default::default()
                };
                for act in ime.process_key(
                    &ev,
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &cfg,
                    &mut predictor,
                ) {
                    if let ime_worker::ImeOutputAction::CandidatesChanged(p) = act {
                        last_popup = Some(p);
                    }
                }
            }

            let popup = last_popup.expect("candidate popup emitted");
            assert_eq!(phonetic.committed_preview(), "আমার");
            assert_eq!(popup.selected_index, 0);
            assert_eq!(popup.candidates[0].text, "আমার");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
