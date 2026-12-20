import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  type AppInfo,
  type ArunConfig,
  type CandidatePopupState,
  createDefaultConfig,
  type HookEnvironmentStatus,
  type InputMethodMode,
  type PredictionStats,
  type TypingPreviewMode,
  type TypingStatus,
} from "../types/arun";

export const EVENT_CONFIG_UPDATED = "arun://config-updated";
export const EVENT_TYPING_STATUS_CHANGED = "arun://typing-status-changed";
export const EVENT_CANDIDATES_UPDATED = "arun://candidates-updated";
export const EVENT_HOOK_ENVIRONMENT_CHANGED = "arun://hook-environment-changed";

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

const configListeners = new Set<(config: ArunConfig) => void>();
const statusListeners = new Set<(status: TypingStatus) => void>();
const candidateListeners = new Set<(state: CandidatePopupState) => void>();
const hookStatusListeners = new Set<(status: HookEnvironmentStatus) => void>();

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
  configListeners.clear();
  statusListeners.clear();
  candidateListeners.clear();
  hookStatusListeners.clear();
}

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauriRuntime()) {
    return {
      name: "ARUN",
      bangla_name: "অরুণ",
      version: "0.1.0",
      platform: "windows",
      hook_ready: false,
      voice_ready: false,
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
    emitPreviewConfig(previewConfig);
    emitPreviewStatus(previewStatus);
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
