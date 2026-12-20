import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { resetPreviewStoreForTests } from "./lib/tauri";
import {
  createDefaultConfig,
  type ArunConfig,
  type HookEnvironmentStatus,
  type InputMethodMode,
  type TypingPreviewMode,
  type TypingStatus,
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
      expect(mockedInvoke).toHaveBeenCalledTimes(6);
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
});
