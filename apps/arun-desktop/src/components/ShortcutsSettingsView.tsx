import { useEffect, useState, type FormEvent } from "react";
import { AlertCircle, CheckCircle2, Command, RotateCcw } from "lucide-react";
import { validateHotkey } from "../lib/tauri";
import {
  createDefaultConfig,
  type ArunConfig,
  type ShortcutsConfig,
} from "../types/arun";

interface ShortcutsSettingsViewProps {
  config: ArunConfig;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
}

const SHORTCUT_FIELDS: {
  key: keyof ShortcutsConfig;
  label: string;
  description: string;
}[] = [
  {
    key: "toggle_language",
    label: "Toggle Bangla / English",
    description: "Switch active keyboard language anywhere in Windows",
  },
  {
    key: "toggle_output_encoding",
    label: "Toggle Unicode / Bijoy ANSI",
    description: "Switch live output encoding between Unicode and Bijoy",
  },
  {
    key: "voice_typing",
    label: "Toggle Voice Typing",
    description: "Start or stop the floating Voice Pill microphone",
  },
  {
    key: "on_screen_keyboard",
    label: "Toggle On-Screen Keyboard",
    description: "Show or hide Avro Mouse interactive Bangla keyboard",
  },
];

export function ShortcutsSettingsView({
  config,
  isSaving,
  onUpdateConfig,
}: ShortcutsSettingsViewProps) {
  const [draft, setDraft] = useState<ShortcutsConfig>(config.shortcuts);
  const [fieldErrors, setFieldErrors] = useState<
    Partial<Record<keyof ShortcutsConfig, string>>
  >({});
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [isValidating, setIsValidating] = useState(false);

  useEffect(() => {
    setDraft(config.shortcuts);
  }, [config.shortcuts]);

  async function handleSave(event: FormEvent) {
    event.preventDefault();
    setIsValidating(true);
    setStatusMessage(null);
    const nextErrors: Partial<Record<keyof ShortcutsConfig, string>> = {};
    const canonical: ShortcutsConfig = { ...draft };

    for (const field of SHORTCUT_FIELDS) {
      try {
        canonical[field.key] = await validateHotkey(draft[field.key]);
      } catch (error) {
        nextErrors[field.key] =
          error instanceof Error ? error.message : "Invalid shortcut binding.";
      }
    }

    // Duplicate detection across canonicalized bindings
    const seen = new Map<string, keyof ShortcutsConfig>();
    for (const field of SHORTCUT_FIELDS) {
      if (nextErrors[field.key]) continue;
      const norm = canonical[field.key].toLowerCase();
      const firstKey = seen.get(norm);
      if (firstKey) {
        const msg = `Duplicate shortcut "${canonical[field.key]}" conflicts with another action.`;
        nextErrors[firstKey] = nextErrors[firstKey] ?? msg;
        nextErrors[field.key] = msg;
      } else {
        seen.set(norm, field.key);
      }
    }

    setFieldErrors(nextErrors);
    setIsValidating(false);

    if (Object.keys(nextErrors).length > 0) {
      return;
    }

    setDraft(canonical);
    onUpdateConfig(
      {
        ...config,
        shortcuts: canonical,
      },
      "Global keyboard shortcuts saved.",
    );
    setStatusMessage("Shortcuts validated and saved.");
  }

  function handleRestoreDefaults() {
    const defaults = createDefaultConfig().shortcuts;
    setDraft(defaults);
    setFieldErrors({});
    onUpdateConfig(
      {
        ...config,
        shortcuts: defaults,
      },
      "Default global shortcuts restored.",
    );
    setStatusMessage("Default shortcuts restored.");
  }

  return (
    <div
      data-testid="shortcuts-settings-view"
      className="flex flex-col gap-4"
    >
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Command className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Global Keyboard Shortcuts
              </h2>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Use modifiers (Ctrl, Shift, Alt, Win) plus a key (e.g. F12, Shift+F12, Ctrl+Shift+V)
              </p>
            </div>
          </div>

          <button
            type="button"
            disabled={isSaving || isValidating}
            onClick={handleRestoreDefaults}
            className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Restore Defaults
          </button>
        </div>

        <form onSubmit={(e) => void handleSave(e)} className="mt-4 flex flex-col gap-3">
          {SHORTCUT_FIELDS.map((field) => {
            const error = fieldErrors[field.key];
            const inputId = `shortcut-${field.key}`;
            return (
              <div
                key={field.key}
                className="flex flex-col gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5"
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <label
                      htmlFor={inputId}
                      className="block text-sm font-semibold text-[var(--arun-text-primary)]"
                    >
                      {field.label}
                    </label>
                    <p className="text-xs text-[var(--arun-text-muted)]">
                      {field.description}
                    </p>
                  </div>

                  <input
                    id={inputId}
                    type="text"
                    value={draft[field.key]}
                    onChange={(e) => {
                      const val = e.target.value;
                      setDraft((prev) => ({ ...prev, [field.key]: val }));
                      if (fieldErrors[field.key]) {
                        setFieldErrors((prev) => {
                          const next = { ...prev };
                          delete next[field.key];
                          return next;
                        });
                      }
                    }}
                    className={`font-mono-code w-48 rounded-xl border px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] focus:outline-none ${
                      error
                        ? "border-[var(--arun-status-err)] bg-[var(--arun-status-err-bg)]"
                        : "border-[var(--arun-border)] bg-[var(--arun-bg-solid)] focus:border-[var(--arun-accent)]"
                    }`}
                  />
                </div>

                {error && (
                  <p
                    role="alert"
                    data-testid={`shortcut-error-${field.key}`}
                    className="flex items-center gap-1.5 text-xs font-semibold text-[var(--arun-status-err)]"
                  >
                    <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                    <span>{error}</span>
                  </p>
                )}
              </div>
            );
          })}

          <div className="mt-1 flex flex-wrap items-center justify-between gap-3">
            {statusMessage ? (
              <span
                role="status"
                className="inline-flex items-center gap-1.5 text-xs font-semibold text-[var(--arun-status-ok)]"
              >
                <CheckCircle2 className="h-4 w-4" />
                {statusMessage}
              </span>
            ) : (
              <span className="text-xs text-[var(--arun-text-muted)]">
                All shortcuts are validated against Win32 hotkey bindings before saving.
              </span>
            )}

            <button
              type="submit"
              disabled={isSaving || isValidating}
              className="arun-accent-pill rounded-xl px-4 py-2 text-xs font-bold focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              {isValidating ? "Validating…" : "Save Shortcuts"}
            </button>
          </div>
        </form>
      </section>
    </div>
  );
}
