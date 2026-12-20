import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { invoke } from "@tauri-apps/api/core";
import { applyDocumentAppearance } from "./lib/appearance";
import { resetPreviewStoreForTests } from "./lib/tauri";
import {
  BUILTIN_THEME_IDS,
  getThemeDefinition,
  getThemeDisplayName,
  registerTheme,
  THEME_REGISTRY,
} from "./themes/registry";
import { createDefaultConfig, type ArunConfig } from "./types/arun";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const mockedInvoke = vi.mocked(invoke);

function clearDocumentAppearanceState() {
  const root = document.documentElement;
  delete root.dataset.theme;
  delete root.dataset.mode;
  delete root.dataset.window;
  delete root.dataset.windowKind;
  delete root.dataset.lowPerf;
  delete root.dataset.noTransparency;
  delete root.dataset.reducedMotion;
  delete root.dataset.animationIntensity;
  delete root.dataset.customBg;
  root.removeAttribute("style");
  document.body.className = "";
}

describe("ARUN Phase 6.1 — Modular 13-Theme Engine", () => {
  beforeEach(() => {
    resetPreviewStoreForTests();
    vi.clearAllMocks();
    clearDocumentAppearanceState();
    window.history.replaceState({}, "", "/");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  afterEach(() => {
    cleanup();
    clearDocumentAppearanceState();
    window.history.replaceState({}, "", "/");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  it("registers all 13 built-in design languages with distinct metadata and tokens", () => {
    expect(BUILTIN_THEME_IDS).toHaveLength(13);
    for (const id of BUILTIN_THEME_IDS) {
      const def = getThemeDefinition(id);
      expect(def.id).toBe(id);
      expect(def.name.length).toBeGreaterThan(2);
      expect(def.preview.canvasBg).toBeTruthy();
      expect(def.preview.accent).toMatch(/^#[0-9A-Fa-f]{6}$/);
    }

    // Verify genuinely distinct surface palettes & visual tokens across themes
    const canvasColors = new Set(
      BUILTIN_THEME_IDS.map((id) => getThemeDefinition(id).preview.canvasBg),
    );
    expect(canvasColors.size).toBeGreaterThanOrEqual(12);
    expect(THEME_REGISTRY.length).toBeGreaterThanOrEqual(13);
    expect(getThemeDisplayName("liquid-glass")).toBe("ARUN Sunrise Glass");
    expect(getThemeDisplayName("windows-fluent")).toBe("Windows Fluent / Mica");
    expect(getThemeDisplayName("brutalist")).toBe("Brutalist");
  });

  it("supports declarative theme registration via registerTheme without touching UI code", () => {
    registerTheme({
      id: "bengal-terracotta",
      name: "Bengal Terracotta",
      banglaSample: "মাটি",
      tagline: "Handcrafted terracotta & warm kiln clay",
      category: "Editorial & Expressive",
      defaultColorMode: "light",
      defaultAccent: "#B45309",
      secondaryAccent: "#D97706",
      defaultRadius: 10,
      defaultBlur: 4,
      defaultShadowIntensity: 40,
      fontUi: '"Segoe UI", sans-serif',
      fontMono: '"Cascadia Code", monospace',
      surfaceVariant: "terracotta",
      motionCurve: "ease",
      preview: {
        canvasBg: "#FDF5EE",
        elevatedBg: "#F6E7DA",
        surfaceBg: "#FFF9F4",
        borderColor: "#D97706",
        borderWidth: 1,
        textPrimary: "#2A180D",
        textMuted: "#7C5236",
        accent: "#B45309",
        accent2: "#D97706",
        radiusPx: 10,
        shadowCss: "0 4px 12px rgba(180, 83, 9, 0.16)",
        gradientCss: "none",
        badgeLabel: "Custom",
        isDarkDefault: false,
      },
      cssVars: {
        light: {
          "--arun-bg-canvas": "#fdf5ee",
        },
      },
    });

    const cfg = createDefaultConfig();
    cfg.appearance.active_theme = "bengal-terracotta";
    cfg.appearance.color_mode = "light";
    applyDocumentAppearance(cfg, "Main");

    expect(document.documentElement.dataset.theme).toBe("bengal-terracotta");
    expect(
      document.documentElement.style.getPropertyValue("--arun-bg-canvas"),
    ).toBe("#fdf5ee");
  });

  it("resolves per-window theme overrides independently across all 5 WindowKind values", () => {
    const cfg = createDefaultConfig();
    cfg.appearance.active_theme = "liquid-glass";
    cfg.appearance.color_mode = "light";
    cfg.appearance.accent_color = "#FF6B35";
    cfg.appearance.blur_intensity = 18;
    cfg.appearance.animation_intensity = 50;
    cfg.appearance.custom_background = "sunrise-mesh";

    cfg.appearance.window_overrides = {
      Candidate: {
        theme_id: "cyberpunk",
        color_mode: "dark",
        accent_color: "#00F0FF",
        border_radius: 4,
        transparency: 240,
      },
      TopBar: {
        theme_id: "minimalist-swiss",
        color_mode: "light",
        border_radius: 0,
      },
      Voice: {
        theme_id: "aurora-gradient",
        color_mode: "dark",
      },
      OnScreenKeyboard: {
        theme_id: "retro-pixel",
        border_radius: 0,
        shadow_intensity: 90,
      },
    };

    // Main inherits global
    applyDocumentAppearance(cfg, "Main");
    expect(document.documentElement.dataset.theme).toBe("liquid-glass");
    expect(document.documentElement.dataset.mode).toBe("light");
    expect(document.documentElement.dataset.customBg).toBe("sunrise-mesh");
    expect(
      document.documentElement.style.getPropertyValue("--arun-accent"),
    ).toBe("#FF6B35");
    expect(document.documentElement.style.getPropertyValue("--arun-blur")).toBe(
      "18px",
    );
    expect(
      document.documentElement.style.getPropertyValue("--arun-motion-normal"),
    ).toBe("110ms");

    // Candidate applies cyberpunk dark + #00F0FF
    applyDocumentAppearance(cfg, "Candidate");
    expect(document.documentElement.dataset.theme).toBe("cyberpunk");
    expect(document.documentElement.dataset.mode).toBe("dark");
    expect(
      document.documentElement.style.getPropertyValue("--arun-accent"),
    ).toBe("#00F0FF");
    expect(
      document.documentElement.style.getPropertyValue("--arun-radius-md"),
    ).toBe("4px");

    // TopBar applies minimalist-swiss + theme default accent #DC2626 + 0px corners
    applyDocumentAppearance(cfg, "TopBar");
    expect(document.documentElement.dataset.theme).toBe("minimalist-swiss");
    expect(
      document.documentElement.style.getPropertyValue("--arun-accent"),
    ).toBe("#DC2626");
    expect(
      document.documentElement.style.getPropertyValue("--arun-radius-lg"),
    ).toBe("0px");

    // Voice applies aurora-gradient dark + #10B981
    applyDocumentAppearance(cfg, "Voice");
    expect(document.documentElement.dataset.theme).toBe("aurora-gradient");
    expect(document.documentElement.dataset.mode).toBe("dark");
    expect(
      document.documentElement.style.getPropertyValue("--arun-accent"),
    ).toBe("#10B981");

    // OnScreenKeyboard applies retro-pixel
    applyDocumentAppearance(cfg, "OnScreenKeyboard");
    expect(document.documentElement.dataset.theme).toBe("retro-pixel");
    expect(
      document.documentElement.style.getPropertyValue("--arun-shadow"),
    ).toContain("4px 4px 0px #1a1c2c");
  });

  it("rejects unsafe custom_background CSS payloads and enforces low_performance_mode / reduced_motion", () => {
    const cfg = createDefaultConfig();
    cfg.appearance.custom_background = "url(https://evil.example/bg.png)";
    cfg.appearance.low_performance_mode = true;
    cfg.appearance.blur_enabled = true;
    cfg.appearance.blur_intensity = 24;
    cfg.appearance.animation_intensity = 0;

    applyDocumentAppearance(cfg, "Main");
    expect(document.documentElement.dataset.customBg).toBeUndefined();
    expect(document.documentElement.style.getPropertyValue("--arun-blur")).toBe(
      "0px",
    );
    expect(document.documentElement.dataset.reducedMotion).toBe("true");
    expect(
      document.documentElement.style.getPropertyValue("--arun-motion-fast"),
    ).toBe("0ms");

    // Valid hex custom_background applies safely
    cfg.appearance.custom_background = "#18202C";
    cfg.appearance.low_performance_mode = false;
    cfg.appearance.animation_intensity = 100;
    applyDocumentAppearance(cfg, "Main");
    expect(document.documentElement.dataset.customBg).toBe("solid-hex");
    expect(
      document.documentElement.style.getPropertyValue("--arun-custom-bg-color"),
    ).toBe("#18202C");
  });

  it("renders all 13 theme cards in Appearance Studio, switches themes, updates sidebar footer, edits per-window overrides, and imports/exports presets", async () => {
    render(<App />);

    expect(
      await screen.findByTestId("sidebar-active-theme"),
    ).toHaveTextContent("Theme: ARUN Sunrise Glass");

    fireEvent.click(
      screen.getByRole("button", { name: /Appearance Studio/i }),
    );
    expect(
      await screen.findByTestId("appearance-settings-view"),
    ).toBeInTheDocument();

    // All 13 built-in theme cards rendered in gallery
    for (const id of BUILTIN_THEME_IDS) {
      expect(screen.getByTestId(`theme-card-${id}`)).toBeInTheDocument();
    }

    // Switch to Brutalist
    fireEvent.click(screen.getByTestId("theme-card-brutalist"));
    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("brutalist");
      expect(screen.getByTestId("sidebar-active-theme")).toHaveTextContent(
        "Theme: Brutalist",
      );
    });

    // Adjust Blur Intensity, Animation Intensity, and Custom Background
    fireEvent.change(screen.getByLabelText("Blur Intensity"), {
      target: { value: "22" },
    });
    await waitFor(() => {
      expect(
        document.documentElement.style.getPropertyValue("--arun-blur"),
      ).toBe("22px");
    });

    fireEvent.change(screen.getByLabelText("Animation Intensity"), {
      target: { value: "50" },
    });
    await waitFor(() => {
      expect(
        document.documentElement.style.getPropertyValue("--arun-motion-normal"),
      ).toBe("110ms");
    });

    fireEvent.change(screen.getByLabelText("Custom Background Preset"), {
      target: { value: "midnight-aurora" },
    });
    await waitFor(() => {
      expect(document.documentElement.dataset.customBg).toBe(
        "midnight-aurora",
      );
    });

    // Edit per-window override for Candidate popup
    fireEvent.click(screen.getByTestId("window-tab-Candidate"));
    fireEvent.change(screen.getByLabelText("Window Theme Override"), {
      target: { value: "cyberpunk" },
    });
    await waitFor(() => {
      expect(
        screen.getByTestId("clear-window-override"),
      ).toBeInTheDocument();
    });

    // Export Preset JSON
    fireEvent.click(
      screen.getByRole("button", { name: /Export Preset JSON/i }),
    );
    const exportedPre = await screen.findByTestId("exported-preset-json");
    expect(exportedPre.textContent).toContain('"active_theme": "brutalist"');
    expect(exportedPre.textContent).toContain('"theme_id": "cyberpunk"');

    // Import invalid Preset JSON -> shows validation error
    fireEvent.click(
      screen.getByRole("button", { name: /Import Preset JSON/i }),
    );
    const jsonTextarea = screen.getByLabelText("Preset JSON Input");
    fireEvent.change(jsonTextarea, {
      target: {
        value: JSON.stringify({
          schema_version: 1,
          name: "Bad",
          appearance: {
            active_theme: "INVALID THEME!",
            color_mode: "dark",
          },
        }),
      },
    });
    fireEvent.click(screen.getByRole("button", { name: /Apply Preset/i }));
    expect(
      await screen.findByTestId("import-preset-error"),
    ).toHaveTextContent(/lowercase slug/i);

    // Import valid Preset JSON -> switches theme to glassmorphism
    fireEvent.change(jsonTextarea, {
      target: {
        value: JSON.stringify({
          schema_version: 1,
          name: "Frosted Teal",
          appearance: {
            active_theme: "glassmorphism",
            color_mode: "dark",
            accent_color: "#0EA5E9",
            custom_background: "slate-grid",
            transparency: 210,
            blur_enabled: true,
            blur_intensity: 24,
            border_radius: 16,
            shadow_intensity: 60,
            animation_intensity: 80,
            bangla_font: "Kalpurush",
            low_performance_mode: false,
            no_transparency_mode: false,
            reduced_motion: false,
            window_overrides: {},
          },
        }),
      },
    });
    fireEvent.click(screen.getByRole("button", { name: /Apply Preset/i }));

    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("glassmorphism");
      expect(document.documentElement.dataset.mode).toBe("dark");
      expect(document.documentElement.dataset.customBg).toBe("slate-grid");
      expect(screen.getByTestId("sidebar-active-theme")).toHaveTextContent(
        "Theme: Glassmorphism",
      );
    });
  });

  it("honors per-window theme overrides inside CandidatePopup, FloatingTopBar, VoicePill, and OnScreenKeyboard", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    const cfg: ArunConfig = createDefaultConfig();
    cfg.appearance.active_theme = "liquid-glass";
    cfg.appearance.window_overrides = {
      Candidate: { theme_id: "cyberpunk", color_mode: "dark" },
      TopBar: { theme_id: "windows-fluent", color_mode: "light" },
      Voice: { theme_id: "aurora-gradient", color_mode: "dark" },
      OnScreenKeyboard: { theme_id: "brutalist", color_mode: "light" },
    };

    mockedInvoke.mockImplementation(async (cmd) => {
      if (cmd === "get_config") return cfg;
      if (cmd === "get_candidate_state") {
        return {
          visible: true,
          raw_input: "ami",
          selected_index: 0,
          candidates: [{ text: "আমি", source: "Phonetic", score: 100 }],
          popup_mode: "Composition",
          predictions: [],
          context_word: null,
          caret_available: true,
          target_elevated: false,
          target_process: "notepad.exe",
        };
      }
      if (cmd === "get_typing_status") {
        return {
          language: "Bangla",
          input_mode: "Phonetic",
          preview_mode: "ClassicPreview",
          output_encoding: "Unicode",
          voice_state: "Idle",
        };
      }
      if (cmd === "get_voice_status") {
        return {
          state: "Listening",
          visible: true,
          provider_id: "web-speech",
          provider_name: "Browser Web Speech API",
          language: "bn-BD",
          push_to_talk: true,
          spoken_punctuation: true,
          level: 0.4,
          speech_active: true,
          interim_text: "আমি",
          final_text: "",
          error_message: null,
          has_api_key: false,
        };
      }
      if (cmd === "list_layouts") return [];
      if (cmd === "get_layout_definition") {
        return {
          id: "avrophonetic",
          metadata: {
            name: "Avro Phonetic",
            version: "1.0",
            developer: "ARUN",
            comment: "",
            avro_version: 5,
          },
          keys: {},
        };
      }
      return undefined;
    });

    // 1. CandidatePopup
    window.history.replaceState({}, "", "/?window=candidate");
    const { unmount: unmountCandidate } = render(<App />);
    await screen.findByTestId("candidate-popup");
    expect(document.documentElement.dataset.theme).toBe("cyberpunk");
    expect(document.documentElement.dataset.windowKind).toBe("Candidate");
    unmountCandidate();

    // 2. FloatingTopBar
    window.history.replaceState({}, "", "/?window=topbar");
    const { unmount: unmountTopbar } = render(<App />);
    await screen.findByTestId("floating-topbar");
    expect(document.documentElement.dataset.theme).toBe("windows-fluent");
    expect(document.documentElement.dataset.windowKind).toBe("TopBar");
    unmountTopbar();

    // 3. VoicePill
    window.history.replaceState({}, "", "/?window=voice");
    const { unmount: unmountVoice } = render(<App />);
    await screen.findByTestId("voice-pill");
    expect(document.documentElement.dataset.theme).toBe("aurora-gradient");
    expect(document.documentElement.dataset.windowKind).toBe("Voice");
    unmountVoice();

    // 4. OnScreenKeyboard
    window.history.replaceState({}, "", "/?window=osk");
    const { unmount: unmountOsk } = render(<App />);
    await screen.findByTestId("on-screen-keyboard");
    expect(document.documentElement.dataset.theme).toBe("brutalist");
    expect(document.documentElement.dataset.windowKind).toBe("OnScreenKeyboard");
    unmountOsk();
  });
});
