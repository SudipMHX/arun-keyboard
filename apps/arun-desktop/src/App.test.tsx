import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { resetPreviewStoreForTests } from "./lib/tauri";
import {
  createDefaultConfig,
  createDefaultPredictionStats,
  createDefaultVoicePillState,
  type ArunConfig,
  type AudioDeviceInfo,
  type HookEnvironmentStatus,
  type InputMethodMode,
  type PredictionStats,
  type TypingPreviewMode,
  type TypingStatus,
  type VoicePillState,
  type VoiceProviderSummary,
} from "./types/arun";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const mockedInvoke = vi.mocked(invoke);
const mockedListen = vi.mocked(listen);

describe("ARUN Dashboard Shell & Phase 3 Controls", () => {
  beforeEach(() => {
    resetPreviewStoreForTests();
    vi.clearAllMocks();
    window.history.replaceState({}, "", "/");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  afterEach(() => {
    cleanup();
    window.history.replaceState({}, "", "/");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  it("renders Settings Studio navigation, readiness cards, and Standalone Preview badge without Tauri host", async () => {
    render(<App />);

    expect(await screen.findByText("System Readiness")).toBeInTheDocument();
    expect(screen.getByText("Standalone Preview")).toBeInTheDocument();
    expect(screen.getByText("Live Typing Status")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Dashboard/i })).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Appearance Studio/i }),
    ).toBeInTheDocument();
  });

  it("toggles বাংলা / EN language via Tauri IPC when native host is active", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    let status: TypingStatus = {
      language: "Bangla",
      input_mode: "Phonetic",
      preview_mode: "ClassicPreview",
      output_encoding: "Unicode",
      voice_state: "Idle",
    };
    const config = createDefaultConfig();
    const hookStatus: HookEnvironmentStatus = {
      hook_installed: true,
      target_elevated: false,
      target_process: "notepad.exe",
      caret_available: true,
    };

    mockedInvoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_app_info") {
        return {
          name: "ARUN",
          bangla_name: "অরুণ",
          version: "0.1.0",
          platform: "windows",
          hook_ready: true,
          voice_ready: false,
        };
      }
      if (cmd === "get_config") return config;
      if (cmd === "get_typing_status") return status;
      if (cmd === "get_hook_status") return hookStatus;
      if (cmd === "get_prediction_stats") return createDefaultPredictionStats();
      if (cmd === "toggle_typing_language") {
        status = {
          ...status,
          language: status.language === "Bangla" ? "English" : "Bangla",
        };
        return status;
      }
      if (cmd === "set_input_mode") {
        const payload = args as { mode: InputMethodMode };
        status = {
          ...status,
          input_mode: payload.mode,
        };
        return status;
      }
      return status;
    });

    render(<App />);

    expect(await screen.findByText("Tauri Native Host")).toBeInTheDocument();
    expect(screen.getByTestId("active-language-pill")).toHaveTextContent(
      "Bangla",
    );

    const toggleButton = screen.getByRole("button", {
      name: /Toggle typing language/i,
    });
    fireEvent.click(toggleButton);

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("toggle_typing_language");
    });
    expect(screen.getByTestId("active-language-pill")).toHaveTextContent(
      "English",
    );

    const modeSelect = screen.getByLabelText("Input Mode");
    fireEvent.change(modeSelect, { target: { value: "probhat" } });
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("set_input_mode", {
        mode: { FixedLayout: { id: "probhat" } },
      });
    });
    expect(screen.getByTestId("active-input-mode")).toHaveTextContent(
      "Probhat",
    );

    expect(mockedListen).toHaveBeenCalledWith(
      "arun://config-updated",
      expect.any(Function),
    );
  });

  it("persists config changes via update_config and restores defaults via reset_config", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    let currentConfig: ArunConfig = createDefaultConfig();
    let currentStatus: TypingStatus = {
      language: "Bangla",
      input_mode: "Phonetic",
      preview_mode: "ClassicPreview",
      output_encoding: "Unicode",
      voice_state: "Idle",
    };
    const hookStatus: HookEnvironmentStatus = {
      hook_installed: true,
      target_elevated: false,
      target_process: "notepad.exe",
      caret_available: true,
    };

    mockedInvoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_app_info") {
        return {
          name: "ARUN",
          bangla_name: "অরুণ",
          version: "0.1.0",
          platform: "windows",
          hook_ready: true,
          voice_ready: false,
        };
      }
      if (cmd === "get_config") return currentConfig;
      if (cmd === "get_typing_status") return currentStatus;
      if (cmd === "get_hook_status") return hookStatus;
      if (cmd === "get_prediction_stats") return createDefaultPredictionStats();
      if (cmd === "update_config") {
        const payload = args as { config: ArunConfig };
        currentConfig = payload.config;
        currentStatus = {
          ...currentStatus,
          preview_mode: currentConfig.phonetic.show_preview_window
            ? "ClassicPreview"
            : "LiveInline",
        };
        return currentConfig;
      }
      if (cmd === "reset_config") {
        currentConfig = createDefaultConfig();
        currentStatus = {
          ...currentStatus,
          preview_mode: "ClassicPreview",
        };
        return currentConfig;
      }
      return currentConfig;
    });

    render(<App />);

    const previewSwitch = await screen.findByRole("switch", {
      name: /Show Phonetic Preview Window/i,
    });
    expect(previewSwitch).toHaveAttribute("aria-checked", "true");

    fireEvent.click(previewSwitch);

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("update_config", {
        config: expect.objectContaining({
          phonetic: expect.objectContaining({
            show_preview_window: false,
          }),
        }),
      });
    });
    expect(previewSwitch).toHaveAttribute("aria-checked", "false");
    expect(
      screen.getByText("Phonetic preview mode updated."),
    ).toBeInTheDocument();

    const darkRadio = screen.getByRole("radio", { name: "Dark" });
    fireEvent.click(darkRadio);
    await waitFor(() => {
      expect(document.documentElement.dataset.mode).toBe("dark");
    });

    const resetButton = screen.getByRole("button", { name: /Reset Defaults/i });
    fireEvent.click(resetButton);

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("reset_config");
    });
    expect(previewSwitch).toHaveAttribute("aria-checked", "true");
    expect(document.documentElement.dataset.mode).toBe("system");
    expect(
      screen.getByText("Settings restored to ARUN defaults."),
    ).toBeInTheDocument();
  });

  it("switches Preview Mode (ClassicPreview <-> LiveInline) and Output Encoding (Unicode <-> BijoyAnsi) via Tauri commands", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    const currentConfig: ArunConfig = createDefaultConfig();
    let currentStatus: TypingStatus = {
      language: "Bangla",
      input_mode: "Phonetic",
      preview_mode: "ClassicPreview",
      output_encoding: "Unicode",
      voice_state: "Idle",
    };
    const hookStatus: HookEnvironmentStatus = {
      hook_installed: true,
      target_elevated: false,
      target_process: "WINWORD.EXE",
      caret_available: true,
    };

    mockedInvoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_app_info") {
        return {
          name: "ARUN",
          bangla_name: "অরুণ",
          version: "0.1.0",
          platform: "windows",
          hook_ready: true,
          voice_ready: false,
        };
      }
      if (cmd === "get_config") return currentConfig;
      if (cmd === "get_typing_status") return currentStatus;
      if (cmd === "get_hook_status") return hookStatus;
      if (cmd === "get_prediction_stats") return createDefaultPredictionStats();
      if (cmd === "toggle_output_encoding") {
        currentStatus = {
          ...currentStatus,
          output_encoding:
            currentStatus.output_encoding === "Unicode"
              ? "BijoyAnsi"
              : "Unicode",
        };
        return currentStatus;
      }
      if (cmd === "set_preview_mode") {
        const payload = args as { mode: TypingPreviewMode };
        currentStatus = {
          ...currentStatus,
          preview_mode: payload.mode,
        };
        return currentStatus;
      }
      return currentStatus;
    });

    render(<App />);

    const encodingGroup = await screen.findByRole("radiogroup", {
      name: "Output Encoding",
    });
    const unicodeBtn = within(encodingGroup).getByRole("radio", {
      name: "Unicode",
    });
    const bijoyBtn = within(encodingGroup).getByRole("radio", {
      name: "Bijoy ANSI",
    });

    expect(unicodeBtn).toHaveAttribute("aria-checked", "true");
    expect(bijoyBtn).toHaveAttribute("aria-checked", "false");
    expect(screen.getByTestId("active-output-encoding")).toHaveTextContent(
      "Unicode (UTF-8)",
    );

    fireEvent.click(bijoyBtn);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("toggle_output_encoding");
    });
    expect(bijoyBtn).toHaveAttribute("aria-checked", "true");
    expect(screen.getByTestId("active-output-encoding")).toHaveTextContent(
      "Bijoy ANSI",
    );

    fireEvent.click(unicodeBtn);
    await waitFor(() => {
      expect(
        mockedInvoke.mock.calls.filter(
          ([cmdName]) => cmdName === "toggle_output_encoding",
        ),
      ).toHaveLength(2);
    });
    expect(unicodeBtn).toHaveAttribute("aria-checked", "true");
    expect(screen.getByTestId("active-output-encoding")).toHaveTextContent(
      "Unicode (UTF-8)",
    );

    const previewGroup = screen.getByRole("radiogroup", {
      name: "Phonetic Preview Mode",
    });
    const classicBtn = within(previewGroup).getByRole("radio", {
      name: "Classic Preview",
    });
    const liveInlineBtn = within(previewGroup).getByRole("radio", {
      name: "Live Inline",
    });

    expect(classicBtn).toHaveAttribute("aria-checked", "true");
    expect(screen.getByTestId("active-preview-mode")).toHaveTextContent(
      "Classic Preview",
    );

    fireEvent.click(liveInlineBtn);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("set_preview_mode", {
        mode: "LiveInline",
      });
    });
    expect(liveInlineBtn).toHaveAttribute("aria-checked", "true");
    expect(screen.getByTestId("active-preview-mode")).toHaveTextContent(
      "Live Inline",
    );

    fireEvent.click(classicBtn);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("set_preview_mode", {
        mode: "ClassicPreview",
      });
    });
    expect(classicBtn).toHaveAttribute("aria-checked", "true");
    expect(screen.getByTestId("active-preview-mode")).toHaveTextContent(
      "Classic Preview",
    );
  });

  it("displays live HookEnvironmentStatus, UIPI elevation warning, and updates on hook-environment-changed event", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    let hookChangedHandler: ((status: HookEnvironmentStatus) => void) | null =
      null;

    mockedListen.mockImplementation(async (eventName, handler) => {
      if (eventName === "arun://hook-environment-changed") {
        hookChangedHandler = (payload: HookEnvironmentStatus) =>
          handler({ event: eventName, id: 1, payload });
      }
      return () => {};
    });

    mockedInvoke.mockImplementation(async (cmd) => {
      if (cmd === "get_app_info") {
        return {
          name: "ARUN",
          bangla_name: "অরুণ",
          version: "0.1.0",
          platform: "windows",
          hook_ready: true,
          voice_ready: false,
        };
      }
      if (cmd === "get_config") return createDefaultConfig();
      if (cmd === "get_typing_status") {
        return {
          language: "Bangla",
          input_mode: "Phonetic",
          preview_mode: "ClassicPreview",
          output_encoding: "Unicode",
          voice_state: "Idle",
        };
      }
      if (cmd === "get_hook_status") {
        return {
          hook_installed: true,
          target_elevated: true,
          target_process: "powershell.exe",
          caret_available: false,
        };
      }
      if (cmd === "get_prediction_stats") {
        return createDefaultPredictionStats();
      }
      return {};
    });

    render(<App />);

    expect(
      await screen.findByTestId("uipi-elevation-warning"),
    ).toHaveTextContent(/powershell\.exe/);
    expect(screen.getByTestId("hook-installed-status")).toHaveTextContent(
      "Installed",
    );
    expect(screen.getByTestId("hook-target-process")).toHaveTextContent(
      "powershell.exe",
    );
    expect(screen.getByTestId("hook-caret-status")).toHaveTextContent(
      "Window Fallback",
    );
    expect(screen.getByTestId("hook-caret-status")).toHaveTextContent("UIPI");

    expect(hookChangedHandler).not.toBeNull();
    hookChangedHandler!({
      hook_installed: true,
      target_elevated: false,
      target_process: "notepad.exe",
      caret_available: true,
    });

    await waitFor(() => {
      expect(
        screen.queryByTestId("uipi-elevation-warning"),
      ).not.toBeInTheDocument();
    });
    expect(screen.getByTestId("hook-target-process")).toHaveTextContent(
      "notepad.exe",
    );
    expect(screen.getByTestId("hook-caret-status")).toHaveTextContent(
      "Native Caret",
    );
  });

  it("displays live prediction stats (~77 KB) and wires Pause Local Learning and Clear Learned History in QuickSettingsCard", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    let currentConfig: ArunConfig = createDefaultConfig();
    let currentStats: PredictionStats = {
      word_count: 142,
      bigram_count: 318,
      trigram_count: 96,
      memory_bytes: 78848,
      learning_paused: false,
      learn_locally: true,
      enabled: true,
      max_suggestions: 5,
    };

    mockedInvoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_app_info") {
        return {
          name: "ARUN",
          bangla_name: "অরুণ",
          version: "0.1.0",
          platform: "windows",
          hook_ready: true,
          voice_ready: false,
        };
      }
      if (cmd === "get_config") return currentConfig;
      if (cmd === "get_typing_status") {
        return {
          language: "Bangla",
          input_mode: "Phonetic",
          preview_mode: "ClassicPreview",
          output_encoding: "Unicode",
          voice_state: "Idle",
        };
      }
      if (cmd === "get_hook_status") {
        return {
          hook_installed: true,
          target_elevated: false,
          target_process: "notepad.exe",
          caret_available: true,
        };
      }
      if (cmd === "get_prediction_stats") return currentStats;
      if (cmd === "set_learning_paused") {
        const { paused } = args as { paused: boolean };
        currentConfig = {
          ...currentConfig,
          prediction: { ...currentConfig.prediction, learning_paused: paused },
        };
        currentStats = { ...currentStats, learning_paused: paused };
        return currentConfig;
      }
      if (cmd === "clear_learned_history") {
        currentStats = {
          ...currentStats,
          word_count: 0,
          bigram_count: 0,
          trigram_count: 0,
          memory_bytes: 16384,
        };
        return currentStats;
      }
      return {};
    });

    render(<App />);

    expect(
      await screen.findByTestId("quick-prediction-memory"),
    ).toHaveTextContent("~77 KB");
    expect(screen.getByTestId("quick-prediction-counts")).toHaveTextContent(
      "142 words · 318 bigrams · 96 trigrams",
    );

    const pauseSwitch = screen.getByRole("switch", {
      name: /Pause Local Word Learning/i,
    });
    expect(pauseSwitch).toHaveAttribute("aria-checked", "false");
    fireEvent.click(pauseSwitch);

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("set_learning_paused", {
        paused: true,
      });
    });
    expect(pauseSwitch).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Local word learning paused.")).toBeInTheDocument();

    const clearBtn = screen.getByRole("button", {
      name: /Clear Learned History/i,
    });
    fireEvent.click(clearBtn);

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("clear_learned_history");
    });
    expect(screen.getByTestId("quick-prediction-memory")).toHaveTextContent(
      "~16 KB",
    );
    expect(screen.getByTestId("quick-prediction-counts")).toHaveTextContent(
      "0 words · 0 bigrams · 0 trigrams",
    );
    expect(
      screen.getByText("Cleared locally learned prediction history."),
    ).toBeInTheDocument();
  });

  it("manages Next-Word Prediction settings, max suggestions, and excluded_apps in the Prediction view", async () => {
    render(<App />);

    const predictionNavBtn = await screen.findByRole("button", {
      name: /Next-Word Prediction/i,
    });
    fireEvent.click(predictionNavBtn);

    expect(
      await screen.findByTestId("prediction-settings-view"),
    ).toBeInTheDocument();
    expect(screen.getByTestId("prediction-memory-usage")).toHaveTextContent(
      "~77 KB",
    );

    // Toggle max_suggestions to 3
    const maxGroup = screen.getByRole("radiogroup", { name: "Max Suggestions" });
    const count3Radio = within(maxGroup).getByRole("radio", { name: "3" });
    fireEvent.click(count3Radio);
    await waitFor(() => {
      expect(count3Radio).toHaveAttribute("aria-checked", "true");
    });

    // Add excluded app via input
    const appInput = screen.getByLabelText("Excluded application process name");
    fireEvent.change(appInput, { target: { value: "keepassxc.exe" } });
    fireEvent.click(screen.getByRole("button", { name: /Add App/i }));

    await waitFor(() => {
      expect(
        screen.getByRole("button", { name: "Remove keepassxc.exe" }),
      ).toBeInTheDocument();
    });

    // Remove excluded app
    fireEvent.click(
      screen.getByRole("button", { name: "Remove keepassxc.exe" }),
    );
    await waitFor(() => {
      expect(
        screen.queryByRole("button", { name: "Remove keepassxc.exe" }),
      ).not.toBeInTheDocument();
    });

    // Toggle Enable Next-Word Prediction off
    const enabledSwitch = screen.getByRole("switch", {
      name: /Enable Next-Word Prediction/i,
    });
    expect(enabledSwitch).toHaveAttribute("aria-checked", "true");
    fireEvent.click(enabledSwitch);
    await waitFor(() => {
      expect(enabledSwitch).toHaveAttribute("aria-checked", "false");
    });
  });

  it("reflects real voice_ready and active voice state in ReadinessGrid", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    let voiceChangedHandler: ((pill: VoicePillState) => void) | null = null;
    mockedListen.mockImplementation(async (eventName, handler) => {
      if (eventName === "arun://voice-status-changed") {
        voiceChangedHandler = (payload: VoicePillState) =>
          handler({ event: eventName, id: 1, payload });
      }
      return () => {};
    });

    mockedInvoke.mockImplementation(async (cmd) => {
      if (cmd === "get_app_info") {
        return {
          name: "ARUN",
          bangla_name: "অরুণ",
          version: "0.1.0",
          platform: "windows",
          hook_ready: true,
          voice_ready: true,
        };
      }
      if (cmd === "get_config") return createDefaultConfig();
      if (cmd === "get_typing_status") {
        return {
          language: "Bangla",
          input_mode: "Phonetic",
          preview_mode: "ClassicPreview",
          output_encoding: "Unicode",
          voice_state: "Idle",
        };
      }
      if (cmd === "get_hook_status") {
        return {
          hook_installed: true,
          target_elevated: false,
          target_process: "notepad.exe",
          caret_available: true,
        };
      }
      if (cmd === "get_prediction_stats") return createDefaultPredictionStats();
      return {};
    });

    render(<App />);

    expect(
      await screen.findByTestId("voice-pipeline-status"),
    ).toHaveTextContent("Ready");

    expect(voiceChangedHandler).not.toBeNull();
    voiceChangedHandler!({
      ...createDefaultVoicePillState(),
      state: "Listening",
      visible: true,
    });

    await waitFor(() => {
      expect(screen.getByTestId("voice-pipeline-status")).toHaveTextContent(
        "Listening",
      );
    });

    voiceChangedHandler!({
      ...createDefaultVoicePillState(),
      state: "Error",
      visible: true,
      error_message: "Mic error",
    });

    await waitFor(() => {
      expect(screen.getByTestId("voice-pipeline-status")).toHaveTextContent(
        "Error",
      );
    });
  });

  it("manages Voice Typing providers, microphones, spoken punctuation, Push-to-Talk vs Toggle, RAM-only API key, and Start/Stop via Tauri IPC", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    let currentConfig: ArunConfig = createDefaultConfig();
    let currentVoicePill: VoicePillState = createDefaultVoicePillState();
    const microphones: AudioDeviceInfo[] = [
      {
        id: "Built-in Mic",
        name: "Built-in Mic",
        is_default: true,
        sample_rate: 48000,
        channels: 1,
      },
      {
        id: "Studio USB Mic",
        name: "Studio USB Mic",
        is_default: false,
        sample_rate: 16000,
        channels: 1,
      },
    ];
    const providers: VoiceProviderSummary[] = [
      {
        id: "web-speech",
        name: "Browser Web Speech API",
        is_offline: false,
        supports_bangla: true,
        supports_english: true,
        available: true,
        license: "Browser / WebView2 built-in",
        privacy_note: "Audio processed by browser/OS cloud service.",
        limitations: "WebView2 may fail with network error depending on OS.",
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
        privacy_note: "100% offline on-device transcription.",
        limitations: "Missing whisper-cli.exe and ggml-*.bin model.",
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
        available: true,
        license: "OpenAI-compatible REST API",
        privacy_note: "HTTPS upload only; key stays in RAM.",
        limitations: "Requires API key in RAM for remote endpoints.",
        requires_audio_capture: true,
        requires_api_key: true,
        model_ready: true,
      },
    ];

    mockedInvoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_app_info") {
        return {
          name: "ARUN",
          bangla_name: "অরুণ",
          version: "0.1.0",
          platform: "windows",
          hook_ready: true,
          voice_ready: true,
        };
      }
      if (cmd === "get_config") return currentConfig;
      if (cmd === "get_typing_status") {
        return {
          language: "Bangla",
          input_mode: "Phonetic",
          preview_mode: "ClassicPreview",
          output_encoding: "Unicode",
          voice_state: currentVoicePill.state,
        };
      }
      if (cmd === "get_hook_status") {
        return {
          hook_installed: true,
          target_elevated: false,
          target_process: "notepad.exe",
          caret_available: true,
        };
      }
      if (cmd === "get_prediction_stats") return createDefaultPredictionStats();
      if (cmd === "list_voice_microphones") return microphones;
      if (cmd === "list_voice_providers") return providers;
      if (cmd === "get_voice_status") return currentVoicePill;
      if (cmd === "update_config") {
        const payload = args as { config: ArunConfig };
        currentConfig = payload.config;
        return currentConfig;
      }
      if (cmd === "set_voice_api_key") {
        const { apiKey } = args as { apiKey: string };
        currentVoicePill = {
          ...currentVoicePill,
          has_api_key: Boolean(apiKey && apiKey.trim().length > 0),
        };
        return currentVoicePill;
      }
      if (cmd === "start_voice_typing") {
        currentVoicePill = {
          ...currentVoicePill,
          state: "Listening",
          visible: true,
        };
        return currentVoicePill;
      }
      if (cmd === "stop_voice_typing") {
        currentVoicePill = {
          ...currentVoicePill,
          state: "Idle",
          visible: false,
        };
        return currentVoicePill;
      }
      return {};
    });

    render(<App />);

    const voiceNavBtn = await screen.findByRole("button", {
      name: /Voice Typing/i,
    });
    fireEvent.click(voiceNavBtn);

    expect(
      await screen.findByTestId("voice-settings-view"),
    ).toBeInTheDocument();

    // Verify provider metadata & limitations render clearly
    const localWhisperCard = await screen.findByTestId(
      "voice-provider-card-local-whisper",
    );
    expect(localWhisperCard).toHaveTextContent("Local Whisper (whisper.cpp)");
    expect(localWhisperCard).toHaveTextContent("Setup Needed");
    expect(localWhisperCard).toHaveTextContent("Offline");
    expect(localWhisperCard).toHaveTextContent("MIT (whisper.cpp)");
    expect(localWhisperCard).toHaveTextContent(
      "Missing whisper-cli.exe and ggml-*.bin model.",
    );

    const webSpeechCard = screen.getByTestId("voice-provider-card-web-speech");
    expect(webSpeechCard).toHaveTextContent("Ready");
    expect(webSpeechCard).toHaveTextContent("Online");

    // Verify spoken punctuation commands reference card
    const refCard = screen.getByTestId("spoken-commands-reference");
    expect(refCard).toHaveTextContent("দাঁড়ি");
    expect(refCard).toHaveTextContent("কমা");
    expect(refCard).toHaveTextContent("প্রশ্নবোধক");
    expect(refCard).toHaveTextContent("নতুন লাইন");

    // Select microphone
    const micSelect = screen.getByLabelText("Microphone");
    await waitFor(() => {
      expect(
        within(micSelect).getByRole("option", { name: /Studio USB Mic/i }),
      ).toBeInTheDocument();
    });
    fireEvent.change(micSelect, { target: { value: "Studio USB Mic" } });
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("update_config", {
        config: expect.objectContaining({
          voice: expect.objectContaining({
            microphone_id: "Studio USB Mic",
          }),
        }),
      });
    });

    // Toggle spoken punctuation off
    const punctuationSwitch = screen.getByRole("switch", {
      name: /Enable Spoken Punctuation/i,
    });
    expect(punctuationSwitch).toHaveAttribute("aria-checked", "true");
    fireEvent.click(punctuationSwitch);
    await waitFor(() => {
      expect(punctuationSwitch).toHaveAttribute("aria-checked", "false");
    });

    // Switch Push-to-Talk -> Toggle
    const modeGroup = screen.getByRole("radiogroup", {
      name: "Voice Activation Mode",
    });
    const toggleModeRadio = within(modeGroup).getByRole("radio", {
      name: /Toggle/i,
    });
    fireEvent.click(toggleModeRadio);
    await waitFor(() => {
      expect(toggleModeRadio).toHaveAttribute("aria-checked", "true");
    });

    // Apply runtime-only API key in RAM (never saved to config.json)
    const apiKeyInput = screen.getByLabelText(/Runtime API Key/i);
    fireEvent.change(apiKeyInput, { target: { value: "sk-test-ram-key" } });
    fireEvent.click(screen.getByRole("button", { name: /Apply Key in RAM/i }));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("set_voice_api_key", {
        apiKey: "sk-test-ram-key",
      });
    });
    expect(screen.getByTestId("cloud-api-key-status")).toHaveTextContent(
      "Key Loaded in RAM",
    );

    // Start & Stop voice typing test
    fireEvent.click(
      screen.getByRole("button", { name: /Start Voice Typing/i }),
    );
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("start_voice_typing");
    });
    expect(screen.getByTestId("voice-settings-live-state")).toHaveTextContent(
      "Listening",
    );

    fireEvent.click(screen.getByRole("button", { name: /Stop Voice Typing/i }));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("stop_voice_typing");
    });
    expect(screen.getByTestId("voice-settings-live-state")).toHaveTextContent(
      "Idle",
    );
  });
});
