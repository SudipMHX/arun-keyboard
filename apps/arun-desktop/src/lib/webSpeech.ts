export interface WebSpeechAlternativeLike {
  transcript: string;
  confidence?: number;
}

export interface WebSpeechResultLike {
  isFinal: boolean;
  length: number;
  [index: number]: WebSpeechAlternativeLike;
}

export interface WebSpeechResultListLike {
  length: number;
  [index: number]: WebSpeechResultLike;
}

export interface WebSpeechRecognitionEventLike {
  resultIndex: number;
  results: WebSpeechResultListLike;
}

export interface WebSpeechRecognitionErrorEventLike {
  error: string;
  message?: string;
}

export interface WebSpeechRecognitionLike {
  lang: string;
  interimResults: boolean;
  continuous: boolean;
  maxAlternatives: number;
  onresult: ((event: WebSpeechRecognitionEventLike) => void) | null;
  onerror: ((event: WebSpeechRecognitionErrorEventLike) => void) | null;
  onend: (() => void) | null;
  onspeechstart?: (() => void) | null;
  onspeechend?: (() => void) | null;
  start(): void;
  stop(): void;
  abort(): void;
}

export type WebSpeechRecognitionConstructor = new () => WebSpeechRecognitionLike;

interface SpeechRecognitionWindow extends Window {
  SpeechRecognition?: WebSpeechRecognitionConstructor;
  webkitSpeechRecognition?: WebSpeechRecognitionConstructor;
}

export function getSpeechRecognitionConstructor(): WebSpeechRecognitionConstructor | null {
  if (typeof window === "undefined") return null;
  const win = window as SpeechRecognitionWindow;
  return win.SpeechRecognition ?? win.webkitSpeechRecognition ?? null;
}

export function isWebSpeechSupported(): boolean {
  return getSpeechRecognitionConstructor() !== null;
}

export function mapWebSpeechError(errorCode: string, message?: string): string {
  switch (errorCode) {
    case "network":
      return "Web Speech API network error: Windows WebView2 cannot reach the browser speech service. Check your connection, click Retry, or switch to Local Whisper / Sherpa-ONNX / Cloud Whisper.";
    case "not-allowed":
      return "Microphone permission denied. Allow microphone access for ARUN in Windows Privacy Settings, then click Retry.";
    case "service-not-allowed":
      return "Speech recognition service is blocked by system or WebView2 policy. Enable Online Speech Recognition or switch to an offline provider.";
    case "no-speech":
      return "No speech detected. Speak clearly near your microphone and click Retry.";
    case "audio-capture":
      return "No working microphone detected. Connect a microphone or choose another input device in Voice Typing settings.";
    case "aborted":
      return "Speech recognition session was interrupted. Click Retry to resume.";
    default: {
      const detail = message?.trim() ? `: ${message.trim()}` : "";
      return `Web Speech error (${errorCode || "unknown"})${detail}. Click Retry or choose another STT provider.`;
    }
  }
}

export interface WebSpeechSessionOptions {
  language: string;
  pushToTalk: boolean;
  onInterim: (text: string) => void;
  onFinal: (text: string) => void;
  onError: (friendlyMessage: string, errorCode: string) => void;
  onSpeechActivity?: (active: boolean) => void;
  onEnd?: () => void;
}

/**
 * Manages a single WebView2 / browser `SpeechRecognition` session.
 * Intended to be mounted exclusively by the `?window=voice` Voice Pill window.
 */
export class WebSpeechSession {
  private recognition: WebSpeechRecognitionLike | null = null;
  private isStopping = false;
  private active = false;

  start(options: WebSpeechSessionOptions): boolean {
    const RecognitionCtor = getSpeechRecognitionConstructor();
    if (!RecognitionCtor) {
      options.onError(
        "Browser Web Speech API is unavailable in this WebView/browser. Switch to Local Whisper, Sherpa-ONNX, or Cloud Whisper in Voice Typing settings.",
        "unsupported",
      );
      return false;
    }

    this.stop();

    const recognition = new RecognitionCtor();
    recognition.lang = options.language.trim() || "bn-BD";
    recognition.interimResults = true;
    recognition.continuous = !options.pushToTalk;
    recognition.maxAlternatives = 1;

    this.isStopping = false;
    this.active = true;
    this.recognition = recognition;

    recognition.onspeechstart = () => {
      if (!this.isStopping) {
        options.onSpeechActivity?.(true);
      }
    };

    recognition.onspeechend = () => {
      options.onSpeechActivity?.(false);
    };

    recognition.onresult = (event) => {
      if (!event?.results) return;
      const startIndex = Math.max(0, event.resultIndex ?? 0);
      let interimChunk = "";
      const finalChunks: string[] = [];

      for (let i = startIndex; i < event.results.length; i += 1) {
        const result = event.results[i];
        const transcript = result?.[0]?.transcript ?? "";
        if (!transcript) continue;
        if (result.isFinal) {
          const trimmed = transcript.trim();
          if (trimmed) {
            finalChunks.push(trimmed);
          }
        } else {
          interimChunk += transcript;
        }
      }

      if (interimChunk.trim()) {
        options.onInterim(interimChunk.trim());
      }

      if (finalChunks.length > 0) {
        options.onFinal(finalChunks.join(" "));
      }
    };

    recognition.onerror = (event) => {
      const code = event?.error ?? "unknown";
      if (this.isStopping && code === "aborted") {
        return;
      }
      this.active = false;
      options.onSpeechActivity?.(false);
      options.onError(mapWebSpeechError(code, event?.message), code);
    };

    recognition.onend = () => {
      const wasStopping = this.isStopping;
      this.active = false;
      this.recognition = null;
      options.onSpeechActivity?.(false);
      if (!wasStopping) {
        options.onEnd?.();
      }
    };

    try {
      recognition.start();
      return true;
    } catch (error) {
      this.active = false;
      this.recognition = null;
      const msg =
        error instanceof Error
          ? error.message
          : "Unable to start browser SpeechRecognition.";
      options.onError(mapWebSpeechError("start-failed", msg), "start-failed");
      return false;
    }
  }

  stop(): void {
    if (!this.recognition) return;
    this.isStopping = true;
    this.active = false;
    const instance = this.recognition;
    this.recognition = null;
    try {
      instance.stop();
    } catch {
      // Ignore InvalidStateError if recognition already ended.
    }
  }

  abort(): void {
    if (!this.recognition) return;
    this.isStopping = true;
    this.active = false;
    const instance = this.recognition;
    this.recognition = null;
    try {
      instance.abort();
    } catch {
      // Ignore InvalidStateError if recognition already ended.
    }
  }

  isActive(): boolean {
    return this.active;
  }
}
