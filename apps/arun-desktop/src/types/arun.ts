export type TypingLanguage = "Bangla" | "English";

export type InputMethodMode =
  | "Phonetic"
  | {
      FixedLayout: {
        id: string;
      };
    };

export type TypingPreviewMode = "ClassicPreview" | "LiveInline";

export type OutputEncoding = "Unicode" | "BijoyAnsi";

export type VoiceState = "Idle" | "Listening" | "Processing" | "Error";

export type CandidateSource =
  | "Phonetic"
  | "Dictionary"
  | "AutoCorrect"
  | "Prediction"
  | "Raw";

export type PopupMode = "Composition" | "Prediction";

export interface CandidateItem {
  text: string;
  source: CandidateSource;
  score: number;
}

export interface CandidatePopupState {
  visible: boolean;
  raw_input: string;
  selected_index: number;
  candidates: CandidateItem[];
  popup_mode: PopupMode;
  predictions: CandidateItem[];
  context_word: string | null;
  caret_available: boolean;
  target_elevated: boolean;
  target_process: string | null;
}

export interface PredictionStats {
  word_count: number;
  bigram_count: number;
  trigram_count: number;
  memory_bytes: number;
  learning_paused: boolean;
  learn_locally: boolean;
  enabled: boolean;
  max_suggestions: number;
}

export interface HookEnvironmentStatus {
  hook_installed: boolean;
  target_elevated: boolean;
  target_process: string | null;
  caret_available: boolean;
}

export type WindowKind =
  | "Main"
  | "TopBar"
  | "Candidate"
  | "Voice"
  | "OnScreenKeyboard";

export interface AppInfo {
  name: string;
  bangla_name: string;
  version: string;
  platform: string;
  hook_ready: boolean;
  voice_ready: boolean;
}

export interface TypingStatus {
  language: TypingLanguage;
  input_mode: InputMethodMode;
  preview_mode: TypingPreviewMode;
  output_encoding: OutputEncoding;
  voice_state: VoiceState;
}

export interface GeneralConfig {
  start_with_windows: boolean;
  default_ui_mode: string;
  check_updates: boolean;
}

export interface PhoneticConfig {
  show_preview_window: boolean;
  mode: string;
  tab_browsing: boolean;
  save_candidates: boolean;
  autocorrect_enabled: boolean;
  enable_jo_nukta: boolean;
  pipe_to_dot: boolean;
  smart_quotes: boolean;
}

export interface LayoutsConfig {
  active_layout_id: string;
  full_old_style: boolean;
  old_style_reph: boolean;
  vowel_formatting: boolean;
  fix_chandrabindu: boolean;
  numpad_bangla: boolean;
}

export interface PredictionConfig {
  enabled: boolean;
  max_suggestions: number;
  learn_locally: boolean;
  learning_paused: boolean;
  excluded_apps: string[];
}

export interface VoiceConfig {
  enabled: boolean;
  provider: string;
  language: string;
  push_to_talk: boolean;
  spoken_punctuation: boolean;
  microphone_id: string | null;
  silence_timeout_ms: number;
  max_utterance_ms: number;
  cloud_endpoint: string;
  cloud_model: string;
}

export type VoiceEvent =
  | { StateChanged: { state: VoiceState } }
  | { AudioLevel: { level: number; speech_active: boolean } }
  | { TranscriptInterim: { text: string } }
  | { TranscriptFinal: { text: string } }
  | { Error: { message: string } };

export interface AudioDeviceInfo {
  id: string;
  name: string;
  is_default: boolean;
  sample_rate: number;
  channels: number;
}

export interface VoiceProviderSummary {
  id: string;
  name: string;
  is_offline: boolean;
  supports_bangla: boolean;
  supports_english: boolean;
  available: boolean;
  license: string;
  privacy_note: string;
  limitations: string;
  requires_audio_capture: boolean;
  requires_api_key: boolean;
  model_ready: boolean;
}

export interface VoicePillState {
  state: VoiceState;
  visible: boolean;
  provider_id: string;
  provider_name: string;
  language: string;
  push_to_talk: boolean;
  spoken_punctuation: boolean;
  level: number;
  speech_active: boolean;
  interim_text: string;
  final_text: string;
  error_message: string | null;
  has_api_key: boolean;
}

export type BuiltinThemeId =
  | "liquid-glass"
  | "windows-fluent"
  | "glassmorphism"
  | "material-expressive"
  | "minimalist-swiss"
  | "aurora-gradient"
  | "neumorphism"
  | "cyberpunk"
  | "macos-inspired"
  | "windows-11-light"
  | "windows-11-dark"
  | "brutalist"
  | "retro-pixel";

export type CustomBackgroundPreset =
  | ""
  | "none"
  | "sunrise-mesh"
  | "warm-paper"
  | "midnight-aurora"
  | "slate-grid";

export interface WindowAppearanceOverride {
  theme_id?: string | null;
  color_mode?: ColorMode | null;
  accent_color?: string | null;
  transparency?: number | null;
  blur_enabled?: boolean | null;
  border_radius?: number | null;
  shadow_intensity?: number | null;
}

export type ColorMode = "system" | "light" | "dark";

export interface AppearanceConfig {
  active_theme: string;
  color_mode: ColorMode;
  accent_color: string;
  custom_background: string;
  transparency: number;
  blur_enabled: boolean;
  blur_intensity: number;
  border_radius: number;
  shadow_intensity: number;
  animation_intensity: number;
  bangla_font: string;
  low_performance_mode: boolean;
  no_transparency_mode: boolean;
  reduced_motion: boolean;
  window_overrides: Partial<Record<WindowKind, WindowAppearanceOverride>>;
}

export interface ThemePresetPackage {
  schema_version: number;
  name: string;
  appearance: AppearanceConfig;
}

export interface ShortcutsConfig {
  toggle_language: string;
  toggle_output_encoding: string;
  voice_typing: string;
  on_screen_keyboard: string;
}

export type TopBarDock =
  | "top-center"
  | "top-left"
  | "top-right"
  | "bottom-center";

export type KeyCode =
  | "Oem3"
  | "Digit1"
  | "Digit2"
  | "Digit3"
  | "Digit4"
  | "Digit5"
  | "Digit6"
  | "Digit7"
  | "Digit8"
  | "Digit9"
  | "Digit0"
  | "Minus"
  | "Plus"
  | "Q"
  | "W"
  | "E"
  | "R"
  | "T"
  | "Y"
  | "U"
  | "I"
  | "O"
  | "P"
  | "Oem4"
  | "Oem6"
  | "Oem5"
  | "A"
  | "S"
  | "D"
  | "F"
  | "G"
  | "H"
  | "J"
  | "K"
  | "L"
  | "Oem1"
  | "Oem7"
  | "Z"
  | "X"
  | "C"
  | "V"
  | "B"
  | "N"
  | "M"
  | "Comma"
  | "Period"
  | "Oem2"
  | "Num0"
  | "Num1"
  | "Num2"
  | "Num3"
  | "Num4"
  | "Num5"
  | "Num6"
  | "Num7"
  | "Num8"
  | "Num9"
  | "NumAdd"
  | "NumDecimal"
  | "NumDivide"
  | "NumMultiply"
  | "NumSubtract";

export interface KeySlot {
  normal: string | null;
  shift: string | null;
  alt_gr: string | null;
  shift_alt_gr: string | null;
}

export interface LayoutMetadata {
  name: string;
  version: string;
  developer: string;
  comment: string;
  avro_version: number;
}

export interface LayoutSummary {
  id: string;
  name: string;
  version: string;
  developer: string;
  comment: string;
  is_builtin: boolean;
  is_phonetic: boolean;
}

export interface LayoutDefinition {
  id: string;
  metadata: LayoutMetadata;
  keys: Partial<Record<KeyCode, KeySlot>>;
}

export interface AutoCorrectEntry {
  key: string;
  replacement: string;
}

export interface MisspelledToken {
  word: string;
  start_char: number;
  end_char: number;
  suggestions: string[];
}

export interface SpellCheckReport {
  total_tokens: number;
  misspelled: MisspelledToken[];
}

export interface DiagnosticInfo {
  version: string;
  platform: string;
  config_path: string;
  learning_db_path: string | null;
  personal_dict_path: string | null;
  layouts_dir: string;
  models_dir: string;
  dictionary_word_count: number;
}

export interface ArunConfig {
  general: GeneralConfig;
  phonetic: PhoneticConfig;
  layouts: LayoutsConfig;
  prediction: PredictionConfig;
  voice: VoiceConfig;
  appearance: AppearanceConfig;
  shortcuts: ShortcutsConfig;
}

export type StudioSectionId =
  | "dashboard"
  | "general"
  | "phonetic"
  | "layouts"
  | "prediction"
  | "voice"
  | "appearance"
  | "shortcuts"
  | "dictionary"
  | "tools"
  | "about";

export function formatInputModeLabel(mode: InputMethodMode): string {
  if (mode === "Phonetic") {
    return "Avro Phonetic";
  }
  const id = mode.FixedLayout.id;
  if (id === "probhat") return "Probhat";
  if (id === "national") return "National (Jatiya)";
  if (id === "munir_optima") return "Munir Optima";
  if (id === "avro_easy") return "Avro Easy";
  if (id === "bornona") return "Bornona";
  return id;
}

export function inputModeToKey(mode: InputMethodMode): string {
  return mode === "Phonetic" ? "avrophonetic" : mode.FixedLayout.id;
}

export function keyToInputMode(key: string): InputMethodMode {
  if (key === "avrophonetic" || key === "Phonetic") {
    return "Phonetic";
  }
  return { FixedLayout: { id: key } };
}

export function createDefaultConfig(): ArunConfig {
  return {
    general: {
      start_with_windows: false,
      default_ui_mode: "top-bar",
      check_updates: true,
    },
    phonetic: {
      show_preview_window: true,
      mode: "char-and-dict",
      tab_browsing: true,
      save_candidates: true,
      autocorrect_enabled: true,
      enable_jo_nukta: false,
      pipe_to_dot: true,
      smart_quotes: false,
    },
    layouts: {
      active_layout_id: "avrophonetic",
      full_old_style: false,
      old_style_reph: true,
      vowel_formatting: true,
      fix_chandrabindu: true,
      numpad_bangla: true,
    },
    prediction: {
      enabled: true,
      max_suggestions: 5,
      learn_locally: true,
      learning_paused: false,
      excluded_apps: [],
    },
    voice: {
      enabled: false,
      provider: "web-speech",
      language: "bn-BD",
      push_to_talk: true,
      spoken_punctuation: true,
      microphone_id: null,
      silence_timeout_ms: 1800,
      max_utterance_ms: 30000,
      cloud_endpoint: "",
      cloud_model: "whisper-large-v3-turbo",
    },
    appearance: {
      active_theme: "liquid-glass",
      color_mode: "system",
      accent_color: "#FF6B35",
      custom_background: "",
      transparency: 220,
      blur_enabled: true,
      blur_intensity: 14,
      border_radius: 12,
      shadow_intensity: 50,
      animation_intensity: 70,
      bangla_font: "Kalpurush",
      low_performance_mode: false,
      no_transparency_mode: false,
      reduced_motion: false,
      window_overrides: {},
    },
    shortcuts: {
      toggle_language: "F12",
      toggle_output_encoding: "Shift+F12",
      voice_typing: "Ctrl+Shift+V",
      on_screen_keyboard: "Ctrl+Shift+K",
    },
  };
}

export function createDefaultPredictionStats(): PredictionStats {
  return {
    word_count: 0,
    bigram_count: 0,
    trigram_count: 0,
    memory_bytes: 0,
    learning_paused: false,
    learn_locally: true,
    enabled: true,
    max_suggestions: 5,
  };
}

export function createDefaultVoicePillState(): VoicePillState {
  return {
    state: "Idle",
    visible: false,
    provider_id: "web-speech",
    provider_name: "Browser Web Speech API",
    language: "bn-BD",
    push_to_talk: true,
    spoken_punctuation: true,
    level: 0,
    speech_active: false,
    interim_text: "",
    final_text: "",
    error_message: null,
    has_api_key: false,
  };
}

export function formatMemoryBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0 B";
  }
  if (bytes < 1024) {
    return `${Math.round(bytes)} B`;
  }
  if (bytes < 1024 * 1024) {
    return `~${Math.max(1, Math.round(bytes / 1024))} KB`;
  }
  return `~${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
