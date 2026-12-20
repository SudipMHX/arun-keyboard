import {
  cleanup,
  createEvent,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { resetPreviewStoreForTests } from "./lib/tauri";
import {
  createDefaultConfig,
  type CandidatePopupState,
} from "./types/arun";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const mockedInvoke = vi.mocked(invoke);
const mockedListen = vi.mocked(listen);

describe("ARUN Phase 3 Candidate Popup (?window=candidate)", () => {
  beforeEach(() => {
    resetPreviewStoreForTests();
    vi.clearAllMocks();
    window.history.replaceState({}, "", "/?window=candidate");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
    delete document.documentElement.dataset.window;
  });

  afterEach(() => {
    cleanup();
    window.history.replaceState({}, "", "/");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
    delete document.documentElement.dataset.window;
  });

  it("routes ?window=candidate to CandidatePopup in standalone preview mode without rendering Settings Studio", async () => {
    render(<App />);

    expect(await screen.findByTestId("candidate-popup")).toBeInTheDocument();
    expect(document.documentElement.dataset.window).toBe("candidate");
    expect(screen.getByTestId("candidate-raw-input")).toHaveTextContent("ami");
    expect(screen.getByText("আমি")).toBeInTheDocument();
    expect(screen.getByText("↑↓ / Tab · Space commit · Esc cancel")).toBeInTheDocument();
    expect(screen.queryByText("System Readiness")).not.toBeInTheDocument();

    const options = screen.getAllByRole("option");
    expect(options[0]).toHaveAttribute("aria-selected", "true");
    fireEvent.click(options[1]);
    await waitFor(() => {
      expect(options[1]).toHaveAttribute("aria-selected", "true");
    });
  });

  it("renders Bangla candidates, raw input, AutoCorrect badge, elevated warning, caret fallback, and invokes select_candidate on click", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    const popupState: CandidatePopupState = {
      visible: true,
      raw_input: "bangaldesh",
      selected_index: 0,
      candidates: [
        { text: "বাংলাদেশ", source: "AutoCorrect", score: 120 },
        { text: "বাঙালদেশ", source: "Phonetic", score: 95 },
        { text: "বাংলাদেশের", source: "Dictionary", score: 88 },
        { text: "বাংলাদেশী", source: "Prediction", score: 75 },
        { text: "bangaldesh", source: "Raw", score: 10 },
      ],
      popup_mode: "Composition",
      predictions: [],
      context_word: null,
      caret_available: false,
      target_elevated: true,
      target_process: "Taskmgr.exe",
    };

    mockedInvoke.mockImplementation(async (cmd) => {
      if (cmd === "get_candidate_state") return popupState;
      if (cmd === "get_config") return createDefaultConfig();
      if (cmd === "select_candidate") return undefined;
      return undefined;
    });

    render(<App />);

    expect(await screen.findByTestId("candidate-popup")).toBeInTheDocument();
    expect(screen.getByTestId("candidate-raw-input")).toHaveTextContent(
      "bangaldesh",
    );
    expect(screen.getByTestId("autocorrect-badge")).toHaveTextContent(
      "AutoCorrect",
    );
    expect(screen.getByTestId("elevated-warning-badge")).toHaveTextContent(
      "Elevated app",
    );
    expect(screen.getByTestId("caret-fallback-badge")).toHaveTextContent(
      "Caret fallback",
    );

    const listbox = screen.getByRole("listbox", {
      name: "Bangla phonetic candidates",
    });
    expect(listbox).toBeInTheDocument();

    const options = screen.getAllByRole("option");
    expect(options).toHaveLength(5);
    expect(options[0]).toHaveAttribute("aria-selected", "true");
    expect(options[0]).toHaveTextContent("1");
    expect(options[0]).toHaveTextContent("বাংলাদেশ");
    expect(options[0]).toHaveTextContent("AutoCorrect");

    // Verify mousedown prevents default focus stealing
    const mouseDownEvent = createEvent.mouseDown(options[2]);
    fireEvent(options[2], mouseDownEvent);
    expect(mouseDownEvent.defaultPrevented).toBe(true);

    // Click option index 2 -> invokes select_candidate({ index: 2 })
    fireEvent.click(options[2]);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("select_candidate", {
        index: 2,
      });
    });
    expect(options[2]).toHaveAttribute("aria-selected", "true");
  });

  it("caps displayed candidates to 8 rows and updates dynamically on arun://candidates-updated", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    let candidatesHandler: ((state: CandidatePopupState) => void) | null = null;

    mockedListen.mockImplementation(async (eventName, handler) => {
      if (eventName === "arun://candidates-updated") {
        candidatesHandler = (payload: CandidatePopupState) =>
          handler({ event: eventName, id: 1, payload });
      }
      return () => {};
    });

    const tenCandidates = Array.from({ length: 10 }, (_, idx) => ({
      text: `শব্দ-${idx + 1}`,
      source: "Dictionary" as const,
      score: 100 - idx,
    }));

    mockedInvoke.mockImplementation(async (cmd) => {
      if (cmd === "get_candidate_state") {
        return {
          visible: true,
          raw_input: "shobdo",
          selected_index: 0,
          candidates: tenCandidates,
          popup_mode: "Composition",
          predictions: [],
          context_word: null,
          caret_available: true,
          target_elevated: false,
          target_process: "notepad.exe",
        };
      }
      if (cmd === "get_config") return createDefaultConfig();
      return undefined;
    });

    render(<App />);

    expect(await screen.findByTestId("candidate-popup")).toBeInTheDocument();
    expect(screen.getAllByRole("option")).toHaveLength(8);
    expect(screen.queryByText("শব্দ-9")).not.toBeInTheDocument();

    expect(candidatesHandler).not.toBeNull();
    candidatesHandler!({
      visible: true,
      raw_input: "amar",
      selected_index: 1,
      candidates: [
        { text: "আমার", source: "Phonetic", score: 100 },
        { text: "অমর", source: "Dictionary", score: 85 },
      ],
      popup_mode: "Composition",
      predictions: [],
      context_word: null,
      caret_available: true,
      target_elevated: false,
      target_process: "notepad.exe",
    });

    await waitFor(() => {
      expect(screen.getByTestId("candidate-raw-input")).toHaveTextContent("amar");
    });
    const updatedOptions = screen.getAllByRole("option");
    expect(updatedOptions).toHaveLength(2);
    expect(updatedOptions[1]).toHaveAttribute("aria-selected", "true");
    expect(updatedOptions[1]).toHaveTextContent("অমর");
  });

  it("renders Prediction mode with context_word, Elevated app badge, 1..5 numbering, prevents focus on mousedown, caps at 5, and invokes select_prediction", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    const sevenPredictions = [
      { text: "বাংলাদেশ", source: "Prediction" as const, score: 98 },
      { text: "তোমাকে", source: "Prediction" as const, score: 90 },
      { text: "বাঙালি", source: "Prediction" as const, score: 85 },
      { text: "এখন", source: "Prediction" as const, score: 80 },
      { text: "কাজ", source: "Prediction" as const, score: 75 },
      { text: "ষষ্ঠ-অপশন", source: "Prediction" as const, score: 70 },
      { text: "সপ্তম-অপশন", source: "Prediction" as const, score: 65 },
    ];

    const predictionState: CandidatePopupState = {
      visible: true,
      raw_input: "",
      selected_index: 0,
      candidates: [],
      popup_mode: "Prediction",
      predictions: sevenPredictions,
      context_word: "আমি",
      caret_available: true,
      target_elevated: true,
      target_process: "powershell.exe",
    };

    mockedInvoke.mockImplementation(async (cmd) => {
      if (cmd === "get_candidate_state") return predictionState;
      if (cmd === "get_config") return createDefaultConfig();
      if (cmd === "select_prediction") return undefined;
      if (cmd === "dismiss_candidate") return undefined;
      return undefined;
    });

    render(<App />);

    expect(await screen.findByTestId("candidate-popup")).toHaveAttribute(
      "data-popup-mode",
      "Prediction",
    );
    expect(screen.getByTestId("prediction-mode-pill")).toHaveTextContent(
      "Next word",
    );
    expect(screen.getByTestId("prediction-context-word")).toHaveTextContent(
      "আমি →",
    );
    expect(screen.getByTestId("elevated-warning-badge")).toHaveTextContent(
      "Elevated app",
    );
    expect(
      screen.getByText("↑↓ / 1–5 · Tab / Enter accept · Esc close"),
    ).toBeInTheDocument();

    const listbox = screen.getByRole("listbox", {
      name: "Bangla next-word predictions",
    });
    const options = screen.getAllByRole("option");
    expect(options).toHaveLength(5);
    expect(screen.queryByText("ষষ্ঠ-অপশন")).not.toBeInTheDocument();
    expect(options[0]).toHaveTextContent("1");
    expect(options[0]).toHaveTextContent("বাংলাদেশ");
    expect(options[0]).toHaveTextContent("Next");
    expect(options[4]).toHaveTextContent("5");
    expect(options[4]).toHaveTextContent("কাজ");

    // Prevent focus stealing on mousedown
    const mouseDownEvent = createEvent.mouseDown(options[2]);
    fireEvent(options[2], mouseDownEvent);
    expect(mouseDownEvent.defaultPrevented).toBe(true);

    // Click option 2 -> invokes select_prediction({ index: 2 })
    fireEvent.click(options[2]);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("select_prediction", {
        index: 2,
      });
    });

    // Keyboard navigation: ArrowDown -> Tab accepts updated selection, 4 -> immediate, Escape -> dismiss
    fireEvent.keyDown(listbox, { key: "ArrowDown" });
    fireEvent.keyDown(listbox, { key: "Tab" });
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("select_prediction", {
        index: 3,
      });
    });

    fireEvent.keyDown(listbox, { key: "2" });
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("select_prediction", {
        index: 1,
      });
    });

    fireEvent.keyDown(listbox, { key: "Escape" });
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("dismiss_candidate");
    });
  });

  it("shows compact Suggestions chip strip in Composition mode when predictions exist", async () => {
    render(<App />);

    expect(await screen.findByTestId("candidate-popup")).toHaveAttribute(
      "data-popup-mode",
      "Composition",
    );
    const strip = screen.getByTestId("composition-suggestions-strip");
    expect(strip).toHaveTextContent("Suggestions");
    expect(strip).toHaveTextContent("বাংলাদেশ");
    expect(strip).toHaveTextContent("বাঙালি");
    // Candidate listbox still only counts the 4 composition candidates
    expect(screen.getAllByRole("option")).toHaveLength(4);
  });
});
