import {
  act,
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
import type {
  WebSpeechRecognitionErrorEventLike,
  WebSpeechRecognitionEventLike,
  WebSpeechRecognitionLike,
} from "./lib/webSpeech";
import {
  createDefaultConfig,
  createDefaultVoicePillState,
  type VoiceEvent,
  type VoicePillState,
} from "./types/arun";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const mockedInvoke = vi.mocked(invoke);
const mockedListen = vi.mocked(listen);

class MockSpeechRecognition implements WebSpeechRecognitionLike {
  static instances: MockSpeechRecognition[] = [];

  lang = "";
  interimResults = false;
  continuous = false;
  maxAlternatives = 1;
  onresult: ((event: WebSpeechRecognitionEventLike) => void) | null = null;
  onerror: ((event: WebSpeechRecognitionErrorEventLike) => void) | null = null;
  onend: (() => void) | null = null;
  onspeechstart: (() => void) | null = null;
  onspeechend: (() => void) | null = null;

  start = vi.fn();
  stop = vi.fn(() => {
    this.onend?.();
  });
  abort = vi.fn(() => {
    this.onend?.();
  });

  constructor() {
    MockSpeechRecognition.instances.push(this);
  }
}

describe("ARUN Phase 5 Floating Voice Pill (?window=voice)", () => {
  beforeEach(() => {
    resetPreviewStoreForTests();
    vi.clearAllMocks();
    MockSpeechRecognition.instances = [];
    window.history.replaceState({}, "", "/?window=voice");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
    delete (window as Window & { SpeechRecognition?: unknown })
      .SpeechRecognition;
    delete (window as Window & { webkitSpeechRecognition?: unknown })
      .webkitSpeechRecognition;
    delete document.documentElement.dataset.window;
    delete document.documentElement.dataset.reducedMotion;
  });

  afterEach(() => {
    cleanup();
    window.history.replaceState({}, "", "/");
    delete (window as Window & { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
    delete (window as Window & { SpeechRecognition?: unknown })
      .SpeechRecognition;
    delete (window as Window & { webkitSpeechRecognition?: unknown })
      .webkitSpeechRecognition;
    delete document.documentElement.dataset.window;
    delete document.documentElement.dataset.reducedMotion;
  });

  it("renders VoicePill in Listening state, streams Bangla TranscriptInterim, and prevents focus steal on Stop click", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    let voiceEventHandler: ((event: VoiceEvent) => void) | null = null;
    mockedListen.mockImplementation(async (eventName, handler) => {
      if (eventName === "arun://voice-event") {
        voiceEventHandler = (payload: VoiceEvent) =>
          handler({ event: eventName, id: 1, payload });
      }
      return () => {};
    });

    const listeningState: VoicePillState = {
      ...createDefaultVoicePillState(),
      state: "Listening",
      visible: true,
      provider_id: "local-whisper",
      provider_name: "Local Whisper (whisper.cpp)",
      language: "bn-BD",
      level: 0.65,
      speech_active: true,
    };

    mockedInvoke.mockImplementation(async (cmd) => {
      if (cmd === "get_voice_status") return listeningState;
      if (cmd === "get_config") return createDefaultConfig();
      if (cmd === "stop_voice_typing") {
        return {
          ...listeningState,
          state: "Idle",
          visible: false,
          level: 0,
          speech_active: false,
        };
      }
      return undefined;
    });

    render(<App />);

    expect(await screen.findByTestId("voice-pill")).toBeInTheDocument();
    expect(document.documentElement.dataset.window).toBe("voice");
    expect(screen.queryByText("System Readiness")).not.toBeInTheDocument();
    expect(screen.getByTestId("voice-status-badge")).toHaveTextContent(
      "Listening",
    );
    expect(screen.getByTestId("voice-provider-label")).toHaveTextContent(
      "Local Whisper",
    );
    expect(screen.getByTestId("voice-language-badge")).toHaveTextContent("BN");
    expect(screen.getByTestId("voice-waveform")).toBeInTheDocument();

    // Emit interim Bangla transcript over arun://voice-event
    expect(voiceEventHandler).not.toBeNull();
    act(() => {
      voiceEventHandler!({
        TranscriptInterim: { text: "আমার সোনার বাংলা" },
      });
    });

    expect(screen.getByTestId("voice-transcript-preview")).toHaveTextContent(
      "আমার সোনার বাংলা",
    );
    expect(screen.getByTestId("voice-transcript-preview")).toHaveClass(
      "font-bangla",
    );

    // Stop button prevents default mousedown focus stealing and invokes stop_voice_typing
    const stopBtn = screen.getByRole("button", { name: /Stop voice typing/i });
    const mouseDownEvent = createEvent.mouseDown(stopBtn);
    fireEvent(stopBtn, mouseDownEvent);
    expect(mouseDownEvent.defaultPrevented).toBe(true);

    fireEvent.click(stopBtn);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("stop_voice_typing");
    });
  });

  it("renders Error state with Retry and Dismiss buttons that invoke start_voice_typing and dismiss_voice_error", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};

    const errorState: VoicePillState = {
      ...createDefaultVoicePillState(),
      state: "Error",
      visible: true,
      error_message: "Web Speech API network error",
    };

    mockedInvoke.mockImplementation(async (cmd) => {
      if (cmd === "get_voice_status") return errorState;
      if (cmd === "get_config") return createDefaultConfig();
      if (cmd === "start_voice_typing") {
        return {
          ...errorState,
          state: "Listening",
          error_message: null,
        };
      }
      if (cmd === "dismiss_voice_error") {
        return {
          ...errorState,
          state: "Idle",
          visible: false,
          error_message: null,
        };
      }
      return undefined;
    });

    render(<App />);

    const banner = await screen.findByTestId("voice-error-banner");
    expect(banner).toHaveTextContent("Web Speech API network error");
    expect(screen.getByTestId("voice-status-badge")).toHaveTextContent("Error");

    const retryBtn = screen.getByRole("button", { name: /Retry/i });
    const retryMouseDown = createEvent.mouseDown(retryBtn);
    fireEvent(retryBtn, retryMouseDown);
    expect(retryMouseDown.defaultPrevented).toBe(true);

    fireEvent.click(retryBtn);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("start_voice_typing");
    });

    const dismissBtn = screen.getByRole("button", {
      name: /Dismiss voice error/i,
    });
    const dismissMouseDown = createEvent.mouseDown(dismissBtn);
    fireEvent(dismissBtn, dismissMouseDown);
    expect(dismissMouseDown.defaultPrevented).toBe(true);

    fireEvent.click(dismissBtn);
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("dismiss_voice_error");
    });
  });

  it("mounts Web Speech API bridge in VoicePill, streams interim/final Bangla transcripts, and reports network errors", async () => {
    (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ =
      {};
    (
      window as Window & { SpeechRecognition?: unknown }
    ).SpeechRecognition = MockSpeechRecognition;

    let currentPill: VoicePillState = {
      ...createDefaultVoicePillState(),
      state: "Listening",
      visible: true,
      provider_id: "web-speech",
      provider_name: "Browser Web Speech API",
      language: "bn-BD",
      push_to_talk: false,
    };

    const config = createDefaultConfig();
    config.appearance.reduced_motion = true;

    mockedInvoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_voice_status") return currentPill;
      if (cmd === "get_config") return config;
      if (cmd === "submit_voice_transcript") {
        const { text, isFinal } = args as { text: string; isFinal: boolean };
        currentPill = {
          ...currentPill,
          interim_text: isFinal ? "" : text,
          final_text: isFinal ? text : currentPill.final_text,
        };
        return currentPill;
      }
      if (cmd === "report_voice_error") {
        const { message } = args as { message: string };
        currentPill = {
          ...currentPill,
          state: "Error",
          visible: true,
          error_message: message,
        };
        return currentPill;
      }
      return currentPill;
    });

    render(<App />);

    const pill = await screen.findByTestId("voice-pill");
    expect(pill).toHaveAttribute("data-reduced-motion", "true");

    await waitFor(() => {
      expect(MockSpeechRecognition.instances).toHaveLength(1);
    });

    const recognition = MockSpeechRecognition.instances[0];
    expect(recognition.lang).toBe("bn-BD");
    expect(recognition.interimResults).toBe(true);
    expect(recognition.continuous).toBe(true);
    expect(recognition.start).toHaveBeenCalledTimes(1);

    // Stream an interim result
    act(() => {
      recognition.onresult?.({
        resultIndex: 0,
        results: {
          length: 1,
          0: {
            isFinal: false,
            length: 1,
            0: { transcript: "আমি বাংলা" },
          },
        },
      });
    });

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("submit_voice_transcript", {
        text: "আমি বাংলা",
        isFinal: false,
      });
    });

    // Stream a final result
    act(() => {
      recognition.onresult?.({
        resultIndex: 0,
        results: {
          length: 1,
          0: {
            isFinal: true,
            length: 1,
            0: { transcript: "আমি বাংলায় লিখছি দাঁড়ি" },
          },
        },
      });
    });

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("submit_voice_transcript", {
        text: "আমি বাংলায় লিখছি দাঁড়ি",
        isFinal: true,
      });
    });

    // Trigger WebView2 network error -> calls report_voice_error with recovery guidance
    act(() => {
      recognition.onerror?.({ error: "network" });
    });

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("report_voice_error", {
        message: expect.stringMatching(/Web Speech API network error/i),
      });
    });
  });
});
