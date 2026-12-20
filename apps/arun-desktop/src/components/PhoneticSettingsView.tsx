import { useEffect, useState } from "react";
import { FlaskConical, Languages } from "lucide-react";
import { previewPhonetic } from "../lib/tauri";
import type { ArunConfig, CandidateItem } from "../types/arun";
import { SettingsSwitchRow } from "./SettingsSwitchRow";

interface PhoneticSettingsViewProps {
  config: ArunConfig;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
}

const PHONETIC_MODES = [
  {
    value: "char-and-dict",
    label: "Char + Dictionary",
    description: "Hybrid transliteration with Bangla dictionary & AutoCorrect ranking",
  },
  {
    value: "dictionary",
    label: "Dictionary Focus",
    description: "Prioritize matched Bangla dictionary & AutoCorrect entries",
  },
  {
    value: "only-char",
    label: "Only Phonetic",
    description: "Strict rule-based character transliteration without dictionary hints",
  },
] as const;

const TESTER_EXAMPLES = ["ami", "arun", "bangla", "bangladesh"] as const;

export function PhoneticSettingsView({
  config,
  isSaving,
  onUpdateConfig,
}: PhoneticSettingsViewProps) {
  const [testerInput, setTesterInput] = useState("ami");
  const [candidates, setCandidates] = useState<CandidateItem[]>([]);
  const [isTesting, setIsTesting] = useState(false);

  useEffect(() => {
    let active = true;
    async function runPreview() {
      if (!testerInput.trim()) {
        setCandidates([]);
        return;
      }
      setIsTesting(true);
      try {
        const res = await previewPhonetic(testerInput);
        if (active) setCandidates(res);
      } catch {
        if (active) setCandidates([]);
      } finally {
        if (active) setIsTesting(false);
      }
    }
    void runPreview();
    return () => {
      active = false;
    };
  }, [testerInput, config.phonetic]);

  function updatePhonetic(
    patch: Partial<ArunConfig["phonetic"]>,
    label: string,
  ) {
    onUpdateConfig(
      {
        ...config,
        phonetic: {
          ...config.phonetic,
          ...patch,
        },
      },
      label,
    );
  }

  return (
    <div
      data-testid="phonetic-settings-view"
      className="flex flex-col gap-4"
    >
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <Languages className="h-4 w-4" />
          </div>
          <div>
            <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
              Avro Phonetic Engine
            </h2>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Fine-tune English-to-Bangla transliteration, candidate window, and punctuation rules
            </p>
          </div>
        </div>

        <div className="mt-4 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
          <span className="block text-sm font-semibold text-[var(--arun-text-primary)]">
            Phonetic Ranking Mode
          </span>
          <div
            role="radiogroup"
            aria-label="Phonetic Mode"
            className="mt-2.5 grid grid-cols-1 gap-2 md:grid-cols-3"
          >
            {PHONETIC_MODES.map((option) => {
              const selected = config.phonetic.mode === option.value;
              return (
                <button
                  key={option.value}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  disabled={isSaving}
                  onClick={() =>
                    updatePhonetic(
                      { mode: option.value },
                      `Phonetic mode set to ${option.label}.`,
                    )
                  }
                  className={`rounded-xl border p-3 text-left transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
                    selected
                      ? "border-[var(--arun-border-strong)] bg-[var(--arun-accent-soft)]"
                      : "border-[var(--arun-border)] bg-[var(--arun-bg-solid)] hover:bg-[var(--arun-bg-hover)]"
                  }`}
                >
                  <p className="text-xs font-bold text-[var(--arun-text-primary)]">
                    {option.label}
                  </p>
                  <p className="mt-0.5 text-[11px] text-[var(--arun-text-muted)]">
                    {option.description}
                  </p>
                </button>
              );
            })}
          </div>
        </div>

        <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-2">
          <SettingsSwitchRow
            id="phonetic-show-preview"
            label="Show Candidate Preview Window"
            description="Display floating candidate popup near caret while composing"
            checked={config.phonetic.show_preview_window}
            disabled={isSaving}
            onChange={(checked) =>
              updatePhonetic(
                { show_preview_window: checked },
                "Phonetic preview window preference updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="phonetic-tab-browsing"
            label="Tab Candidate Browsing"
            description="Cycle phonetic candidates using the Tab key"
            checked={config.phonetic.tab_browsing}
            disabled={isSaving}
            onChange={(checked) =>
              updatePhonetic(
                { tab_browsing: checked },
                "Tab candidate browsing updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="phonetic-save-candidates"
            label="Remember Selected Candidates"
            description="Prioritize your previously chosen Bangla spellings"
            checked={config.phonetic.save_candidates}
            disabled={isSaving}
            onChange={(checked) =>
              updatePhonetic(
                { save_candidates: checked },
                "Candidate memory preference updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="phonetic-autocorrect"
            label="Enable AutoCorrect"
            description="Automatically suggest curated Bangla words from AutoCorrect"
            checked={config.phonetic.autocorrect_enabled}
            disabled={isSaving}
            onChange={(checked) =>
              updatePhonetic(
                { autocorrect_enabled: checked },
                "AutoCorrect preference updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="phonetic-jo-nukta"
            label="Enable Jo + Nukta (য়) Mapping"
            description="Map phonetic y/Y to য় when enabled"
            checked={config.phonetic.enable_jo_nukta}
            disabled={isSaving}
            onChange={(checked) =>
              updatePhonetic(
                { enable_jo_nukta: checked },
                "Jo + Nukta rule updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="phonetic-pipe-to-dot"
            label="Convert Pipe (|) to Dari (।)"
            description="Type Bangla Dari (।) with standard period or pipe"
            checked={config.phonetic.pipe_to_dot}
            disabled={isSaving}
            onChange={(checked) =>
              updatePhonetic(
                { pipe_to_dot: checked },
                "Pipe-to-Dari preference updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="phonetic-smart-quotes"
            label="Smart Typographic Quotes"
            description="Convert straight quotes into directional quotation marks"
            checked={config.phonetic.smart_quotes}
            disabled={isSaving}
            onChange={(checked) =>
              updatePhonetic(
                { smart_quotes: checked },
                "Smart quotes preference updated.",
              )
            }
          />
        </div>
      </section>

      {/* Live Phonetic Tester */}
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <FlaskConical className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Live Phonetic Tester
              </h3>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Test transliteration & dictionary candidates directly against the Rust engine
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            {TESTER_EXAMPLES.map((sample) => (
              <button
                key={sample}
                type="button"
                onClick={() => setTesterInput(sample)}
                className="font-mono-code rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2 py-0.5 text-[11px] font-semibold text-[var(--arun-text-secondary)] hover:border-[var(--arun-border-strong)] hover:text-[var(--arun-accent)]"
              >
                {sample}
              </button>
            ))}
          </div>
        </div>

        <div className="mt-3 flex flex-col gap-3">
          <div>
            <label
              htmlFor="phonetic-tester-input"
              className="mb-1 block text-xs font-semibold text-[var(--arun-text-secondary)]"
            >
              Romanized Bangla Input
            </label>
            <input
              id="phonetic-tester-input"
              type="text"
              value={testerInput}
              onChange={(e) => setTesterInput(e.target.value)}
              placeholder="Type Romanized Bangla (e.g. ami, bangla, arun)…"
              className="font-mono-code w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-sm text-[var(--arun-text-primary)] focus:border-[var(--arun-accent)] focus:outline-none"
            />
          </div>

          <div
            data-testid="phonetic-tester-results"
            className="flex flex-wrap items-center gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3"
          >
            {isTesting ? (
              <span className="text-xs text-[var(--arun-text-muted)]">
                Transliterating…
              </span>
            ) : candidates.length === 0 ? (
              <span className="text-xs text-[var(--arun-text-muted)]">
                Enter Romanized text above to preview candidates.
              </span>
            ) : (
              candidates.map((item, idx) => (
                <div
                  key={`${item.text}-${item.source}-${idx}`}
                  className={`flex items-center gap-2 rounded-xl border px-3 py-1.5 ${
                    idx === 0
                      ? "border-[var(--arun-border-strong)] bg-[var(--arun-accent-soft)]"
                      : "border-[var(--arun-border)] bg-[var(--arun-bg-solid)]"
                  }`}
                >
                  <span className="font-bangla text-base font-bold text-[var(--arun-text-primary)]">
                    {item.text}
                  </span>
                  <span className="rounded bg-[var(--arun-bg-elevated)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--arun-text-muted)]">
                    {item.source}
                  </span>
                </div>
              ))
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
