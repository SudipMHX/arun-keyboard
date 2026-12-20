import { useState } from "react";
import {
  ArrowLeftRight,
  Check,
  Copy,
  PlusCircle,
  SpellCheck2,
  Wrench,
} from "lucide-react";
import {
  addPersonalWord,
  checkSpelling,
  convertBijoyToUnicode,
  convertUnicodeToBijoy,
} from "../lib/tauri";
import type { SpellCheckReport } from "../types/arun";

type ConversionDirection = "unicode-to-bijoy" | "bijoy-to-unicode";

export function ToolsView() {
  // Unicode <-> Bijoy Converter state
  const [direction, setDirection] =
    useState<ConversionDirection>("unicode-to-bijoy");
  const [converterInput, setConverterInput] = useState("আমি বাংলায় গান গাই");
  const [converterOutput, setConverterOutput] = useState("");
  const [copied, setCopied] = useState(false);

  // Bangla Spell Checker state
  const [spellText, setSpellText] = useState("আমি বাংলদেশ ভালোবাসি");
  const [spellReport, setSpellReport] = useState<SpellCheckReport | null>(null);
  const [spellError, setSpellError] = useState<string | null>(null);
  const [spellStatusNote, setSpellStatusNote] = useState<string | null>(null);

  async function runConversion(
    text: string,
    targetDirection: ConversionDirection,
  ) {
    const res =
      targetDirection === "unicode-to-bijoy"
        ? await convertUnicodeToBijoy(text)
        : await convertBijoyToUnicode(text);
    setConverterOutput(res);
  }

  async function handleSwapDirection() {
    const nextDir: ConversionDirection =
      direction === "unicode-to-bijoy"
        ? "bijoy-to-unicode"
        : "unicode-to-bijoy";
    const nextInput = converterOutput || converterInput;
    setDirection(nextDir);
    setConverterInput(nextInput);
    await runConversion(nextInput, nextDir);
  }

  async function handleCopyOutput() {
    if (!converterOutput) return;
    try {
      await navigator.clipboard?.writeText(converterOutput);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setCopied(false);
    }
  }

  async function runSpellCheck(textToCheck: string) {
    setSpellError(null);
    setSpellStatusNote(null);
    try {
      const report = await checkSpelling(textToCheck);
      setSpellReport(report);
    } catch (error) {
      setSpellError(
        error instanceof Error ? error.message : "Failed to run spell check.",
      );
    }
  }

  async function handleApplySuggestion(
    word: string,
    startChar: number,
    endChar: number,
    suggestion: string,
  ) {
    const chars = Array.from(spellText);
    const updated =
      chars.slice(0, startChar).join("") +
      suggestion +
      chars.slice(endChar).join("");
    setSpellText(updated);
    setSpellStatusNote(`Replaced "${word}" with "${suggestion}".`);
    await runSpellCheck(updated);
  }

  async function handleAddWordToDictionary(word: string) {
    try {
      await addPersonalWord(word);
      setSpellStatusNote(`Added "${word}" to Personal Dictionary.`);
      await runSpellCheck(spellText);
    } catch (error) {
      setSpellError(
        error instanceof Error
          ? error.message
          : "Failed to add word to personal dictionary.",
      );
    }
  }

  const isUniToBijoy = direction === "unicode-to-bijoy";

  return (
    <div data-testid="tools-view" className="flex flex-col gap-4">
      {/* Unicode <-> Bijoy 2000 Converter */}
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Wrench className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Unicode ↔ Bijoy 2000 Converter
              </h2>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Convert between modern Unicode Bangla and legacy Bijoy ANSI encoding
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <span
              data-testid="converter-direction-label"
              className="rounded-full bg-[var(--arun-accent-soft)] px-2.5 py-1 text-xs font-semibold text-[var(--arun-accent)]"
            >
              {isUniToBijoy ? "Unicode → Bijoy ANSI" : "Bijoy ANSI → Unicode"}
            </span>
            <button
              type="button"
              onClick={() => void handleSwapDirection()}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)]"
            >
              <ArrowLeftRight className="h-3.5 w-3.5" />
              Swap
            </button>
          </div>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-3 md:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <label
              htmlFor="converter-input"
              className="text-xs font-semibold text-[var(--arun-text-secondary)]"
            >
              {isUniToBijoy ? "Unicode Bangla Input" : "Bijoy ANSI Input"}
            </label>
            <textarea
              id="converter-input"
              rows={4}
              value={converterInput}
              onChange={(e) => setConverterInput(e.target.value)}
              className="font-bangla rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-3 text-sm text-[var(--arun-text-primary)] focus:border-[var(--arun-accent)] focus:outline-none"
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between">
              <label
                htmlFor="converter-output"
                className="text-xs font-semibold text-[var(--arun-text-secondary)]"
              >
                {isUniToBijoy ? "Bijoy ANSI Output" : "Unicode Bangla Output"}
              </label>
              <button
                type="button"
                onClick={() => void handleCopyOutput()}
                disabled={!converterOutput}
                className="inline-flex items-center gap-1 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2 py-0.5 text-[11px] font-semibold text-[var(--arun-text-primary)] disabled:opacity-50"
              >
                {copied ? (
                  <Check className="h-3 w-3 text-[var(--arun-status-ok)]" />
                ) : (
                  <Copy className="h-3 w-3" />
                )}
                {copied ? "Copied" : "Copy"}
              </button>
            </div>
            <textarea
              id="converter-output"
              readOnly
              rows={4}
              value={converterOutput}
              placeholder="Converted output will appear here…"
              className="font-bangla rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3 text-sm text-[var(--arun-text-primary)]"
            />
          </div>
        </div>

        <div className="mt-3 flex justify-end">
          <button
            type="button"
            onClick={() => void runConversion(converterInput, direction)}
            className="arun-accent-pill rounded-xl px-4 py-2 text-xs font-bold focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
          >
            Convert Now
          </button>
        </div>
      </section>

      {/* Bangla Spell Checker */}
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <SpellCheck2 className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Bangla Spell Checker
              </h2>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Detect misspelled Bangla words with ranked correction suggestions
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={() => void runSpellCheck(spellText)}
            className="arun-accent-pill rounded-xl px-4 py-2 text-xs font-bold focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
          >
            Check Spelling
          </button>
        </div>

        <div className="mt-3 flex flex-col gap-3">
          <textarea
            aria-label="Bangla text to spell check"
            rows={3}
            value={spellText}
            onChange={(e) => setSpellText(e.target.value)}
            className="font-bangla rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-3 text-sm text-[var(--arun-text-primary)] focus:border-[var(--arun-accent)] focus:outline-none"
          />

          {spellError && (
            <p
              role="alert"
              className="rounded-xl bg-[var(--arun-status-err-bg)] px-3 py-2 text-xs font-semibold text-[var(--arun-status-err)]"
            >
              {spellError}
            </p>
          )}

          {spellStatusNote && (
            <p
              role="status"
              className="rounded-xl bg-[var(--arun-status-ok-bg)] px-3 py-2 text-xs font-semibold text-[var(--arun-status-ok)]"
            >
              {spellStatusNote}
            </p>
          )}

          {spellReport && (
            <div
              data-testid="spell-check-report"
              className="flex flex-col gap-2.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5"
            >
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-[var(--arun-text-secondary)]">
                  Checked {spellReport.total_tokens} Bangla words
                </span>
                <span
                  className={`rounded-full px-2.5 py-0.5 font-semibold ${
                    spellReport.misspelled.length === 0
                      ? "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
                      : "bg-[var(--arun-status-warn-bg)] text-[var(--arun-status-warn)]"
                  }`}
                >
                  {spellReport.misspelled.length === 0
                    ? "No spelling issues found"
                    : `${spellReport.misspelled.length} misspelled`}
                </span>
              </div>

              {spellReport.misspelled.map((token, idx) => (
                <div
                  key={`${token.word}-${token.start_char}-${idx}`}
                  data-testid={`misspelled-token-${token.word}`}
                  className="flex flex-col gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-3"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="font-bangla rounded bg-[var(--arun-status-err-bg)] px-2 py-0.5 text-sm font-bold text-[var(--arun-status-err)]">
                      {token.word}
                    </span>

                    <button
                      type="button"
                      onClick={() => void handleAddWordToDictionary(token.word)}
                      className="inline-flex items-center gap-1 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2.5 py-1 text-[11px] font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)]"
                    >
                      <PlusCircle className="h-3 w-3 text-[var(--arun-accent)]" />
                      Add to Personal Dictionary
                    </button>
                  </div>

                  {token.suggestions.length > 0 && (
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="text-[11px] font-medium text-[var(--arun-text-muted)]">
                        Suggestions:
                      </span>
                      {token.suggestions.map((suggestion) => (
                        <button
                          key={suggestion}
                          type="button"
                          onClick={() =>
                            void handleApplySuggestion(
                              token.word,
                              token.start_char,
                              token.end_char,
                              suggestion,
                            )
                          }
                          className="font-bangla rounded-lg border border-[var(--arun-border)] bg-[var(--arun-accent-soft)] px-2.5 py-0.5 text-xs font-semibold text-[var(--arun-accent)] hover:border-[var(--arun-border-strong)]"
                        >
                          {suggestion}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
