import { Keyboard, Sun } from "lucide-react";
import { PREVIEW_BUILTIN_LAYOUTS } from "../lib/keyboardLayout";
import {
  type AppInfo,
  type InputMethodMode,
  inputModeToKey,
  keyToInputMode,
  type LayoutSummary,
  type TypingStatus,
} from "../types/arun";

interface StudioHeaderProps {
  appInfo: AppInfo;
  typingStatus: TypingStatus;
  layouts?: LayoutSummary[];
  isTauriHost: boolean;
  isUpdating: boolean;
  onToggleLanguage: () => void;
  onChangeInputMode: (mode: InputMethodMode) => void;
}

export function StudioHeader({
  appInfo,
  typingStatus,
  layouts,
  isTauriHost,
  isUpdating,
  onToggleLanguage,
  onChangeInputMode,
}: StudioHeaderProps) {
  const isBangla = typingStatus.language === "Bangla";
  const activeModeKey = inputModeToKey(typingStatus.input_mode);
  const options =
    layouts && layouts.length > 0 ? layouts : PREVIEW_BUILTIN_LAYOUTS;

  return (
    <header className="arun-glass flex flex-wrap items-center justify-between gap-4 rounded-2xl px-5 py-4">
      <div className="flex items-center gap-3.5">
        <div
          aria-hidden="true"
          className="arun-accent-pill flex h-11 w-11 shrink-0 items-center justify-center rounded-xl"
        >
          <Sun className="h-6 w-6 text-white" />
        </div>
        <div>
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="text-lg font-bold tracking-tight text-[var(--arun-text-primary)]">
              <span className="font-bangla">{appInfo.bangla_name}</span> :{" "}
              {appInfo.name}
            </h1>
            <span
              className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${
                isTauriHost
                  ? "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
                  : "bg-[var(--arun-status-warn-bg)] text-[var(--arun-status-warn)]"
              }`}
            >
              {isTauriHost ? "Tauri Native Host" : "Standalone Preview"}
            </span>
          </div>
          <p className="text-xs text-[var(--arun-text-muted)]">
            Bangla Typing, Reimagined — v{appInfo.version} ({appInfo.platform})
          </p>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <div className="flex items-center gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2.5 py-1.5">
          <Keyboard className="h-4 w-4 text-[var(--arun-text-muted)]" />
          <label
            htmlFor="input-mode-select"
            className="text-xs font-medium text-[var(--arun-text-secondary)]"
          >
            Input Mode
          </label>
          <select
            id="input-mode-select"
            aria-label="Input Mode"
            disabled={isUpdating}
            value={activeModeKey}
            onChange={(event) =>
              onChangeInputMode(keyToInputMode(event.target.value))
            }
            className="rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1 text-xs font-semibold text-[var(--arun-text-primary)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
          >
            {options.map((option) => (
              <option key={option.id} value={option.id}>
                {option.is_phonetic ? "Phonetic" : option.name}
              </option>
            ))}
          </select>
        </div>

        <button
          type="button"
          onClick={onToggleLanguage}
          disabled={isUpdating}
          aria-pressed={isBangla}
          aria-label={`Toggle typing language, currently ${typingStatus.language}`}
          className={`flex items-center gap-2 rounded-xl px-4 py-2 text-sm font-semibold transition-all focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60 ${
            isBangla
              ? "arun-accent-pill"
              : "border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
          }`}
        >
          <span className="font-bangla text-base leading-none">বাংলা</span>
          <span className="opacity-60">/</span>
          <span>EN</span>
          <span
            className={`ml-1 rounded-md px-1.5 py-0.5 text-[11px] font-bold ${
              isBangla
                ? "bg-white/20 text-white"
                : "bg-[var(--arun-bg-elevated)] text-[var(--arun-text-secondary)]"
            }`}
          >
            {isBangla ? "BN" : "EN"}
          </span>
        </button>
      </div>
    </header>
  );
}
