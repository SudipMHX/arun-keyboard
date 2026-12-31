//! Application configuration schema, validation, and atomic persistence.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::error::{ArunError, Result};
use crate::types::WindowKind;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Canonical identifiers of the 13 built-in ARUN design languages.
pub const BUILTIN_THEME_IDS: [&str; 13] = [
    "liquid-glass",
    "windows-fluent",
    "glassmorphism",
    "material-expressive",
    "minimalist-swiss",
    "aurora-gradient",
    "neumorphism",
    "cyberpunk",
    "macos-inspired",
    "windows-11-light",
    "windows-11-dark",
    "brutalist",
    "retro-pixel",
];

const SAFE_BACKGROUND_PRESETS: [&str; 6] = [
    "",
    "none",
    "sunrise-mesh",
    "warm-paper",
    "midnight-aurora",
    "slate-grid",
];

fn is_valid_theme_slug(slug: &str) -> bool {
    let trimmed = slug.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 48
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_valid_hex_color(value: &str) -> bool {
    let trimmed = value.trim();
    let Some(hex) = trimmed.strip_prefix('#') else {
        return false;
    };
    (hex.len() == 6 || hex.len() == 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_valid_accent_color(value: &str) -> bool {
    let trimmed = value.trim();
    matches!(trimmed, "auto" | "windows") || is_valid_hex_color(trimmed)
}

fn is_safe_custom_background(value: &str) -> bool {
    let trimmed = value.trim();
    SAFE_BACKGROUND_PRESETS.contains(&trimmed) || is_valid_hex_color(trimmed)
}

fn is_safe_font_name(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 64
        && !trimmed
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, ';' | '{' | '}' | '<' | '>' | '"' | '\''))
}

fn is_safe_optional_font_name(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.is_empty() || is_safe_font_name(trimmed)
}

fn is_valid_cloud_endpoint(value: &str) -> bool {
    if value.chars().any(|ch| ch.is_control()) {
        return false;
    }
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.chars().any(|ch| ch.is_whitespace()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("https://") {
        return !rest.is_empty() && !rest.starts_with('/') && !rest.starts_with(':');
    }
    for prefix in ["http://127.0.0.1", "http://localhost", "http://[::1]"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            return rest.is_empty() || rest.starts_with(':') || rest.starts_with('/');
        }
    }
    false
}

fn is_safe_whisper_model_name(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return true;
    }
    trimmed.len() <= 64
        && !trimmed.contains(['/', '\\', ':'])
        && !trimmed.contains("..")
        && !trimmed.chars().any(char::is_control)
        && trimmed.to_ascii_lowercase().ends_with(".bin")
}

/// Root configuration for অরুণ : ARUN.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ArunConfig {
    /// General application lifecycle settings.
    pub general: GeneralConfig,
    /// Avro-compatible phonetic typing settings.
    pub phonetic: PhoneticConfig,
    /// Fixed keyboard layout settings.
    pub layouts: LayoutsConfig,
    /// Next-word prediction and local learning settings.
    pub prediction: PredictionConfig,
    /// Voice typing settings.
    pub voice: VoiceConfig,
    /// Visual theme, Liquid Glass, and accessibility settings.
    pub appearance: AppearanceConfig,
    /// Global shortcut bindings.
    pub shortcuts: ShortcutsConfig,
}

impl ArunConfig {
    /// Validates configuration invariants and value bounds.
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.general.default_ui_mode.as_str(), "top-bar" | "tray") {
            return Err(ArunError::Validation(format!(
                "general.default_ui_mode must be \"top-bar\" or \"tray\" (got {:?})",
                self.general.default_ui_mode
            )));
        }

        if !matches!(
            self.phonetic.mode.as_str(),
            "char-and-dict" | "dictionary" | "only-char"
        ) {
            return Err(ArunError::Validation(format!(
                "phonetic.mode must be \"char-and-dict\", \"dictionary\", or \"only-char\" (got {:?})",
                self.phonetic.mode
            )));
        }

        if self.prediction.max_suggestions > 5 {
            return Err(ArunError::Validation(format!(
                "prediction.max_suggestions must be <= 5 (got {})",
                self.prediction.max_suggestions
            )));
        }

        if self.prediction.excluded_apps.len() > 256 {
            return Err(ArunError::Validation(format!(
                "prediction.excluded_apps must contain at most 256 entries (got {})",
                self.prediction.excluded_apps.len()
            )));
        }

        for (idx, app) in self.prediction.excluded_apps.iter().enumerate() {
            let trimmed = app.trim();
            if trimmed.is_empty()
                || app.chars().count() > 128
                || app.chars().any(|ch| ch.is_control())
            {
                return Err(ArunError::Validation(format!(
                    "prediction.excluded_apps[{idx}] must be non-empty, <= 128 chars, and contain no control characters (got {app:?})"
                )));
            }
        }

        self.appearance.validate()?;

        if !matches!(
            self.voice.provider.as_str(),
            "web-speech" | "local-whisper" | "sherpa-onnx" | "cloud-whisper"
        ) {
            return Err(ArunError::Validation(format!(
                "voice.provider must be \"web-speech\", \"local-whisper\", \"sherpa-onnx\", or \"cloud-whisper\" (got {:?})",
                self.voice.provider
            )));
        }

        if !is_valid_cloud_endpoint(&self.voice.cloud_endpoint) {
            return Err(ArunError::Validation(format!(
                "voice.cloud_endpoint must be empty, https://..., or a loopback http:// URL without whitespace or control chars (got {:?})",
                self.voice.cloud_endpoint
            )));
        }

        if !(500..=10_000).contains(&self.voice.silence_timeout_ms) {
            return Err(ArunError::Validation(format!(
                "voice.silence_timeout_ms must be in 500..=10000 (got {})",
                self.voice.silence_timeout_ms
            )));
        }

        if !(3_000..=120_000).contains(&self.voice.max_utterance_ms) {
            return Err(ArunError::Validation(format!(
                "voice.max_utterance_ms must be in 3000..=120000 (got {})",
                self.voice.max_utterance_ms
            )));
        }

        if !matches!(
            self.voice.web_speech_browser.as_str(),
            "auto" | "edge" | "chrome" | "brave" | "default"
        ) {
            return Err(ArunError::Validation(format!(
                "voice.web_speech_browser must be \"auto\", \"edge\", \"chrome\", \"brave\", or \"default\" (got {:?})",
                self.voice.web_speech_browser
            )));
        }

        if !is_safe_whisper_model_name(&self.voice.whisper_model) {
            return Err(ArunError::Validation(format!(
                "voice.whisper_model must be empty or a safe .bin filename without path separators (got {:?})",
                self.voice.whisper_model
            )));
        }

        Ok(())
    }
}

/// General application behavior settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    /// Launch ARUN automatically on Windows sign-in.
    pub start_with_windows: bool,
    /// Initial UI surface (`"top-bar"` or `"tray"`).
    pub default_ui_mode: String,
    /// Whether to check for application updates.
    pub check_updates: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            default_ui_mode: "top-bar".into(),
            check_updates: true,
        }
    }
}

/// Phonetic engine settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhoneticConfig {
    /// Show the floating phonetic candidate/preview popup.
    pub show_preview_window: bool,
    /// Phonetic mode (`"char-and-dict"`, `"dictionary"`, or `"only-char"`).
    pub mode: String,
    /// Allow cycling candidates with `Tab`.
    pub tab_browsing: bool,
    /// Persist per-word user candidate selections.
    pub save_candidates: bool,
    /// Enable `autodict.dct` autocorrect replacements.
    pub autocorrect_enabled: bool,
    /// Map uppercase `J` to `জ়` (`জ + nukta`).
    pub enable_jo_nukta: bool,
    /// Convert `|` (`Shift+\`) into `.` / Dari when appropriate.
    pub pipe_to_dot: bool,
    /// Convert straight quotes into smart Bangla/typographic quotes.
    pub smart_quotes: bool,
}

impl Default for PhoneticConfig {
    fn default() -> Self {
        Self {
            show_preview_window: true,
            mode: "char-and-dict".into(),
            tab_browsing: true,
            save_candidates: true,
            autocorrect_enabled: true,
            enable_jo_nukta: false,
            pipe_to_dot: true,
            smart_quotes: false,
        }
    }
}

/// Fixed keyboard layout settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutsConfig {
    /// Active layout identifier (e.g. `"avrophonetic"`, `"probhat"`, `"national"`).
    pub active_layout_id: String,
    /// Use full old-style pre-base kar buffering.
    pub full_old_style: bool,
    /// Reorder `র + ্` (Ref) automatically before consonant clusters.
    pub old_style_reph: bool,
    /// Format kar typed after dead key / vowel into independent vowel.
    pub vowel_formatting: bool,
    /// Keep Chandrabindu (`ঁ`) after vowel signs.
    pub fix_chandrabindu: bool,
    /// Output Bangla digits/operators from the numeric keypad.
    pub numpad_bangla: bool,
}

impl Default for LayoutsConfig {
    fn default() -> Self {
        Self {
            active_layout_id: "avrophonetic".into(),
            full_old_style: false,
            old_style_reph: true,
            vowel_formatting: true,
            fix_chandrabindu: true,
            numpad_bangla: true,
        }
    }
}

/// Next-word prediction and local learning settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PredictionConfig {
    /// Enable next-word prediction.
    pub enabled: bool,
    /// Maximum number of predicted suggestions (`0..=5`).
    pub max_suggestions: usize,
    /// Learn user unigrams/bigrams locally in SQLite.
    pub learn_locally: bool,
    /// Temporarily pause all local learning.
    pub learning_paused: bool,
    /// Process/application names excluded from learning and prediction.
    pub excluded_apps: Vec<String>,
}

impl Default for PredictionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_suggestions: 5,
            learn_locally: true,
            learning_paused: false,
            excluded_apps: Vec::new(),
        }
    }
}

fn default_web_speech_browser() -> String {
    "auto".into()
}

/// Voice typing settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceConfig {
    /// Enable voice typing integration.
    pub enabled: bool,
    /// Speech-to-text backend provider ID (`"web-speech"`, `"local-whisper"`, `"sherpa-onnx"`, `"cloud-whisper"`).
    pub provider: String,
    /// BCP-47 speech recognition language tag (`"bn-BD"`, `"en-US"`, etc.).
    pub language: String,
    /// Hold shortcut for push-to-talk instead of toggle.
    pub push_to_talk: bool,
    /// Convert spoken punctuation commands (e.g., "dari") to symbols.
    pub spoken_punctuation: bool,
    /// Preferred audio input device identifier (`None` = system default microphone).
    pub microphone_id: Option<String>,
    /// Silence duration (ms) before finalizing an utterance (`500..=10000`).
    pub silence_timeout_ms: u32,
    /// Maximum continuous recording duration (ms) before safety stop (`3000..=120000`).
    pub max_utterance_ms: u32,
    /// Optional OpenAI-compatible transcription URL for `"cloud-whisper"` provider.
    pub cloud_endpoint: String,
    /// Model identifier for `"cloud-whisper"` (e.g. `"whisper-large-v3-turbo"`).
    pub cloud_model: String,
    /// Preferred browser for Web Speech API (`"auto"`, `"edge"`, `"chrome"`, `"brave"`, `"default"`).
    #[serde(default = "default_web_speech_browser")]
    pub web_speech_browser: String,
    /// Selected local whisper GGML filename (empty = auto-pick first available `ggml-*.bin`).
    #[serde(default)]
    pub whisper_model: String,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: "local-whisper".into(),
            language: "bn-BD".into(),
            push_to_talk: true,
            spoken_punctuation: true,
            microphone_id: None,
            silence_timeout_ms: 1800,
            max_utterance_ms: 30_000,
            cloud_endpoint: String::new(),
            cloud_model: "whisper-large-v3-turbo".into(),
            web_speech_browser: default_web_speech_browser(),
            whisper_model: String::new(),
        }
    }
}

/// Per-window visual overrides for theme customization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct WindowAppearanceOverride {
    /// Optional per-window theme preset identifier.
    pub theme_id: Option<String>,
    /// Optional per-window color mode (`"system"`, `"light"`, or `"dark"`).
    pub color_mode: Option<String>,
    /// Optional per-window accent hex color (`#RRGGBB`).
    pub accent_color: Option<String>,
    /// Optional opacity override (`0..=255`).
    pub transparency: Option<u8>,
    /// Optional backdrop blur override.
    pub blur_enabled: Option<bool>,
    /// Optional corner radius override in pixels (`0..=32`).
    pub border_radius: Option<u8>,
    /// Optional drop-shadow intensity override (`0..=100`).
    pub shadow_intensity: Option<u8>,
    /// Optional per-window backdrop override (`"live"`, `"wallpaper"`, or `"solid"`).
    pub backdrop_mode: Option<String>,
}

impl WindowAppearanceOverride {
    /// Validates per-window override bounds and safe CSS/theme values.
    pub fn validate(&self) -> Result<()> {
        if let Some(theme_id) = &self.theme_id {
            if !is_valid_theme_slug(theme_id) {
                return Err(ArunError::Validation(format!(
                    "window_overrides.theme_id must be a lowercase slug (got {:?})",
                    theme_id
                )));
            }
        }
        if let Some(mode) = &self.color_mode {
            if !matches!(mode.as_str(), "system" | "light" | "dark") {
                return Err(ArunError::Validation(format!(
                    "window_overrides.color_mode must be \"system\", \"light\", or \"dark\" (got {:?})",
                    mode
                )));
            }
        }
        if let Some(accent) = &self.accent_color {
            if !is_valid_accent_color(accent) {
                return Err(ArunError::Validation(format!(
                    "window_overrides.accent_color must be \"auto\", \"windows\", or a valid hex color (got {:?})",
                    accent
                )));
            }
        }
        if let Some(radius) = self.border_radius {
            if radius > 32 {
                return Err(ArunError::Validation(format!(
                    "window_overrides.border_radius must be <= 32 (got {radius})"
                )));
            }
        }
        if let Some(shadow) = self.shadow_intensity {
            if shadow > 100 {
                return Err(ArunError::Validation(format!(
                    "window_overrides.shadow_intensity must be <= 100 (got {shadow})"
                )));
            }
        }
        if let Some(mode) = &self.backdrop_mode {
            if !matches!(mode.as_str(), "live" | "wallpaper" | "solid") {
                return Err(ArunError::Validation(format!(
                    "window_overrides.backdrop_mode must be \"live\", \"wallpaper\", or \"solid\" (got {:?})",
                    mode
                )));
            }
        }
        Ok(())
    }
}

fn default_blur_intensity() -> u8 {
    14
}

fn default_animation_intensity() -> u8 {
    70
}

fn default_backdrop_mode() -> String {
    "live".into()
}

fn default_border_style() -> String {
    "normal".into()
}

fn default_motion_style() -> String {
    "springy".into()
}

fn default_motion_speed() -> String {
    "normal".into()
}

/// Appearance, 13-theme engine, and accessibility configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    /// Active UI theme preset (default `"liquid-glass"` — ARUN Sunrise Glass).
    pub active_theme: String,
    /// Color scheme preference: `"system"`, `"light"`, or `"dark"`.
    pub color_mode: String,
    /// Primary brand accent hex color (default `"#FF6B35"`), or `"auto"` / `"windows"`.
    pub accent_color: String,
    /// Glass backdrop mode: `"live"`, `"wallpaper"`, or `"solid"`.
    #[serde(default = "default_backdrop_mode")]
    pub backdrop_mode: String,
    /// Edge/rim border clarity: `"normal"`, `"clear"`, or `"off"`.
    #[serde(default = "default_border_style")]
    pub border_style: String,
    /// Spring motion character: `"springy"` or `"calm"`.
    #[serde(default = "default_motion_style")]
    pub motion_style: String,
    /// Motion tempo: `"relaxed"`, `"normal"`, or `"snappy"`.
    #[serde(default = "default_motion_speed")]
    pub motion_speed: String,
    /// Safe background preset ID (`""`, `"none"`, `"sunrise-mesh"`, `"warm-paper"`,
    /// `"midnight-aurora"`, `"slate-grid"`) or `#RRGGBB`/`#RRGGBBAA` hex color.
    pub custom_background: String,
    /// Window surface opacity (`0..=255`).
    pub transparency: u8,
    /// Enable acrylic/mica/blur backdrop effects.
    pub blur_enabled: bool,
    /// Backdrop blur strength in pixels (`0..=32`).
    #[serde(default = "default_blur_intensity")]
    pub blur_intensity: u8,
    /// Surface corner radius in logical pixels (`0..=32`).
    pub border_radius: u8,
    /// Shadow intensity (`0..=100`).
    pub shadow_intensity: u8,
    /// Animation intensity (`0..=100`, 0 disables non-essential transitions).
    #[serde(default = "default_animation_intensity")]
    pub animation_intensity: u8,
    /// Optional Latin/UI font override (empty uses system Segoe UI Variable / Segoe UI).
    #[serde(default)]
    pub ui_font: String,
    /// Preferred Bangla UI/candidate font family.
    pub bangla_font: String,
    /// Disable expensive shaders/blur for low-spec hardware.
    pub low_performance_mode: bool,
    /// Force opaque surfaces regardless of theme transparency.
    pub no_transparency_mode: bool,
    /// Minimize UI animations and transitions.
    pub reduced_motion: bool,
    /// Window-specific visual overrides keyed by [`WindowKind`].
    pub window_overrides: BTreeMap<WindowKind, WindowAppearanceOverride>,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            active_theme: "liquid-glass".into(),
            color_mode: "system".into(),
            accent_color: "#FF6B35".into(),
            backdrop_mode: default_backdrop_mode(),
            border_style: default_border_style(),
            motion_style: default_motion_style(),
            motion_speed: default_motion_speed(),
            custom_background: String::new(),
            transparency: 220,
            blur_enabled: true,
            blur_intensity: default_blur_intensity(),
            border_radius: 12,
            shadow_intensity: 50,
            animation_intensity: default_animation_intensity(),
            ui_font: String::new(),
            bangla_font: "Kalpurush".into(),
            low_performance_mode: false,
            no_transparency_mode: false,
            reduced_motion: false,
            window_overrides: BTreeMap::new(),
        }
    }
}

impl AppearanceConfig {
    /// Validates theme preset IDs, hex colors, safe backgrounds, bounds, and per-window overrides.
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.color_mode.as_str(), "system" | "light" | "dark") {
            return Err(ArunError::Validation(format!(
                "appearance.color_mode must be \"system\", \"light\", or \"dark\" (got {:?})",
                self.color_mode
            )));
        }

        if !is_valid_theme_slug(&self.active_theme) {
            return Err(ArunError::Validation(format!(
                "appearance.active_theme must be a lowercase slug (got {:?})",
                self.active_theme
            )));
        }

        if !is_valid_accent_color(&self.accent_color) {
            return Err(ArunError::Validation(format!(
                "appearance.accent_color must be \"auto\", \"windows\", or a valid hex color (got {:?})",
                self.accent_color
            )));
        }

        if !matches!(self.backdrop_mode.as_str(), "live" | "wallpaper" | "solid") {
            return Err(ArunError::Validation(format!(
                "appearance.backdrop_mode must be \"live\", \"wallpaper\", or \"solid\" (got {:?})",
                self.backdrop_mode
            )));
        }

        if !matches!(self.border_style.as_str(), "normal" | "clear" | "off") {
            return Err(ArunError::Validation(format!(
                "appearance.border_style must be \"normal\", \"clear\", or \"off\" (got {:?})",
                self.border_style
            )));
        }

        if !matches!(self.motion_style.as_str(), "springy" | "calm") {
            return Err(ArunError::Validation(format!(
                "appearance.motion_style must be \"springy\" or \"calm\" (got {:?})",
                self.motion_style
            )));
        }

        if !matches!(self.motion_speed.as_str(), "relaxed" | "normal" | "snappy") {
            return Err(ArunError::Validation(format!(
                "appearance.motion_speed must be \"relaxed\", \"normal\", or \"snappy\" (got {:?})",
                self.motion_speed
            )));
        }

        if !is_safe_custom_background(&self.custom_background) {
            return Err(ArunError::Validation(format!(
                "appearance.custom_background must be a safe preset or hex color (got {:?})",
                self.custom_background
            )));
        }

        if self.blur_intensity > 32 {
            return Err(ArunError::Validation(format!(
                "appearance.blur_intensity must be <= 32 (got {})",
                self.blur_intensity
            )));
        }

        if self.border_radius > 32 {
            return Err(ArunError::Validation(format!(
                "appearance.border_radius must be <= 32 (got {})",
                self.border_radius
            )));
        }

        if self.shadow_intensity > 100 {
            return Err(ArunError::Validation(format!(
                "appearance.shadow_intensity must be <= 100 (got {})",
                self.shadow_intensity
            )));
        }

        if self.animation_intensity > 100 {
            return Err(ArunError::Validation(format!(
                "appearance.animation_intensity must be <= 100 (got {})",
                self.animation_intensity
            )));
        }

        if !is_safe_optional_font_name(&self.ui_font) {
            return Err(ArunError::Validation(format!(
                "appearance.ui_font contains unsafe font name ({:?})",
                self.ui_font
            )));
        }

        if !is_safe_font_name(&self.bangla_font) {
            return Err(ArunError::Validation(format!(
                "appearance.bangla_font contains unsafe or empty font name ({:?})",
                self.bangla_font
            )));
        }

        for override_cfg in self.window_overrides.values() {
            override_cfg.validate()?;
        }

        Ok(())
    }
}

/// Global keyboard shortcut bindings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutsConfig {
    /// Toggle Bangla <-> English mode.
    pub toggle_language: String,
    /// Toggle Unicode <-> Bijoy ANSI output encoding.
    pub toggle_output_encoding: String,
    /// Activate voice typing overlay.
    pub voice_typing: String,
    /// Toggle visual on-screen keyboard viewer.
    pub on_screen_keyboard: String,
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        Self {
            toggle_language: "F12".into(),
            toggle_output_encoding: "Shift+F12".into(),
            voice_typing: "Ctrl+Shift+V".into(),
            on_screen_keyboard: "Ctrl+Shift+K".into(),
        }
    }
}

/// Atomic JSON configuration persistence helper.
pub struct ConfigStore;

impl ConfigStore {
    /// Loads configuration from `path`, returning [`ArunConfig::default()`] if the
    /// file does not yet exist. Validates bounds after deserialization.
    pub fn load_or_default(path: impl AsRef<Path>) -> Result<ArunConfig> {
        let path = path.as_ref();
        if !path.exists() {
            return Ok(ArunConfig::default());
        }

        let raw = fs::read_to_string(path)?;
        let config: ArunConfig = serde_json::from_str(&raw)?;
        config.validate()?;
        Ok(config)
    }

    /// Validates `config` and persists it atomically via temp-file write + rename.
    pub fn save_atomic(path: impl AsRef<Path>, config: &ArunConfig) -> Result<()> {
        config.validate()?;

        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let json = serde_json::to_string_pretty(config)?;
        let tmp_path = build_temp_path(path);

        let write_result = (|| -> std::io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(ArunError::Io(err));
        }

        if let Err(err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(ArunError::Io(err));
        }

        Ok(())
    }
}

fn build_temp_path(target: &Path) -> PathBuf {
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("arun-config");
    let tmp_name = format!(".{file_name}.{pid}.{seq}.tmp");
    match target.parent() {
        Some(parent) => parent.join(tmp_name),
        None => PathBuf::from(tmp_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config_path(name: &str) -> PathBuf {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "arun_core_test_{name}_{}_{}.json",
            std::process::id(),
            seq
        ))
    }

    #[test]
    fn default_config_is_valid_and_has_expected_defaults() {
        let cfg = ArunConfig::default();
        assert!(cfg.validate().is_ok());
        assert_eq!(cfg.prediction.max_suggestions, 5);
        assert_eq!(cfg.appearance.active_theme, "liquid-glass");
        assert_eq!(cfg.appearance.color_mode, "system");
        assert_eq!(cfg.appearance.accent_color, "#FF6B35");
        assert_eq!(cfg.appearance.transparency, 220);
        assert_eq!(cfg.layouts.active_layout_id, "avrophonetic");
    }

    #[test]
    fn load_or_default_returns_default_when_missing() {
        let path = temp_config_path("missing");
        let cfg = ConfigStore::load_or_default(&path).unwrap();
        assert_eq!(cfg, ArunConfig::default());
    }

    #[test]
    fn save_atomic_and_load_roundtrip_with_window_overrides() {
        let path = temp_config_path("roundtrip");
        let mut cfg = ArunConfig::default();
        cfg.appearance.color_mode = "dark".into();
        cfg.appearance.transparency = 180;
        cfg.prediction.max_suggestions = 3;
        cfg.prediction.excluded_apps.push("keepass.exe".into());
        cfg.appearance.window_overrides.insert(
            WindowKind::Candidate,
            WindowAppearanceOverride {
                theme_id: Some("minimalist-swiss".into()),
                color_mode: Some("light".into()),
                accent_color: Some("#1D4ED8".into()),
                transparency: Some(240),
                blur_enabled: Some(true),
                border_radius: Some(16),
                shadow_intensity: Some(75),
                backdrop_mode: Some("solid".into()),
            },
        );

        ConfigStore::save_atomic(&path, &cfg).unwrap();
        let loaded = ConfigStore::load_or_default(&path).unwrap();
        assert_eq!(loaded, cfg);

        // Overwrite atomically and confirm latest values win.
        cfg.appearance.transparency = 255;
        ConfigStore::save_atomic(&path, &cfg).unwrap();
        let reloaded = ConfigStore::load_or_default(&path).unwrap();
        assert_eq!(reloaded.appearance.transparency, 255);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn validation_rejects_out_of_bounds_values() {
        let path = temp_config_path("invalid");

        let mut bad_suggestions = ArunConfig::default();
        bad_suggestions.prediction.max_suggestions = 6;
        assert!(matches!(
            bad_suggestions.validate(),
            Err(ArunError::Validation(_))
        ));
        assert!(matches!(
            ConfigStore::save_atomic(&path, &bad_suggestions),
            Err(ArunError::Validation(_))
        ));
        assert!(!path.exists());

        let mut bad_color_mode = ArunConfig::default();
        bad_color_mode.appearance.color_mode = "neon".into();
        assert!(matches!(
            bad_color_mode.validate(),
            Err(ArunError::Validation(_))
        ));

        // JSON with transparency > 255 fails u8 deserialization.
        let overflow_json = r#"{"appearance":{"transparency":300}}"#;
        assert!(serde_json::from_str::<ArunConfig>(overflow_json).is_err());
    }

    #[test]
    fn validation_enforces_ui_mode_phonetic_mode_voice_provider_endpoint_and_excluded_apps() {
        // Valid variants pass.
        for ui_mode in ["top-bar", "tray"] {
            let mut cfg = ArunConfig::default();
            cfg.general.default_ui_mode = ui_mode.into();
            assert!(cfg.validate().is_ok(), "ui_mode {ui_mode} should pass");
        }
        for mode in ["char-and-dict", "dictionary", "only-char"] {
            let mut cfg = ArunConfig::default();
            cfg.phonetic.mode = mode.into();
            assert!(cfg.validate().is_ok(), "phonetic mode {mode} should pass");
        }
        for provider in [
            "web-speech",
            "local-whisper",
            "sherpa-onnx",
            "cloud-whisper",
        ] {
            let mut cfg = ArunConfig::default();
            cfg.voice.provider = provider.into();
            assert!(cfg.validate().is_ok(), "provider {provider} should pass");
        }
        for endpoint in [
            "",
            "   ",
            "https://api.openai.com/v1/audio/transcriptions",
            "http://127.0.0.1:8080/v1",
            "http://localhost:11434/transcribe",
            "http://[::1]:8000/v1",
        ] {
            let mut cfg = ArunConfig::default();
            cfg.voice.cloud_endpoint = endpoint.into();
            assert!(cfg.validate().is_ok(), "endpoint {endpoint:?} should pass");
        }

        // Invalid general.default_ui_mode
        let mut bad_ui = ArunConfig::default();
        bad_ui.general.default_ui_mode = "floating".into();
        assert!(matches!(bad_ui.validate(), Err(ArunError::Validation(_))));

        // Invalid phonetic.mode
        let mut bad_phonetic = ArunConfig::default();
        bad_phonetic.phonetic.mode = "auto".into();
        assert!(matches!(
            bad_phonetic.validate(),
            Err(ArunError::Validation(_))
        ));

        // Invalid voice.provider
        let mut bad_provider = ArunConfig::default();
        bad_provider.voice.provider = "deepgram".into();
        assert!(matches!(
            bad_provider.validate(),
            Err(ArunError::Validation(_))
        ));

        // Voice browser and whisper_model validation
        for ok_browser in ["auto", "edge", "chrome", "brave", "default"] {
            let mut ok_cfg = ArunConfig::default();
            ok_cfg.voice.web_speech_browser = ok_browser.into();
            assert!(ok_cfg.validate().is_ok());
        }
        let mut bad_browser = ArunConfig::default();
        bad_browser.voice.web_speech_browser = "opera".into();
        assert!(matches!(
            bad_browser.validate(),
            Err(ArunError::Validation(_))
        ));

        for bad_model in [
            "../ggml-base.bin",
            "dir/ggml-base.bin",
            "C:\\ggml.bin",
            "notbin.txt",
        ] {
            let mut bad_cfg = ArunConfig::default();
            bad_cfg.voice.whisper_model = bad_model.into();
            assert!(matches!(bad_cfg.validate(), Err(ArunError::Validation(_))));
        }

        // Invalid voice.cloud_endpoint cases
        for bad_endpoint in [
            "http://example.com/v1",
            "ftp://example.com/v1",
            "https://",
            "https://api.example.com/v1 with space",
            "https://api.example.com/v1\n",
            "https://api.example.com/v1\nfoo",
            "http://localhost.evil.com/v1",
            "http://127.0.0.1.evil.com/v1",
            "javascript:alert(1)",
        ] {
            let mut cfg = ArunConfig::default();
            cfg.voice.cloud_endpoint = bad_endpoint.into();
            assert!(
                matches!(cfg.validate(), Err(ArunError::Validation(_))),
                "endpoint {bad_endpoint:?} should fail"
            );
        }

        // excluded_apps bounds
        let mut ok_excluded = ArunConfig::default();
        ok_excluded.prediction.excluded_apps = (0..256).map(|i| format!("app{i}.exe")).collect();
        assert!(ok_excluded.validate().is_ok());

        let mut too_many_excluded = ArunConfig::default();
        too_many_excluded.prediction.excluded_apps =
            (0..257).map(|i| format!("app{i}.exe")).collect();
        assert!(matches!(
            too_many_excluded.validate(),
            Err(ArunError::Validation(_))
        ));

        for bad_app in ["", "   ", "bad\0app.exe", &"x".repeat(129)] {
            let mut cfg = ArunConfig::default();
            cfg.prediction.excluded_apps = vec![bad_app.into()];
            assert!(
                matches!(cfg.validate(), Err(ArunError::Validation(_))),
                "excluded app {bad_app:?} should fail"
            );
        }

        // Smooth appearance & motion fields validation + backward compatibility
        for accent in ["auto", "windows", "#FF6B35", "#2563EBCC"] {
            let mut cfg = ArunConfig::default();
            cfg.appearance.accent_color = accent.into();
            assert!(cfg.validate().is_ok(), "accent {accent:?} should pass");
        }
        for backdrop in ["live", "wallpaper", "solid"] {
            let mut cfg = ArunConfig::default();
            cfg.appearance.backdrop_mode = backdrop.into();
            assert!(cfg.validate().is_ok());
        }
        for border in ["normal", "clear", "off"] {
            let mut cfg = ArunConfig::default();
            cfg.appearance.border_style = border.into();
            assert!(cfg.validate().is_ok());
        }
        for style in ["springy", "calm"] {
            let mut cfg = ArunConfig::default();
            cfg.appearance.motion_style = style.into();
            assert!(cfg.validate().is_ok());
        }
        for speed in ["relaxed", "normal", "snappy"] {
            let mut cfg = ArunConfig::default();
            cfg.appearance.motion_speed = speed.into();
            assert!(cfg.validate().is_ok());
        }
        for bad_appearance in [
            ("backdrop_mode", "frosted"),
            ("border_style", "thick"),
            ("motion_style", "bouncy"),
            ("motion_speed", "instant"),
            ("ui_font", "Segoe UI; color: red"),
        ] {
            let mut cfg = ArunConfig::default();
            match bad_appearance.0 {
                "backdrop_mode" => cfg.appearance.backdrop_mode = bad_appearance.1.into(),
                "border_style" => cfg.appearance.border_style = bad_appearance.1.into(),
                "motion_style" => cfg.appearance.motion_style = bad_appearance.1.into(),
                "motion_speed" => cfg.appearance.motion_speed = bad_appearance.1.into(),
                "ui_font" => cfg.appearance.ui_font = bad_appearance.1.into(),
                _ => unreachable!(),
            }
            assert!(matches!(cfg.validate(), Err(ArunError::Validation(_))));
        }

        let mut solid_theme_cfg = ArunConfig::default();
        solid_theme_cfg.appearance.backdrop_mode = "solid".into();
        solid_theme_cfg.appearance.custom_background.clear();
        solid_theme_cfg.appearance.active_theme = "aurora-gradient".into();
        assert!(solid_theme_cfg.validate().is_ok());

        let legacy: AppearanceConfig =
            serde_json::from_str(r#"{"active_theme":"liquid-glass"}"#).expect("legacy defaults");
        assert_eq!(legacy.backdrop_mode, "live");
        assert_eq!(legacy.border_style, "normal");
        assert_eq!(legacy.motion_style, "springy");
        assert_eq!(legacy.motion_speed, "normal");
        assert_eq!(legacy.ui_font, "");
    }
}
