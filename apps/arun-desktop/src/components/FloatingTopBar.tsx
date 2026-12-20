import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import {
  Anchor,
  GripVertical,
  Keyboard,
  Layers,
  Mic,
  MicOff,
  Minimize2,
  Settings,
  Sun,
  X,
} from "lucide-react";
import {
  applyDocumentAppearance,
  setTopBarWindowSurface,
} from "../lib/appearance";
import { PREVIEW_BUILTIN_LAYOUTS } from "../lib/keyboardLayout";
import {
  dockTopbar,
  getConfig,
  getTypingStatus,
  getVoiceStatus,
  hideTopbar,
  listLayouts,
  moveTopbarBy,
  setInputMode,
  showMainWindow,
  subscribeConfigUpdated,
  subscribeTypingStatusChanged,
  subscribeVoiceStatusChanged,
  toggleOsk,
  toggleTypingLanguage,
  toggleVoiceTyping,
} from "../lib/tauri";
import {
  formatInputModeLabel,
  inputModeToKey,
  keyToInputMode,
  type LayoutSummary,
  type TopBarDock,
  type TypingStatus,
} from "../types/arun";

const DOCK_OPTIONS: { value: TopBarDock; label: string }[] = [
  { value: "top-left", label: "Top Left" },
  { value: "top-center", label: "Top Center" },
  { value: "top-right", label: "Top Right" },
  { value: "bottom-center", label: "Bottom Center" },
];

type ActivePopover = "none" | "layouts" | "dock";

export function FloatingTopBar() {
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
  const [activePopover, setActivePopover] = useState<ActivePopover>("none");
  const [oskActive, setOskActive] = useState(false);
  const dragOriginRef = useRef<{ x: number; y: number } | null>(null);
  const dragCleanupRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    setTopBarWindowSurface(true);
    let active = true;
    const unlisteners: Array<() => void> = [];

    async function bootstrap() {
      try {
        const [status, config, layoutList, voiceStatus] = await Promise.all([
          getTypingStatus(),
          getConfig(),
          listLayouts().catch(() => PREVIEW_BUILTIN_LAYOUTS),
          getVoiceStatus(),
        ]);
        if (!active) return;
        setTypingStatus({
          ...status,
          voice_state: voiceStatus.state,
        });
        if (layoutList.length > 0) {
          setLayouts(layoutList);
        }
        applyDocumentAppearance(config, "TopBar");

        const [unlistenStatus, unlistenConfig, unlistenVoice] =
          await Promise.all([
            subscribeTypingStatusChanged((nextStatus) => {
              if (!active) return;
              setTypingStatus(nextStatus);
            }),
            subscribeConfigUpdated((nextConfig) => {
              if (!active) return;
              applyDocumentAppearance(nextConfig, "TopBar");
            }),
            subscribeVoiceStatusChanged((nextVoice) => {
              if (!active) return;
              setTypingStatus((prev) => ({
                ...prev,
                voice_state: nextVoice.state,
              }));
            }),
          ]);

        if (!active) {
          unlistenStatus();
          unlistenConfig();
          unlistenVoice();
          return;
        }
        unlisteners.push(unlistenStatus, unlistenConfig, unlistenVoice);
      } catch {
        // Keep floating bar resilient during early startup
      }
    }

    void bootstrap();

    return () => {
      active = false;
      setTopBarWindowSurface(false);
      dragCleanupRef.current?.();
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  function getPointerCoords(event: {
    screenX?: number;
    screenY?: number;
    clientX: number;
    clientY: number;
  }) {
    const x =
      typeof event.screenX === "number" && Number.isFinite(event.screenX)
        ? event.screenX
        : event.clientX;
    const y =
      typeof event.screenY === "number" && Number.isFinite(event.screenY)
        ? event.screenY
        : event.clientY;
    return { x, y };
  }

  function handleDragStart(event: ReactPointerEvent<HTMLButtonElement>) {
    event.preventDefault();
    dragCleanupRef.current?.();
    dragOriginRef.current = getPointerCoords(event);

    const handlePointerMove = (moveEvent: PointerEvent) => {
      const origin = dragOriginRef.current;
      if (!origin) return;
      const cur = getPointerCoords(moveEvent);
      const dx = Math.round(cur.x - origin.x);
      const dy = Math.round(cur.y - origin.y);
      if (
        !Number.isFinite(dx) ||
        !Number.isFinite(dy) ||
        (dx === 0 && dy === 0)
      ) {
        return;
      }
      dragOriginRef.current = cur;
      void moveTopbarBy(dx, dy);
    };

    const handlePointerUp = () => {
      dragOriginRef.current = null;
      dragCleanupRef.current?.();
      dragCleanupRef.current = null;
    };

    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    window.addEventListener("pointercancel", handlePointerUp);
    dragCleanupRef.current = () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
      window.removeEventListener("pointercancel", handlePointerUp);
    };

    try {
      event.currentTarget.setPointerCapture?.(event.pointerId);
    } catch {
      // Safe fallback in environments without pointer capture
    }
  }

  async function handleToggleLanguage() {
    try {
      const next = await toggleTypingLanguage();
      setTypingStatus(next);
    } catch {
      // Ignore transient IPC error
    }
  }

  async function handleSelectLayout(layoutId: string) {
    try {
      const next = await setInputMode(keyToInputMode(layoutId));
      setTypingStatus(next);
      setActivePopover("none");
    } catch {
      // Ignore transient IPC error
    }
  }

  async function handleToggleVoice() {
    try {
      const nextVoice = await toggleVoiceTyping();
      setTypingStatus((prev) => ({
        ...prev,
        voice_state: nextVoice.state,
      }));
    } catch {
      // Ignore transient IPC error
    }
  }

  async function handleToggleOsk() {
    try {
      const visible = await toggleOsk();
      setOskActive(visible);
    } catch {
      // Ignore transient IPC error
    }
  }

  async function handleDock(dock: TopBarDock) {
    try {
      await dockTopbar(dock);
      setActivePopover("none");
    } catch {
      // Ignore transient IPC error
    }
  }

  const isBangla = typingStatus.language === "Bangla";
  const isVoiceActive =
    typingStatus.voice_state === "Listening" ||
    typingStatus.voice_state === "Processing";
  const activeLayoutKey = inputModeToKey(typingStatus.input_mode);
  const activeLayoutLabel =
    layouts.find((l) => l.id === activeLayoutKey)?.name ??
    formatInputModeLabel(typingStatus.input_mode);

  return (
    <div
      data-testid="floating-topbar"
      className="flex h-full w-full items-center justify-center bg-transparent p-1 select-none"
    >
      <div className="arun-topbar-surface flex h-11 w-full items-center justify-between gap-1.5 rounded-2xl px-2 text-[var(--arun-text-primary)]">
        {/* Left: Drag handle & ARUN Sunrise identity */}
        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            aria-label="Drag Floating Top Bar"
            data-testid="topbar-drag-handle"
            onMouseDown={(e) => e.preventDefault()}
            onPointerDown={handleDragStart}
            className="flex h-7 w-6 cursor-grab items-center justify-center rounded-lg text-[var(--arun-text-muted)] hover:bg-[var(--arun-bg-hover)] hover:text-[var(--arun-text-primary)] active:cursor-grabbing focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            title="Drag to reposition"
          >
            <GripVertical className="h-3.5 w-3.5" aria-hidden="true" />
          </button>

          <div
            className="flex items-center gap-1.5 pr-1"
            title="অরুণ : ARUN"
          >
            <span
              aria-hidden="true"
              className="arun-accent-pill flex h-7 w-7 items-center justify-center rounded-lg"
            >
              <Sun className="h-4 w-4 text-white" />
            </span>
            <span className="font-bangla hidden text-xs font-bold tracking-tight sm:inline">
              অরুণ
            </span>
          </div>
        </div>

        {/* Center: Either Main Controls or Inline Picker Strip (fits cleanly inside 560x56) */}
        {activePopover === "layouts" ? (
          <div
            role="menu"
            aria-label="Switch Keyboard Layout"
            data-testid="topbar-layout-menu"
            className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto px-1"
          >
            {layouts.map((layout) => {
              const selected = layout.id === activeLayoutKey;
              return (
                <button
                  key={layout.id}
                  type="button"
                  role="menuitemradio"
                  aria-checked={selected}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => void handleSelectLayout(layout.id)}
                  className={`shrink-0 rounded-lg px-2 py-1 text-[11px] font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
                    selected
                      ? "arun-accent-pill"
                      : "border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
                  }`}
                >
                  {layout.name}
                </button>
              );
            })}
            <button
              type="button"
              aria-label="Close layout menu"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setActivePopover("none")}
              className="ml-auto flex h-6 w-6 shrink-0 items-center justify-center rounded-lg text-[var(--arun-text-muted)] hover:bg-[var(--arun-bg-hover)]"
            >
              <X className="h-3.5 w-3.5" aria-hidden="true" />
            </button>
          </div>
        ) : activePopover === "dock" ? (
          <div
            role="menu"
            aria-label="Dock Top Bar"
            data-testid="topbar-dock-menu"
            className="flex min-w-0 flex-1 items-center justify-center gap-1 px-1"
          >
            {DOCK_OPTIONS.map((option) => (
              <button
                key={option.value}
                type="button"
                role="menuitem"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => void handleDock(option.value)}
                className="shrink-0 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2.5 py-1 text-[11px] font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              >
                {option.label}
              </button>
            ))}
            <button
              type="button"
              aria-label="Close dock menu"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setActivePopover("none")}
              className="ml-1 flex h-6 w-6 shrink-0 items-center justify-center rounded-lg text-[var(--arun-text-muted)] hover:bg-[var(--arun-bg-hover)]"
            >
              <X className="h-3.5 w-3.5" aria-hidden="true" />
            </button>
          </div>
        ) : (
          <div className="flex min-w-0 flex-1 items-center justify-center gap-1.5">
            <button
              type="button"
              data-testid="topbar-language-toggle"
              aria-pressed={isBangla}
              aria-label={`Toggle typing language, currently ${typingStatus.language}`}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void handleToggleLanguage()}
              className={`flex shrink-0 items-center gap-1.5 rounded-xl px-2.5 py-1 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
                isBangla
                  ? "arun-accent-pill"
                  : "border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
              }`}
            >
              <span className="font-bangla text-xs leading-none">বাংলা</span>
              <span className="opacity-65">/</span>
              <span>EN</span>
            </button>

            <button
              type="button"
              data-testid="topbar-layout-button"
              aria-haspopup="menu"
              aria-expanded={false}
              aria-label={`Keyboard layout: ${activeLayoutLabel}`}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setActivePopover("layouts")}
              className="flex min-w-0 max-w-[140px] items-center gap-1 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2.5 py-1 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              title="Switch keyboard layout"
            >
              <Layers
                className="h-3.5 w-3.5 shrink-0 text-[var(--arun-accent)]"
                aria-hidden="true"
              />
              <span className="truncate">{activeLayoutLabel}</span>
            </button>
          </div>
        )}

        {/* Right: Voice, OSK, Dock, Settings Studio, Hide */}
        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            data-testid="topbar-voice-toggle"
            aria-pressed={isVoiceActive}
            aria-label={
              isVoiceActive ? "Stop Voice Typing" : "Start Voice Typing"
            }
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => void handleToggleVoice()}
            title="Voice Typing"
            className={`flex h-7 w-7 items-center justify-center rounded-lg border transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
              isVoiceActive
                ? "border-transparent bg-[var(--arun-status-ok)] text-white"
                : "border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-secondary)] hover:bg-[var(--arun-bg-hover)] hover:text-[var(--arun-accent)]"
            }`}
          >
            {isVoiceActive ? (
              <MicOff className="h-3.5 w-3.5" aria-hidden="true" />
            ) : (
              <Mic className="h-3.5 w-3.5" aria-hidden="true" />
            )}
          </button>

          <button
            type="button"
            data-testid="topbar-osk-toggle"
            aria-pressed={oskActive}
            aria-label="Toggle On-Screen Keyboard"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => void handleToggleOsk()}
            title="Avro Mouse / On-Screen Keyboard"
            className={`flex h-7 w-7 items-center justify-center rounded-lg border transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
              oskActive
                ? "arun-accent-pill border-transparent"
                : "border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-secondary)] hover:bg-[var(--arun-bg-hover)] hover:text-[var(--arun-accent)]"
            }`}
          >
            <Keyboard className="h-3.5 w-3.5" aria-hidden="true" />
          </button>

          <button
            type="button"
            data-testid="topbar-dock-button"
            aria-haspopup="menu"
            aria-expanded={activePopover === "dock"}
            aria-label="Open Dock Position Menu"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() =>
              setActivePopover((prev) => (prev === "dock" ? "none" : "dock"))
            }
            title="Dock Position"
            className={`flex h-7 w-7 items-center justify-center rounded-lg border transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
              activePopover === "dock"
                ? "arun-accent-pill border-transparent"
                : "border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-secondary)] hover:bg-[var(--arun-bg-hover)] hover:text-[var(--arun-accent)]"
            }`}
          >
            <Anchor className="h-3.5 w-3.5" aria-hidden="true" />
          </button>

          <button
            type="button"
            data-testid="topbar-settings-button"
            aria-label="Open Settings Studio"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => void showMainWindow()}
            title="Open Settings Studio"
            className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-secondary)] hover:bg-[var(--arun-bg-hover)] hover:text-[var(--arun-accent)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
          >
            <Settings className="h-3.5 w-3.5" aria-hidden="true" />
          </button>

          <button
            type="button"
            data-testid="topbar-hide-button"
            aria-label="Hide Floating Top Bar"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => void hideTopbar()}
            title="Hide Floating Top Bar"
            className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-muted)] hover:bg-[var(--arun-status-err-bg)] hover:text-[var(--arun-status-err)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
          >
            <Minimize2 className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        </div>
      </div>
    </div>
  );
}
