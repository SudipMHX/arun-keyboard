import { Database, Keyboard, PanelTop, RotateCcw, Sliders, Trash2 } from "lucide-react";
import { getThemeDisplayName } from "../themes/registry";
import {
  type ArunConfig,
  type ColorMode,
  formatMemoryBytes,
  type OutputEncoding,
  type PredictionStats,
  type TypingPreviewMode,
  type TypingStatus,
} from "../types/arun";

interface QuickSettingsCardProps {
  config: ArunConfig;
  typingStatus: TypingStatus;
  predictionStats: PredictionStats;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
  onResetConfig: () => void;
  onToggleOutputEncoding: () => void;
  onChangePreviewMode: (mode: TypingPreviewMode) => void;
  onSetLearningPaused: (paused: boolean) => void;
  onClearLearnedHistory: () => void;
  onOpenPredictionSettings?: () => void;
  onToggleTopbar?: () => void;
  onToggleOsk?: () => void;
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
  predictionStats,
  isSaving,
  onUpdateConfig,
  onResetConfig,
  onToggleOutputEncoding,
  onChangePreviewMode,
  onSetLearningPaused,
  onClearLearnedHistory,
  onOpenPredictionSettings,
  onToggleTopbar,
  onToggleOsk,
}: QuickSettingsCardProps) {
  const wordCount = predictionStats?.word_count ?? 0;
  const bigramCount = predictionStats?.bigram_count ?? 0;
  const trigramCount = predictionStats?.trigram_count ?? 0;
  const memoryLabel = formatMemoryBytes(predictionStats?.memory_bytes ?? 0);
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

        <div className="flex flex-wrap items-center gap-2">
          {onToggleTopbar && (
            <button
              type="button"
              onClick={onToggleTopbar}
              disabled={isSaving}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] transition-colors hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              <PanelTop className="h-3.5 w-3.5" />
              Floating Top Bar
            </button>
          )}
          {onToggleOsk && (
            <button
              type="button"
              onClick={onToggleOsk}
              disabled={isSaving}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] transition-colors hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              <Keyboard className="h-3.5 w-3.5" />
              On-Screen Keyboard
            </button>
          )}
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
          onChange={onSetLearningPaused}
        />

        <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3">
          <div>
            <span className="block text-sm font-semibold text-[var(--arun-text-primary)]">
              Appearance Color Mode
            </span>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Switch {getThemeDisplayName(config.appearance.active_theme)} between System, Light, or Dark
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

      {/* Prediction Memory & Privacy Footer Strip */}
      <div
        data-testid="quick-prediction-privacy-card"
        className="mt-3 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3"
      >
        <div className="flex items-start gap-2.5">
          <Database className="mt-0.5 h-4 w-4 shrink-0 text-[var(--arun-accent)]" />
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-sm font-semibold text-[var(--arun-text-primary)]">
                Prediction Memory & Privacy
              </span>
              <span
                data-testid="quick-prediction-memory"
                className="font-mono-code rounded-full bg-[var(--arun-accent-soft)] px-2 py-0.5 text-[11px] font-semibold text-[var(--arun-accent)]"
              >
                {memoryLabel}
              </span>
            </div>
            <p
              data-testid="quick-prediction-counts"
              className="mt-0.5 text-xs text-[var(--arun-text-muted)]"
            >
              {wordCount.toLocaleString()} words ·{" "}
              {bigramCount.toLocaleString()} bigrams ·{" "}
              {trigramCount.toLocaleString()} trigrams stored locally
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {onOpenPredictionSettings && (
            <button
              type="button"
              onClick={onOpenPredictionSettings}
              className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] transition-colors hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)]"
            >
              Privacy & Excluded Apps
            </button>
          )}
          <button
            type="button"
            onClick={onClearLearnedHistory}
            disabled={isSaving}
            className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-status-err)]/30 bg-[var(--arun-status-err-bg)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-status-err)] transition-colors hover:opacity-90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
          >
            <Trash2 className="h-3.5 w-3.5" />
            Clear Learned History
          </button>
        </div>
      </div>
    </section>
  );
}
