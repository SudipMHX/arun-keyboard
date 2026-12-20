import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  type AppInfo,
  type ArunConfig,
  createDefaultConfig,
  type InputMethodMode,
  type TypingStatus,
} from "../types/arun";

export const EVENT_CONFIG_UPDATED = "arun://config-updated";
export const EVENT_TYPING_STATUS_CHANGED = "arun://typing-status-changed";

interface TauriWindow extends Window {
  __TAURI_INTERNALS__?: unknown;
}

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    Boolean((window as TauriWindow).__TAURI_INTERNALS__)
  );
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

const configListeners = new Set<(config: ArunConfig) => void>();
const statusListeners = new Set<(status: TypingStatus) => void>();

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

export function resetPreviewStoreForTests(): void {
  previewConfig = createDefaultConfig();
  previewStatus = {
    language: "Bangla",
    input_mode: "Phonetic",
    preview_mode: "ClassicPreview",
    output_encoding: "Unicode",
    voice_state: "Idle",
  };
  configListeners.clear();
  statusListeners.clear();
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
