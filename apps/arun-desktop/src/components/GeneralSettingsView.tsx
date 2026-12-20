import { useState } from "react";
import {
  Anchor,
  EyeOff,
  Keyboard,
  PanelTop,
  SlidersHorizontal,
} from "lucide-react";
import {
  dockTopbar,
  hideMainWindow,
  toggleOsk,
  toggleTopbar,
} from "../lib/tauri";
import type { ArunConfig, TopBarDock } from "../types/arun";
import { SettingsSwitchRow } from "./SettingsSwitchRow";

interface GeneralSettingsViewProps {
  config: ArunConfig;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
}

const UI_MODE_OPTIONS = [
  {
    value: "top-bar",
    label: "Floating Top Bar",
    description: "Show compact non-activating top bar when ARUN starts",
  },
  {
    value: "tray",
    label: "System Tray Only",
    description: "Start quietly in the Windows notification tray",
  },
] as const;

const DOCK_POSITIONS: { value: TopBarDock; label: string }[] = [
  { value: "top-left", label: "Top Left" },
  { value: "top-center", label: "Top Center" },
  { value: "top-right", label: "Top Right" },
  { value: "bottom-center", label: "Bottom Center" },
];

export function GeneralSettingsView({
  config,
  isSaving,
  onUpdateConfig,
}: GeneralSettingsViewProps) {
  const [topbarVisible, setTopbarVisible] = useState(false);
  const [oskVisible, setOskVisible] = useState(false);
  const [overlayNotice, setOverlayNotice] = useState<string | null>(null);

  async function handleToggleTopbar() {
    try {
      const next = await toggleTopbar();
      setTopbarVisible(next);
      setOverlayNotice(
        next ? "Floating Top Bar shown." : "Floating Top Bar hidden.",
      );
    } catch (error) {
      setOverlayNotice(
        error instanceof Error ? error.message : "Failed to toggle Top Bar.",
      );
    }
  }

  async function handleToggleOsk() {
    try {
      const next = await toggleOsk();
      setOskVisible(next);
      setOverlayNotice(
        next ? "On-Screen Keyboard shown." : "On-Screen Keyboard hidden.",
      );
    } catch (error) {
      setOverlayNotice(
        error instanceof Error
          ? error.message
          : "Failed to toggle On-Screen Keyboard.",
      );
    }
  }

  async function handleDockTopbar(dock: TopBarDock) {
    try {
      await dockTopbar(dock);
      setOverlayNotice(`Floating Top Bar docked to ${dock}.`);
    } catch (error) {
      setOverlayNotice(
        error instanceof Error ? error.message : "Failed to dock Top Bar.",
      );
    }
  }

  async function handleHideToTray() {
    try {
      await hideMainWindow();
      setOverlayNotice("Settings Studio minimized to system tray.");
    } catch (error) {
      setOverlayNotice(
        error instanceof Error ? error.message : "Failed to hide window.",
      );
    }
  }

  return (
    <div
      data-testid="general-settings-view"
      className="flex flex-col gap-4"
    >
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <SlidersHorizontal className="h-4 w-4" />
          </div>
          <div>
            <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
              General & Startup Behavior
            </h2>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Configure Windows startup, default launch surface, and update checks
            </p>
          </div>
        </div>

        <div className="mt-4 flex flex-col gap-3">
          <SettingsSwitchRow
            id="general-start-with-windows"
            label="Start ARUN with Windows"
            description="Launch অরুণ : ARUN automatically when you sign in to Windows"
            checked={config.general.start_with_windows}
            disabled={isSaving}
            onChange={(checked) =>
              onUpdateConfig(
                {
                  ...config,
                  general: {
                    ...config.general,
                    start_with_windows: checked,
                  },
                },
                checked
                  ? "Enabled launch with Windows."
                  : "Disabled launch with Windows.",
              )
            }
          />

          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
            <span className="block text-sm font-semibold text-[var(--arun-text-primary)]">
              Default UI Mode
            </span>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Choose whether ARUN shows the Floating Top Bar or runs tray-only at startup
            </p>
            <div
              role="radiogroup"
              aria-label="Default UI Mode"
              className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2"
            >
              {UI_MODE_OPTIONS.map((option) => {
                const selected = config.general.default_ui_mode === option.value;
                return (
                  <button
                    key={option.value}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    disabled={isSaving}
                    onClick={() =>
                      onUpdateConfig(
                        {
                          ...config,
                          general: {
                            ...config.general,
                            default_ui_mode: option.value,
                          },
                        },
                        `Default UI mode set to ${option.label}.`,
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

          <SettingsSwitchRow
            id="general-check-updates"
            label="Check for Updates Automatically"
            description="Notify when new releases of অরুণ : ARUN are published"
            checked={config.general.check_updates}
            disabled={isSaving}
            onChange={(checked) =>
              onUpdateConfig(
                {
                  ...config,
                  general: {
                    ...config.general,
                    check_updates: checked,
                  },
                },
                checked
                  ? "Automatic update checks enabled."
                  : "Automatic update checks disabled.",
              )
            }
          />
        </div>
      </section>

      <section className="arun-glass rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <PanelTop className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Floating Overlays & Tray Controls
              </h3>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Launch or dock non-activating desktop overlays without disturbing active apps
              </p>
            </div>
          </div>
          {overlayNotice && (
            <span
              data-testid="general-overlay-notice"
              className="rounded-full bg-[var(--arun-accent-soft)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--arun-accent)]"
            >
              {overlayNotice}
            </span>
          )}
        </div>

        <div className="mt-4 flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void handleToggleTopbar()}
            className={`inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
              topbarVisible
                ? "arun-accent-pill"
                : "border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
            }`}
          >
            <PanelTop className="h-3.5 w-3.5" />
            {topbarVisible ? "Hide Floating Top Bar" : "Show Floating Top Bar"}
          </button>

          <button
            type="button"
            onClick={() => void handleToggleOsk()}
            className={`inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
              oskVisible
                ? "arun-accent-pill"
                : "border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
            }`}
          >
            <Keyboard className="h-3.5 w-3.5" />
            {oskVisible ? "Hide On-Screen Keyboard" : "Show On-Screen Keyboard"}
          </button>

          <button
            type="button"
            onClick={() => void handleHideToTray()}
            className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3.5 py-2 text-xs font-semibold text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
          >
            <EyeOff className="h-3.5 w-3.5" />
            Hide to Tray
          </button>
        </div>

        <div className="mt-4 flex flex-wrap items-center gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3.5 py-2.5">
          <span className="flex items-center gap-1.5 text-xs font-semibold text-[var(--arun-text-secondary)]">
            <Anchor className="h-3.5 w-3.5 text-[var(--arun-accent)]" />
            Dock Top Bar:
          </span>
          {DOCK_POSITIONS.map((dock) => (
            <button
              key={dock.value}
              type="button"
              onClick={() => void handleDockTopbar(dock.value)}
              className="rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1 text-xs font-medium text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            >
              {dock.label}
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}
