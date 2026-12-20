import { useEffect, useState } from "react";
import {
  AlertTriangle,
  CornerDownLeft,
  Delete,
  Layers,
  Space,
  Sun,
  X,
} from "lucide-react";
import {
  applyDocumentAppearance,
  setOskWindowSurface,
} from "../lib/appearance";
import {
  AVRO_PHONETIC_REFERENCE_KEYS,
  BANGA_KARS,
  BANGLA_FALAS_AND_MARKS,
  KEYBOARD_ROWS,
  PREVIEW_BUILTIN_LAYOUTS,
  resolveKeySlotOutput,
} from "../lib/keyboardLayout";
import {
  getConfig,
  getLayoutDefinition,
  getTypingStatus,
  hideOsk,
  listLayouts,
  oskInjectText,
  oskSendKey,
  setInputMode,
  subscribeConfigUpdated,
  subscribeTypingStatusChanged,
  toggleTypingLanguage,
} from "../lib/tauri";
import {
  formatInputModeLabel,
  inputModeToKey,
  keyToInputMode,
  type LayoutDefinition,
  type LayoutSummary,
  type TypingStatus,
} from "../types/arun";

export function OnScreenKeyboard() {
  const [typingStatus, setTypingStatus] = useState<TypingStatus>({
    language: "Bangla",
    input_mode: "Phonetic",
    preview_mode: "ClassicPreview",
    output_encoding: "Unicode",
    voice_state: "Idle",
  });
  const [layouts, setLayouts] = useState<LayoutSummary[]>(
    PREVIEW_BUILTIN_LAYOUTS,
  );
  const [layoutDef, setLayoutDef] = useState<LayoutDefinition | null>(null);
  const [shiftActive, setShiftActive] = useState(false);
  const [altGrActive, setAltGrActive] = useState(false);
  const [layoutMenuOpen, setLayoutMenuOpen] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const activeLayoutId = inputModeToKey(typingStatus.input_mode);

  useEffect(() => {
    setOskWindowSurface(true);
    let active = true;
    const unlisteners: Array<() => void> = [];

    async function bootstrap() {
      try {
        const [status, config, layoutList] = await Promise.all([
          getTypingStatus(),
          getConfig(),
          listLayouts().catch(() => PREVIEW_BUILTIN_LAYOUTS),
        ]);
        if (!active) return;
        setTypingStatus(status);
        if (layoutList.length > 0) {
          setLayouts(layoutList);
        }
        applyDocumentAppearance(config, "OnScreenKeyboard");

        const [unlistenStatus, unlistenConfig] = await Promise.all([
          subscribeTypingStatusChanged((nextStatus) => {
            if (!active) return;
            setTypingStatus(nextStatus);
          }),
          subscribeConfigUpdated((nextConfig) => {
            if (!active) return;
            applyDocumentAppearance(nextConfig, "OnScreenKeyboard");
          }),
        ]);

        if (!active) {
          unlistenStatus();
          unlistenConfig();
          return;
        }
        unlisteners.push(unlistenStatus, unlistenConfig);
      } catch {
        // Keep OSK resilient during startup
      }
    }

    void bootstrap();

    return () => {
      active = false;
      setOskWindowSurface(false);
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  useEffect(() => {
    let active = true;
    async function loadLayout() {
      try {
        const def = await getLayoutDefinition(activeLayoutId);
        if (!active) return;
        setLayoutDef(def);
      } catch {
        if (!active) return;
        setLayoutDef(null);
      }
    }
    void loadLayout();
    return () => {
      active = false;
    };
  }, [activeLayoutId]);

  async function handleInjectText(text: string) {
    if (!text) return;
    setErrorMessage(null);
    try {
      await oskInjectText(text);
    } catch (error) {
      setErrorMessage(
        error instanceof Error ? error.message : "Failed to inject character.",
      );
    }
  }

  async function handleSendKey(key: "backspace" | "space" | "enter" | "tab") {
    setErrorMessage(null);
    try {
      await oskSendKey(key);
    } catch (error) {
      setErrorMessage(
        error instanceof Error ? error.message : `Failed to send ${key}.`,
      );
    }
  }

  async function handleToggleLanguage() {
    try {
      const next = await toggleTypingLanguage();
      setTypingStatus(next);
    } catch {
      // Ignore transient error
    }
  }

  async function handleSelectLayout(id: string) {
    try {
      const next = await setInputMode(keyToInputMode(id));
      setTypingStatus(next);
      setLayoutMenuOpen(false);
    } catch {
      // Ignore transient error
    }
  }

  const isBangla = typingStatus.language === "Bangla";
  const isPhonetic = activeLayoutId === "avrophonetic";
  const keyMap =
    isPhonetic ||
    !layoutDef ||
    Object.keys(layoutDef.keys ?? {}).length === 0
      ? isPhonetic
        ? AVRO_PHONETIC_REFERENCE_KEYS
        : layoutDef?.keys ?? {}
      : layoutDef.keys;

  const activeLayoutName =
    layouts.find((l) => l.id === activeLayoutId)?.name ??
    layoutDef?.metadata.name ??
    formatInputModeLabel(typingStatus.input_mode);

  return (
    <div
      data-testid="on-screen-keyboard"
      className="flex h-full w-full items-center justify-center bg-transparent p-1.5 select-none"
    >
      <div className="arun-osk-surface relative flex h-full w-full flex-col justify-between gap-1.5 rounded-2xl p-2 text-[var(--arun-text-primary)]">
        {/* Header Bar */}
        <header className="flex items-center justify-between gap-2 border-b border-[var(--arun-border)] pb-1.5">
          <div className="flex items-center gap-2">
            <span
              aria-hidden="true"
              className="arun-accent-pill flex h-6 w-6 items-center justify-center rounded-lg"
            >
              <Sun className="h-3.5 w-3.5 text-white" />
            </span>
            <span className="text-xs font-bold tracking-tight">
              <span className="font-bangla">অরুণ</span> Avro Mouse
            </span>
            {isPhonetic && (
              <span className="rounded-full bg-[var(--arun-accent-soft)] px-2 py-0.5 text-[10px] font-semibold text-[var(--arun-accent)]">
                Phonetic Map
              </span>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              data-testid="osk-language-indicator"
              aria-pressed={isBangla}
              aria-label={`Typing language: ${typingStatus.language}`}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void handleToggleLanguage()}
              className={`rounded-lg px-2 py-0.5 text-[11px] font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
                isBangla
                  ? "arun-accent-pill"
                  : "border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-primary)]"
              }`}
            >
              <span className="font-bangla">বাংলা</span> / EN ·{" "}
              {isBangla ? "BN" : "EN"}
            </button>

            <div className="relative">
              <button
                type="button"
                data-testid="osk-layout-switcher"
                aria-haspopup="menu"
                aria-expanded={layoutMenuOpen}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setLayoutMenuOpen((prev) => !prev)}
                className="flex items-center gap-1 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2 py-0.5 text-[11px] font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              >
                <Layers
                  className="h-3 w-3 text-[var(--arun-accent)]"
                  aria-hidden="true"
                />
                <span>{activeLayoutName}</span>
              </button>

              {layoutMenuOpen && (
                <div
                  role="menu"
                  aria-label="OSK Layout Switcher"
                  data-testid="osk-layout-menu"
                  className="arun-osk-surface absolute top-full right-0 z-20 mt-1 flex min-w-[160px] flex-col gap-0.5 rounded-xl p-1"
                >
                  {layouts.map((layout) => {
                    const selected = layout.id === activeLayoutId;
                    return (
                      <button
                        key={layout.id}
                        type="button"
                        role="menuitemradio"
                        aria-checked={selected}
                        onMouseDown={(e) => e.preventDefault()}
                        onClick={() => void handleSelectLayout(layout.id)}
                        className={`rounded-lg px-2.5 py-1 text-left text-xs font-semibold ${
                          selected
                            ? "arun-accent-pill"
                            : "text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
                        }`}
                      >
                        {layout.name}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            <button
              type="button"
              data-testid="osk-close-button"
              aria-label="Close On-Screen Keyboard"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void hideOsk()}
              className="flex h-6 w-6 items-center justify-center rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-muted)] hover:bg-[var(--arun-status-err-bg)] hover:text-[var(--arun-status-err)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            >
              <X className="h-3.5 w-3.5" aria-hidden="true" />
            </button>
          </div>
        </header>

        {errorMessage && (
          <div
            role="alert"
            data-testid="osk-error-banner"
            className="flex items-center justify-between gap-2 rounded-lg border border-[var(--arun-status-err)]/30 bg-[var(--arun-status-err-bg)] px-2.5 py-1 text-[11px] font-medium text-[var(--arun-status-err)]"
          >
            <span className="flex items-center gap-1.5 truncate">
              <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
              {errorMessage}
            </span>
            <button
              type="button"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setErrorMessage(null)}
              className="text-[10px] font-bold underline"
            >
              Dismiss
            </button>
          </div>
        )}

        {/* Smart Kar & Fala Quick-Bar */}
        <div
          aria-label="Bangla Kars and Falas Quick Bar"
          data-testid="osk-kar-fala-bar"
          className="flex items-center gap-1 overflow-x-auto rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-1.5 py-1"
        >
          <span className="shrink-0 text-[10px] font-bold text-[var(--arun-text-muted)] uppercase">
            কার
          </span>
          {BANGA_KARS.map((item) => (
            <button
              key={item.char}
              type="button"
              title={item.label}
              aria-label={`Insert ${item.label}`}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void handleInjectText(item.char)}
              className="font-bangla flex h-6 min-w-[26px] shrink-0 items-center justify-center rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-1 text-sm font-semibold text-[var(--arun-accent)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            >
              {item.char}
            </button>
          ))}

          <span
            aria-hidden="true"
            className="mx-0.5 h-4 w-px shrink-0 bg-[var(--arun-border)]"
          />

          <span className="shrink-0 text-[10px] font-bold text-[var(--arun-text-muted)] uppercase">
            ফলা
          </span>
          {BANGLA_FALAS_AND_MARKS.map((item) => (
            <button
              key={item.char}
              type="button"
              title={item.label}
              aria-label={`Insert ${item.label}`}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void handleInjectText(item.char)}
              className="font-bangla flex h-6 min-w-[26px] shrink-0 items-center justify-center rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-1 text-sm font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            >
              {item.char}
            </button>
          ))}
        </div>

        {/* Dynamic QWERTY + Bangla Key Matrix */}
        <div
          data-testid="osk-key-matrix"
          className="flex flex-1 flex-col justify-center gap-1"
        >
          {KEYBOARD_ROWS.map((row, rowIndex) => (
            <div key={rowIndex} className="flex items-center justify-center gap-1">
              {row.map((keySpec) => {
                const slot = keyMap[keySpec.code];
                const mapped = resolveKeySlotOutput(
                  slot,
                  shiftActive,
                  altGrActive,
                );
                const fallbackCap = shiftActive
                  ? keySpec.shiftLabel ?? keySpec.label
                  : keySpec.label;
                const displayChar = mapped ?? (isBangla ? "" : fallbackCap);
                const injectValue = mapped ?? fallbackCap;

                return (
                  <button
                    key={keySpec.code}
                    type="button"
                    data-testid={`osk-key-${keySpec.code}`}
                    aria-label={`${keySpec.label}${mapped ? ` (${mapped})` : ""}`}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => void handleInjectText(injectValue)}
                    className="relative flex h-9 min-w-[44px] flex-1 items-center justify-center rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-1 transition-colors hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
                  >
                    <span className="font-mono-code absolute top-0.5 left-1 text-[9px] leading-none font-medium text-[var(--arun-text-muted)]">
                      {keySpec.label}
                    </span>
                    <span className="font-bangla mt-1.5 text-[15px] leading-none font-semibold text-[var(--arun-text-primary)]">
                      {displayChar || "·"}
                    </span>
                  </button>
                );
              })}
            </div>
          ))}
        </div>

        {/* Modifier & Action Row */}
        <div className="flex items-center justify-between gap-1.5">
          <div className="flex items-center gap-1">
            <button
              type="button"
              data-testid="osk-shift-toggle"
              aria-pressed={shiftActive}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setShiftActive((prev) => !prev)}
              className={`h-8 rounded-lg border px-3 text-xs font-bold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
                shiftActive
                  ? "arun-accent-pill border-transparent"
                  : "border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
              }`}
            >
              Shift
            </button>

            <button
              type="button"
              data-testid="osk-altgr-toggle"
              aria-pressed={altGrActive}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setAltGrActive((prev) => !prev)}
              className={`h-8 rounded-lg border px-3 text-xs font-bold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
                altGrActive
                  ? "arun-accent-pill border-transparent"
                  : "border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
              }`}
            >
              AltGr
            </button>

            <button
              type="button"
              data-testid="osk-key-tab"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void handleSendKey("tab")}
              className="h-8 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2.5 text-xs font-semibold text-[var(--arun-text-secondary)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            >
              Tab
            </button>
          </div>

          <button
            type="button"
            data-testid="osk-key-space"
            aria-label="Space"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => void handleSendKey("space")}
            className="flex h-8 flex-1 items-center justify-center gap-1.5 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-xs font-semibold text-[var(--arun-text-secondary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
          >
            <Space className="h-3.5 w-3.5" aria-hidden="true" />
            <span>Space</span>
          </button>

          <div className="flex items-center gap-1">
            <button
              type="button"
              data-testid="osk-key-backspace"
              aria-label="Backspace"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void handleSendKey("backspace")}
              className="flex h-8 items-center gap-1 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 text-xs font-semibold text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            >
              <Delete className="h-3.5 w-3.5" aria-hidden="true" />
              <span>Backspace</span>
            </button>

            <button
              type="button"
              data-testid="osk-key-enter"
              aria-label="Enter"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void handleSendKey("enter")}
              className="arun-accent-pill flex h-8 items-center gap-1 rounded-lg px-3 text-xs font-bold focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            >
              <CornerDownLeft className="h-3.5 w-3.5" aria-hidden="true" />
              <span>Enter</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
