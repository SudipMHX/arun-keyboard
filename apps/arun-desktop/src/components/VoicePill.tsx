import { useEffect, useRef, useState } from "react";
import { AlertTriangle, Mic, RotateCcw, Square, X } from "lucide-react";
import {
  applyDocumentAppearance,
  setVoiceWindowSurface,
} from "../lib/appearance";
import {
  dismissVoiceError,
  getConfig,
  getVoiceStatus,
  startVoiceTyping,
  stopVoiceTyping,
  submitVoiceTranscript,
  reportVoiceError,
  subscribeConfigUpdated,
  subscribeVoiceEvent,
  subscribeVoiceStatusChanged,
} from "../lib/tauri";
import { WebSpeechSession } from "../lib/webSpeech";
import {
  type ArunConfig,
  createDefaultConfig,
  createDefaultVoicePillState,
  type VoiceEvent,
  type VoicePillState,
  type VoiceState,
} from "../types/arun";

const WAVEFORM_WEIGHTS = [0.45, 0.78, 1.0, 0.78, 0.45] as const;

function formatProviderShortLabel(providerId: string, providerName: string): string {
  switch (providerId) {
    case "web-speech":
      return "Web Speech";
    case "local-whisper":
      return "Local Whisper";
    case "sherpa-onnx":
      return "Sherpa-ONNX";
    case "cloud-whisper":
      return "Cloud Whisper";
    default:
      return providerName || providerId;
  }
}

function formatLanguageShortBadge(language: string): string {
  const lower = language.trim().toLowerCase();
  if (lower.startsWith("bn")) return "BN";
  if (lower.startsWith("en")) return "EN";
  return language.toUpperCase() || "BN";
}

function getStatusBadgeMeta(state: VoiceState): {
  label: string;
  badgeClass: string;
  dotClass: string;
} {
  switch (state) {
    case "Listening":
      return {
        label: "Listening",
        badgeClass:
          "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]",
        dotClass: "bg-[var(--arun-status-ok)]",
      };
    case "Processing":
      return {
        label: "Processing",
        badgeClass:
          "bg-[var(--arun-status-warn-bg)] text-[var(--arun-status-warn)]",
        dotClass: "bg-[var(--arun-status-warn)]",
      };
    case "Error":
      return {
        label: "Error",
        badgeClass:
          "bg-[var(--arun-status-err-bg)] text-[var(--arun-status-err)]",
        dotClass: "bg-[var(--arun-status-err)]",
      };
    default:
      return {
        label: "Idle",
        badgeClass:
          "bg-[var(--arun-bg-elevated)] text-[var(--arun-text-muted)]",
        dotClass: "bg-[var(--arun-text-muted)]",
      };
  }
}

function applyVoiceEventToPill(
  prev: VoicePillState,
  event: VoiceEvent,
): VoicePillState {
  if ("StateChanged" in event) {
    const nextState = event.StateChanged.state;
    return {
      ...prev,
      state: nextState,
      visible:
        nextState === "Listening" ||
        nextState === "Processing" ||
        nextState === "Error",
      level: nextState === "Idle" ? 0 : prev.level,
      speech_active: nextState === "Idle" ? false : prev.speech_active,
      error_message: nextState === "Listening" ? null : prev.error_message,
    };
  }
  if ("AudioLevel" in event) {
    return {
      ...prev,
      level: event.AudioLevel.level,
      speech_active: event.AudioLevel.speech_active,
    };
  }
  if ("TranscriptInterim" in event) {
    return {
      ...prev,
      interim_text: event.TranscriptInterim.text,
    };
  }
  if ("TranscriptFinal" in event) {
    return {
      ...prev,
      interim_text: "",
      final_text: event.TranscriptFinal.text,
      error_message: null,
    };
  }
  if ("Error" in event) {
    return {
      ...prev,
      state: "Error",
      visible: true,
      level: 0,
      speech_active: false,
      error_message: event.Error.message,
    };
  }
  return prev;
}

export function VoicePill() {
  const [pillState, setPillState] = useState<VoicePillState>(() =>
    createDefaultVoicePillState(),
  );
  const [config, setConfig] = useState<ArunConfig>(() => createDefaultConfig());
  const [fallbackTick, setFallbackTick] = useState(0);
  const [webSpeechActivity, setWebSpeechActivity] = useState(false);
  const webSpeechRef = useRef<WebSpeechSession | null>(null);

  useEffect(() => {
    setVoiceWindowSurface(true);
    let active = true;
    const unlisteners: Array<() => void> = [];

    async function bootstrap() {
      try {
        const [initialStatus, initialConfig] = await Promise.all([
          getVoiceStatus(),
          getConfig(),
        ]);
        if (!active) return;
        setPillState(initialStatus);
        setConfig(initialConfig);
        applyDocumentAppearance(initialConfig, "Voice");

        const [unlistenStatus, unlistenEvent, unlistenConfig] =
          await Promise.all([
            subscribeVoiceStatusChanged((nextStatus) => {
              if (!active) return;
              setPillState(nextStatus);
            }),
            subscribeVoiceEvent((voiceEvent) => {
              if (!active) return;
              setPillState((prev) => applyVoiceEventToPill(prev, voiceEvent));
            }),
            subscribeConfigUpdated((nextConfig) => {
              if (!active) return;
              setConfig(nextConfig);
              applyDocumentAppearance(nextConfig, "Voice");
            }),
          ]);

        if (!active) {
          unlistenStatus();
          unlistenEvent();
          unlistenConfig();
          return;
        }
        unlisteners.push(unlistenStatus, unlistenEvent, unlistenConfig);
      } catch {
        // Keep floating pill resilient if IPC is initializing
      }
    }

    void bootstrap();

    return () => {
      active = false;
      setVoiceWindowSurface(false);
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  const isListening = pillState.state === "Listening";
  const isProcessing = pillState.state === "Processing";
  const isError = pillState.state === "Error";
  const isActiveCapture = isListening || isProcessing;
  const isWebSpeechActive =
    pillState.provider_id === "web-speech" && isListening;
  const reducedMotion = config.appearance.reduced_motion;

  // Mount Web Speech API bridge strictly in the dedicated ?window=voice window
  // so it remains operational even when the main Settings window is hidden to tray.
  useEffect(() => {
    if (!isWebSpeechActive) {
      webSpeechRef.current?.stop();
      setWebSpeechActivity(false);
      return;
    }

    const session = new WebSpeechSession();
    webSpeechRef.current = session;

    session.start({
      language: pillState.language,
      pushToTalk: pillState.push_to_talk,
      onInterim: (text) => {
        void submitVoiceTranscript(text, false);
      },
      onFinal: (text) => {
        void submitVoiceTranscript(text, true);
      },
      onError: (friendlyMessage) => {
        void reportVoiceError(friendlyMessage);
      },
      onSpeechActivity: (active) => {
        setWebSpeechActivity(active);
      },
    });

    return () => {
      session.stop();
      if (webSpeechRef.current === session) {
        webSpeechRef.current = null;
      }
    };
  }, [isWebSpeechActive, pillState.language, pillState.push_to_talk]);

  // Lightweight fallback waveform cadence for Web Speech (which lacks raw PCM meter events)
  useEffect(() => {
    if (
      reducedMotion ||
      !isListening ||
      pillState.provider_id !== "web-speech" ||
      pillState.level > 0
    ) {
      return;
    }

    const timer = window.setInterval(() => {
      setFallbackTick((tick) => (tick + 1) % 8);
    }, 150);

    return () => window.clearInterval(timer);
  }, [reducedMotion, isListening, pillState.provider_id, pillState.level]);

  const isVisible = pillState.visible || pillState.state !== "Idle";
  if (!isVisible) {
    return (
      <div
        data-testid="voice-pill-hidden"
        className="h-full w-full bg-transparent"
        aria-hidden="true"
      />
    );
  }

  const statusMeta = getStatusBadgeMeta(pillState.state);
  const providerLabel = formatProviderShortLabel(
    pillState.provider_id,
    pillState.provider_name,
  );
  const languageBadge = formatLanguageShortBadge(pillState.language);
  const effectiveSpeechActive = pillState.speech_active || webSpeechActivity;

  function computeBarScale(index: number): number {
    if (!isActiveCapture) {
      return 0.22;
    }
    const weight = WAVEFORM_WEIGHTS[index] ?? 0.5;
    if (reducedMotion) {
      return effectiveSpeechActive ? 0.35 + weight * 0.45 : 0.3 + weight * 0.2;
    }
    if (pillState.level > 0) {
      const clamped = Math.min(1, Math.max(0.08, pillState.level));
      const speechBoost = effectiveSpeechActive ? 0.2 : 0.04;
      return Math.min(1, 0.2 + clamped * weight * 0.8 + speechBoost * weight);
    }
    if (pillState.provider_id === "web-speech") {
      const phase = ((fallbackTick + index * 2) % 4) / 3;
      const amplitude = effectiveSpeechActive ? 0.72 : 0.34;
      return Math.min(1, 0.22 + phase * amplitude * weight);
    }
    return 0.24 + weight * 0.25;
  }

  const transcriptDisplay =
    pillState.interim_text.trim() ||
    pillState.final_text.trim() ||
    (isProcessing
      ? "Transcribing speech…"
      : languageBadge === "BN"
        ? "বাংলায় কথা বলুন…"
        : "Speak now…");
  const isPlaceholder =
    !pillState.interim_text.trim() && !pillState.final_text.trim();

  async function handleStop() {
    try {
      await stopVoiceTyping();
    } catch {
      // Rust runtime remains authoritative
    }
  }

  async function handleRetry() {
    try {
      await startVoiceTyping();
    } catch {
      // Error state is emitted by runtime if retry fails
    }
  }

  async function handleDismissError() {
    try {
      await dismissVoiceError();
    } catch {
      // Ignore IPC errors on dismiss
    }
  }

  return (
    <div
      data-testid="voice-pill"
      data-voice-state={pillState.state}
      data-reduced-motion={String(reducedMotion)}
      className="flex h-full w-full items-center justify-center bg-transparent p-1.5 select-none"
    >
      <div className="arun-voice-surface flex h-full w-full flex-col justify-between rounded-2xl px-3 py-2 text-[var(--arun-text-primary)]">
        {/* Top bar: Waveform + Status + Provider + Language + Stop */}
        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 items-center gap-2">
            <div
              data-testid="voice-waveform"
              aria-hidden="true"
              className="flex h-5 items-center gap-0.5 rounded-lg bg-[var(--arun-bg-elevated)] px-1.5"
            >
              {WAVEFORM_WEIGHTS.map((_, index) => {
                const scale = computeBarScale(index);
                return (
                  <span
                    key={index}
                    data-testid={`voice-wave-bar-${index}`}
                    style={{ transform: `scaleY(${scale.toFixed(2)})` }}
                    className={`h-3.5 w-1 origin-center rounded-full ${
                      reducedMotion ? "" : "transition-transform duration-100"
                    } ${
                      isError
                        ? "bg-[var(--arun-status-err)]"
                        : effectiveSpeechActive || isListening
                          ? "bg-[var(--arun-accent)]"
                          : "bg-[var(--arun-text-muted)]"
                    }`}
                  />
                );
              })}
            </div>

            <span
              data-testid="voice-status-badge"
              className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-bold ${statusMeta.badgeClass}`}
            >
              <span
                aria-hidden="true"
                className={`h-1.5 w-1.5 rounded-full ${statusMeta.dotClass}`}
              />
              {statusMeta.label}
            </span>

            <span
              data-testid="voice-provider-label"
              className="truncate text-[10px] font-semibold text-[var(--arun-text-secondary)]"
              title={pillState.provider_name}
            >
              {providerLabel}
            </span>
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <span
              data-testid="voice-language-badge"
              className="rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-1.5 py-0.5 text-[10px] font-bold text-[var(--arun-accent)]"
            >
              {languageBadge}
            </span>

            {!isError && (
              <button
                type="button"
                aria-label="Stop voice typing"
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => void handleStop()}
                className="inline-flex items-center gap-1 rounded-lg bg-[var(--arun-status-err-bg)] px-2 py-0.5 text-[10px] font-bold text-[var(--arun-status-err)] hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              >
                <Square className="h-2.5 w-2.5 fill-current" aria-hidden="true" />
                Stop
              </button>
            )}
          </div>
        </div>

        {/* Bottom row: Recoverable Error Banner or Live Bangla Transcript Preview */}
        {isError ? (
          <div
            role="alert"
            data-testid="voice-error-banner"
            className="flex items-center justify-between gap-2 rounded-xl border border-[var(--arun-status-err)]/30 bg-[var(--arun-status-err-bg)] px-2.5 py-1.5 text-[11px] text-[var(--arun-status-err)]"
          >
            <div className="flex min-w-0 items-center gap-1.5">
              <AlertTriangle className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
              <span
                className="truncate font-medium"
                title={pillState.error_message ?? "Voice typing error"}
              >
                {pillState.error_message ?? "Voice typing failed."}
              </span>
            </div>
            <div className="flex shrink-0 items-center gap-1">
              <button
                type="button"
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => void handleRetry()}
                className="inline-flex items-center gap-1 rounded-md bg-[var(--arun-bg-solid)] px-2 py-0.5 text-[10px] font-bold text-[var(--arun-text-primary)] shadow-xs hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              >
                <RotateCcw className="h-2.5 w-2.5" aria-hidden="true" />
                Retry
              </button>
              <button
                type="button"
                aria-label="Dismiss voice error"
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => void handleDismissError()}
                className="inline-flex items-center rounded-md px-1.5 py-0.5 text-[10px] font-semibold hover:bg-[var(--arun-bg-solid)]/60 focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              >
                <X className="h-3 w-3" aria-hidden="true" />
                <span className="sr-only">Dismiss</span>
              </button>
            </div>
          </div>
        ) : (
          <div className="flex items-center gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2.5 py-1.5">
            <Mic
              className={`h-3.5 w-3.5 shrink-0 ${
                effectiveSpeechActive || isListening
                  ? "text-[var(--arun-accent)]"
                  : "text-[var(--arun-text-muted)]"
              }`}
              aria-hidden="true"
            />
            <p
              data-testid="voice-transcript-preview"
              className={`font-bangla truncate text-sm leading-snug ${
                isPlaceholder
                  ? "italic text-[var(--arun-text-muted)]"
                  : "font-semibold text-[var(--arun-text-primary)]"
              }`}
              title={transcriptDisplay}
            >
              {transcriptDisplay}
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
