import { useEffect, useState, type FormEvent } from "react";
import { BookOpen, Plus, Search, Sparkles, Trash2 } from "lucide-react";
import {
  addPersonalWord,
  listPersonalWords,
  removeAutocorrectEntry,
  removePersonalWord,
  searchAutocorrect,
  upsertAutocorrectEntry,
} from "../lib/tauri";
import type { AutoCorrectEntry } from "../types/arun";

export function DictionaryView() {
  const [query, setQuery] = useState("");
  const [autocorrectEntries, setAutocorrectEntries] = useState<
    AutoCorrectEntry[]
  >([]);
  const [acKey, setAcKey] = useState("");
  const [acReplacement, setAcReplacement] = useState("");
  const [acError, setAcError] = useState<string | null>(null);

  const [personalWords, setPersonalWords] = useState<string[]>([]);
  const [newWord, setNewWord] = useState("");
  const [personalError, setPersonalError] = useState<string | null>(null);

  async function refreshAutocorrect(searchQuery: string) {
    try {
      const results = await searchAutocorrect(searchQuery, 50);
      setAutocorrectEntries(results);
    } catch {
      setAutocorrectEntries([]);
    }
  }

  async function refreshPersonalWords() {
    try {
      const words = await listPersonalWords();
      setPersonalWords(words);
    } catch {
      setPersonalWords([]);
    }
  }

  useEffect(() => {
    void refreshAutocorrect(query);
  }, [query]);

  useEffect(() => {
    void refreshPersonalWords();
  }, []);

  async function handleUpsertAutocorrect(event: FormEvent) {
    event.preventDefault();
    setAcError(null);
    try {
      await upsertAutocorrectEntry(acKey, acReplacement);
      setAcKey("");
      setAcReplacement("");
      await refreshAutocorrect(query);
    } catch (error) {
      setAcError(
        error instanceof Error
          ? error.message
          : "Failed to save AutoCorrect entry.",
      );
    }
  }

  async function handleRemoveAutocorrect(key: string) {
    setAcError(null);
    try {
      await removeAutocorrectEntry(key);
      await refreshAutocorrect(query);
    } catch (error) {
      setAcError(
        error instanceof Error
          ? error.message
          : "Failed to remove AutoCorrect entry.",
      );
    }
  }

  async function handleAddPersonalWord(event: FormEvent) {
    event.preventDefault();
    setPersonalError(null);
    try {
      await addPersonalWord(newWord);
      setNewWord("");
      await refreshPersonalWords();
    } catch (error) {
      setPersonalError(
        error instanceof Error
          ? error.message
          : "Failed to add personal word.",
      );
    }
  }

  async function handleRemovePersonalWord(word: string) {
    setPersonalError(null);
    try {
      await removePersonalWord(word);
      await refreshPersonalWords();
    } catch (error) {
      setPersonalError(
        error instanceof Error
          ? error.message
          : "Failed to remove personal word.",
      );
    }
  }

  return (
    <div
      data-testid="dictionary-view"
      className="grid grid-cols-1 gap-4 lg:grid-cols-2"
    >
      {/* AutoCorrect Dictionary Editor */}
      <section className="arun-glass flex flex-col gap-3 rounded-2xl p-5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <Sparkles className="h-4 w-4" />
          </div>
          <div>
            <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
              AutoCorrect Dictionary
            </h2>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Map Romanized shortcuts to exact Bangla replacements
            </p>
          </div>
        </div>

        <div className="relative">
          <Search className="pointer-events-none absolute top-2.5 left-3 h-3.5 w-3.5 text-[var(--arun-text-muted)]" />
          <input
            type="search"
            aria-label="Search AutoCorrect entries"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search key or Bangla replacement…"
            className="w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] py-1.5 pr-3 pl-8 text-xs text-[var(--arun-text-primary)] focus:border-[var(--arun-accent)] focus:outline-none"
          />
        </div>

        <form
          onSubmit={(e) => void handleUpsertAutocorrect(e)}
          className="flex flex-wrap items-center gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-2.5"
        >
          <input
            type="text"
            aria-label="AutoCorrect key"
            value={acKey}
            onChange={(e) => setAcKey(e.target.value)}
            placeholder="Key (e.g. bristy)"
            className="font-mono-code min-w-[110px] flex-1 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1.5 text-xs text-[var(--arun-text-primary)]"
          />
          <input
            type="text"
            aria-label="AutoCorrect replacement"
            value={acReplacement}
            onChange={(e) => setAcReplacement(e.target.value)}
            placeholder="Bangla (e.g. বৃষ্টি)"
            className="font-bangla min-w-[120px] flex-1 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1.5 text-xs text-[var(--arun-text-primary)]"
          />
          <button
            type="submit"
            className="arun-accent-pill inline-flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs font-semibold"
          >
            <Plus className="h-3.5 w-3.5" />
            Save
          </button>
        </form>

        {acError && (
          <p
            role="alert"
            className="rounded-lg bg-[var(--arun-status-err-bg)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-status-err)]"
          >
            {acError}
          </p>
        )}

        <ul
          data-testid="autocorrect-list"
          className="flex max-h-64 flex-col gap-1.5 overflow-y-auto pr-1"
        >
          {autocorrectEntries.length === 0 ? (
            <li className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3 text-center text-xs text-[var(--arun-text-muted)]">
              No matching AutoCorrect entries.
            </li>
          ) : (
            autocorrectEntries.map((entry) => (
              <li
                key={entry.key}
                className="flex items-center justify-between gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2 text-xs"
              >
                <div className="flex min-w-0 items-center gap-2">
                  <span className="font-mono-code font-semibold text-[var(--arun-accent)]">
                    {entry.key}
                  </span>
                  <span className="text-[var(--arun-text-muted)]">→</span>
                  <span className="font-bangla truncate text-sm font-semibold text-[var(--arun-text-primary)]">
                    {entry.replacement}
                  </span>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <button
                    type="button"
                    onClick={() => {
                      setAcKey(entry.key);
                      setAcReplacement(entry.replacement);
                    }}
                    className="rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2 py-0.5 text-[11px] font-semibold text-[var(--arun-text-secondary)] hover:bg-[var(--arun-bg-hover)]"
                  >
                    Edit
                  </button>
                  <button
                    type="button"
                    aria-label={`Delete autocorrect ${entry.key}`}
                    onClick={() => void handleRemoveAutocorrect(entry.key)}
                    className="rounded-md p-1 text-[var(--arun-status-err)] hover:bg-[var(--arun-status-err-bg)]"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </li>
            ))
          )}
        </ul>
      </section>

      {/* Personal Bangla Dictionary */}
      <section className="arun-glass flex flex-col gap-3 rounded-2xl p-5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <BookOpen className="h-4 w-4" />
          </div>
          <div>
            <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
              Personal Bangla Dictionary
            </h2>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Custom words shared across phonetic suggestions, prediction, and spell check
            </p>
          </div>
        </div>

        <form
          onSubmit={(e) => void handleAddPersonalWord(e)}
          className="flex items-center gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-2.5"
        >
          <input
            type="text"
            aria-label="Personal Bangla word"
            value={newWord}
            onChange={(e) => setNewWord(e.target.value)}
            placeholder="Add Bangla word (e.g. রবীন্দ্রনাথ)…"
            className="font-bangla flex-1 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1.5 text-xs text-[var(--arun-text-primary)]"
          />
          <button
            type="submit"
            className="arun-accent-pill inline-flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs font-semibold"
          >
            <Plus className="h-3.5 w-3.5" />
            Add Word
          </button>
        </form>

        {personalError && (
          <p
            role="alert"
            className="rounded-lg bg-[var(--arun-status-err-bg)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-status-err)]"
          >
            {personalError}
          </p>
        )}

        <ul
          data-testid="personal-words-list"
          className="flex max-h-72 flex-wrap gap-2 overflow-y-auto rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3"
        >
          {personalWords.length === 0 ? (
            <li className="text-xs text-[var(--arun-text-muted)]">
              Your personal Bangla dictionary is empty.
            </li>
          ) : (
            personalWords.map((word) => (
              <li
                key={word}
                className="inline-flex items-center gap-1.5 rounded-full border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1 text-xs font-semibold text-[var(--arun-text-primary)]"
              >
                <span className="font-bangla text-sm">{word}</span>
                <button
                  type="button"
                  aria-label={`Remove ${word}`}
                  onClick={() => void handleRemovePersonalWord(word)}
                  className="rounded-full p-0.5 text-[var(--arun-text-muted)] hover:bg-[var(--arun-status-err-bg)] hover:text-[var(--arun-status-err)]"
                >
                  <Trash2 className="h-3 w-3" />
                </button>
              </li>
            ))
          )}
        </ul>
      </section>
    </div>
  );
}
