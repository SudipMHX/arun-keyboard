import { useEffect, useState, type FormEvent } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Cloud,
  Cpu,
  KeyRound,
  Languages,
  MessageSquareQuote,
  Mic,
  Play,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Sliders,
  Square,
  Volume2,
  Wifi,
  WifiOff,
  X,
} from "lucide-react";
import {
  dismissVoiceError,
  getVoiceStatus,
  listVoiceMicrophones,
  listVoiceProviders,
  setVoiceApiKey,
  startVoiceTyping,
  stopVoiceTyping,
  subscribeVoiceEvent,
  subscribeVoiceStatusChanged,
  toggleVoiceTyping,
} from "../lib/tauri";
import {
  type ArunConfig,
  type AudioDeviceInfo,
  createDefaultVoicePillState,
  type VoiceEvent,
  type VoicePillState,
  type VoiceProviderSummary,
} from "../types/arun";

interface VoiceSettingsViewProps {
  config: ArunConfig;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
}

const SPOKEN_COMMANDS = [
  { spoken: "দাঁড়ি", output: "।", label: "Dari (period)" },
  { spoken: "কমা", output: ",", label: "Comma" },
  { spoken: "প্রশ্নবোধক", output: "?", label: "Question mark" },
  { spoken: "নতুন লাইন", output: "↵ \\n", label: "New line" },
] as const;

const LANGUAGE_OPTIONS = [
  { value: "bn-BD", label: "বাংলা (bn-BD)", sublabel: "Bangla (Bangladesh)" },
  { value: "en-US", label: "English (en-US)", sublabel: "English (US)" },
] as const;

interface SwitchRowProps {
  id: string;
  label: string;
  description: string;
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}

function SwitchRow({
  id,
  label,
  description,
  checked,
  disabled,
  onChange,
}: SwitchRowProps) {
  return (
    <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3">
      <div>
        <label
          htmlFor={id}
          className="block cursor-pointer text-sm font-semibold text-[var(--arun-text-primary)]"
        >
          {label}
        </label>
        <p className="text-xs text-[var(--arun-text-muted)]">{description}</p>
      </div>
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:cursor-not-allowed disabled:opacity-60 ${
          checked
            ? "border-transparent bg-[var(--arun-accent)]"
            : "border-[var(--arun-border)] bg-[var(--arun-bg-solid)]"
        }`}
      >
        <span
          aria-hidden="true"
          className={`inline-block h-4 w-4 rounded-full bg-white shadow transition-transform ${
            checked ? "translate-x-6" : "translate-x-1"
          }`}
        />
      </button>
    </div>
  );
}

export function VoiceSettingsView({
  config,
  isSaving,
  onUpdateConfig,
}: VoiceSettingsViewProps) {
  const [microphones, setMicrophones] = useState<AudioDeviceInfo[]>([]);
  const [providers, setProviders] = useState<VoiceProviderSummary[]>([]);
  const [voiceStatus, setVoiceStatus] = useState<VoicePillState>(() =>
    createDefaultVoicePillState(),
  );
  const [isRefreshingMics, setIsRefreshingMics] = useState(false);
  const [isVoiceBusy, setIsVoiceBusy] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [keyStatusNote, setKeyStatusNote] = useState<string | null>(null);

  const [silenceInput, setSilenceInput] = useState(
    String(config.voice.silence_timeout_ms),
  );
  const [maxUtteranceInput, setMaxUtteranceInput] = useState(
    String(config.voice.max_utterance_ms),
  );
  const [timingError, setTimingError] = useState<string | null>(null);

  const [cloudEndpointInput, setCloudEndpointInput] = useState(
    config.voice.cloud_endpoint,
  );
  const [cloudModelInput, setCloudModelInput] = useState(
    config.voice.cloud_model,
  );
  const [apiKeyInput, setApiKeyInput] = useState("");

  useEffect(() => {
    setSilenceInput(String(config.voice.silence_timeout_ms));
    setMaxUtteranceInput(String(config.voice.max_utterance_ms));
    setCloudEndpointInput(config.voice.cloud_endpoint);
    setCloudModelInput(config.voice.cloud_model);
    setTimingError(null);
  }, [
    config.voice.silence_timeout_ms,
    config.voice.max_utterance_ms,
    config.voice.cloud_endpoint,
    config.voice.cloud_model,
  ]);

  async function refreshProvidersAndStatus() {
    try {
      const [loadedProviders, loadedStatus] = await Promise.all([
        listVoiceProviders(),
        getVoiceStatus(),
      ]);
      setProviders(loadedProviders);
      setVoiceStatus(loadedStatus);
    } catch (error) {
      setLocalError(
        error instanceof Error
          ? error.message
          : "Unable to query voice providers.",
      );
    }
  }

  async function refreshMicrophones() {
    setIsRefreshingMics(true);
    try {
      const devices = await listVoiceMicrophones();
      setMicrophones(devices);
    } catch (error) {
      setLocalError(
        error instanceof Error
          ? error.message
          : "Unable to enumerate audio input devices.",
      );
    } finally {
      setIsRefreshingMics(false);
    }
  }

  useEffect(() => {
    let active = true;
    const unlisteners: Array<() => void> = [];

    async function bootstrap() {
      try {
        const [loadedMics, loadedProviders, loadedStatus] = await Promise.all([
          listVoiceMicrophones(),
          listVoiceProviders(),
          getVoiceStatus(),
        ]);
        if (!active) return;
        setMicrophones(loadedMics);
        setProviders(loadedProviders);
        setVoiceStatus(loadedStatus);

        const [unlistenStatus, unlistenEvent] = await Promise.all([
          subscribeVoiceStatusChanged((nextStatus) => {
            if (!active) return;
            setVoiceStatus(nextStatus);
          }),
          subscribeVoiceEvent((voiceEvent: VoiceEvent) => {
            if (!active) return;
            if ("AudioLevel" in voiceEvent) {
              setVoiceStatus((prev) => ({
                ...prev,
                level: voiceEvent.AudioLevel.level,
                speech_active: voiceEvent.AudioLevel.speech_active,
              }));
            } else if ("TranscriptInterim" in voiceEvent) {
              setVoiceStatus((prev) => ({
                ...prev,
                interim_text: voiceEvent.TranscriptInterim.text,
              }));
            } else if ("TranscriptFinal" in voiceEvent) {
              setVoiceStatus((prev) => ({
                ...prev,
                interim_text: "",
                final_text: voiceEvent.TranscriptFinal.text,
                error_message: null,
              }));
            } else if ("Error" in voiceEvent) {
              setVoiceStatus((prev) => ({
                ...prev,
                state: "Error",
                error_message: voiceEvent.Error.message,
              }));
            } else if ("StateChanged" in voiceEvent) {
              setVoiceStatus((prev) => ({
                ...prev,
                state: voiceEvent.StateChanged.state,
              }));
            }
          }),
        ]);

        if (!active) {
          unlistenStatus();
          unlistenEvent();
          return;
        }
        unlisteners.push(unlistenStatus, unlistenEvent);
      } catch (error) {
        if (!active) return;
        setLocalError(
          error instanceof Error
            ? error.message
            : "Failed to initialize Voice Typing workspace.",
        );
      }
    }

    void bootstrap();

    return () => {
      active = false;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  // Re-fetch provider readiness whenever cloud endpoint or active provider changes
  useEffect(() => {
    void refreshProvidersAndStatus();
  }, [config.voice.provider, config.voice.cloud_endpoint, config.voice.enabled]);

  const isListeningOrProcessing =
    voiceStatus.state === "Listening" || voiceStatus.state === "Processing";
  const effectiveError =
    voiceStatus.state === "Error"
      ? voiceStatus.error_message || "Voice typing encountered an error."
      : localError;

  async function handleStartVoice() {
    setIsVoiceBusy(true);
    setLocalError(null);
    try {
      const next = await startVoiceTyping();
      setVoiceStatus(next);
    } catch (error) {
      setLocalError(
        error instanceof Error ? error.message : "Failed to start voice typing.",
      );
    } finally {
      setIsVoiceBusy(false);
    }
  }

  async function handleStopVoice() {
    setIsVoiceBusy(true);
    setLocalError(null);
    try {
      const next = await stopVoiceTyping();
      setVoiceStatus(next);
    } catch (error) {
      setLocalError(
        error instanceof Error ? error.message : "Failed to stop voice typing.",
      );
    } finally {
      setIsVoiceBusy(false);
    }
  }

  async function handleToggleVoice() {
    setIsVoiceBusy(true);
    setLocalError(null);
    try {
      const next = await toggleVoiceTyping();
      setVoiceStatus(next);
    } catch (error) {
      setLocalError(
        error instanceof Error
          ? error.message
          : "Failed to toggle voice typing.",
      );
    } finally {
      setIsVoiceBusy(false);
    }
  }

  async function handleDismissError() {
    setLocalError(null);
    try {
      const next = await dismissVoiceError();
      setVoiceStatus(next);
    } catch {
      // Ignore dismiss failures
    }
  }

  function handleSaveTiming(event?: FormEvent) {
    event?.preventDefault();
    const silenceMs = Number(silenceInput);
    const maxMs = Number(maxUtteranceInput);

    if (
      !Number.isFinite(silenceMs) ||
      silenceMs < 500 ||
      silenceMs > 10000
    ) {
      setTimingError("Silence timeout must be between 500 and 10000 ms.");
      return;
    }
    if (!Number.isFinite(maxMs) || maxMs < 3000 || maxMs > 120000) {
      setTimingError("Max utterance must be between 3000 and 120000 ms.");
      return;
    }

    setTimingError(null);
    onUpdateConfig(
      {
        ...config,
        voice: {
          ...config.voice,
          silence_timeout_ms: Math.round(silenceMs),
          max_utterance_ms: Math.round(maxMs),
        },
      },
      "Voice VAD timing parameters updated.",
    );
  }

  function handleSaveCloudConfig(event: FormEvent) {
    event.preventDefault();
    onUpdateConfig(
      {
        ...config,
        voice: {
          ...config.voice,
          cloud_endpoint: cloudEndpointInput.trim(),
          cloud_model: cloudModelInput.trim() || "whisper-large-v3-turbo",
        },
      },
      "Cloud Whisper endpoint and model saved.",
    );
  }

  async function handleApplyApiKey(event: FormEvent) {
    event.preventDefault();
    setIsVoiceBusy(true);
    setLocalError(null);
    try {
      const next = await setVoiceApiKey(apiKeyInput);
      setVoiceStatus(next);
      setApiKeyInput("");
      setKeyStatusNote(
        next.has_api_key
          ? "API key applied in RAM (never saved to config.json)."
          : "Runtime API key cleared from RAM.",
      );
    } catch (error) {
      setLocalError(
        error instanceof Error
          ? error.message
          : "Failed to apply runtime API key.",
      );
    } finally {
      setIsVoiceBusy(false);
    }
  }

  async function handleClearApiKey() {
    setIsVoiceBusy(true);
    setLocalError(null);
    try {
      const next = await setVoiceApiKey("");
      setVoiceStatus(next);
      setApiKeyInput("");
      setKeyStatusNote("Runtime API key cleared from RAM.");
    } finally {
      setIsVoiceBusy(false);
    }
  }

  const meterPercent = Math.round(
    Math.min(1, Math.max(0, voiceStatus.level)) * 100,
  );
  const shortcutLabel = config.shortcuts.voice_typing || "Ctrl+Shift+V";

  return (
    <div data-testid="voice-settings-view" className="flex flex-col gap-4">
      {/* Master Enable & Live Test Strip */}
      <section
        aria-label="Voice Typing Control and Live Test"
        className="arun-glass rounded-2xl p-5"
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Mic className="h-4 w-4" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
                  Voice Typing Studio
                </h2>
                <span
                  data-testid="voice-settings-live-state"
                  className={`rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                    voiceStatus.state === "Listening"
                      ? "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
                      : voiceStatus.state === "Error"
                        ? "bg-[var(--arun-status-err-bg)] text-[var(--arun-status-err)]"
                        : voiceStatus.state === "Processing"
                          ? "bg-[var(--arun-status-warn-bg)] text-[var(--arun-status-warn)]"
                          : "bg-[var(--arun-bg-elevated)] text-[var(--arun-text-muted)]"
                  }`}
                >
                  {voiceStatus.state}
                </span>
              </div>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Dictate Bangla & English anywhere via{" "}
                <span className="font-mono-code font-semibold">
                  {shortcutLabel}
                </span>{" "}
                with automatic spoken punctuation
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {isListeningOrProcessing ? (
              <button
                type="button"
                disabled={isVoiceBusy}
                onClick={() => void handleStopVoice()}
                className="inline-flex items-center gap-1.5 rounded-xl bg-[var(--arun-status-err-bg)] px-3.5 py-1.5 text-xs font-semibold text-[var(--arun-status-err)] transition-colors hover:opacity-90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
              >
                <Square className="h-3.5 w-3.5 fill-current" />
                Stop Voice Typing
              </button>
            ) : (
              <button
                type="button"
                disabled={isVoiceBusy}
                onClick={() => void handleStartVoice()}
                className="arun-accent-pill inline-flex items-center gap-1.5 rounded-xl px-3.5 py-1.5 text-xs font-semibold transition-opacity hover:opacity-95 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
              >
                <Play className="h-3.5 w-3.5 fill-current" />
                Start Voice Typing
              </button>
            )}

            <button
              type="button"
              disabled={isVoiceBusy}
              onClick={() => void handleToggleVoice()}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              <Activity className="h-3.5 w-3.5 text-[var(--arun-accent)]" />
              Toggle
            </button>
          </div>
        </div>

        <div className="mt-4">
          <SwitchRow
            id="voice-enabled-switch"
            label="Enable Voice Typing"
            description="Allow Ctrl+Shift+V hotkey and system tray Voice Typing activation."
            checked={config.voice.enabled}
            disabled={isSaving}
            onChange={(checked) =>
              onUpdateConfig(
                {
                  ...config,
                  voice: { ...config.voice, enabled: checked },
                },
                checked
                  ? "Voice Typing enabled."
                  : "Voice Typing disabled.",
              )
            }
          />
        </div>

        {/* Live Audio Meter & Transcript Preview */}
        <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-2">
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3">
            <div className="flex items-center justify-between text-xs">
              <span className="flex items-center gap-1.5 font-semibold text-[var(--arun-text-primary)]">
                <Volume2 className="h-3.5 w-3.5 text-[var(--arun-accent)]" />
                Live Audio Meter
              </span>
              <span className="font-mono-code text-[var(--arun-text-muted)]">
                {voiceStatus.speech_active ? "Speech Active" : `${meterPercent}%`}
              </span>
            </div>
            <div
              role="progressbar"
              aria-label="Microphone audio level"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={meterPercent}
              className="mt-2 h-2.5 w-full overflow-hidden rounded-full bg-[var(--arun-bg-solid)]"
            >
              <div
                data-testid="voice-audio-meter-fill"
                style={{ width: `${meterPercent}%` }}
                className={`h-full rounded-full transition-[width] duration-75 ${
                  voiceStatus.speech_active
                    ? "bg-[var(--arun-accent)]"
                    : "bg-[var(--arun-accent-2)]"
                }`}
              />
            </div>
          </div>

          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3">
            <span className="block text-xs font-semibold text-[var(--arun-text-primary)]">
              Transcript Preview
            </span>
            <p
              data-testid="voice-settings-transcript"
              className="font-bangla mt-1 truncate text-sm font-semibold text-[var(--arun-text-primary)]"
            >
              {voiceStatus.interim_text.trim() ||
                voiceStatus.final_text.trim() ||
                "Start a voice test to preview live Bangla or English output."}
            </p>
          </div>
        </div>

        {effectiveError && (
          <div
            role="alert"
            data-testid="voice-settings-error-banner"
            className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[var(--arun-status-err)]/35 bg-[var(--arun-status-err-bg)] px-4 py-2.5 text-xs text-[var(--arun-status-err)]"
          >
            <span className="flex items-center gap-2 font-medium">
              <AlertTriangle className="h-4 w-4 shrink-0" />
              <span>{effectiveError}</span>
            </span>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => void handleStartVoice()}
                className="inline-flex items-center gap-1 rounded-lg bg-[var(--arun-bg-solid)] px-2.5 py-1 font-semibold text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              >
                <RotateCcw className="h-3 w-3" />
                Retry
              </button>
              <button
                type="button"
                onClick={() => void handleDismissError()}
                className="inline-flex items-center gap-1 rounded-lg px-2 py-1 font-semibold hover:bg-[var(--arun-bg-solid)]/60 focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              >
                <X className="h-3 w-3" />
                Dismiss
              </button>
            </div>
          </div>
        )}
      </section>

      {/* STT Provider Cards */}
      <section
        aria-label="Speech-to-Text Providers"
        className="arun-glass rounded-2xl p-5"
      >
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <Cpu className="h-4 w-4" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
              Speech-to-Text Providers
            </h3>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Choose between built-in browser recognition, 100% offline local
              models, or BYOK Cloud Whisper
            </p>
          </div>
        </div>

        <div
          role="radiogroup"
          aria-label="STT Provider"
          className="mt-4 grid grid-cols-1 gap-3 md:grid-cols-2"
        >
          {providers.map((provider) => {
            const selected = config.voice.provider === provider.id;
            return (
              <button
                key={provider.id}
                type="button"
                role="radio"
                aria-checked={selected}
                disabled={isSaving}
                data-testid={`voice-provider-card-${provider.id}`}
                onClick={() =>
                  onUpdateConfig(
                    {
                      ...config,
                      voice: { ...config.voice, provider: provider.id },
                    },
                    `Switched STT provider to ${provider.name}.`,
                  )
                }
                className={`flex flex-col justify-between rounded-xl border p-4 text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
                  selected
                    ? "border-[var(--arun-accent)] bg-[var(--arun-accent-soft)]/50 shadow-xs"
                    : "border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] hover:border-[var(--arun-border-strong)]"
                }`}
              >
                <div>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-sm font-bold text-[var(--arun-text-primary)]">
                      {provider.name}
                    </span>
                    <span
                      className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-bold ${
                        provider.available
                          ? "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
                          : "bg-[var(--arun-status-warn-bg)] text-[var(--arun-status-warn)]"
                      }`}
                    >
                      {provider.available ? "Ready" : "Setup Needed"}
                    </span>
                  </div>

                  <div className="mt-2 flex flex-wrap items-center gap-1.5">
                    <span
                      className={`inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[10px] font-semibold ${
                        provider.is_offline
                          ? "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
                          : "border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-[var(--arun-text-secondary)]"
                      }`}
                    >
                      {provider.is_offline ? (
                        <WifiOff className="h-2.5 w-2.5" />
                      ) : (
                        <Wifi className="h-2.5 w-2.5" />
                      )}
                      {provider.is_offline ? "Offline" : "Online"}
                    </span>

                    {provider.supports_bangla && (
                      <span className="rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--arun-text-primary)]">
                        Bangla
                      </span>
                    )}
                    {provider.supports_english && (
                      <span className="rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--arun-text-primary)]">
                        English
                      </span>
                    )}
                    <span className="font-mono-code rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-1.5 py-0.5 text-[10px] text-[var(--arun-text-muted)]">
                      {provider.license}
                    </span>
                  </div>

                  <p className="mt-2.5 text-xs text-[var(--arun-text-secondary)]">
                    {provider.privacy_note}
                  </p>
                </div>

                <p className="mt-2 border-t border-[var(--arun-border)] pt-2 text-[11px] text-[var(--arun-text-muted)]">
                  <strong className="font-semibold text-[var(--arun-text-secondary)]">
                    Limitations:
                  </strong>{" "}
                  {provider.limitations}
                </p>
              </button>
            );
          })}
        </div>
      </section>

      {/* Microphone, Language, and Mode Controls */}
      <section
        aria-label="Microphone, Language, and Activation Mode"
        className="arun-glass rounded-2xl p-5"
      >
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <Languages className="h-4 w-4" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
              Microphone, Language & Activation Mode
            </h3>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Configure audio input hardware, dictation language, and{" "}
              {shortcutLabel} behavior
            </p>
          </div>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-4 lg:grid-cols-3">
          {/* Microphone Selector */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5">
            <div className="flex items-center justify-between gap-2">
              <label
                htmlFor="voice-mic-select"
                className="text-xs font-bold text-[var(--arun-text-primary)]"
              >
                Microphone
              </label>
              <button
                type="button"
                aria-label="Refresh microphones"
                disabled={isRefreshingMics}
                onClick={() => void refreshMicrophones()}
                className="inline-flex items-center gap-1 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2 py-0.5 text-[11px] font-semibold text-[var(--arun-text-secondary)] hover:text-[var(--arun-text-primary)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
              >
                <RefreshCw
                  className={`h-3 w-3 ${isRefreshingMics ? "animate-spin" : ""}`}
                />
                Refresh
              </button>
            </div>
            <select
              id="voice-mic-select"
              aria-label="Microphone"
              disabled={isSaving}
              value={config.voice.microphone_id ?? ""}
              onChange={(event) => {
                const val = event.target.value;
                onUpdateConfig(
                  {
                    ...config,
                    voice: {
                      ...config.voice,
                      microphone_id: val ? val : null,
                    },
                  },
                  val
                    ? `Selected microphone: ${val}`
                    : "Selected system default microphone.",
                );
              }}
              className="mt-2 w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-xs font-semibold text-[var(--arun-text-primary)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              <option value="">System Default Microphone</option>
              {microphones.map((mic) => (
                <option key={mic.id} value={mic.id}>
                  {mic.name}
                  {mic.is_default ? " (Default)" : ""} ·{" "}
                  {Math.round(mic.sample_rate / 1000)} kHz
                </option>
              ))}
            </select>
          </div>

          {/* Language Selector */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5">
            <span className="block text-xs font-bold text-[var(--arun-text-primary)]">
              Recognition Language
            </span>
            <div
              role="radiogroup"
              aria-label="Voice Recognition Language"
              className="mt-2 grid grid-cols-2 gap-2"
            >
              {LANGUAGE_OPTIONS.map((lang) => {
                const selected = config.voice.language === lang.value;
                return (
                  <button
                    key={lang.value}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    disabled={isSaving}
                    onClick={() =>
                      onUpdateConfig(
                        {
                          ...config,
                          voice: { ...config.voice, language: lang.value },
                        },
                        `Voice language set to ${lang.label}.`,
                      )
                    }
                    className={`rounded-xl border px-3 py-2 text-left text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
                      selected
                        ? "arun-accent-pill border-transparent"
                        : "border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
                    }`}
                  >
                    <span className="font-bangla block">{lang.label}</span>
                    <span
                      className={`block text-[10px] ${
                        selected
                          ? "text-white/80"
                          : "text-[var(--arun-text-muted)]"
                      }`}
                    >
                      {lang.sublabel}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Mode Selector: Push-to-Talk vs Toggle */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5">
            <span className="block text-xs font-bold text-[var(--arun-text-primary)]">
              Activation Mode ({shortcutLabel})
            </span>
            <div
              role="radiogroup"
              aria-label="Voice Activation Mode"
              className="mt-2 grid grid-cols-2 gap-2"
            >
              <button
                type="button"
                role="radio"
                aria-checked={config.voice.push_to_talk}
                disabled={isSaving}
                onClick={() =>
                  onUpdateConfig(
                    {
                      ...config,
                      voice: { ...config.voice, push_to_talk: true },
                    },
                    "Activation mode set to Push-to-Talk.",
                  )
                }
                className={`rounded-xl border px-3 py-2 text-left text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
                  config.voice.push_to_talk
                    ? "arun-accent-pill border-transparent"
                    : "border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
                }`}
              >
                <span className="block">Push-to-Talk</span>
                <span
                  className={`block text-[10px] ${
                    config.voice.push_to_talk
                      ? "text-white/80"
                      : "text-[var(--arun-text-muted)]"
                  }`}
                >
                  Hold {shortcutLabel}
                </span>
              </button>

              <button
                type="button"
                role="radio"
                aria-checked={!config.voice.push_to_talk}
                disabled={isSaving}
                onClick={() =>
                  onUpdateConfig(
                    {
                      ...config,
                      voice: { ...config.voice, push_to_talk: false },
                    },
                    "Activation mode set to Toggle.",
                  )
                }
                className={`rounded-xl border px-3 py-2 text-left text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
                  !config.voice.push_to_talk
                    ? "arun-accent-pill border-transparent"
                    : "border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
                }`}
              >
                <span className="block">Toggle</span>
                <span
                  className={`block text-[10px] ${
                    !config.voice.push_to_talk
                      ? "text-white/80"
                      : "text-[var(--arun-text-muted)]"
                  }`}
                >
                  Press {shortcutLabel}
                </span>
              </button>
            </div>
          </div>
        </div>
      </section>

      {/* Spoken Punctuation & VAD Timing */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <section
          aria-label="Spoken Punctuation"
          className="arun-glass rounded-2xl p-5"
        >
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <MessageSquareQuote className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Spoken Punctuation
              </h3>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Automatically convert spoken Bangla punctuation phrases
              </p>
            </div>
          </div>

          <div className="mt-4">
            <SwitchRow
              id="voice-spoken-punctuation-switch"
              label="Enable Spoken Punctuation"
              description="Replace spoken command words like দাঁড়ি and কমা with punctuation symbols."
              checked={config.voice.spoken_punctuation}
              disabled={isSaving}
              onChange={(checked) =>
                onUpdateConfig(
                  {
                    ...config,
                    voice: { ...config.voice, spoken_punctuation: checked },
                  },
                  checked
                    ? "Spoken punctuation enabled."
                    : "Spoken punctuation disabled.",
                )
              }
            />
          </div>

          <div
            data-testid="spoken-commands-reference"
            className="mt-3 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5"
          >
            <p className="text-xs font-bold text-[var(--arun-text-primary)]">
              Spoken Commands Reference
            </p>
            <ul className="mt-2 grid grid-cols-2 gap-2 text-xs">
              {SPOKEN_COMMANDS.map((cmd) => (
                <li
                  key={cmd.spoken}
                  className="flex items-center justify-between rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1.5"
                >
                  <span className="font-bangla font-semibold text-[var(--arun-text-primary)]">
                    {cmd.spoken}
                  </span>
                  <span className="font-mono-code rounded bg-[var(--arun-accent-soft)] px-1.5 py-0.5 font-bold text-[var(--arun-accent)]">
                    {cmd.output}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        </section>

        <section
          aria-label="Voice Activity Detection Timing"
          className="arun-glass rounded-2xl p-5"
        >
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Sliders className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Silence & Utterance Limits
              </h3>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Configure native VAD auto-finalization and safety stop windows
              </p>
            </div>
          </div>

          <form
            onSubmit={handleSaveTiming}
            className="mt-4 flex flex-col gap-3"
          >
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3">
                <label
                  htmlFor="voice-silence-timeout"
                  className="block text-xs font-bold text-[var(--arun-text-primary)]"
                >
                  Silence Timeout (ms)
                </label>
                <p className="text-[11px] text-[var(--arun-text-muted)]">
                  Range: 500–10000 ms
                </p>
                <input
                  id="voice-silence-timeout"
                  type="number"
                  min={500}
                  max={10000}
                  step={100}
                  value={silenceInput}
                  disabled={isSaving}
                  onChange={(event) => setSilenceInput(event.target.value)}
                  className="font-mono-code mt-2 w-full rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
                />
              </div>

              <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3">
                <label
                  htmlFor="voice-max-utterance"
                  className="block text-xs font-bold text-[var(--arun-text-primary)]"
                >
                  Max Utterance (ms)
                </label>
                <p className="text-[11px] text-[var(--arun-text-muted)]">
                  Range: 3000–120000 ms
                </p>
                <input
                  id="voice-max-utterance"
                  type="number"
                  min={3000}
                  max={120000}
                  step={1000}
                  value={maxUtteranceInput}
                  disabled={isSaving}
                  onChange={(event) => setMaxUtteranceInput(event.target.value)}
                  className="font-mono-code mt-2 w-full rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
                />
              </div>
            </div>

            {timingError && (
              <p
                role="alert"
                className="text-xs font-semibold text-[var(--arun-status-err)]"
              >
                {timingError}
              </p>
            )}

            <div className="flex justify-end">
              <button
                type="submit"
                disabled={isSaving}
                className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3.5 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
              >
                Apply Timing
              </button>
            </div>
          </form>
        </section>
      </div>

      {/* Cloud Whisper Configuration (BYOK, RAM-only API Key) */}
      <section
        aria-label="Cloud Whisper Configuration"
        className="arun-glass rounded-2xl p-5"
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Cloud className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Cloud Whisper Configuration (BYOK)
              </h3>
              <p className="text-xs text-[var(--arun-text-muted)]">
                OpenAI-compatible{" "}
                <span className="font-mono-code">/audio/transcriptions</span>{" "}
                endpoint over HTTPS (or localhost)
              </p>
            </div>
          </div>

          <span
            data-testid="cloud-api-key-status"
            className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-semibold ${
              voiceStatus.has_api_key
                ? "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
                : "bg-[var(--arun-bg-elevated)] text-[var(--arun-text-muted)]"
            }`}
          >
            <ShieldCheck className="h-3.5 w-3.5" />
            {voiceStatus.has_api_key ? "Key Loaded in RAM" : "No Key in RAM"}
          </span>
        </div>

        <form
          onSubmit={handleSaveCloudConfig}
          className="mt-4 grid grid-cols-1 gap-3 md:grid-cols-12"
        >
          <div className="md:col-span-6">
            <label
              htmlFor="voice-cloud-endpoint"
              className="block text-xs font-bold text-[var(--arun-text-primary)]"
            >
              Endpoint URL
            </label>
            <input
              id="voice-cloud-endpoint"
              type="url"
              placeholder="https://api.openai.com/v1/audio/transcriptions"
              value={cloudEndpointInput}
              disabled={isSaving}
              onChange={(event) => setCloudEndpointInput(event.target.value)}
              className="font-mono-code mt-1.5 w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-xs text-[var(--arun-text-primary)] placeholder:text-[var(--arun-text-muted)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            />
          </div>

          <div className="md:col-span-4">
            <label
              htmlFor="voice-cloud-model"
              className="block text-xs font-bold text-[var(--arun-text-primary)]"
            >
              Model Name
            </label>
            <input
              id="voice-cloud-model"
              type="text"
              placeholder="whisper-large-v3-turbo"
              value={cloudModelInput}
              disabled={isSaving}
              onChange={(event) => setCloudModelInput(event.target.value)}
              className="font-mono-code mt-1.5 w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-xs text-[var(--arun-text-primary)] placeholder:text-[var(--arun-text-muted)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            />
          </div>

          <div className="flex items-end md:col-span-2">
            <button
              type="submit"
              disabled={isSaving}
              className="w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              Save Cloud
            </button>
          </div>
        </form>

        <form
          onSubmit={(event) => void handleApplyApiKey(event)}
          className="mt-4 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <label
              htmlFor="voice-cloud-api-key"
              className="flex items-center gap-1.5 text-xs font-bold text-[var(--arun-text-primary)]"
            >
              <KeyRound className="h-3.5 w-3.5 text-[var(--arun-accent)]" />
              Runtime API Key (RAM Only)
            </label>
            <span className="text-[11px] font-medium text-[var(--arun-text-muted)]">
              Held strictly in RAM — never written to config.json or logs
            </span>
          </div>

          <div className="mt-2 flex flex-wrap items-center gap-2">
            <input
              id="voice-cloud-api-key"
              type="password"
              autoComplete="off"
              placeholder="Paste API key (e.g. sk-...)"
              value={apiKeyInput}
              disabled={isVoiceBusy}
              onChange={(event) => setApiKeyInput(event.target.value)}
              className="font-mono-code min-w-0 flex-1 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-xs text-[var(--arun-text-primary)] placeholder:text-[var(--arun-text-muted)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            />
            <button
              type="submit"
              disabled={isVoiceBusy}
              className="arun-accent-pill rounded-xl px-3.5 py-2 text-xs font-semibold focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              Apply Key in RAM
            </button>
            {voiceStatus.has_api_key && (
              <button
                type="button"
                disabled={isVoiceBusy}
                onClick={() => void handleClearApiKey()}
                className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-xs font-semibold text-[var(--arun-text-secondary)] hover:text-[var(--arun-status-err)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              >
                Clear Key
              </button>
            )}
          </div>

          {keyStatusNote && (
            <p className="mt-2 flex items-center gap-1.5 text-xs font-medium text-[var(--arun-status-ok)]">
              <CheckCircle2 className="h-3.5 w-3.5 shrink-0" />
              {keyStatusNote}
            </p>
          )}
        </form>
      </section>
    </div>
  );
}
