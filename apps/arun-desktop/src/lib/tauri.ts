import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  type AppInfo,
  type ArunConfig,
  type AudioDeviceInfo,
  type CandidatePopupState,
  createDefaultConfig,
  createDefaultVoicePillState,
  type HookEnvironmentStatus,
  type InputMethodMode,
  type PredictionStats,
  type TypingPreviewMode,
  type TypingStatus,
  type VoiceEvent,
  type VoicePillState,
  type VoiceProviderSummary,
} from "../types/arun";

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
