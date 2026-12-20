//! Application state management and subsystem wiring for অরুণ : ARUN.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use arun_core::{
    ArunConfig, CandidateItem, ConfigStore, InputMethodMode, OutputEncoding, TypingLanguage,
    TypingPreviewMode, VoiceState,
};
use arun_hook::{HookConfig, HookController};
use arun_layouts::{
    load_builtin_by_id, LayoutDefinition, LayoutEngine, LayoutMetadata, LayoutOptions, LayoutStyle,
};
use arun_phonetic::{PhoneticMode, PhoneticOptions, PhoneticSession};
use arun_predict::{LearningStore, NextWordPredictor};
use arun_voice::VoiceController;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::ime_worker::{start_live_runtime, ImeCompositionState, ImeOutputAction, LiveImeRuntime};
use crate::voice_runtime::VoiceRuntime;

/// Event emitted when `ArunConfig` is updated or reset.
pub const EVENT_CONFIG_UPDATED: &str = "arun://config-updated";

/// Event emitted when [`TypingStatus`] changes (language, input mode, preview, etc.).
pub const EVENT_TYPING_STATUS_CHANGED: &str = "arun://typing-status-changed";

/// Event emitted when candidate popup items, selection, or visibility change.
pub const EVENT_CANDIDATES_UPDATED: &str = "arun://candidates-updated";

/// Event emitted when foreground hook/elevation/caret environment metadata changes.
pub const EVENT_HOOK_ENVIRONMENT_CHANGED: &str = "arun://hook-environment-changed";

/// Static & readiness metadata returned by `get_app_info`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    /// English product name (`"ARUN"`).
    pub name: String,
    /// Bangla product name (`"অরুণ"`).
    pub bangla_name: String,
    /// Application semantic version.
    pub version: String,
    /// Host operating system identifier (`"windows"`, etc.).
    pub platform: String,
    /// Whether the keyboard hook controller is active/ready.
    pub hook_ready: bool,
    /// Whether a voice recognition provider is available.
    pub voice_ready: bool,
}

/// Live typing & voice status snapshot returned by `get_typing_status` and status commands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypingStatus {
    /// Active typing language (`Bangla` or `English`).
    pub language: TypingLanguage,
    /// Active input method (`Phonetic` or `FixedLayout`).
    pub input_mode: InputMethodMode,
    /// Candidate preview / inline composition mode.
    pub preview_mode: TypingPreviewMode,
    /// Output character encoding (`Unicode` or `BijoyAnsi`).
    pub output_encoding: OutputEncoding,
    /// Current voice typing lifecycle state.
    pub voice_state: VoiceState,
}

/// Presentation mode of the floating candidate/prediction popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PopupMode {
    #[default]
    Composition,
    Prediction,
}

/// Live candidate popup payload emitted via `arun://candidates-updated` and `get_candidate_state`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CandidatePopupState {
    pub visible: bool,
    pub raw_input: String,
    pub selected_index: usize,
    pub candidates: Vec<CandidateItem>,
    pub popup_mode: PopupMode,
    pub predictions: Vec<CandidateItem>,
    pub context_word: Option<String>,
    pub caret_available: bool,
    pub target_elevated: bool,
    pub target_process: Option<String>,
}

/// Aggregated local learning, memory footprint, and prediction settings snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PredictionStats {
    pub word_count: u64,
    pub bigram_count: u64,
    pub trigram_count: u64,
    pub memory_bytes: usize,
    pub learning_paused: bool,
    pub learn_locally: bool,
    pub enabled: bool,
    pub max_suggestions: usize,
}

/// Live Win32 hook & foreground target status emitted via `arun://hook-environment-changed`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HookEnvironmentStatus {
    pub hook_installed: bool,
    pub target_elevated: bool,
    pub target_process: Option<String>,
    pub caret_available: bool,
}

/// Shared desktop host state managed by Tauri 2.
pub struct AppState {
    pub config: RwLock<ArunConfig>,
    pub config_path: PathBuf,
    pub typing_status: RwLock<TypingStatus>,
    pub hook: Arc<HookController>,
    pub voice: Mutex<VoiceController>,
    pub voice_runtime: VoiceRuntime,
    pub phonetic: Mutex<PhoneticSession>,
    pub layout_engine: Mutex<LayoutEngine>,
    pub learning_store: Mutex<LearningStore>,
    pub predictor: Mutex<NextWordPredictor>,
    pub candidate_state: RwLock<CandidatePopupState>,
    pub hook_status: RwLock<HookEnvironmentStatus>,
    pub ime_composition: Mutex<ImeCompositionState>,
    live_runtime: Mutex<Option<LiveImeRuntime>>,
}

impl AppState {
    /// Loads configuration from `config_path` (or defaults) and initializes all ARUN subsystems.
    pub fn initialize(
        config_path: PathBuf,
        learning_db_path: Option<&Path>,
    ) -> Result<Self, String> {
        let config = ConfigStore::load_or_default(&config_path).map_err(|e| e.to_string())?;
        let mut voice = VoiceController::new(config.voice.clone());
        let voice_runtime = VoiceRuntime::initialize(&mut voice, &config)?;
        let typing_status = build_typing_status(&config, voice.state());

        let hook = Arc::new(HookController::new(hook_config_from(
            &config,
            &typing_status,
        )));
        hook.start().map_err(|e| e.to_string())?;

        let phonetic = PhoneticSession::new(phonetic_options_from(&config));
        let layout_engine = build_layout_engine(&config);
        let learning_store = match learning_db_path {
            Some(path) => LearningStore::open_file(path),
            None => LearningStore::open_in_memory(),
        }
        .map_err(|e| e.to_string())?;

        let mut predictor = NextWordPredictor::new();
        if let Ok(user_words) = learning_store.all_user_words() {
            let synced: Vec<(String, u32)> = user_words
                .into_iter()
                .map(|(word, freq)| (word, freq.min(u64::from(u32::MAX)) as u32))
                .collect();
            predictor.sync_user_words(&synced);
        }
        for word in phonetic.personal_dict().words() {
            predictor.add_user_word(word);
        }

        Ok(Self {
            config: RwLock::new(config),
            config_path,
            typing_status: RwLock::new(typing_status),
            hook,
            voice: Mutex::new(voice),
            voice_runtime,
            phonetic: Mutex::new(phonetic),
            layout_engine: Mutex::new(layout_engine),
            learning_store: Mutex::new(learning_store),
            predictor: Mutex::new(predictor),
            candidate_state: RwLock::new(CandidatePopupState::default()),
            hook_status: RwLock::new(HookEnvironmentStatus::default()),
            ime_composition: Mutex::new(ImeCompositionState::default()),
            live_runtime: Mutex::new(None),
        })
    }

    /// Returns application metadata and subsystem readiness flags.
    pub fn app_info(&self) -> AppInfo {
        let voice_ready = self
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .has_available_provider();

        AppInfo {
            name: "ARUN".into(),
            bangla_name: "অরুণ".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            platform: std::env::consts::OS.into(),
            hook_ready: self.hook.is_running(),
            voice_ready,
        }
    }

    /// Returns a cloned snapshot of the current [`ArunConfig`].
    pub fn get_config(&self) -> ArunConfig {
        self.config
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Validates, persists atomically, and applies `new_config` across all subsystems.
    pub fn update_config(&self, new_config: ArunConfig) -> Result<ArunConfig, String> {
        ConfigStore::save_atomic(&self.config_path, &new_config).map_err(|e| e.to_string())?;

        if !new_config.voice.enabled {
            let _ = crate::voice_runtime::stop_voice_typing(self, None);
        }

        let voice_state = {
            let mut voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            voice.update_config(new_config.voice.clone());
            self.voice_runtime.sync_config(&voice, &new_config);
            voice.state()
        };

        {
            let mut phonetic = self
                .phonetic
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            phonetic.set_options(phonetic_options_from(&new_config));
        }

        {
            let mut layout_engine = self
                .layout_engine
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *layout_engine = build_layout_engine(&new_config);
        }

        let updated_status = {
            let mut status = self
                .typing_status
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            status.input_mode = input_mode_from_config(&new_config);
            status.preview_mode = preview_mode_from_config(&new_config);
            status.voice_state = voice_state;
            status.clone()
        };

        self.hook
            .update_config(hook_config_from(&new_config, &updated_status));

        {
            let mut config_guard = self
                .config
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *config_guard = new_config.clone();
        }

        self.sync_live_filter(&new_config, &updated_status);

        tracing::info!("configuration updated and persisted");
        Ok(new_config)
    }

    /// Resets configuration to [`ArunConfig::default()`] and persists atomically.
    pub fn reset_config(&self) -> Result<ArunConfig, String> {
        self.update_config(ArunConfig::default())
    }

    /// Returns a snapshot of the current [`TypingStatus`].
    pub fn get_typing_status(&self) -> TypingStatus {
        self.typing_status
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Toggles active typing language between [`TypingLanguage::Bangla`] and [`TypingLanguage::English`].
    pub fn toggle_typing_language(&self) -> TypingStatus {
        let updated_status = {
            let mut status = self
                .typing_status
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            status.language = match status.language {
                TypingLanguage::Bangla => TypingLanguage::English,
                TypingLanguage::English => TypingLanguage::Bangla,
            };
            status.clone()
        };

        let cfg = self.get_config();
        self.hook
            .update_config(hook_config_from(&cfg, &updated_status));

        self.phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .reset();
        self.layout_engine
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .reset();
        self.sync_live_filter(&cfg, &updated_status);

        tracing::info!(language = ?updated_status.language, "typing language toggled");
        updated_status
    }

    /// Switches the active [`InputMethodMode`] (`Phonetic` or `FixedLayout`) and resets active buffers.
    pub fn set_input_mode(&self, mode: InputMethodMode) -> TypingStatus {
        {
            let mut config_guard = self
                .config
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            config_guard.layouts.active_layout_id = match &mode {
                InputMethodMode::Phonetic => "avrophonetic".into(),
                InputMethodMode::FixedLayout { id } => id.clone(),
            };
        }

        let cfg = self.get_config();
        {
            let mut layout_engine = self
                .layout_engine
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *layout_engine = build_layout_engine(&cfg);
        }
        self.phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .reset();

        let updated = {
            let mut status = self
                .typing_status
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            status.input_mode = mode;
            status.clone()
        };
        self.hook.update_config(hook_config_from(&cfg, &updated));
        self.sync_live_filter(&cfg, &updated);
        tracing::info!(input_mode = ?updated.input_mode, "input mode updated");
        updated
    }

    /// Toggles output character encoding (`Unicode` <-> `BijoyAnsi`).
    pub fn toggle_output_encoding(&self) -> TypingStatus {
        let updated = {
            let mut status = self
                .typing_status
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            status.output_encoding = match status.output_encoding {
                OutputEncoding::Unicode => OutputEncoding::BijoyAnsi,
                OutputEncoding::BijoyAnsi => OutputEncoding::Unicode,
            };
            status.clone()
        };

        let cfg = self.get_config();
        self.hook.update_config(hook_config_from(&cfg, &updated));
        self.sync_live_filter(&cfg, &updated);
        tracing::info!(output_encoding = ?updated.output_encoding, "output encoding toggled");
        updated
    }

    /// Sets [`TypingPreviewMode`] (`ClassicPreview` or `LiveInline`) and updates hook config.
    pub fn set_preview_mode(&self, mode: TypingPreviewMode) -> TypingStatus {
        {
            let mut config_guard = self
                .config
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            config_guard.phonetic.show_preview_window = mode == TypingPreviewMode::ClassicPreview;
        }

        let updated = {
            let mut status = self
                .typing_status
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            status.preview_mode = mode;
            status.clone()
        };

        let cfg = self.get_config();
        self.hook.update_config(hook_config_from(&cfg, &updated));
        self.sync_live_filter(&cfg, &updated);
        tracing::info!(preview_mode = ?updated.preview_mode, "preview mode updated");
        updated
    }

    /// Returns the latest [`CandidatePopupState`] snapshot.
    pub fn get_candidate_state(&self) -> CandidatePopupState {
        self.candidate_state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Returns the latest [`HookEnvironmentStatus`] snapshot.
    pub fn get_hook_status(&self) -> HookEnvironmentStatus {
        self.hook_status
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Selects candidate `index` via the live IME worker (if running) or locally in unit tests.
    pub fn select_candidate(&self, index: usize) -> Result<(), String> {
        let runtime_guard = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(runtime) = runtime_guard.as_ref() {
            return runtime.select_candidate(index);
        }
        drop(runtime_guard);

        let config = self.get_config();
        let status = self.get_typing_status();
        let mut ime = self
            .ime_composition
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut phonetic = self
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let learning = self
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let predictor = self
            .predictor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let actions = ime.process_select_candidate(
            index,
            &mut phonetic,
            &learning,
            &status,
            &config,
            &predictor,
        )?;
        for action in actions {
            if let ImeOutputAction::CandidatesChanged(popup) = action {
                *self
                    .candidate_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup;
            }
        }
        Ok(())
    }

    /// Selects and commits prediction `index` via the live IME worker (if running) or locally in unit tests.
    pub fn select_prediction(&self, index: usize) -> Result<(), String> {
        let runtime_guard = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(runtime) = runtime_guard.as_ref() {
            return runtime.select_prediction(index);
        }
        drop(runtime_guard);

        let config = self.get_config();
        let status = self.get_typing_status();
        let mut ime = self
            .ime_composition
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut phonetic = self
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut layout = self
            .layout_engine
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let learning = self
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut predictor = self
            .predictor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let actions = ime.process_select_prediction(
            index,
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &config,
            &mut predictor,
        )?;
        for action in actions {
            if let ImeOutputAction::CandidatesChanged(popup) = action {
                *self
                    .candidate_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup;
            }
        }
        Ok(())
    }

    /// Clears all learned unigrams, bigrams, and trigrams from SQLite and resets the in-memory predictor.
    pub fn clear_learned_history(&self) -> Result<PredictionStats, String> {
        let runtime_guard = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(runtime) = runtime_guard.as_ref() {
            runtime.clear_learned_history()?;
            drop(runtime_guard);
            return self.get_prediction_stats();
        }
        drop(runtime_guard);

        let status = self.get_typing_status();
        {
            let mut ime = self
                .ime_composition
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let phonetic = self
                .phonetic
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let learning = self
                .learning_store
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut predictor = self
                .predictor
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            predictor
                .clear_learned(&learning)
                .map_err(|e| e.to_string())?;
            let actions = ime.clear_learned_context(&phonetic, &status);
            for action in actions {
                if let ImeOutputAction::CandidatesChanged(popup) = action {
                    *self
                        .candidate_state
                        .write()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup;
                }
            }
        }

        self.get_prediction_stats()
    }

    /// Returns current learned n-gram counts, predictor memory footprint, and privacy settings.
    pub fn get_prediction_stats(&self) -> Result<PredictionStats, String> {
        let learned = self
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .learned_stats()
            .map_err(|e| e.to_string())?;
        let mem = self
            .predictor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .memory_usage_bytes();
        let cfg = self.get_config();
        Ok(PredictionStats {
            word_count: learned.word_count,
            bigram_count: learned.bigram_count,
            trigram_count: learned.trigram_count,
            memory_bytes: mem.total_bytes,
            learning_paused: cfg.prediction.learning_paused,
            learn_locally: cfg.prediction.learn_locally,
            enabled: cfg.prediction.enabled,
            max_suggestions: cfg.prediction.max_suggestions,
        })
    }

    /// Updates `prediction.learning_paused` and persists the configuration atomically.
    pub fn set_learning_paused(&self, paused: bool) -> Result<ArunConfig, String> {
        let mut cfg = self.get_config();
        cfg.prediction.learning_paused = paused;
        self.update_config(cfg)
    }

    /// Commits the active candidate via the live IME worker (if running) or locally in unit tests.
    pub fn commit_candidate(&self) -> Result<(), String> {
        let runtime_guard = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(runtime) = runtime_guard.as_ref() {
            return runtime.commit_candidate();
        }
        drop(runtime_guard);

        let config = self.get_config();
        let status = self.get_typing_status();
        let mut ime = self
            .ime_composition
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut phonetic = self
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut layout = self
            .layout_engine
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let learning = self
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut predictor = self
            .predictor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let actions = ime.process_commit_candidate(
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &config,
            &mut predictor,
        );
        for action in actions {
            if let ImeOutputAction::CandidatesChanged(popup) = action {
                *self
                    .candidate_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup;
            }
        }
        Ok(())
    }

    /// Dismisses/cancels active composition via the live IME worker (if running) or locally.
    pub fn dismiss_candidate(&self) -> Result<(), String> {
        let runtime_guard = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(runtime) = runtime_guard.as_ref() {
            return runtime.dismiss_candidate();
        }
        drop(runtime_guard);

        let status = self.get_typing_status();
        let mut ime = self
            .ime_composition
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut phonetic = self
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut layout = self
            .layout_engine
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let actions = ime.process_dismiss_candidate(&mut phonetic, &mut layout, &status);
        for action in actions {
            if let ImeOutputAction::CandidatesChanged(popup) = action {
                *self
                    .candidate_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup;
            }
        }
        Ok(())
    }

    /// Starts the live Win32 keyboard/mouse hooks, non-activating candidate overlay, and IME worker.
    ///
    /// Called only from Tauri `setup()` during real desktop execution (never in unit tests).
    pub fn start_live_hooks(&self, app_handle: AppHandle) -> Result<(), String> {
        let mut guard = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let runtime = start_live_runtime(app_handle)?;
        *guard = Some(runtime);
        Ok(())
    }

    /// Cleanly tears down the live Win32 hooks, voice capture, worker thread, and controller state.
    pub fn shutdown_live_hooks(&self) {
        let _ = crate::voice_runtime::stop_voice_typing(self, None);
        if let Some(mut runtime) = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            runtime.shutdown();
        }
        {
            let mut status = self
                .hook_status
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            status.hook_installed = false;
        }
        self.hook.shutdown();
    }

    pub(crate) fn sync_live_filter(&self, config: &ArunConfig, status: &TypingStatus) {
        if let Some(runtime) = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            runtime.sync_filter(config, status);
        }
    }

    /// Returns the initialized SQLite table names (verifies [`LearningStore`] wiring).
    pub fn learning_table_names(&self) -> Result<Vec<String>, String> {
        self.learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .table_names()
            .map_err(|e| e.to_string())
    }
}

fn input_mode_from_config(config: &ArunConfig) -> InputMethodMode {
    let layout_id = config.layouts.active_layout_id.trim();
    if layout_id.is_empty() || layout_id.eq_ignore_ascii_case("avrophonetic") {
        InputMethodMode::Phonetic
    } else {
        InputMethodMode::FixedLayout {
            id: layout_id.to_owned(),
        }
    }
}

fn preview_mode_from_config(config: &ArunConfig) -> TypingPreviewMode {
    if config.phonetic.show_preview_window {
        TypingPreviewMode::ClassicPreview
    } else {
        TypingPreviewMode::LiveInline
    }
}

fn build_typing_status(config: &ArunConfig, voice_state: VoiceState) -> TypingStatus {
    TypingStatus {
        language: TypingLanguage::Bangla,
        input_mode: input_mode_from_config(config),
        preview_mode: preview_mode_from_config(config),
        output_encoding: OutputEncoding::Unicode,
        voice_state,
    }
}

fn hook_config_from(_config: &ArunConfig, status: &TypingStatus) -> HookConfig {
    HookConfig {
        typing_language: status.language,
        preview_mode: status.preview_mode,
        output_encoding: status.output_encoding,
        intercept_enabled: status.language == TypingLanguage::Bangla,
    }
}

fn phonetic_options_from(config: &ArunConfig) -> PhoneticOptions {
    let mode = match config.phonetic.mode.as_str() {
        "dictionary" => PhoneticMode::Dictionary,
        "only-char" => PhoneticMode::OnlyChar,
        _ => PhoneticMode::CharAndDict,
    };

    PhoneticOptions {
        mode,
        autocorrect_enabled: config.phonetic.autocorrect_enabled,
        enable_jo_nukta: config.phonetic.enable_jo_nukta,
        pipe_to_dot: config.phonetic.pipe_to_dot,
        smart_quotes: config.phonetic.smart_quotes,
        save_candidates: config.phonetic.save_candidates,
    }
}

fn layout_style_from(config: &ArunConfig) -> LayoutStyle {
    if config.layouts.full_old_style {
        LayoutStyle::OldStyle
    } else {
        LayoutStyle::Modern
    }
}

fn layout_options_from(config: &ArunConfig) -> LayoutOptions {
    LayoutOptions {
        style: layout_style_from(config),
        old_style_reph: config.layouts.old_style_reph,
        vowel_formatting: config.layouts.vowel_formatting,
        fix_chandrabindu: config.layouts.fix_chandrabindu,
        numpad_bangla: config.layouts.numpad_bangla,
    }
}

fn empty_layout_definition(id: &str) -> LayoutDefinition {
    LayoutDefinition {
        id: id.to_owned(),
        metadata: LayoutMetadata {
            name: id.to_owned(),
            version: "1.0".into(),
            developer: "ARUN".into(),
            comment: String::new(),
            avro_version: 5,
        },
        keys: BTreeMap::new(),
    }
}

fn build_layout_engine(config: &ArunConfig) -> LayoutEngine {
    let layout_id = config.layouts.active_layout_id.trim();
    let id = if layout_id.is_empty() {
        "avrophonetic"
    } else {
        layout_id
    };

    let definition = if id.eq_ignore_ascii_case("avrophonetic") {
        empty_layout_definition(id)
    } else {
        load_builtin_by_id(id).unwrap_or_else(|err| {
            tracing::warn!(layout_id = id, error = %err, "unknown fixed layout, falling back to empty definition");
            empty_layout_definition(id)
        })
    };

    let mut engine = LayoutEngine::with_options(definition, layout_options_from(config));
    engine.set_numpad_bangla(config.layouts.numpad_bangla);
    engine
}
