import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { resetPreviewStoreForTests } from "./lib/tauri";
import { createDefaultConfig, type ArunConfig, type InputMethodMode, type TypingStatus } from "./types/arun";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const mockedInvoke = vi.mocked(invoke);
const mockedListen = vi.mocked(listen);

describe("ARUN Phase 1 Dashboard Shell", () => {
  beforeEach(() => {
    resetPreviewStoreForTests();
    vi.clearAllMocks();
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  afterEach(() => {
    cleanup();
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
});
