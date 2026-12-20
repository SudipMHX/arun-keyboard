//! Application state management and subsystem wiring for অরুণ : ARUN.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use arun_core::{
    ArunConfig, ConfigStore, InputMethodMode, OutputEncoding, TypingLanguage, TypingPreviewMode,
    VoiceState,
};
use arun_hook::{HookConfig, HookController};
use arun_layouts::{LayoutDefinition, LayoutEngine, LayoutMetadata, LayoutStyle};
use arun_phonetic::{PhoneticMode, PhoneticOptions, PhoneticSession};
use arun_predict::LearningStore;
use arun_voice::VoiceController;
use serde::{Deserialize, Serialize};

/// Event emitted when `ArunConfig` is updated or reset.
pub const EVENT_CONFIG_UPDATED: &str = "arun://config-updated";

/// Event emitted when [`TypingStatus`] changes (language, input mode, preview, etc.).
pub const EVENT_TYPING_STATUS_CHANGED: &str = "arun://typing-status-changed";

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

/// Shared desktop host state managed by Tauri 2.
pub struct AppState {
    pub config: RwLock<ArunConfig>,
    pub config_path: PathBuf,
    pub typing_status: RwLock<TypingStatus>,
    pub hook: Arc<HookController>,
    pub voice: Mutex<VoiceController>,
    pub phonetic: Mutex<PhoneticSession>,
    pub layout_engine: Mutex<LayoutEngine>,
    pub learning_store: Mutex<LearningStore>,
}

impl AppState {
    /// Loads configuration from `config_path` (or defaults) and initializes all ARUN subsystems.
    pub fn initialize(
        config_path: PathBuf,
        learning_db_path: Option<&Path>,
    ) -> Result<Self, String> {
        let config = ConfigStore::load_or_default(&config_path).map_err(|e| e.to_string())?;
        let voice = VoiceController::new(config.voice.clone());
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

        Ok(Self {
            config: RwLock::new(config),
            config_path,
            typing_status: RwLock::new(typing_status),
            hook,
            voice: Mutex::new(voice),
            phonetic: Mutex::new(phonetic),
            layout_engine: Mutex::new(layout_engine),
            learning_store: Mutex::new(learning_store),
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

        let voice_state = {
            let mut voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            voice.update_config(new_config.voice.clone());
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

        let mut status = self
            .typing_status
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        status.input_mode = mode;
        tracing::info!(input_mode = ?status.input_mode, "input mode updated");
        status.clone()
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

fn build_layout_engine(config: &ArunConfig) -> LayoutEngine {
    let layout_id = config.layouts.active_layout_id.trim();
    let id = if layout_id.is_empty() {
        "avrophonetic".to_owned()
    } else {
        layout_id.to_owned()
    };

    let definition = LayoutDefinition {
        id: id.clone(),
        metadata: LayoutMetadata {
            name: id,
            version: "1.0".into(),
            developer: "ARUN".into(),
            comment: String::new(),
            avro_version: 5,
        },
        keys: BTreeMap::new(),
    };

    let mut engine = LayoutEngine::new(definition, layout_style_from(config));
    engine.set_numpad_bangla(config.layouts.numpad_bangla);
    engine
}
