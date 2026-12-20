import { useEffect, useState, type KeyboardEvent } from "react";
import { AlertTriangle, Crosshair, Sparkles } from "lucide-react";
import {
  applyDocumentAppearance,
  setCandidateWindowSurface,
} from "../lib/appearance";
import {
  commitCandidate,
  dismissCandidate,
  getCandidateState,
  getConfig,
  selectCandidate,
  selectPrediction,
  subscribeCandidatesUpdated,
  subscribeConfigUpdated,
} from "../lib/tauri";
import type { CandidatePopupState, CandidateSource } from "../types/arun";

const MAX_VISIBLE_CANDIDATES = 8;
const MAX_VISIBLE_PREDICTIONS = 5;

const EMPTY_POPUP_STATE: CandidatePopupState = {
  visible: false,
  raw_input: "",
  selected_index: 0,
  candidates: [],
  popup_mode: "Composition",
  predictions: [],
  context_word: null,
  caret_available: true,
  target_elevated: false,
  target_process: null,
};

function formatSourceLabel(source: CandidateSource): string {
  return source;
}

export function CandidatePopup() {
  const [popupState, setPopupState] =
    useState<CandidatePopupState>(EMPTY_POPUP_STATE);
  const [hoveredIndex, setHoveredIndex] = useState<number | null>(null);

  useEffect(() => {
    setCandidateWindowSurface(true);
    let active = true;
    const unlisteners: Array<() => void> = [];

    async function bootstrap() {
      try {
        const [initialPopup, initialConfig] = await Promise.all([
          getCandidateState(),
          getConfig(),
        ]);
        if (!active) return;
        setPopupState(initialPopup);
        applyDocumentAppearance(initialConfig, "Candidate");

        const [unlistenCandidates, unlistenConfig] = await Promise.all([
          subscribeCandidatesUpdated((nextState) => {
            if (!active) return;
            setPopupState(nextState);
            setHoveredIndex(null);
          }),
          subscribeConfigUpdated((nextConfig) => {
            if (!active) return;
            applyDocumentAppearance(nextConfig, "Candidate");
          }),
        ]);

        if (!active) {
          unlistenCandidates();
          unlistenConfig();
          return;
        }
        unlisteners.push(unlistenCandidates, unlistenConfig);
      } catch {
        // Keep popup resilient if IPC is unavailable during early startup
      }
    }

    void bootstrap();

    return () => {
      active = false;
      setCandidateWindowSurface(false);
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  const isPredictionMode = popupState.popup_mode === "Prediction";
  const visibleCandidates = popupState.candidates.slice(
    0,
    MAX_VISIBLE_CANDIDATES,
  );
  const visiblePredictions = (popupState.predictions ?? []).slice(
    0,
    MAX_VISIBLE_PREDICTIONS,
  );
  const activeItems = isPredictionMode ? visiblePredictions : visibleCandidates;
  const isVisible =
    popupState.visible &&
    (isPredictionMode
      ? visiblePredictions.length > 0
      : visibleCandidates.length > 0);

  const selectedIndex =
    activeItems.length > 0
      ? Math.min(popupState.selected_index, activeItems.length - 1)
      : 0;

  const hasAutoCorrect =
    !isPredictionMode &&
    (visibleCandidates[selectedIndex]?.source === "AutoCorrect" ||
      visibleCandidates[0]?.source === "AutoCorrect");

  async function handleSelectCandidate(index: number) {
    setPopupState((prev) => ({ ...prev, selected_index: index }));
    try {
      await selectCandidate(index);
    } catch {
      // Errors are handled gracefully; Rust hook worker keeps authoritative state
    }
  }

  async function handleSelectPrediction(index: number) {
    setPopupState((prev) => ({ ...prev, selected_index: index }));
    try {
      await selectPrediction(index);
    } catch {
      // Errors are handled gracefully; Rust hook worker keeps authoritative state
    }
  }

  function handleListKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (!activeItems.length) return;

    if (isPredictionMode) {
      if (event.key === "ArrowDown" || event.key === "ArrowRight") {
        event.preventDefault();
        const next = (selectedIndex + 1) % visiblePredictions.length;
        setPopupState((prev) => ({ ...prev, selected_index: next }));
      } else if (event.key === "ArrowUp" || event.key === "ArrowLeft") {
        event.preventDefault();
        const prevIdx =
          (selectedIndex - 1 + visiblePredictions.length) %
          visiblePredictions.length;
        setPopupState((prev) => ({ ...prev, selected_index: prevIdx }));
      } else if (event.key === "Tab" || event.key === "Enter") {
        event.preventDefault();
        void handleSelectPrediction(selectedIndex);
      } else if (event.key === "Escape") {
        event.preventDefault();
        void dismissCandidate();
      } else if (event.key >= "1" && event.key <= "5") {
        const idx = Number(event.key) - 1;
        if (idx < visiblePredictions.length) {
          event.preventDefault();
          void handleSelectPrediction(idx);
        }
      }
      return;
    }

    if (event.key === "ArrowDown" || event.key === "Tab") {
      event.preventDefault();
      const next = (selectedIndex + 1) % visibleCandidates.length;
      void handleSelectCandidate(next);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      const prev =
        (selectedIndex - 1 + visibleCandidates.length) %
        visibleCandidates.length;
      void handleSelectCandidate(prev);
    } else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      void commitCandidate();
    } else if (event.key === "Escape") {
      event.preventDefault();
      void dismissCandidate();
    } else if (event.key >= "1" && event.key <= "8") {
      const idx = Number(event.key) - 1;
      if (idx < visibleCandidates.length) {
        event.preventDefault();
        void handleSelectCandidate(idx);
      }
    }
  }

  if (!isVisible) {
    return (
      <div
        data-testid="candidate-popup-hidden"
        className="h-full w-full bg-transparent"
        aria-hidden="true"
      />
    );
  }

  const activeDescendantId = isPredictionMode
    ? `arun-prediction-option-${selectedIndex}`
    : `arun-candidate-option-${selectedIndex}`;

  return (
    <div
      data-testid="candidate-popup"
      data-popup-mode={popupState.popup_mode}
      className="flex h-full w-full items-start justify-start bg-transparent p-1.5 select-none"
    >
      <div className="arun-candidate-surface flex w-full flex-col overflow-hidden rounded-xl text-[var(--arun-text-primary)]">
        {/* Header strip */}
        <header className="flex items-center justify-between gap-2 border-b border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2.5 py-1.5">
          {isPredictionMode ? (
            <div className="flex min-w-0 items-center gap-1.5">
              <span
                data-testid="prediction-mode-pill"
                className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[var(--arun-accent-soft)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--arun-accent)]"
              >
                <Sparkles className="h-2.5 w-2.5" aria-hidden="true" />
                Next word
              </span>
              {popupState.context_word && (
                <span
                  data-testid="prediction-context-word"
                  className="font-bangla truncate text-xs font-semibold text-[var(--arun-text-primary)]"
                  title={popupState.context_word}
                >
                  {popupState.context_word} →
                </span>
              )}
            </div>
          ) : (
            <div className="flex min-w-0 items-center gap-1.5">
              <span
                className="h-2 w-2 shrink-0 rounded-full bg-[var(--arun-accent)]"
                aria-hidden="true"
              />
              <span
                data-testid="candidate-raw-input"
                className="font-mono-code truncate text-xs font-semibold tracking-tight text-[var(--arun-text-primary)]"
                title={popupState.raw_input}
              >
                {popupState.raw_input || "…"}
              </span>
            </div>
          )}

          <div className="flex shrink-0 items-center gap-1">
            {hasAutoCorrect && (
              <span
                data-testid="autocorrect-badge"
                className="inline-flex items-center gap-1 rounded-full bg-[var(--arun-accent-soft)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--arun-accent)]"
              >
                <Sparkles className="h-2.5 w-2.5" aria-hidden="true" />
                AutoCorrect
              </span>
            )}
            {popupState.target_elevated && (
              <span
                data-testid="elevated-warning-badge"
                title={
                  popupState.target_process
                    ? `${popupState.target_process} is elevated (UIPI)`
                    : "Target window is elevated (UIPI)"
                }
                className="inline-flex items-center gap-1 rounded-full bg-[var(--arun-status-warn-bg)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--arun-status-warn)]"
              >
                <AlertTriangle className="h-2.5 w-2.5" aria-hidden="true" />
                Elevated app
              </span>
            )}
            {!popupState.caret_available && (
              <span
                data-testid="caret-fallback-badge"
                className="inline-flex items-center gap-1 rounded-full border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--arun-text-muted)]"
              >
                <Crosshair className="h-2.5 w-2.5" aria-hidden="true" />
                Caret fallback
              </span>
            )}
          </div>
        </header>

        {/* Candidate or Prediction Listbox */}
        <div
          role="listbox"
          tabIndex={0}
          aria-label={
            isPredictionMode
              ? "Bangla next-word predictions"
              : "Bangla phonetic candidates"
          }
          aria-activedescendant={activeDescendantId}
          onKeyDown={handleListKeyDown}
          onMouseDown={(event) => event.preventDefault()}
          className="flex flex-col gap-0.5 p-1 focus:outline-none"
        >
          {activeItems.map((item, index) => {
            const isSelected = index === selectedIndex;
            const isHovered = hoveredIndex === index && !isSelected;
            const optionId = isPredictionMode
              ? `arun-prediction-option-${index}`
              : `arun-candidate-option-${index}`;
            const tagLabel = isPredictionMode
              ? "Next"
              : formatSourceLabel(item.source);

            return (
              <button
                key={`${item.text}-${item.source}-${index}`}
                id={optionId}
                type="button"
                role="option"
                aria-selected={isSelected}
                onMouseDown={(event) => event.preventDefault()}
                onMouseEnter={() => setHoveredIndex(index)}
                onMouseLeave={() => setHoveredIndex(null)}
                onClick={() =>
                  void (isPredictionMode
                    ? handleSelectPrediction(index)
                    : handleSelectCandidate(index))
                }
                className={`flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2 py-0.5 text-left ${
                  isSelected
                    ? "bg-[var(--arun-accent)] text-white"
                    : isHovered
                      ? "bg-[var(--arun-bg-hover)] text-[var(--arun-text-primary)]"
                      : "bg-transparent text-[var(--arun-text-primary)]"
                }`}
              >
                <span className="flex min-w-0 items-center gap-2">
                  <span
                    className={`font-mono-code inline-flex h-4 w-4 shrink-0 items-center justify-center rounded text-[10px] font-bold ${
                      isSelected
                        ? "bg-white/20 text-white"
                        : "border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-muted)]"
                    }`}
                  >
                    {index + 1}
                  </span>
                  <span className="font-bangla truncate text-[15px] leading-snug font-medium">
                    {item.text}
                  </span>
                </span>

                <span
                  className={`shrink-0 rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                    isSelected
                      ? "bg-white/20 text-white"
                      : !isPredictionMode && item.source === "AutoCorrect"
                        ? "bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]"
                        : "text-[var(--arun-text-muted)]"
                  }`}
                >
                  {tagLabel}
                </span>
              </button>
            );
          })}
        </div>

        {/* Compact prefix/context Suggestions chip strip in Composition mode */}
        {!isPredictionMode && visiblePredictions.length > 0 && (
          <div
            data-testid="composition-suggestions-strip"
            onMouseDown={(event) => event.preventDefault()}
            className="flex flex-wrap items-center gap-1 border-t border-[var(--arun-border)] bg-[var(--arun-bg-elevated)]/70 px-2 py-1"
          >
            <span className="text-[10px] font-semibold text-[var(--arun-text-muted)]">
              Suggestions
            </span>
            {visiblePredictions.map((pred, idx) => (
              <span
                key={`${pred.text}-${idx}`}
                className="font-bangla inline-flex items-center rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-1.5 py-0.5 text-[11px] font-medium text-[var(--arun-text-secondary)]"
              >
                {pred.text}
              </span>
            ))}
          </div>
        )}

        {/* Footer Micro-hint */}
        <footer className="flex items-center justify-between border-t border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2.5 py-1 text-[10px] font-medium text-[var(--arun-text-muted)]">
          <span>
            {isPredictionMode
              ? "↑↓ / 1–5 · Tab / Enter accept · Esc close"
              : "↑↓ / Tab · Space commit · Esc cancel"}
          </span>
          {popupState.target_process && (
            <span className="font-mono-code max-w-[85px] truncate opacity-80">
              {popupState.target_process}
            </span>
          )}
        </footer>
      </div>
    </div>
  );
}
