//! Application state management and subsystem wiring for অরুণ : ARUN.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use arun_core::{
    ArunConfig, CandidateItem, ConfigStore, InputMethodMode, OutputEncoding, TypingLanguage,
    TypingPreviewMode, VoiceState,
};
use arun_hook::{HookConfig, HookController};
use arun_layouts::{
    load_builtin_by_id, LayoutDefinition, LayoutEngine, LayoutMetadata, LayoutOptions, LayoutStyle,
};
use arun_phonetic::{
    AutoCorrectDict, PersonalDictionary, PhoneticMode, PhoneticOptions, PhoneticSession,
};
use arun_predict::{
    CustomDictionary, LearnedDbEntries, LearningStore, NextWordPredictor, WordDictionary,
};
use arun_voice::VoiceController;
use serde::{Deserialize, Serialize};

use crate::events::{NoopEventSink, RuntimeEvent, RuntimeEventSink, WindowHandles};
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

/// Static & readiness metadata returned by `app_info`.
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

/// Live candidate popup payload emitted via `RuntimeEvent::CandidatesUpdated` and `get_candidate_state`.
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

/// Top learned SQLite entries + database file path shown in the Next-Word DB explorer.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PredictionDbOverview {
    pub db_path: Option<String>,
    pub entries: LearnedDbEntries,
}

/// Live Win32 hook & foreground target status emitted via `RuntimeEvent::HookEnvironmentChanged`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HookEnvironmentStatus {
    pub hook_installed: bool,
    pub target_elevated: bool,
    pub target_process: Option<String>,
    pub caret_available: bool,
}

/// Shared UI-independent desktop runtime state for অরুণ : ARUN.
pub struct AppState {
    pub config: RwLock<ArunConfig>,
    pub config_path: PathBuf,
    pub config_dir: PathBuf,
    pub layouts_dir: PathBuf,
    pub data_dir: Option<PathBuf>,
    pub learning_db_path: Option<PathBuf>,
    pub personal_dict_path: Option<PathBuf>,
    pub autocorrect_custom_path: PathBuf,
    pub models_dir: PathBuf,
    pub resource_dir: RwLock<Option<PathBuf>>,
    pub typing_status: RwLock<TypingStatus>,
    pub hook: Arc<HookController>,
    pub voice: Mutex<VoiceController>,
    pub voice_runtime: VoiceRuntime,
    pub phonetic: Mutex<PhoneticSession>,
    pub custom_autocorrect: Mutex<AutoCorrectDict>,
    pub custom_spell_dict: Mutex<CustomDictionary>,
    pub word_dict: RwLock<Option<Arc<WordDictionary>>>,
    pub layout_engine: Mutex<LayoutEngine>,
    pub learning_store: Mutex<LearningStore>,
    pub predictor: Mutex<NextWordPredictor>,
    pub candidate_state: RwLock<CandidatePopupState>,
    pub hook_status: RwLock<HookEnvironmentStatus>,
    pub ime_composition: Mutex<ImeCompositionState>,
    pub topbar_hwnd: AtomicIsize,
    pub osk_hwnd: AtomicIsize,
    pub topbar_visible: AtomicBool,
    pub osk_visible: AtomicBool,
    pub topbar_positioned: AtomicBool,
    pub osk_positioned: AtomicBool,
    pub portable: AtomicBool,
    live_active: AtomicBool,
    event_sink: RwLock<Arc<dyn RuntimeEventSink>>,
    window_handles: RwLock<Option<Arc<WindowHandles>>>,
    live_runtime: Mutex<Option<LiveImeRuntime>>,
}

impl AppState {
    /// Loads configuration from `config_path` (or defaults) and initializes all ARUN subsystems.
    ///
    /// Corrupt persisted files (`config.json`, `personal_dict.txt`, `learning.db`) are quarantined
    /// as `<filename>.corrupt.<epoch_secs>` and recovered safely with clean defaults.
    pub fn initialize(
        config_path: PathBuf,
        learning_db_path: Option<&Path>,
    ) -> Result<Self, String> {
        let config = match ConfigStore::load_or_default(&config_path) {
            Ok(cfg) => cfg,
            Err(err) => {
                tracing::warn!(
                    path = %config_path.display(),
                    error = %err,
                    "config.json is corrupt or invalid; quarantining and falling back to defaults"
                );
                quarantine_corrupt_file(&config_path);
                ArunConfig::default()
            }
        };
        let config_dir = config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let layouts_dir = config_dir.join("layouts");
        let autocorrect_custom_path = config_dir.join("autocorrect_custom.dct");
        let data_dir = learning_db_path
            .and_then(|p| p.parent())
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf);
        let personal_dict_path = data_dir.as_ref().map(|d| d.join("personal_dict.txt"));
        let models_dir = crate::services::default_models_root_dir();

        let mut voice = VoiceController::new(config.voice.clone());
        let voice_runtime = VoiceRuntime::initialize(&mut voice, &config)?;
        let typing_status = build_typing_status(&config, voice.state());

        let hook = Arc::new(HookController::new(hook_config_from(
            &config,
            &typing_status,
        )));
        hook.start().map_err(|e| e.to_string())?;

        let (combined_autocorrect, custom_autocorrect) =
            crate::services::load_initial_autocorrect(&autocorrect_custom_path);
        let personal_dict = match &personal_dict_path {
            Some(path) => match PersonalDictionary::load_or_empty(path) {
                Ok(dict) => dict,
                Err(err) => {
                    tracing::warn!(
                        path = %path.display(),
                        error = %err,
                        "personal_dict.txt is corrupt; quarantining and starting empty"
                    );
                    quarantine_corrupt_file(path);
                    PersonalDictionary::new()
                }
            },
            None => PersonalDictionary::new(),
        };
        let phonetic = PhoneticSession::with_dictionaries(
            phonetic_options_from(&config),
            combined_autocorrect,
            personal_dict,
        );
        let layout_engine = build_layout_engine(&config, Some(&layouts_dir));
        let learning_store = match learning_db_path {
            Some(path) => match LearningStore::open_file(path) {
                Ok(store) => store,
                Err(err) => {
                    tracing::warn!(
                        path = %path.display(),
                        error = %err,
                        "learning.db is corrupt; quarantining and recreating database"
                    );
                    quarantine_corrupt_file(path);
                    quarantine_sqlite_sidecars(path);
                    match LearningStore::open_file(path) {
                        Ok(store) => store,
                        Err(retry_err) => {
                            tracing::warn!(
                                path = %path.display(),
                                error = %retry_err,
                                "retrying learning.db failed; falling back to in-memory learning store"
                            );
                            LearningStore::open_in_memory().map_err(|e| e.to_string())?
                        }
                    }
                }
            },
            None => LearningStore::open_in_memory().map_err(|e| e.to_string())?,
        };

        let mut predictor = NextWordPredictor::new();
        if let Ok(user_words) = learning_store.all_user_words() {
            let synced: Vec<(String, u32)> = user_words
                .into_iter()
                .map(|(word, freq)| (word, freq.min(u64::from(u32::MAX)) as u32))
                .collect();
            predictor.sync_user_words(&synced);
        }
        let mut custom_spell_dict = CustomDictionary::new();
        for word in phonetic.personal_dict().words() {
            predictor.add_user_word(word);
            custom_spell_dict.add(word);
        }

        let noop_sink: Arc<dyn RuntimeEventSink> = Arc::new(NoopEventSink);

        Ok(Self {
            config: RwLock::new(config),
            config_path,
            config_dir,
            layouts_dir,
            data_dir,
            learning_db_path: learning_db_path.map(Path::to_path_buf),
            personal_dict_path,
            autocorrect_custom_path,
            models_dir,
            resource_dir: RwLock::new(None),
            typing_status: RwLock::new(typing_status),
            hook,
            voice: Mutex::new(voice),
            voice_runtime,
            phonetic: Mutex::new(phonetic),
            custom_autocorrect: Mutex::new(custom_autocorrect),
            custom_spell_dict: Mutex::new(custom_spell_dict),
            word_dict: RwLock::new(None),
            layout_engine: Mutex::new(layout_engine),
            learning_store: Mutex::new(learning_store),
            predictor: Mutex::new(predictor),
            candidate_state: RwLock::new(CandidatePopupState::default()),
            hook_status: RwLock::new(HookEnvironmentStatus::default()),
            ime_composition: Mutex::new(ImeCompositionState::default()),
            topbar_hwnd: AtomicIsize::new(0),
            osk_hwnd: AtomicIsize::new(0),
            topbar_visible: AtomicBool::new(false),
            osk_visible: AtomicBool::new(false),
            topbar_positioned: AtomicBool::new(false),
            osk_positioned: AtomicBool::new(false),
            portable: AtomicBool::new(false),
            live_active: AtomicBool::new(false),
            event_sink: RwLock::new(noop_sink),
            window_handles: RwLock::new(None),
            live_runtime: Mutex::new(None),
        })
    }

    /// Returns the active [`RuntimeEventSink`] (defaults to [`NoopEventSink`]).
    pub fn event_sink(&self) -> Arc<dyn RuntimeEventSink> {
        self.event_sink
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Replaces the active [`RuntimeEventSink`].
    pub fn set_event_sink(&self, sink: Arc<dyn RuntimeEventSink>) {
        let mut guard = self
            .event_sink
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = sink;
    }

    /// Returns the registered [`WindowHandles`], if live hooks have been started.
    pub fn window_handles(&self) -> Option<Arc<WindowHandles>> {
        self.window_handles
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Returns `true` when live desktop hooks have been started and not yet shut down.
    pub fn is_live(&self) -> bool {
        self.live_active.load(Ordering::Acquire)
    }

    /// Registers Win32 window handles from `handles` into runtime slots and the live hook filter.
    pub fn register_live_handles(&self, handles: &WindowHandles) {
        let voice_hwnd = handles.voice.load(Ordering::Acquire);
        let topbar_hwnd = handles.topbar.load(Ordering::Acquire);
        let osk_hwnd = handles.osk.load(Ordering::Acquire);
        self.voice_runtime.set_voice_hwnd(voice_hwnd);
        self.topbar_hwnd.store(topbar_hwnd, Ordering::Release);
        self.osk_hwnd.store(osk_hwnd, Ordering::Release);

        #[cfg(windows)]
        if let Some(runtime) = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            handles.register_with_filter(&runtime.filter);
        }
    }

    /// Updates TopBar visibility state and emits [`RuntimeEvent::OverlayVisibilityChanged`] if changed.
    pub fn set_topbar_visible(&self, visible: bool) {
        let prev = self.topbar_visible.swap(visible, Ordering::AcqRel);
        if prev != visible {
            self.emit_overlay_visibility_changed();
        }
    }

    /// Returns whether the floating TopBar overlay is currently marked visible.
    pub fn is_topbar_visible(&self) -> bool {
        self.topbar_visible.load(Ordering::Acquire)
    }

    /// Updates OSK visibility state and emits [`RuntimeEvent::OverlayVisibilityChanged`] if changed.
    pub fn set_osk_visible(&self, visible: bool) {
        let prev = self.osk_visible.swap(visible, Ordering::AcqRel);
        if prev != visible {
            self.emit_overlay_visibility_changed();
        }
    }

    /// Returns whether the On-Screen Keyboard overlay is currently marked visible.
    pub fn is_osk_visible(&self) -> bool {
        self.osk_visible.load(Ordering::Acquire)
    }

    fn emit_overlay_visibility_changed(&self) {
        let event = RuntimeEvent::OverlayVisibilityChanged {
            topbar_visible: self.is_topbar_visible(),
            osk_visible: self.is_osk_visible(),
        };
        self.event_sink().emit(event);
    }

    /// Records whether the desktop runtime is operating in portable mode.
    pub fn set_portable(&self, portable: bool) {
        self.portable.store(portable, Ordering::Release);
    }

    /// Returns whether the desktop runtime is operating in portable mode.
    pub fn is_portable(&self) -> bool {
        self.portable.load(Ordering::Acquire)
    }

    /// Stores the resolved bundle resource directory for asset lookups.
    pub fn set_resource_dir(&self, dir: Option<PathBuf>) {
        let mut guard = self
            .resource_dir
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = dir;
    }

    /// Returns the stored bundle resource directory, if available.
    pub fn resource_dir(&self) -> Option<PathBuf> {
        self.resource_dir
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Refreshes the autocorrect dictionary using the stored `resource_dir`.
    pub fn reload_autocorrect_from_resource_dir(&self) {
        let res_dir = self.resource_dir();
        if res_dir.is_none() {
            return;
        }
        let (combined, custom) = crate::services::load_initial_autocorrect_with_resource_dir(
            &self.autocorrect_custom_path,
            res_dir.as_deref(),
        );
        {
            let mut custom_guard = self
                .custom_autocorrect
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *custom_guard = custom;
        }
        {
            let mut phonetic = self
                .phonetic
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *phonetic.autocorrect_mut() = combined;
        }
    }

    /// Stores the loaded [`WordDictionary`] for spell checking and phonetic diagnostics.
    pub fn set_word_dictionary(&self, dict: Arc<WordDictionary>) {
        let mut guard = self
            .word_dict
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(dict);
    }

    /// Returns a cloned handle to the loaded [`WordDictionary`], if available.
    pub fn word_dictionary(&self) -> Option<Arc<WordDictionary>> {
        self.word_dict
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Returns application metadata and subsystem readiness flags.
    pub fn app_info(&self) -> AppInfo {
        let voice_ready = self
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .has_available_provider();

        AppInfo {
            name: "Arun".into(),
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

        let prev_voice = self.get_config().voice;
        let voice_active = matches!(
            self.voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .state(),
            VoiceState::Listening | VoiceState::Processing
        );
        let capture_target_changed = prev_voice.provider != new_config.voice.provider
            || prev_voice.microphone_id != new_config.voice.microphone_id
            || prev_voice.web_speech_browser != new_config.voice.web_speech_browser
            || prev_voice.whisper_model != new_config.voice.whisper_model;

        if !new_config.voice.enabled || (voice_active && capture_target_changed) {
            let _ = crate::voice_runtime::stop_voice_typing(self);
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
            *layout_engine = build_layout_engine(&new_config, Some(&self.layouts_dir));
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

        let sink = self.event_sink();
        sink.emit(RuntimeEvent::ConfigUpdated(new_config.clone()));
        sink.emit(RuntimeEvent::TypingStatusChanged(updated_status));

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

    /// Maps [`TypingLanguage`] to the corresponding BCP-47 voice recognition tag.
    pub const fn voice_language_for_typing(language: TypingLanguage) -> &'static str {
        match language {
            TypingLanguage::Bangla => "bn-BD",
            TypingLanguage::English => "en-US",
        }
    }

    /// Toggles active typing language between [`TypingLanguage::Bangla`] and [`TypingLanguage::English`]
    /// and automatically keeps Voice Typing language (`"bn-BD"` / `"en-US"`) synchronized.
    pub fn toggle_typing_language(&self) -> TypingStatus {
        let next = match self.get_typing_status().language {
            TypingLanguage::Bangla => TypingLanguage::English,
            TypingLanguage::English => TypingLanguage::Bangla,
        };
        self.set_typing_language(next)
    }

    /// Sets active typing language to `target`, updates the Win32 IME hook, resets composition
    /// buffers, and automatically synchronizes `voice.language` (`"bn-BD"` / `"en-US"`).
    pub fn set_typing_language(&self, target: TypingLanguage) -> TypingStatus {
        let updated_status = {
            let mut status = self
                .typing_status
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            status.language = target;
            status.clone()
        };

        let synced_voice_lang = Self::voice_language_for_typing(target).to_string();
        let cfg = {
            let mut cfg_guard = self
                .config
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            cfg_guard.voice.language = synced_voice_lang;
            cfg_guard.clone()
        };

        let pill = {
            let mut voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            voice.update_config(cfg.voice.clone());
            self.voice_runtime.sync_config(&voice, &cfg);
            self.voice_runtime.get_status()
        };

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

        let sink = self.event_sink();
        sink.emit(RuntimeEvent::TypingStatusChanged(updated_status.clone()));
        sink.emit(RuntimeEvent::VoiceStatusChanged(pill));

        tracing::info!(
            language = ?updated_status.language,
            voice_language = %cfg.voice.language,
            "typing & voice language synchronized"
        );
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
            *layout_engine = build_layout_engine(&cfg, Some(&self.layouts_dir));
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
        self.event_sink()
            .emit(RuntimeEvent::TypingStatusChanged(updated.clone()));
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
        self.event_sink()
            .emit(RuntimeEvent::TypingStatusChanged(updated.clone()));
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
        self.event_sink()
            .emit(RuntimeEvent::TypingStatusChanged(updated.clone()));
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
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup.clone();
                self.event_sink()
                    .emit(RuntimeEvent::CandidatesUpdated(popup));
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
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup.clone();
                self.event_sink()
                    .emit(RuntimeEvent::CandidatesUpdated(popup));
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
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup.clone();
                    self.event_sink()
                        .emit(RuntimeEvent::CandidatesUpdated(popup));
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

    /// Seeds the curated Bangla starter corpus (`unigrams`, `bigrams`, `trigrams`) into
    /// SQLite `learning.db` and refreshes the in-memory predictor.
    pub fn seed_starter_prediction_db(&self) -> Result<PredictionStats, String> {
        let now = unix_now_secs();
        let learning = self
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut predictor = self
            .predictor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        predictor
            .seed_starter_into_store(&learning, now)
            .map_err(|e| e.to_string())?;
        drop((learning, predictor));
        self.get_prediction_stats()
    }

    /// Trains `learning.db` and the live predictor from free-form Bangla text (`sentences`),
    /// returning `(updated_stats, tokens_learned)`.
    pub fn train_prediction_db_text(&self, text: &str) -> Result<(PredictionStats, usize), String> {
        if text.trim().is_empty() {
            return Err("Enter Bangla text or sentences to train the Next-Word DB.".into());
        }
        let now = unix_now_secs();
        let learning = self
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut predictor = self
            .predictor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (_stats, learned_tokens) = predictor
            .train_text_into_store(&learning, text, now)
            .map_err(|e| e.to_string())?;
        drop((learning, predictor));
        if learned_tokens == 0 {
            return Err(
                "No Bangla words found to train. Paste or import Bangla script text (বাংলা).".into(),
            );
        }
        Ok((self.get_prediction_stats()?, learned_tokens))
    }

    /// Imports a UTF-8 `.txt` / `.csv` / `.tsv` Bangla text file into `learning.db` (5 MiB limit).
    pub fn import_prediction_db_file(
        &self,
        path: &Path,
    ) -> Result<(PredictionStats, usize), String> {
        const MAX_CORPUS_BYTES: u64 = 5 * 1024 * 1024;
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("Could not read '{}': {e}", path.display()))?;
        if meta.len() > MAX_CORPUS_BYTES {
            return Err("Corpus file exceeds 5 MiB size limit.".into());
        }
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Could not read UTF-8 text from '{}': {e}", path.display()))?;
        self.train_prediction_db_text(&content)
    }

    /// Adds a custom `(context -> next_word)` prediction rule into `learning.db`.
    pub fn add_custom_prediction_rule(
        &self,
        context: &str,
        next_word: &str,
    ) -> Result<PredictionStats, String> {
        let now = unix_now_secs();
        let learning = self
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut predictor = self
            .predictor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        predictor
            .add_custom_next_word(&learning, context, next_word, now)
            .map_err(|e| e.to_string())?;
        drop((learning, predictor));
        self.get_prediction_stats()
    }

    /// Returns the `learning.db` path and top unigram, bigram, and trigram entries.
    pub fn list_prediction_db_entries(&self, limit: usize) -> Result<PredictionDbOverview, String> {
        let entries = self
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .list_entries(limit)
            .map_err(|e| e.to_string())?;
        Ok(PredictionDbOverview {
            db_path: self
                .learning_db_path
                .as_ref()
                .map(|p| p.display().to_string()),
            entries,
        })
    }

    /// Removes one unigram, bigram, or trigram entry from `learning.db`.
    pub fn remove_prediction_db_entry(
        &self,
        kind: &str,
        w1: &str,
        w2: &str,
        w3: &str,
    ) -> Result<PredictionStats, String> {
        let learning = self
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match kind {
            "word" => {
                learning.delete_word(w1).map_err(|e| e.to_string())?;
                self.predictor
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .remove_user_word(w1);
            }
            "bigram" => learning.delete_bigram(w1, w2).map_err(|e| e.to_string())?,
            "trigram" => learning
                .delete_trigram(w1, w2, w3)
                .map_err(|e| e.to_string())?,
            _ => return Err(format!("Unsupported entry kind '{kind}'.")),
        }
        drop(learning);
        self.get_prediction_stats()
    }

    /// Opens the folder containing `learning.db` in Windows Explorer.
    pub fn open_prediction_db_folder(&self) -> Result<(), String> {
        let target_dir = self
            .learning_db_path
            .as_deref()
            .and_then(Path::parent)
            .filter(|p| !p.as_os_str().is_empty())
            .or(self.data_dir.as_deref())
            .ok_or_else(|| "Next-Word DB is running in ephemeral memory mode.".to_string())?;
        std::fs::create_dir_all(target_dir)
            .map_err(|e| format!("Failed to access '{}': {e}", target_dir.display()))?;
        #[cfg(windows)]
        {
            std::process::Command::new("explorer.exe")
                .arg(target_dir)
                .spawn()
                .map_err(|e| format!("Failed to launch File Explorer: {e}"))?;
        }
        Ok(())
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
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup.clone();
                self.event_sink()
                    .emit(RuntimeEvent::CandidatesUpdated(popup));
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
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup.clone();
                self.event_sink()
                    .emit(RuntimeEvent::CandidatesUpdated(popup));
            }
        }
        Ok(())
    }

    /// Starts the live Win32 keyboard/mouse hooks, non-activating candidate overlay, and IME worker.
    ///
    /// Called only during real desktop execution (never in unit tests).
    pub fn start_live_hooks(
        self: &Arc<Self>,
        handles: Arc<WindowHandles>,
        sink: Arc<dyn RuntimeEventSink>,
    ) -> Result<(), String> {
        self.set_event_sink(Arc::clone(&sink));
        {
            let mut handles_guard = self
                .window_handles
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *handles_guard = Some(Arc::clone(&handles));
        }
        self.register_live_handles(&handles);

        let mut guard = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.is_some() {
            self.live_active.store(true, Ordering::Release);
            return Ok(());
        }
        let runtime = start_live_runtime(Arc::clone(self), handles, sink)?;
        *guard = Some(runtime);
        self.live_active.store(true, Ordering::Release);
        Ok(())
    }

    /// Cleanly tears down the live Win32 hooks, voice capture, worker thread, and controller state.
    pub fn shutdown_live_hooks(&self) {
        self.live_active.store(false, Ordering::Release);
        let _ = crate::voice_runtime::stop_voice_typing(self);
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

    /// Registers a lazily-created ARUN window `HWND` with the live Win32 mouse/keyboard filter.
    pub fn register_arun_hwnd(&self, hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        if let Some(runtime) = self
            .live_runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            runtime.register_hwnd(hwnd);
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

fn build_layout_engine(config: &ArunConfig, layouts_dir: Option<&Path>) -> LayoutEngine {
    let layout_id = config.layouts.active_layout_id.trim();
    let id = if layout_id.is_empty() {
        "avrophonetic"
    } else {
        layout_id
    };

    let definition = if id.eq_ignore_ascii_case("avrophonetic") {
        empty_layout_definition(id)
    } else {
        load_builtin_by_id(id)
            .or_else(|builtin_err| {
                if let Some(dir) = layouts_dir {
                    if let Ok(custom) = crate::services::load_custom_layout_by_id(dir, id) {
                        return Ok(custom);
                    }
                }
                Err(builtin_err)
            })
            .unwrap_or_else(|err| {
                tracing::warn!(layout_id = id, error = %err, "unknown fixed layout, falling back to empty definition");
                empty_layout_definition(id)
            })
    };

    let mut engine = LayoutEngine::with_options(definition, layout_options_from(config));
    engine.set_numpad_bangla(config.layouts.numpad_bangla);
    engine
}

fn unix_now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn quarantine_corrupt_file(path: &Path) {
    if !path.exists() {
        return;
    }
    let epoch_secs = unix_now_secs();
    let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let mut candidate = parent.join(format!("{file_name}.corrupt.{epoch_secs}"));
    let mut suffix = 1u32;
    while candidate.exists() {
        candidate = parent.join(format!("{file_name}.corrupt.{epoch_secs}.{suffix}"));
        suffix = suffix.saturating_add(1);
    }
    match std::fs::rename(path, &candidate) {
        Ok(()) => {
            tracing::warn!(
                original = %path.display(),
                quarantined = %candidate.display(),
                "quarantined corrupt file"
            );
        }
        Err(err) => {
            tracing::warn!(
                original = %path.display(),
                error = %err,
                "failed to quarantine corrupt file"
            );
        }
    }
}

fn quarantine_sqlite_sidecars(db_path: &Path) {
    let mut wal_os = db_path.as_os_str().to_os_string();
    wal_os.push("-wal");
    quarantine_corrupt_file(Path::new(&wal_os));

    let mut shm_os = db_path.as_os_str().to_os_string();
    shm_os.push("-shm");
    quarantine_corrupt_file(Path::new(&shm_os));
}

#[cfg(test)]
mod tests {
    use super::{quarantine_corrupt_file, quarantine_sqlite_sidecars};

    #[test]
    fn quarantine_corrupt_file_and_sidecars_avoid_overwrites() {
        let dir = std::env::temp_dir().join(format!("arun_quarantine_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let db_path = dir.join("learning.db");
        let wal_path = dir.join("learning.db-wal");
        let shm_path = dir.join("learning.db-shm");

        std::fs::write(&db_path, b"first").unwrap();
        quarantine_corrupt_file(&db_path);
        assert!(!db_path.exists());

        std::fs::write(&db_path, b"second").unwrap();
        std::fs::write(&wal_path, b"wal").unwrap();
        std::fs::write(&shm_path, b"shm").unwrap();
        quarantine_corrupt_file(&db_path);
        quarantine_sqlite_sidecars(&db_path);

        assert!(!db_path.exists());
        assert!(!wal_path.exists());
        assert!(!shm_path.exists());

        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        assert_eq!(
            names
                .iter()
                .filter(|n| n.starts_with("learning.db.corrupt."))
                .count(),
            2
        );
        assert!(names
            .iter()
            .any(|n| n.starts_with("learning.db-wal.corrupt.")));
        assert!(names
            .iter()
            .any(|n| n.starts_with("learning.db-shm.corrupt.")));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
