import { useState, type FormEvent } from "react";
import {
  Database,
  Plus,
  ShieldAlert,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import {
  type ArunConfig,
  formatMemoryBytes,
  type PredictionStats,
} from "../types/arun";

interface PredictionSettingsViewProps {
  config: ArunConfig;
  predictionStats: PredictionStats;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
  onSetLearningPaused: (paused: boolean) => void;
  onClearLearnedHistory: () => void;
}

const SUGGESTION_COUNTS = [1, 2, 3, 4, 5] as const;
const COMMON_EXCLUDED_APPS = [
  "keepassxc.exe",
  "1password.exe",
  "bitwarden.exe",
] as const;

interface SwitchControlProps {
  id: string;
  label: string;
  description: string;
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}

function SwitchControl({
  id,
  label,
  description,
  checked,
  disabled,
  onChange,
}: SwitchControlProps) {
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

export function PredictionSettingsView({
  config,
  predictionStats,
  isSaving,
  onUpdateConfig,
  onSetLearningPaused,
  onClearLearnedHistory,
}: PredictionSettingsViewProps) {
  const [appInput, setAppInput] = useState("");

  const wordCount = predictionStats?.word_count ?? 0;
  const bigramCount = predictionStats?.bigram_count ?? 0;
  const trigramCount = predictionStats?.trigram_count ?? 0;
  const memoryLabel = formatMemoryBytes(predictionStats?.memory_bytes ?? 0);

  const learningStatus = !config.prediction.enabled
    ? { label: "Disabled", ok: false }
    : config.prediction.learning_paused || !config.prediction.learn_locally
      ? { label: "Learning Paused", ok: false }
      : { label: "Active (Local SQLite)", ok: true };

  function addExcludedApp(rawName: string) {
    const trimmed = rawName.trim();
    if (!trimmed) return;
    const normalized = trimmed.toLowerCase();
    const exists = config.prediction.excluded_apps.some(
      (item) => item.toLowerCase() === normalized,
    );
    if (exists) {
      setAppInput("");
      return;
    }

    onUpdateConfig(
      {
        ...config,
        prediction: {
          ...config.prediction,
          excluded_apps: [...config.prediction.excluded_apps, trimmed],
        },
      },
      `Excluded ${trimmed} from prediction learning.`,
    );
    setAppInput("");
  }

  function handleSubmitExcludedApp(event: FormEvent) {
    event.preventDefault();
    addExcludedApp(appInput);
  }

  function handleRemoveExcludedApp(appToRemove: string) {
    onUpdateConfig(
      {
        ...config,
        prediction: {
          ...config.prediction,
          excluded_apps: config.prediction.excluded_apps.filter(
            (item) => item !== appToRemove,
          ),
        },
      },
      `Removed ${appToRemove} from excluded apps.`,
    );
  }

  const remainingPresets = COMMON_EXCLUDED_APPS.filter(
    (preset) =>
      !config.prediction.excluded_apps.some(
        (item) => item.toLowerCase() === preset.toLowerCase(),
      ),
  );

  return (
    <div
      data-testid="prediction-settings-view"
      className="flex flex-col gap-4"
    >
      {/* Memory & Learned Stats Card */}
      <section
        aria-label="Prediction Memory and Counts"
        className="arun-glass rounded-2xl p-5"
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Database className="h-4 w-4" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
                  Next-Word Prediction & Local Learning
                </h2>
                <span
                  className={`rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                    learningStatus.ok
                      ? "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
                      : "bg-[var(--arun-status-warn-bg)] text-[var(--arun-status-warn)]"
                  }`}
                >
                  {learningStatus.label}
                </span>
              </div>
              <p className="text-xs text-[var(--arun-text-muted)]">
                100% offline N-gram engine stored locally in encrypted-at-rest
                OS profile SQLite
              </p>
            </div>
          </div>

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

        <dl className="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-4">
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3.5 py-2.5">
            <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
              Learned Words
            </dt>
            <dd
              data-testid="prediction-word-count"
              className="font-mono-code mt-0.5 text-base font-bold text-[var(--arun-text-primary)]"
            >
              {wordCount.toLocaleString()}
            </dd>
          </div>
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3.5 py-2.5">
            <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
              Bigrams
            </dt>
            <dd
              data-testid="prediction-bigram-count"
              className="font-mono-code mt-0.5 text-base font-bold text-[var(--arun-text-primary)]"
            >
              {bigramCount.toLocaleString()}
            </dd>
          </div>
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3.5 py-2.5">
            <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
              Trigrams
            </dt>
            <dd
              data-testid="prediction-trigram-count"
              className="font-mono-code mt-0.5 text-base font-bold text-[var(--arun-text-primary)]"
            >
              {trigramCount.toLocaleString()}
            </dd>
          </div>
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3.5 py-2.5">
            <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
              Memory Footprint
            </dt>
            <dd
              data-testid="prediction-memory-usage"
              className="font-mono-code mt-0.5 text-base font-bold text-[var(--arun-accent)]"
            >
              {memoryLabel}
            </dd>
          </div>
        </dl>
      </section>

      {/* Prediction Behavior & Privacy Controls */}
      <section
        aria-label="Prediction Behavior Controls"
        className="arun-glass rounded-2xl p-5"
      >
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <Sparkles className="h-4 w-4" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
              Prediction & Learning Controls
            </h3>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Tune suggestion count and local learning privacy rules
            </p>
          </div>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-3 md:grid-cols-2">
          <SwitchControl
            id="prediction-enabled-switch"
            label="Enable Next-Word Prediction"
            description="Show up to 5 Bangla word predictions after committing a word"
            checked={config.prediction.enabled}
            disabled={isSaving}
            onChange={(checked) =>
              onUpdateConfig(
                {
                  ...config,
                  prediction: {
                    ...config.prediction,
                    enabled: checked,
                  },
                },
                checked
                  ? "Next-word prediction enabled."
                  : "Next-word prediction disabled.",
              )
            }
          />

          <SwitchControl
            id="prediction-learn-locally-switch"
            label="Learn from My Typing Locally"
            description="Improve future rankings using your on-device SQLite n-grams"
            checked={config.prediction.learn_locally}
            disabled={isSaving}
            onChange={(checked) =>
              onUpdateConfig(
                {
                  ...config,
                  prediction: {
                    ...config.prediction,
                    learn_locally: checked,
                  },
                },
                checked
                  ? "Local prediction learning enabled."
                  : "Local prediction learning turned off.",
              )
            }
          />

          <SwitchControl
            id="prediction-pause-learning-switch"
            label="Pause Local Learning"
            description="Temporarily freeze recording without losing existing learned words"
            checked={config.prediction.learning_paused}
            disabled={isSaving}
            onChange={onSetLearningPaused}
          />

          <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3">
            <div>
              <span className="block text-sm font-semibold text-[var(--arun-text-primary)]">
                Max Suggestions
              </span>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Maximum next-word options shown (1–5)
              </p>
            </div>
            <div
              role="radiogroup"
              aria-label="Max Suggestions"
              className="inline-flex shrink-0 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-0.5"
            >
              {SUGGESTION_COUNTS.map((count) => {
                const selected = config.prediction.max_suggestions === count;
                return (
                  <button
                    key={count}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    disabled={isSaving}
                    onClick={() =>
                      onUpdateConfig(
                        {
                          ...config,
                          prediction: {
                            ...config.prediction,
                            max_suggestions: count,
                          },
                        },
                        `Max predictions set to ${count}.`,
                      )
                    }
                    className={`rounded-lg px-2.5 py-1 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
                      selected
                        ? "arun-accent-pill"
                        : "text-[var(--arun-text-secondary)] hover:text-[var(--arun-text-primary)]"
                    }`}
                  >
                    {count}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </section>

      {/* Excluded Sensitive Apps */}
      <section
        aria-label="Excluded Sensitive Applications"
        className="arun-glass rounded-2xl p-5"
      >
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <ShieldAlert className="h-4 w-4" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
              Excluded Sensitive Apps
            </h3>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Password fields are always skipped automatically. Add process
              names to never record or predict inside them.
            </p>
          </div>
        </div>

        <form
          onSubmit={handleSubmitExcludedApp}
          className="mt-4 flex flex-wrap items-center gap-2"
        >
          <label htmlFor="excluded-app-input" className="sr-only">
            Excluded application process name
          </label>
          <input
            id="excluded-app-input"
            type="text"
            value={appInput}
            onChange={(event) => setAppInput(event.target.value)}
            placeholder="e.g. keepassxc.exe"
            disabled={isSaving}
            className="font-mono-code min-w-[220px] flex-1 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-xs text-[var(--arun-text-primary)] placeholder:text-[var(--arun-text-muted)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
          />
          <button
            type="submit"
            disabled={isSaving || !appInput.trim()}
            className="arun-accent-pill inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-50"
          >
            <Plus className="h-3.5 w-3.5" />
            Add App
          </button>
        </form>

        {remainingPresets.length > 0 && (
          <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
            <span className="text-[11px] font-medium text-[var(--arun-text-muted)]">
              Quick add:
            </span>
            {remainingPresets.map((preset) => (
              <button
                key={preset}
                type="button"
                disabled={isSaving}
                onClick={() => addExcludedApp(preset)}
                className="font-mono-code rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2 py-0.5 text-[11px] text-[var(--arun-text-secondary)] transition-colors hover:border-[var(--arun-border-strong)] hover:text-[var(--arun-text-primary)]"
              >
                + {preset}
              </button>
            ))}
          </div>
        )}

        <div className="mt-4">
          {config.prediction.excluded_apps.length === 0 ? (
            <p className="rounded-xl border border-dashed border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-4 py-3 text-xs text-[var(--arun-text-muted)]">
              No custom applications excluded yet.
            </p>
          ) : (
            <ul
              aria-label="Excluded applications list"
              className="flex flex-wrap gap-2"
            >
              {config.prediction.excluded_apps.map((app) => (
                <li
                  key={app}
                  className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)]"
                >
                  <span className="font-mono-code">{app}</span>
                  <button
                    type="button"
                    disabled={isSaving}
                    aria-label={`Remove ${app}`}
                    onClick={() => handleRemoveExcludedApp(app)}
                    className="rounded p-0.5 text-[var(--arun-text-muted)] transition-colors hover:bg-[var(--arun-bg-hover)] hover:text-[var(--arun-status-err)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>
    </div>
  );
}
