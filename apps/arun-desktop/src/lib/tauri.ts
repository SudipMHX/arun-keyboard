import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  type AppInfo,
  type AppearanceConfig,
  type ArunConfig,
  type AudioDeviceInfo,
  type AutoCorrectEntry,
  type CandidateItem,
  type CandidatePopupState,
  createDefaultConfig,
  createDefaultVoicePillState,
  type DiagnosticInfo,
  type HookEnvironmentStatus,
  type InputMethodMode,
  type LayoutDefinition,
  type LayoutSummary,
  type MisspelledToken,
  type PredictionStats,
  type SpellCheckReport,
  type ThemePresetPackage,
  type TopBarDock,
  type TypingPreviewMode,
  type TypingStatus,
  type VoiceEvent,
  type VoicePillState,
  type VoiceProviderSummary,
  type WindowAppearanceOverride,
  type WindowKind,
} from "../types/arun";
import {
  isSafeCustomBackground,
  isSafeFontName,
  isValidHexColor,
  isValidThemeSlug,
} from "./appearance";
import {
  getPreviewLayoutDefinition,
  parseAvroLayoutXmlPreview,
  PREVIEW_BUILTIN_LAYOUTS,
} from "./keyboardLayout";

export const EVENT_CONFIG_UPDATED = "arun://config-updated";
export const EVENT_TYPING_STATUS_CHANGED = "arun://typing-status-changed";
export const EVENT_CANDIDATES_UPDATED = "arun://candidates-updated";
export const EVENT_HOOK_ENVIRONMENT_CHANGED = "arun://hook-environment-changed";
export const EVENT_VOICE_EVENT = "arun://voice-event";
export const EVENT_VOICE_STATUS_CHANGED = "arun://voice-status-changed";

interface TauriWindow extends Window {
  __TAURI_INTERNALS__?: unknown;
}

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    Boolean((window as TauriWindow).__TAURI_INTERNALS__)
  );
}

function createDefaultPreviewCandidates(): CandidatePopupState {
  return {
    visible: true,
    raw_input: "ami",
    selected_index: 0,
    candidates: [
      { text: "আমি", source: "Phonetic", score: 100 },
      { text: "আমী", source: "Dictionary", score: 86 },
      { text: "অমি", source: "Dictionary", score: 72 },
      { text: "ami", source: "Raw", score: 10 },
    ],
    popup_mode: "Composition",
    predictions: [
      { text: "বাংলাদেশ", source: "Prediction", score: 90 },
      { text: "বাঙালি", source: "Prediction", score: 82 },
    ],
    context_word: "আমি",
    caret_available: true,
    target_elevated: false,
    target_process: "notepad.exe",
  };
}

function createDefaultPreviewHookStatus(): HookEnvironmentStatus {
  return {
    hook_installed: false,
    target_elevated: false,
    target_process: null,
    caret_available: true,
  };
}

function createDefaultPreviewLearnedCounts() {
  return {
    word_count: 142,
    bigram_count: 318,
    trigram_count: 96,
    memory_bytes: 78848,
  };
}

function createDefaultPreviewMicrophones(): AudioDeviceInfo[] {
  return [
    {
      id: "Default System Microphone",
      name: "Default System Microphone",
      is_default: true,
      sample_rate: 48000,
      channels: 1,
    },
    {
      id: "USB Headset Microphone",
      name: "USB Headset Microphone",
      is_default: false,
      sample_rate: 16000,
      channels: 1,
    },
  ];
}

function buildPreviewProviders(config: ArunConfig): VoiceProviderSummary[] {
  const cloudEndpointValid =
    config.voice.cloud_endpoint.trim().startsWith("https://") ||
    config.voice.cloud_endpoint.trim().startsWith("http://localhost") ||
    config.voice.cloud_endpoint.trim().startsWith("http://127.0.0.1");
  return [
    {
      id: "web-speech",
      name: "Browser Web Speech API",
      is_offline: false,
      supports_bangla: true,
      supports_english: true,
      available: true,
      license: "Browser / WebView2 built-in",
      privacy_note:
        "Uses the WebView2 SpeechRecognition API; spoken audio is processed by the browser/OS cloud speech service.",
      limitations:
        "In Windows WebView2, SpeechRecognition may fail with a 'network' error or be unavailable depending on region and OS speech policies.",
      requires_audio_capture: false,
      requires_api_key: false,
      model_ready: true,
    },
    {
      id: "local-whisper",
      name: "Local Whisper (whisper.cpp)",
      is_offline: true,
      supports_bangla: true,
      supports_english: true,
      available: false,
      license: "MIT (whisper.cpp)",
      privacy_note:
        "100% offline on-device transcription; no audio leaves your PC.",
      limitations:
        "Requires whisper-cli.exe and a ggml-*.bin model file in %LOCALAPPDATA%\\arun\\models\\whisper.",
      requires_audio_capture: true,
      requires_api_key: false,
      model_ready: false,
    },
    {
      id: "sherpa-onnx",
      name: "Sherpa-ONNX (Offline)",
      is_offline: true,
      supports_bangla: true,
      supports_english: true,
      available: false,
      license: "Apache-2.0 (Sherpa-ONNX)",
      privacy_note:
        "100% offline on-device transcription; no audio leaves your PC.",
      limitations:
        "Requires sherpa-onnx-offline.exe and an ONNX model bundle + tokens.txt in %LOCALAPPDATA%\\arun\\models\\sherpa-onnx.",
      requires_audio_capture: true,
      requires_api_key: false,
      model_ready: false,
    },
    {
      id: "cloud-whisper",
      name: "Cloud Whisper API (BYOK)",
      is_offline: false,
      supports_bangla: true,
      supports_english: true,
      available: cloudEndpointValid,
      license: "OpenAI-compatible REST API (BYOK)",
      privacy_note:
        "Audio segments are uploaded over HTTPS to your configured endpoint; API key stays strictly in RAM.",
      limitations: cloudEndpointValid
        ? "Requires internet access and a valid API key in RAM for remote endpoints."
        : "Configure an https:// transcription endpoint URL (or http://localhost) to enable.",
      requires_audio_capture: true,
      requires_api_key: true,
      model_ready: cloudEndpointValid,
    },
  ];
}

function applyPreviewSpokenPunctuation(
  text: string,
  enabled: boolean,
): string {
  if (!enabled) return text;
  return text
    .replace(/\s+দাঁ[ড়র]ি/g, "।")
    .replace(/\s+কমা/g, ",")
    .replace(/\s+প্রশ্নবোধক/g, "?")
    .replace(/\s*নতুন লাইন\s*/g, "\n");
}

// Stateful standalone preview store for browser-only `pnpm dev` / unit testing
// when the Tauri native host is not present.
let previewConfig: ArunConfig = createDefaultConfig();
let previewStatus: TypingStatus = {
  language: "Bangla",
  input_mode: "Phonetic",
  preview_mode: "ClassicPreview",
  output_encoding: "Unicode",
  voice_state: "Idle",
};
let previewCandidateState: CandidatePopupState = createDefaultPreviewCandidates();
let previewHookStatus: HookEnvironmentStatus = createDefaultPreviewHookStatus();
let previewLearnedCounts = createDefaultPreviewLearnedCounts();
let previewMicrophones: AudioDeviceInfo[] = createDefaultPreviewMicrophones();
let previewVoiceApiKey: string | null = null;
let previewVoiceStatus: VoicePillState = createDefaultVoicePillState();

// Phase 6 preview stores
let previewTopbarVisible = false;
let previewTopbarPosition = { x: 480, y: 12 };
let previewTopbarDock: TopBarDock = "top-center";
let previewOskVisible = false;
let previewMainVisible = true;
let previewCustomLayouts: Record<string, LayoutDefinition> = {};
let previewAutocorrectEntries: AutoCorrectEntry[] = [
  { key: "ami", replacement: "আমি" },
  { key: "arun", replacement: "অরুণ" },
  { key: "bangla", replacement: "বাংলা" },
  { key: "bangladesh", replacement: "বাংলাদেশ" },
  { key: "bristy", replacement: "বৃষ্টি" },
  { key: "shonar", replacement: "সোনার" },
  { key: "tumi", replacement: "তুমি" },
];
let previewPersonalWords: string[] = ["অরুণ", "প্রভাত", "বাংলাদেশ"];

const PREVIEW_KNOWN_WORDS = new Set([
  "আমি",
  "তুমি",
  "আমার",
  "সোনার",
  "বাংলা",
  "বাংলাদেশ",
  "ভালোবাসি",
  "অরুণ",
  "প্রভাত",
  "ভাষা",
  "কবিতা",
  "নতুন",
  "দেশ",
  "বৃষ্টি",
]);

const configListeners = new Set<(config: ArunConfig) => void>();
const statusListeners = new Set<(status: TypingStatus) => void>();
const candidateListeners = new Set<(state: CandidatePopupState) => void>();
const hookStatusListeners = new Set<(status: HookEnvironmentStatus) => void>();
const voiceEventListeners = new Set<(event: VoiceEvent) => void>();
const voiceStatusListeners = new Set<(state: VoicePillState) => void>();

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function emitPreviewConfig(config: ArunConfig): void {
  const snapshot = clone(config);
  for (const listener of configListeners) {
    listener(snapshot);
  }
}

function emitPreviewStatus(status: TypingStatus): void {
  const snapshot = clone(status);
  for (const listener of statusListeners) {
    listener(snapshot);
  }
}

function emitPreviewCandidates(state: CandidatePopupState): void {
  const snapshot = clone(state);
  for (const listener of candidateListeners) {
    listener(snapshot);
  }
}

function emitPreviewVoiceEvent(event: VoiceEvent): void {
  const snapshot = clone(event);
  for (const listener of voiceEventListeners) {
    listener(snapshot);
  }
}

function emitPreviewVoiceStatus(state: VoicePillState): void {
  const snapshot = clone(state);
  for (const listener of voiceStatusListeners) {
    listener(snapshot);
  }
}

function syncPreviewVoiceFromConfig(): void {
  const providers = buildPreviewProviders(previewConfig);
  const active = providers.find((p) => p.id === previewConfig.voice.provider);
  previewVoiceStatus = {
    ...previewVoiceStatus,
    provider_id: previewConfig.voice.provider,
    provider_name: active?.name ?? previewConfig.voice.provider,
    language: previewConfig.voice.language,
    push_to_talk: previewConfig.voice.push_to_talk,
    spoken_punctuation: previewConfig.voice.spoken_punctuation,
    has_api_key: previewVoiceApiKey !== null,
  };
  if (!previewConfig.voice.enabled) {
    previewVoiceStatus.state = "Idle";
    previewVoiceStatus.visible = false;
    previewVoiceStatus.level = 0;
    previewVoiceStatus.speech_active = false;
    previewStatus = { ...previewStatus, voice_state: "Idle" };
  }
}

export function resetPreviewStoreForTests(): void {
  previewConfig = createDefaultConfig();
  previewStatus = {
    language: "Bangla",
    input_mode: "Phonetic",
    preview_mode: "ClassicPreview",
    output_encoding: "Unicode",
    voice_state: "Idle",
  };
  previewCandidateState = createDefaultPreviewCandidates();
  previewHookStatus = createDefaultPreviewHookStatus();
  previewLearnedCounts = createDefaultPreviewLearnedCounts();
  previewMicrophones = createDefaultPreviewMicrophones();
  previewVoiceApiKey = null;
  previewVoiceStatus = createDefaultVoicePillState();
  previewTopbarVisible = false;
  previewTopbarPosition = { x: 480, y: 12 };
  previewTopbarDock = "top-center";
  previewOskVisible = false;
  previewMainVisible = true;
  previewCustomLayouts = {};
  previewAutocorrectEntries = [
    { key: "ami", replacement: "আমি" },
    { key: "arun", replacement: "অরুণ" },
    { key: "bangla", replacement: "বাংলা" },
    { key: "bangladesh", replacement: "বাংলাদেশ" },
    { key: "bristy", replacement: "বৃষ্টি" },
    { key: "shonar", replacement: "সোনার" },
    { key: "tumi", replacement: "তুমি" },
  ];
  previewPersonalWords = ["অরুণ", "প্রভাত", "বাংলাদেশ"];
  configListeners.clear();
  statusListeners.clear();
  candidateListeners.clear();
  hookStatusListeners.clear();
  voiceEventListeners.clear();
  voiceStatusListeners.clear();
}

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauriRuntime()) {
    const providers = buildPreviewProviders(previewConfig);
    return {
      name: "ARUN",
      bangla_name: "অরুণ",
      version: "0.1.0",
      platform: "windows",
      hook_ready: false,
      voice_ready: providers.some((p) => p.available),
    };
  }
  return invoke<AppInfo>("get_app_info");
}

export async function getConfig(): Promise<ArunConfig> {
  if (!isTauriRuntime()) {
    return clone(previewConfig);
  }
  return invoke<ArunConfig>("get_config");
}

export async function updateConfig(config: ArunConfig): Promise<ArunConfig> {
  if (!isTauriRuntime()) {
    previewConfig = clone(config);
    previewStatus = {
      ...previewStatus,
      input_mode:
        previewConfig.layouts.active_layout_id === "avrophonetic"
          ? "Phonetic"
          : { FixedLayout: { id: previewConfig.layouts.active_layout_id } },
      preview_mode: previewConfig.phonetic.show_preview_window
        ? "ClassicPreview"
        : "LiveInline",
    };
    syncPreviewVoiceFromConfig();
    emitPreviewConfig(previewConfig);
    emitPreviewStatus(previewStatus);
    emitPreviewVoiceStatus(previewVoiceStatus);
    return clone(previewConfig);
  }
  return invoke<ArunConfig>("update_config", { config });
}

export async function resetConfig(): Promise<ArunConfig> {
  if (!isTauriRuntime()) {
    return updateConfig(createDefaultConfig());
  }
  return invoke<ArunConfig>("reset_config");
}

export async function getTypingStatus(): Promise<TypingStatus> {
  if (!isTauriRuntime()) {
    return clone(previewStatus);
  }
  return invoke<TypingStatus>("get_typing_status");
}

export async function toggleTypingLanguage(): Promise<TypingStatus> {
  if (!isTauriRuntime()) {
    previewStatus = {
      ...previewStatus,
      language: previewStatus.language === "Bangla" ? "English" : "Bangla",
    };
    emitPreviewStatus(previewStatus);
    return clone(previewStatus);
  }
  return invoke<TypingStatus>("toggle_typing_language");
}

export async function setInputMode(mode: InputMethodMode): Promise<TypingStatus> {
  if (!isTauriRuntime()) {
    previewConfig = {
      ...previewConfig,
      layouts: {
        ...previewConfig.layouts,
        active_layout_id:
          mode === "Phonetic" ? "avrophonetic" : mode.FixedLayout.id,
      },
    };
    previewStatus = {
      ...previewStatus,
      input_mode: mode,
    };
    emitPreviewStatus(previewStatus);
    return clone(previewStatus);
  }
  return invoke<TypingStatus>("set_input_mode", { mode });
}

export async function toggleOutputEncoding(): Promise<TypingStatus> {
  if (!isTauriRuntime()) {
    previewStatus = {
      ...previewStatus,
      output_encoding:
        previewStatus.output_encoding === "Unicode" ? "BijoyAnsi" : "Unicode",
    };
    emitPreviewStatus(previewStatus);
    return clone(previewStatus);
  }
  return invoke<TypingStatus>("toggle_output_encoding");
}

export async function setPreviewMode(
  mode: TypingPreviewMode,
): Promise<TypingStatus> {
  if (!isTauriRuntime()) {
    previewConfig = {
      ...previewConfig,
      phonetic: {
        ...previewConfig.phonetic,
        show_preview_window: mode === "ClassicPreview",
      },
    };
    previewStatus = {
      ...previewStatus,
      preview_mode: mode,
    };
    emitPreviewConfig(previewConfig);
    emitPreviewStatus(previewStatus);
    return clone(previewStatus);
  }
  return invoke<TypingStatus>("set_preview_mode", { mode });
}

export async function getCandidateState(): Promise<CandidatePopupState> {
  if (!isTauriRuntime()) {
    return clone(previewCandidateState);
  }
  return invoke<CandidatePopupState>("get_candidate_state");
}

export async function selectCandidate(index: number): Promise<void> {
  if (!isTauriRuntime()) {
    if (index >= 0 && index < previewCandidateState.candidates.length) {
      previewCandidateState = {
        ...previewCandidateState,
        selected_index: index,
      };
      emitPreviewCandidates(previewCandidateState);
    }
    return;
  }
  return invoke<void>("select_candidate", { index });
}

export async function commitCandidate(): Promise<void> {
  if (!isTauriRuntime()) {
    previewCandidateState = {
      ...previewCandidateState,
      visible: false,
      raw_input: "",
      selected_index: 0,
      candidates: [],
      popup_mode: "Composition",
      predictions: [],
      context_word: null,
    };
    emitPreviewCandidates(previewCandidateState);
    return;
  }
  return invoke<void>("commit_candidate");
}

export async function dismissCandidate(): Promise<void> {
  if (!isTauriRuntime()) {
    previewCandidateState = {
      ...previewCandidateState,
      visible: false,
      raw_input: "",
      selected_index: 0,
      candidates: [],
      popup_mode: "Composition",
      predictions: [],
      context_word: null,
    };
    emitPreviewCandidates(previewCandidateState);
    return;
  }
  return invoke<void>("dismiss_candidate");
}

export async function selectPrediction(index: number): Promise<void> {
  if (!isTauriRuntime()) {
    if (
      previewCandidateState.popup_mode === "Prediction" &&
      index >= 0 &&
      index < previewCandidateState.predictions.length
    ) {
      const chosen = previewCandidateState.predictions[index];
      previewCandidateState = {
        ...previewCandidateState,
        visible: false,
        raw_input: "",
        selected_index: 0,
        candidates: [],
        popup_mode: "Composition",
        predictions: [],
        context_word: chosen.text,
      };
      emitPreviewCandidates(previewCandidateState);
    }
    return;
  }
  return invoke<void>("select_prediction", { index });
}

function buildPreviewPredictionStats(): PredictionStats {
  return {
    ...previewLearnedCounts,
    learning_paused: previewConfig.prediction.learning_paused,
    learn_locally: previewConfig.prediction.learn_locally,
    enabled: previewConfig.prediction.enabled,
    max_suggestions: previewConfig.prediction.max_suggestions,
  };
}

export async function clearLearnedHistory(): Promise<PredictionStats> {
  if (!isTauriRuntime()) {
    previewLearnedCounts = {
      word_count: 0,
      bigram_count: 0,
      trigram_count: 0,
      memory_bytes: 16384,
    };
    return buildPreviewPredictionStats();
  }
  return invoke<PredictionStats>("clear_learned_history");
}

export async function getPredictionStats(): Promise<PredictionStats> {
  if (!isTauriRuntime()) {
    return buildPreviewPredictionStats();
  }
  return invoke<PredictionStats>("get_prediction_stats");
}

export async function setLearningPaused(paused: boolean): Promise<ArunConfig> {
  if (!isTauriRuntime()) {
    previewConfig = {
      ...previewConfig,
      prediction: {
        ...previewConfig.prediction,
        learning_paused: paused,
      },
    };
    emitPreviewConfig(previewConfig);
    return clone(previewConfig);
  }
  return invoke<ArunConfig>("set_learning_paused", { paused });
}

export async function getHookStatus(): Promise<HookEnvironmentStatus> {
  if (!isTauriRuntime()) {
    return clone(previewHookStatus);
  }
  return invoke<HookEnvironmentStatus>("get_hook_status");
}

export async function listVoiceMicrophones(): Promise<AudioDeviceInfo[]> {
  if (!isTauriRuntime()) {
    return clone(previewMicrophones);
  }
  return invoke<AudioDeviceInfo[]>("list_voice_microphones");
}

export async function listVoiceProviders(): Promise<VoiceProviderSummary[]> {
  if (!isTauriRuntime()) {
    return buildPreviewProviders(previewConfig);
  }
  return invoke<VoiceProviderSummary[]>("list_voice_providers");
}

export async function getVoiceStatus(): Promise<VoicePillState> {
  if (!isTauriRuntime()) {
    return clone(previewVoiceStatus);
  }
  return invoke<VoicePillState>("get_voice_status");
}

export async function startVoiceTyping(): Promise<VoicePillState> {
  if (!isTauriRuntime()) {
    if (previewConfig.voice.provider === "cloud-whisper") {
      const endpoint = previewConfig.voice.cloud_endpoint.trim();
      const isLoopback =
        endpoint.startsWith("http://localhost") ||
        endpoint.startsWith("http://127.0.0.1");
      if (!endpoint) {
        const msg = "cloud transcription endpoint URL must not be empty";
        return reportVoiceError(msg);
      }
      if (!isLoopback && !previewVoiceApiKey) {
        const msg =
          "API key is required for remote Cloud Whisper transcription";
        return reportVoiceError(msg);
      }
    }
    syncPreviewVoiceFromConfig();
    previewVoiceStatus = {
      ...previewVoiceStatus,
      state: "Listening",
      visible: true,
      level: 0,
      speech_active: false,
      interim_text: "",
      error_message: null,
    };
    previewStatus = { ...previewStatus, voice_state: "Listening" };
    emitPreviewStatus(previewStatus);
    emitPreviewVoiceEvent({ StateChanged: { state: "Listening" } });
    emitPreviewVoiceStatus(previewVoiceStatus);
    return clone(previewVoiceStatus);
  }
  return invoke<VoicePillState>("start_voice_typing");
}

export async function stopVoiceTyping(): Promise<VoicePillState> {
  if (!isTauriRuntime()) {
    previewVoiceStatus = {
      ...previewVoiceStatus,
      state: "Idle",
      visible: false,
      level: 0,
      speech_active: false,
      interim_text: "",
    };
    previewStatus = { ...previewStatus, voice_state: "Idle" };
    emitPreviewStatus(previewStatus);
    emitPreviewVoiceEvent({ StateChanged: { state: "Idle" } });
    emitPreviewVoiceStatus(previewVoiceStatus);
    return clone(previewVoiceStatus);
  }
  return invoke<VoicePillState>("stop_voice_typing");
}

export async function toggleVoiceTyping(): Promise<VoicePillState> {
  if (!isTauriRuntime()) {
    if (
      previewVoiceStatus.state === "Listening" ||
      previewVoiceStatus.state === "Processing"
    ) {
      return stopVoiceTyping();
    }
    return startVoiceTyping();
  }
  return invoke<VoicePillState>("toggle_voice_typing");
}

export async function setVoiceApiKey(apiKey: string): Promise<VoicePillState> {
  if (!isTauriRuntime()) {
    const trimmed = apiKey.trim();
    previewVoiceApiKey = trimmed.length > 0 ? trimmed : null;
    previewVoiceStatus = {
      ...previewVoiceStatus,
      has_api_key: previewVoiceApiKey !== null,
    };
    emitPreviewVoiceStatus(previewVoiceStatus);
    return clone(previewVoiceStatus);
  }
  return invoke<VoicePillState>("set_voice_api_key", { apiKey });
}

export async function submitVoiceTranscript(
  text: string,
  isFinal: boolean,
): Promise<VoicePillState> {
  if (!isTauriRuntime()) {
    if (!isFinal) {
      previewVoiceStatus = {
        ...previewVoiceStatus,
        interim_text: text,
      };
      emitPreviewVoiceEvent({ TranscriptInterim: { text } });
      emitPreviewVoiceStatus(previewVoiceStatus);
      return clone(previewVoiceStatus);
    }

    const punctuated = applyPreviewSpokenPunctuation(
      text,
      previewConfig.voice.spoken_punctuation,
    );
    previewVoiceStatus = {
      ...previewVoiceStatus,
      interim_text: "",
      final_text: punctuated,
      error_message: null,
    };
    emitPreviewVoiceEvent({ TranscriptFinal: { text: punctuated } });
    emitPreviewVoiceStatus(previewVoiceStatus);
    return clone(previewVoiceStatus);
  }
  return invoke<VoicePillState>("submit_voice_transcript", { text, isFinal });
}

export async function reportVoiceError(
  message: string,
): Promise<VoicePillState> {
  if (!isTauriRuntime()) {
    previewVoiceStatus = {
      ...previewVoiceStatus,
      state: "Error",
      visible: true,
      level: 0,
      speech_active: false,
      error_message: message,
    };
    previewStatus = { ...previewStatus, voice_state: "Error" };
    emitPreviewStatus(previewStatus);
    emitPreviewVoiceEvent({ Error: { message } });
    emitPreviewVoiceStatus(previewVoiceStatus);
    return clone(previewVoiceStatus);
  }
  return invoke<VoicePillState>("report_voice_error", { message });
}

export async function dismissVoiceError(): Promise<VoicePillState> {
  if (!isTauriRuntime()) {
    previewVoiceStatus = {
      ...previewVoiceStatus,
      state: "Idle",
      visible: false,
      level: 0,
      speech_active: false,
      interim_text: "",
      error_message: null,
    };
    previewStatus = { ...previewStatus, voice_state: "Idle" };
    emitPreviewStatus(previewStatus);
    emitPreviewVoiceEvent({ StateChanged: { state: "Idle" } });
    emitPreviewVoiceStatus(previewVoiceStatus);
    return clone(previewVoiceStatus);
  }
  return invoke<VoicePillState>("dismiss_voice_error");
}

export async function subscribeConfigUpdated(
  handler: (config: ArunConfig) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    configListeners.add(handler);
    return () => {
      configListeners.delete(handler);
    };
  }
  return listen<ArunConfig>(EVENT_CONFIG_UPDATED, (event) => {
    handler(event.payload);
  });
}

export async function subscribeTypingStatusChanged(
  handler: (status: TypingStatus) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    statusListeners.add(handler);
    return () => {
      statusListeners.delete(handler);
    };
  }
  return listen<TypingStatus>(EVENT_TYPING_STATUS_CHANGED, (event) => {
    handler(event.payload);
  });
}

export async function subscribeCandidatesUpdated(
  handler: (state: CandidatePopupState) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    candidateListeners.add(handler);
    return () => {
      candidateListeners.delete(handler);
    };
  }
  return listen<CandidatePopupState>(EVENT_CANDIDATES_UPDATED, (event) => {
    handler(event.payload);
  });
}

export async function subscribeHookEnvironmentChanged(
  handler: (status: HookEnvironmentStatus) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    hookStatusListeners.add(handler);
    return () => {
      hookStatusListeners.delete(handler);
    };
  }
  return listen<HookEnvironmentStatus>(
    EVENT_HOOK_ENVIRONMENT_CHANGED,
    (event) => {
      handler(event.payload);
    },
  );
}

export async function subscribeVoiceEvent(
  handler: (event: VoiceEvent) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    voiceEventListeners.add(handler);
    return () => {
      voiceEventListeners.delete(handler);
    };
  }
  return listen<VoiceEvent>(EVENT_VOICE_EVENT, (event) => {
    handler(event.payload);
  });
}

export async function subscribeVoiceStatusChanged(
  handler: (state: VoicePillState) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    voiceStatusListeners.add(handler);
    return () => {
      voiceStatusListeners.delete(handler);
    };
  }
  return listen<VoicePillState>(EVENT_VOICE_STATUS_CHANGED, (event) => {
    handler(event.payload);
  });
}

// ---------------------------------------------------------------------------
// Phase 6 Overlay Windows, Layouts, Phonetic Preview, Dictionaries, & Tools
// ---------------------------------------------------------------------------

export async function showTopbar(): Promise<void> {
  if (!isTauriRuntime()) {
    previewTopbarVisible = true;
    return;
  }
  return invoke<void>("show_topbar");
}

export async function hideTopbar(): Promise<void> {
  if (!isTauriRuntime()) {
    previewTopbarVisible = false;
    return;
  }
  return invoke<void>("hide_topbar");
}

export async function toggleTopbar(): Promise<boolean> {
  if (!isTauriRuntime()) {
    previewTopbarVisible = !previewTopbarVisible;
    return previewTopbarVisible;
  }
  return invoke<boolean>("toggle_topbar");
}

export async function setTopbarPosition(x: number, y: number): Promise<void> {
  if (!isTauriRuntime()) {
    previewTopbarPosition = { x: Math.round(x), y: Math.round(y) };
    return;
  }
  return invoke<void>("set_topbar_position", {
    x: Math.round(x),
    y: Math.round(y),
  });
}

export async function moveTopbarBy(dx: number, dy: number): Promise<void> {
  if (!isTauriRuntime()) {
    previewTopbarPosition = {
      x: previewTopbarPosition.x + Math.round(dx),
      y: previewTopbarPosition.y + Math.round(dy),
    };
    return;
  }
  return invoke<void>("move_topbar_by", {
    dx: Math.round(dx),
    dy: Math.round(dy),
  });
}

export async function dockTopbar(dock: TopBarDock): Promise<void> {
  if (!isTauriRuntime()) {
    previewTopbarDock = dock;
    return;
  }
  return invoke<void>("dock_topbar", { dock });
}

export function getPreviewOverlayStateForTests() {
  return {
    topbarVisible: previewTopbarVisible,
    topbarPosition: { ...previewTopbarPosition },
    topbarDock: previewTopbarDock,
    oskVisible: previewOskVisible,
    mainVisible: previewMainVisible,
  };
}

export async function showOsk(): Promise<void> {
  if (!isTauriRuntime()) {
    previewOskVisible = true;
    return;
  }
  return invoke<void>("show_osk");
}

export async function hideOsk(): Promise<void> {
  if (!isTauriRuntime()) {
    previewOskVisible = false;
    return;
  }
  return invoke<void>("hide_osk");
}

export async function toggleOsk(): Promise<boolean> {
  if (!isTauriRuntime()) {
    previewOskVisible = !previewOskVisible;
    return previewOskVisible;
  }
  return invoke<boolean>("toggle_osk");
}

export async function oskInjectText(text: string): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("osk_inject_text", { text });
}

export async function oskSendKey(
  key: "backspace" | "space" | "enter" | "tab" | string,
): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("osk_send_key", { key });
}

export async function showMainWindow(): Promise<void> {
  if (!isTauriRuntime()) {
    previewMainVisible = true;
    return;
  }
  return invoke<void>("show_main_window");
}

export async function hideMainWindow(): Promise<void> {
  if (!isTauriRuntime()) {
    previewMainVisible = false;
    return;
  }
  return invoke<void>("hide_main_window");
}

export async function listLayouts(): Promise<LayoutSummary[]> {
  if (!isTauriRuntime()) {
    const customSummaries: LayoutSummary[] = Object.values(
      previewCustomLayouts,
    ).map((def) => ({
      id: def.id,
      name: def.metadata.name || def.id,
      version: def.metadata.version,
      developer: def.metadata.developer,
      comment: def.metadata.comment,
      is_builtin: false,
      is_phonetic: false,
    }));
    return [...PREVIEW_BUILTIN_LAYOUTS, ...customSummaries];
  }
  return invoke<LayoutSummary[]>("list_layouts");
}

export async function getLayoutDefinition(
  layoutId: string,
): Promise<LayoutDefinition> {
  if (!isTauriRuntime()) {
    const custom = previewCustomLayouts[layoutId.trim().toLowerCase()];
    if (custom) return clone(custom);
    const builtin = getPreviewLayoutDefinition(layoutId);
    if (builtin) return clone(builtin);
    throw new Error(`Layout '${layoutId}' not found`);
  }
  return invoke<LayoutDefinition>("get_layout_definition", { layoutId });
}

export async function importAvrolayoutXml(
  fileName: string,
  xmlContent: string,
): Promise<LayoutSummary> {
  if (!isTauriRuntime()) {
    const def = parseAvroLayoutXmlPreview(fileName, xmlContent);
    if (PREVIEW_BUILTIN_LAYOUTS.some((b) => b.id === def.id)) {
      throw new Error(
        `cannot overwrite built-in layout '${def.id}'; choose a distinct file name`,
      );
    }
    previewCustomLayouts[def.id] = def;
    return {
      id: def.id,
      name: def.metadata.name || def.id,
      version: def.metadata.version,
      developer: def.metadata.developer,
      comment: def.metadata.comment,
      is_builtin: false,
      is_phonetic: false,
    };
  }
  return invoke<LayoutSummary>("import_avrolayout_xml", {
    fileName,
    xmlContent,
  });
}

const PREVIEW_PHONETIC_SAMPLES: Record<string, CandidateItem[]> = {
  ami: [
    { text: "আমি", source: "Phonetic", score: 100 },
    { text: "আমী", source: "Dictionary", score: 85 },
    { text: "অমি", source: "Dictionary", score: 70 },
  ],
  arun: [
    { text: "অরুণ", source: "Phonetic", score: 100 },
    { text: "আরুন", source: "Dictionary", score: 82 },
  ],
  bangla: [
    { text: "বাংলা", source: "Phonetic", score: 100 },
    { text: "বাঙলা", source: "Dictionary", score: 78 },
  ],
  bangladesh: [
    { text: "বাংলাদেশ", source: "AutoCorrect", score: 100 },
  ],
  tumi: [{ text: "তুমি", source: "Phonetic", score: 100 }],
  sonar: [{ text: "সোনার", source: "Phonetic", score: 100 }],
  desh: [{ text: "দেশ", source: "Phonetic", score: 100 }],
};

export async function previewPhonetic(input: string): Promise<CandidateItem[]> {
  if (!isTauriRuntime()) {
    const trimmed = input.trim().toLowerCase();
    if (!trimmed) return [];
    const sample = PREVIEW_PHONETIC_SAMPLES[trimmed];
    if (sample) return clone(sample);
    const acMatch = previewAutocorrectEntries.find(
      (e) => e.key.toLowerCase() === trimmed,
    );
    if (acMatch) {
      return [
        { text: acMatch.replacement, source: "AutoCorrect", score: 100 },
        { text: input, source: "Raw", score: 10 },
      ];
    }
    return [
      { text: input, source: "Phonetic", score: 90 },
      { text: input, source: "Raw", score: 10 },
    ];
  }
  return invoke<CandidateItem[]>("preview_phonetic", { input });
}

const VALID_HOTKEY_KEYS = new Set([
  "SPACE",
  "TAB",
  "ENTER",
  "ESC",
  "ESCAPE",
  "BACKSPACE",
  "INSERT",
  "DELETE",
  "HOME",
  "END",
  "PAGEUP",
  "PAGEDOWN",
  "UP",
  "DOWN",
  "LEFT",
  "RIGHT",
  "CAPSLOCK",
  "SCROLLLOCK",
  "PAUSE",
  "PRINTSCREEN",
  "`",
  ";",
  "=",
  ",",
  "-",
  ".",
  "/",
  "[",
  "\\",
  "]",
  "'",
]);

function normalizeHotkeyTokenPreview(token: string): string | null {
  const upper = token.trim().toUpperCase();
  if (/^[A-Z0-9]$/.test(upper)) return upper;
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(upper)) return upper;
  if (VALID_HOTKEY_KEYS.has(upper)) {
    if (upper === "ESCAPE") return "Esc";
    if (upper.length <= 1) return upper;
    return upper.charAt(0) + upper.slice(1).toLowerCase();
  }
  return null;
}

export async function validateHotkey(binding: string): Promise<string> {
  if (!isTauriRuntime()) {
    const tokens = binding
      .split("+")
      .map((t) => t.trim())
      .filter(Boolean);
    if (tokens.length === 0) {
      throw new Error("Shortcut binding cannot be empty.");
    }
    let ctrl = false;
    let shift = false;
    let alt = false;
    let win = false;
    let keyName: string | null = null;
    for (const token of tokens) {
      const low = token.toLowerCase();
      if (low === "ctrl" || low === "control") ctrl = true;
      else if (low === "shift") shift = true;
      else if (low === "alt") alt = true;
      else if (low === "win" || low === "meta" || low === "super") win = true;
      else if (keyName === null) {
        keyName = normalizeHotkeyTokenPreview(token);
        if (!keyName) {
          throw new Error(
            `Invalid hotkey binding "${binding}". Use modifiers (Ctrl, Shift, Alt, Win) plus a valid key.`,
          );
        }
      } else {
        throw new Error(
          `Invalid hotkey binding "${binding}": multiple primary keys specified.`,
        );
      }
    }
    if (!keyName) {
      throw new Error(
        `Invalid hotkey binding "${binding}": missing primary key.`,
      );
    }
    const parts: string[] = [];
    if (ctrl) parts.push("Ctrl");
    if (shift) parts.push("Shift");
    if (alt) parts.push("Alt");
    if (win) parts.push("Win");
    parts.push(keyName);
    return parts.join("+");
  }
  return invoke<string>("validate_hotkey", { binding });
}

export async function searchAutocorrect(
  query: string,
  limit = 50,
): Promise<AutoCorrectEntry[]> {
  if (!isTauriRuntime()) {
    if (limit <= 0) return [];
    const q = query.trim().toLowerCase();
    if (!q) return clone(previewAutocorrectEntries.slice(0, limit));
    const prefix = previewAutocorrectEntries.filter((e) =>
      e.key.toLowerCase().startsWith(q),
    );
    const other = previewAutocorrectEntries.filter(
      (e) =>
        !e.key.toLowerCase().startsWith(q) &&
        (e.key.toLowerCase().includes(q) ||
          e.replacement.toLowerCase().includes(q)),
    );
    return clone([...prefix, ...other].slice(0, limit));
  }
  return invoke<AutoCorrectEntry[]>("search_autocorrect", { query, limit });
}

export async function upsertAutocorrectEntry(
  key: string,
  replacement: string,
): Promise<void> {
  if (!isTauriRuntime()) {
    const cleanKey = key.trim();
    const cleanReplacement = replacement.trim();
    if (!cleanKey || cleanKey.startsWith("/") || /\s/.test(cleanKey)) {
      throw new Error(
        "autocorrect key must be non-empty, must not contain whitespace, and cannot start with '/'",
      );
    }
    if (!cleanReplacement || /[\r\n]/.test(cleanReplacement)) {
      throw new Error(
        "autocorrect replacement must be non-empty and single-line",
      );
    }
    const idx = previewAutocorrectEntries.findIndex((e) => e.key === cleanKey);
    if (idx >= 0) {
      previewAutocorrectEntries[idx] = {
        key: cleanKey,
        replacement: cleanReplacement,
      };
    } else {
      previewAutocorrectEntries.push({
        key: cleanKey,
        replacement: cleanReplacement,
      });
      previewAutocorrectEntries.sort((a, b) => a.key.localeCompare(b.key));
    }
    return;
  }
  return invoke<void>("upsert_autocorrect_entry", { key, replacement });
}

export async function removeAutocorrectEntry(key: string): Promise<boolean> {
  if (!isTauriRuntime()) {
    const cleanKey = key.trim();
    const prevLen = previewAutocorrectEntries.length;
    previewAutocorrectEntries = previewAutocorrectEntries.filter(
      (e) => e.key !== cleanKey,
    );
    return previewAutocorrectEntries.length !== prevLen;
  }
  return invoke<boolean>("remove_autocorrect_entry", { key });
}

export async function listPersonalWords(): Promise<string[]> {
  if (!isTauriRuntime()) {
    return [...previewPersonalWords].sort();
  }
  return invoke<string[]>("list_personal_words");
}

export async function addPersonalWord(word: string): Promise<boolean> {
  if (!isTauriRuntime()) {
    const clean = word.trim();
    if (!clean) {
      throw new Error("Personal word cannot be empty.");
    }
    if (previewPersonalWords.includes(clean)) return false;
    previewPersonalWords.push(clean);
    previewPersonalWords.sort();
    return true;
  }
  return invoke<boolean>("add_personal_word", { word });
}

export async function removePersonalWord(word: string): Promise<boolean> {
  if (!isTauriRuntime()) {
    const clean = word.trim();
    const prevLen = previewPersonalWords.length;
    previewPersonalWords = previewPersonalWords.filter((w) => w !== clean);
    return previewPersonalWords.length !== prevLen;
  }
  return invoke<boolean>("remove_personal_word", { word });
}

const PREVIEW_UNICODE_TO_BIJOY_SAMPLES: [string, string][] = [
  ["আমি বাংলায় গান গাই", "Avwg evsjvq Mvb MvB"],
  ["আমি", "Avwg"],
  ["বাংলা", "evsjv"],
  ["অরুণ", "AiæY"],
  ["।", "|"],
];

export async function convertUnicodeToBijoy(text: string): Promise<string> {
  if (!isTauriRuntime()) {
    let out = text;
    for (const [uni, bij] of PREVIEW_UNICODE_TO_BIJOY_SAMPLES) {
      out = out.split(uni).join(bij);
    }
    return out;
  }
  return invoke<string>("convert_unicode_to_bijoy", { text });
}

export async function convertBijoyToUnicode(text: string): Promise<string> {
  if (!isTauriRuntime()) {
    let out = text;
    for (const [uni, bij] of PREVIEW_UNICODE_TO_BIJOY_SAMPLES) {
      out = out.split(bij).join(uni);
    }
    return out;
  }
  return invoke<string>("convert_bijoy_to_unicode", { text });
}

export async function checkSpelling(text: string): Promise<SpellCheckReport> {
  if (!isTauriRuntime()) {
    const matches = Array.from(text.matchAll(/[\u0980-\u09EF\u09F0\u09F1]+/g));
    const personalSet = new Set(previewPersonalWords);
    const misspelled: MisspelledToken[] = [];
    for (const m of matches) {
      const word = m[0];
      if (!word || word === "।" || word === "॥") continue;
      if (!PREVIEW_KNOWN_WORDS.has(word) && !personalSet.has(word)) {
        const start = m.index ?? 0;
        misspelled.push({
          word,
          start_char: start,
          end_char: start + word.length,
          suggestions: ["বাংলা", "অরুণ", "আমি"].slice(0, 3),
        });
      }
    }
    return {
      total_tokens: matches.length,
      misspelled,
    };
  }
  return invoke<SpellCheckReport>("check_spelling", { text });
}

export async function getDiagnosticInfo(): Promise<DiagnosticInfo> {
  if (!isTauriRuntime()) {
    return {
      version: "0.1.0",
      platform: "windows",
      config_path: "%APPDATA%\\arun\\config.toml",
      learning_db_path: "%LOCALAPPDATA%\\arun\\learning.db",
      personal_dict_path: "%LOCALAPPDATA%\\arun\\personal_dict.txt",
      layouts_dir: "%APPDATA%\\arun\\layouts",
      models_dir: "%LOCALAPPDATA%\\arun\\models",
      dictionary_word_count: 148200,
    };
  }
  return invoke<DiagnosticInfo>("get_diagnostic_info");
}

const MAX_THEME_PRESET_BYTES = 128 * 1024;
const VALID_WINDOW_KINDS: readonly WindowKind[] = [
  "Main",
  "TopBar",
  "Candidate",
  "Voice",
  "OnScreenKeyboard",
];

function validateWindowOverride(
  windowKey: string,
  override: WindowAppearanceOverride,
): void {
  if (!(VALID_WINDOW_KINDS as readonly string[]).includes(windowKey)) {
    throw new Error(
      `window_overrides contains unknown window key "${windowKey}"`,
    );
  }
  if (override.theme_id != null && !isValidThemeSlug(override.theme_id)) {
    throw new Error(
      `window_overrides.theme_id must be a lowercase slug (got "${override.theme_id}")`,
    );
  }
  if (
    override.color_mode != null &&
    !["system", "light", "dark"].includes(override.color_mode)
  ) {
    throw new Error(
      `window_overrides.color_mode must be "system", "light", or "dark" (got "${override.color_mode}")`,
    );
  }
  if (
    override.accent_color != null &&
    !isValidHexColor(override.accent_color)
  ) {
    throw new Error(
      `window_overrides.accent_color must be a valid hex color (got "${override.accent_color}")`,
    );
  }
  if (
    override.transparency != null &&
    (!Number.isInteger(override.transparency) ||
      override.transparency < 0 ||
      override.transparency > 255)
  ) {
    throw new Error(
      `window_overrides.transparency must be in 0..=255 (got ${override.transparency})`,
    );
  }
  if (
    override.border_radius != null &&
    (!Number.isInteger(override.border_radius) ||
      override.border_radius < 0 ||
      override.border_radius > 32)
  ) {
    throw new Error(
      `window_overrides.border_radius must be <= 32 (got ${override.border_radius})`,
    );
  }
  if (
    override.shadow_intensity != null &&
    (!Number.isInteger(override.shadow_intensity) ||
      override.shadow_intensity < 0 ||
      override.shadow_intensity > 100)
  ) {
    throw new Error(
      `window_overrides.shadow_intensity must be <= 100 (got ${override.shadow_intensity})`,
    );
  }
}

export function validateAppearanceConfig(appearance: AppearanceConfig): void {
  if (!["system", "light", "dark"].includes(appearance.color_mode)) {
    throw new Error(
      `appearance.color_mode must be "system", "light", or "dark" (got "${appearance.color_mode}")`,
    );
  }
  if (!isValidThemeSlug(appearance.active_theme)) {
    throw new Error(
      `appearance.active_theme must be a lowercase slug (got "${appearance.active_theme}")`,
    );
  }
  if (!isValidHexColor(appearance.accent_color)) {
    throw new Error(
      `appearance.accent_color must be a valid hex color (got "${appearance.accent_color}")`,
    );
  }
  if (!isSafeCustomBackground(appearance.custom_background ?? "")) {
    throw new Error(
      `appearance.custom_background must be a safe preset or hex color (got "${appearance.custom_background}")`,
    );
  }
  if (
    !Number.isInteger(appearance.transparency) ||
    appearance.transparency < 0 ||
    appearance.transparency > 255
  ) {
    throw new Error(
      `appearance.transparency must be in 0..=255 (got ${appearance.transparency})`,
    );
  }
  if (
    !Number.isInteger(appearance.blur_intensity) ||
    appearance.blur_intensity < 0 ||
    appearance.blur_intensity > 32
  ) {
    throw new Error(
      `appearance.blur_intensity must be <= 32 (got ${appearance.blur_intensity})`,
    );
  }
  if (
    !Number.isInteger(appearance.border_radius) ||
    appearance.border_radius < 0 ||
    appearance.border_radius > 32
  ) {
    throw new Error(
      `appearance.border_radius must be <= 32 (got ${appearance.border_radius})`,
    );
  }
  if (
    !Number.isInteger(appearance.shadow_intensity) ||
    appearance.shadow_intensity < 0 ||
    appearance.shadow_intensity > 100
  ) {
    throw new Error(
      `appearance.shadow_intensity must be <= 100 (got ${appearance.shadow_intensity})`,
    );
  }
  if (
    !Number.isInteger(appearance.animation_intensity) ||
    appearance.animation_intensity < 0 ||
    appearance.animation_intensity > 100
  ) {
    throw new Error(
      `appearance.animation_intensity must be <= 100 (got ${appearance.animation_intensity})`,
    );
  }
  if (!isSafeFontName(appearance.bangla_font)) {
    throw new Error(
      `appearance.bangla_font contains unsafe or empty font name ("${appearance.bangla_font}")`,
    );
  }
  for (const [windowKey, overrideCfg] of Object.entries(
    appearance.window_overrides ?? {},
  )) {
    if (overrideCfg) {
      validateWindowOverride(windowKey, overrideCfg);
    }
  }
}

export async function exportThemePreset(name?: string): Promise<string> {
  if (!isTauriRuntime()) {
    const trimmed = name?.trim();
    const presetName =
      trimmed && trimmed.length > 0
        ? trimmed
        : `ARUN Preset (${previewConfig.appearance.active_theme})`;
    const pkg: ThemePresetPackage = {
      schema_version: 1,
      name: presetName,
      appearance: clone(previewConfig.appearance),
    };
    return JSON.stringify(pkg, null, 2);
  }
  return invoke<string>("export_theme_preset", { name: name ?? null });
}

export async function importThemePreset(
  jsonContent: string,
): Promise<ArunConfig> {
  if (!isTauriRuntime()) {
    if (jsonContent.length > MAX_THEME_PRESET_BYTES) {
      throw new Error("theme preset JSON exceeds 128 KiB safety limit");
    }
    const trimmed = jsonContent.trim();
    if (!trimmed) {
      throw new Error("theme preset JSON must not be empty");
    }

    let parsed: unknown;
    try {
      parsed = JSON.parse(trimmed);
    } catch (error) {
      throw new Error(
        `invalid theme preset JSON: ${error instanceof Error ? error.message : String(error)}`,
      );
    }

    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      throw new Error("invalid theme preset JSON: expected an object");
    }

    const record = parsed as Record<string, unknown>;
    const defaults = createDefaultConfig().appearance;
    let rawAppearance: Partial<AppearanceConfig>;

    if ("schema_version" in record || "appearance" in record) {
      if (record.schema_version !== 1) {
        throw new Error(
          `unsupported theme preset schema_version ${String(record.schema_version)} (expected 1)`,
        );
      }
      if (
        !record.appearance ||
        typeof record.appearance !== "object" ||
        Array.isArray(record.appearance)
      ) {
        throw new Error("theme preset package missing appearance object");
      }
      rawAppearance = record.appearance as Partial<AppearanceConfig>;
    } else {
      rawAppearance = record as Partial<AppearanceConfig>;
    }

    const mergedAppearance: AppearanceConfig = {
      ...defaults,
      ...rawAppearance,
      window_overrides:
        rawAppearance.window_overrides &&
        typeof rawAppearance.window_overrides === "object"
          ? rawAppearance.window_overrides
          : {},
    };

    validateAppearanceConfig(mergedAppearance);

    previewConfig = {
      ...previewConfig,
      appearance: clone(mergedAppearance),
    };
    emitPreviewConfig(previewConfig);
    return clone(previewConfig);
  }
  return invoke<ArunConfig>("import_theme_preset", { jsonContent });
}
