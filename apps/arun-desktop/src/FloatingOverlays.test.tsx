import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { invoke } from "@tauri-apps/api/core";
import { resetPreviewStoreForTests } from "./lib/tauri";
import {
  createDefaultConfig,
  createDefaultVoicePillState,
  type LayoutDefinition,
  type LayoutSummary,
  type TypingStatus,
  type VoicePillState,
} from "./types/arun";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const mockedInvoke = vi.mocked(invoke);

const MOCK_LAYOUTS: LayoutSummary[] = [
  {
    id: "avrophonetic",
    name: "Avro Phonetic",
    version: "1.0",
    developer: "ARUN",
    comment: "Phonetic",
    is_builtin: true,
    is_phonetic: true,
  },
  {
    id: "probhat",
    name: "Probhat",
    version: "1.0",
    developer: "Shabab Mustafa",
    comment: "Probhat fixed layout",
    is_builtin: true,
    is_phonetic: false,
  },
  {
    id: "national",
    name: "National (Jatiya)",
    version: "1.0",
    developer: "BCC",
    comment: "National fixed layout",
    is_builtin: true,
    is_phonetic: false,
  },
];

const MOCK_PROBHAT_DEF: LayoutDefinition = {
  id: "probhat",
  metadata: {
    name: "Probhat",
    version: "1.0",
    developer: "Shabab Mustafa",
    comment: "Probhat",
    avro_version: 5,
  },
  keys: {
    A: {
      normal: "া",
      shift: "অ",
      alt_gr: "ঌ",
      shift_alt_gr: "ৠ",
    },
    K: {
      normal: "ক",
      shift: "খ",
      alt_gr: null,
      shift_alt_gr: null,
    },
  },
};

describe("Floating TopBar (?window=topbar) and On-Screen Keyboard (?window=osk)", () => {
  beforeEach(() => {
    resetPreviewStoreForTests();
    vi.clearAllMocks();
    delete document.documentElement.dataset.window;
    document.body.className = "";
    window.history.replaceState({}, "", "/");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  afterEach(() => {
    cleanup();
    delete document.documentElement.dataset.window;
    document.body.className = "";
    window.history.replaceState({}, "", "/");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  it("renders FloatingTopBar at ?window=topbar and wires language, layout, mic, OSK, settings, hide, drag, and dock IPC", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};
    window.history.replaceState({}, "", "/?window=topbar");

    let status: TypingStatus = {
      language: "Bangla",
      input_mode: "Phonetic",
      preview_mode: "ClassicPreview",
      output_encoding: "Unicode",
      voice_state: "Idle",
    };
    let voicePill: VoicePillState = createDefaultVoicePillState();
    let oskVisible = false;

    mockedInvoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_typing_status") return status;
      if (cmd === "get_config") return createDefaultConfig();
      if (cmd === "list_layouts") return MOCK_LAYOUTS;
      if (cmd === "get_voice_status") return voicePill;
      if (cmd === "toggle_typing_language") {
        status = {
          ...status,
          language: status.language === "Bangla" ? "English" : "Bangla",
        };
        return status;
      }
      if (cmd === "set_input_mode") {
        const payload = args as { mode: TypingStatus["input_mode"] };
        status = { ...status, input_mode: payload.mode };
        return status;
      }
      if (cmd === "toggle_voice_typing") {
        voicePill = {
          ...voicePill,
          state: voicePill.state === "Listening" ? "Idle" : "Listening",
          visible: voicePill.state !== "Listening",
        };
        return voicePill;
      }
      if (cmd === "toggle_osk") {
        oskVisible = !oskVisible;
        return oskVisible;
      }
      return undefined;
    });

    render(<App />);

    expect(await screen.findByTestId("floating-topbar")).toBeInTheDocument();
    expect(document.documentElement.dataset.window).toBe("topbar");

    // Verify mousedown prevents focus stealing
    const langBtn = screen.getByTestId("topbar-language-toggle");
    const mousedownAllowed = fireEvent.mouseDown(langBtn);
    expect(mousedownAllowed).toBe(false);

    // Toggle language
    fireEvent.click(langBtn);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("toggle_typing_language");
    });

    // Switch layout via layout menu
    fireEvent.click(screen.getByTestId("topbar-layout-button"));
    const layoutMenu = await screen.findByTestId("topbar-layout-menu");
    const probhatItem = within(layoutMenu).getByRole("menuitemradio", {
      name: "Probhat",
    });
    expect(fireEvent.mouseDown(probhatItem)).toBe(false);
    fireEvent.click(probhatItem);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("set_input_mode", {
        mode: { FixedLayout: { id: "probhat" } },
      });
    });

    // Voice toggle
    fireEvent.click(screen.getByTestId("topbar-voice-toggle"));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("toggle_voice_typing");
    });

    // OSK toggle
    fireEvent.click(screen.getByTestId("topbar-osk-toggle"));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("toggle_osk");
    });

    // Settings Studio button
    fireEvent.click(screen.getByTestId("topbar-settings-button"));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("show_main_window");
    });

    // Dock menu -> Top Left
    fireEvent.click(screen.getByTestId("topbar-dock-button"));
    const dockMenu = await screen.findByTestId("topbar-dock-menu");
    fireEvent.click(within(dockMenu).getByRole("menuitem", { name: "Top Left" }));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("dock_topbar", {
        dock: "top-left",
      });
    });

    // Drag handle -> move_topbar_by(dx, dy)
    const dragHandle = screen.getByTestId("topbar-drag-handle");
    const pointerDownEvt = Object.assign(
      new Event("pointerdown", { bubbles: true, cancelable: true }),
      { screenX: 200, screenY: 20, clientX: 200, clientY: 20, pointerId: 1 },
    );
    const pointerMoveEvt = Object.assign(
      new Event("pointermove", { bubbles: true, cancelable: true }),
      { screenX: 230, screenY: 45, clientX: 230, clientY: 45, pointerId: 1 },
    );
    const pointerUpEvt = Object.assign(
      new Event("pointerup", { bubbles: true, cancelable: true }),
      { pointerId: 1 },
    );
    fireEvent(dragHandle, pointerDownEvt);
    fireEvent(window, pointerMoveEvt);
    fireEvent(window, pointerUpEvt);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("move_topbar_by", {
        dx: 30,
        dy: 25,
      });
    });

    // Hide TopBar
    fireEvent.click(screen.getByTestId("topbar-hide-button"));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("hide_topbar");
    });
  });

  it("renders OnScreenKeyboard at ?window=osk with dynamic layout layers, Kar/Fala bar, virtual keys, and no focus stealing", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};
    window.history.replaceState({}, "", "/?window=osk");

    const status: TypingStatus = {
      language: "Bangla",
      input_mode: { FixedLayout: { id: "probhat" } },
      preview_mode: "ClassicPreview",
      output_encoding: "Unicode",
      voice_state: "Idle",
    };

    mockedInvoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_typing_status") return status;
      if (cmd === "get_config") return createDefaultConfig();
      if (cmd === "list_layouts") return MOCK_LAYOUTS;
      if (cmd === "get_layout_definition") {
        const { layoutId } = args as { layoutId: string };
        if (layoutId === "probhat") return MOCK_PROBHAT_DEF;
        return {
          id: layoutId,
          metadata: {
            name: layoutId,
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

    render(<App />);

    expect(
      await screen.findByTestId("on-screen-keyboard"),
    ).toBeInTheDocument();
    expect(document.documentElement.dataset.window).toBe("osk");

    // Probhat normal layer: Key A -> া
    const keyA = await screen.findByTestId("osk-key-A");
    await waitFor(() => {
      expect(keyA).toHaveTextContent("া");
    });

    // Focus-steal prevention check on key mousedown
    expect(fireEvent.mouseDown(keyA)).toBe(false);

    // Click Key A -> osk_inject_text("া")
    fireEvent.click(keyA);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("osk_inject_text", {
        text: "া",
      });
    });

    // Toggle Shift -> Key A updates to অ
    fireEvent.click(screen.getByTestId("osk-shift-toggle"));
    expect(keyA).toHaveTextContent("অ");

    // Toggle AltGr -> Shift+AltGr updates Key A to ৠ
    fireEvent.click(screen.getByTestId("osk-altgr-toggle"));
    expect(keyA).toHaveTextContent("ৠ");

    // Turn off Shift (AltGr only) -> Key A updates to ঌ
    fireEvent.click(screen.getByTestId("osk-shift-toggle"));
    expect(keyA).toHaveTextContent("ঌ");

    // Click Kar quick-bar button (ি)
    const karBar = screen.getByTestId("osk-kar-fala-bar");
    const karIButton = within(karBar).getByRole("button", {
      name: /Insert ি/i,
    });
    expect(fireEvent.mouseDown(karIButton)).toBe(false);
    fireEvent.click(karIButton);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("osk_inject_text", {
        text: "ি",
      });
    });

    // Click Space, Backspace, Enter -> osk_send_key
    fireEvent.click(screen.getByTestId("osk-key-space"));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("osk_send_key", {
        key: "space",
      });
    });

    fireEvent.click(screen.getByTestId("osk-key-backspace"));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("osk_send_key", {
        key: "backspace",
      });
    });

    fireEvent.click(screen.getByTestId("osk-key-enter"));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("osk_send_key", {
        key: "enter",
      });
    });

    // Close OSK -> hide_osk
    fireEvent.click(screen.getByTestId("osk-close-button"));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("hide_osk");
    });
  });
});
