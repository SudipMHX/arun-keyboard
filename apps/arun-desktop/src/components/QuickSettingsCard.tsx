import { RotateCcw, Sliders } from "lucide-react";
import type {
  ArunConfig,
  ColorMode,
  OutputEncoding,
  TypingPreviewMode,
  TypingStatus,
} from "../types/arun";

interface QuickSettingsCardProps {
  config: ArunConfig;
  typingStatus: TypingStatus;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
  onResetConfig: () => void;
  onToggleOutputEncoding: () => void;
  onChangePreviewMode: (mode: TypingPreviewMode) => void;
}

interface ToggleRowProps {
  id: string;
  label: string;
  description: string;
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}

function ToggleRow({
  id,
  label,
  description,
  checked,
  disabled,
  onChange,
}: ToggleRowProps) {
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

const COLOR_MODES: { value: ColorMode; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

const PREVIEW_MODES: { value: TypingPreviewMode; label: string }[] = [
  { value: "ClassicPreview", label: "Classic Preview" },
  { value: "LiveInline", label: "Live Inline" },
];

const OUTPUT_ENCODINGS: { value: OutputEncoding; label: string }[] = [
  { value: "Unicode", label: "Unicode" },
  { value: "BijoyAnsi", label: "Bijoy ANSI" },
];

export function QuickSettingsCard({
  config,
  typingStatus,
  isSaving,
  onUpdateConfig,
  onResetConfig,
  onToggleOutputEncoding,
  onChangePreviewMode,
}: QuickSettingsCardProps) {
  return (
    <section className="arun-glass rounded-2xl p-5" aria-label="Quick Settings">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <Sliders className="h-4 w-4" />
          </div>
          <div>
            <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
              Quick Settings
            </h2>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Changes validate and persist atomically to ARUN config & live IME
            </p>
          </div>
        </div>

        <button
          type="button"
          onClick={onResetConfig}
          disabled={isSaving}
          className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] transition-colors hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          Reset Defaults
        </button>
      </div>

      <div className="mt-4 grid grid-cols-1 gap-3 md:grid-cols-2">
        <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3">
          <div>
            <span className="block text-sm font-semibold text-[var(--arun-text-primary)]">
              Output Encoding
            </span>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Switch live output between Unicode UTF-8 and Bijoy ANSI
            </p>
          </div>
          <div
            role="radiogroup"
            aria-label="Output Encoding"
            className="inline-flex shrink-0 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-0.5"
          >
            {OUTPUT_ENCODINGS.map((option) => {
              const selected = typingStatus.output_encoding === option.value;
              return (
                <button
                  key={option.value}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  disabled={isSaving}
                  onClick={() => {
                    if (!selected) {
                      onToggleOutputEncoding();
                    }
                  }}
                  className={`rounded-lg px-2.5 py-1 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
                    selected
                      ? "arun-accent-pill"
                      : "text-[var(--arun-text-secondary)] hover:text-[var(--arun-text-primary)]"
                  }`}
                >
                  {option.label}
                </button>
              );
            })}
          </div>
        </div>

        <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3">
          <div>
            <span className="block text-sm font-semibold text-[var(--arun-text-primary)]">
              Phonetic Preview Mode
            </span>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Choose floating candidate popup or direct live inline typing
            </p>
          </div>
          <div
            role="radiogroup"
            aria-label="Phonetic Preview Mode"
            className="inline-flex shrink-0 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-0.5"
          >
            {PREVIEW_MODES.map((option) => {
              const selected = typingStatus.preview_mode === option.value;
              return (
                <button
                  key={option.value}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  disabled={isSaving}
                  onClick={() => {
                    if (!selected) {
                      onChangePreviewMode(option.value);
                    }
                  }}
                  className={`rounded-lg px-2.5 py-1 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
                    selected
                      ? "arun-accent-pill"
                      : "text-[var(--arun-text-secondary)] hover:text-[var(--arun-text-primary)]"
                  }`}
                >
                  {option.label}
                </button>
              );
            })}
          </div>
        </div>

        <ToggleRow
          id="toggle-preview-window"
          label="Show Phonetic Preview Window"
          description="Persist floating candidate popup preference in ARUN config"
          checked={config.phonetic.show_preview_window}
          disabled={isSaving}
          onChange={(checked) =>
            onUpdateConfig(
              {
                ...config,
                phonetic: {
                  ...config.phonetic,
                  show_preview_window: checked,
                },
              },
              "Phonetic preview mode updated.",
            )
          }
        />

        <ToggleRow
          id="toggle-low-perf"
          label="Low Performance Mode"
          description="Disable backdrop blur and heavy gradients for low-spec PCs"
          checked={config.appearance.low_performance_mode}
          disabled={isSaving}
          onChange={(checked) =>
            onUpdateConfig(
              {
                ...config,
                appearance: {
                  ...config.appearance,
                  low_performance_mode: checked,
                },
              },
              "Performance mode updated.",
            )
          }
        />

        <ToggleRow
          id="toggle-pause-learning"
          label="Pause Local Word Learning"
          description="Temporarily stop recording next-word predictions in SQLite"
          checked={config.prediction.learning_paused}
          disabled={isSaving}
          onChange={(checked) =>
            onUpdateConfig(
              {
                ...config,
                prediction: {
                  ...config.prediction,
                  learning_paused: checked,
                },
              },
              "Prediction learning preference updated.",
            )
          }
        />

        <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3">
          <div>
            <span className="block text-sm font-semibold text-[var(--arun-text-primary)]">
              Appearance Color Mode
            </span>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Switch Sunrise Glass between System, Light, or Dark
            </p>
          </div>
          <div
            role="radiogroup"
            aria-label="Appearance Color Mode"
            className="inline-flex rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-0.5"
          >
            {COLOR_MODES.map((modeOption) => {
              const selected = config.appearance.color_mode === modeOption.value;
              return (
                <button
                  key={modeOption.value}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  disabled={isSaving}
                  onClick={() =>
                    onUpdateConfig(
                      {
                        ...config,
                        appearance: {
                          ...config.appearance,
                          color_mode: modeOption.value,
                        },
                      },
                      `Color mode set to ${modeOption.label}.`,
                    )
                  }
                  className={`rounded-lg px-2.5 py-1 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
                    selected
                      ? "arun-accent-pill"
                      : "text-[var(--arun-text-secondary)] hover:text-[var(--arun-text-primary)]"
                  }`}
                >
                  {modeOption.label}
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </section>
  );
}
