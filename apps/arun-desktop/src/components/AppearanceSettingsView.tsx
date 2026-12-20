import { useState, type ChangeEvent } from "react";
import {
  AlertCircle,
  Check,
  Download,
  Monitor,
  Palette,
  RotateCcw,
  Sparkles,
  Trash2,
  Upload,
} from "lucide-react";
import { isValidHexColor } from "../lib/appearance";
import { exportThemePreset, importThemePreset } from "../lib/tauri";
import {
  getRegisteredThemes,
  getThemeDefinition,
  SAFE_BACKGROUND_OPTIONS,
  type ThemeCategory,
} from "../themes/registry";
import type {
  ArunConfig,
  ColorMode,
  WindowAppearanceOverride,
  WindowKind,
} from "../types/arun";
import { SettingsSwitchRow } from "./SettingsSwitchRow";

interface AppearanceSettingsViewProps {
  config: ArunConfig;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
  onPresetImported?: (importedConfig: ArunConfig, actionLabel: string) => void;
  onResetConfig: () => void;
}

const COLOR_MODES: { value: ColorMode; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

const SUNRISE_SWATCHES: { hex: string; name: string }[] = [
  { hex: "#FF6B35", name: "Sunrise Orange" },
  { hex: "#F59E0B", name: "Amber Gold" },
  { hex: "#E11D48", name: "Crimson Rose" },
  { hex: "#10B981", name: "Bengal Emerald" },
  { hex: "#2563EB", name: "Padma Blue" },
  { hex: "#7C3AED", name: "Twilight Violet" },
];

const BANGLA_FONTS = [
  "Kalpurush",
  "Noto Sans Bengali",
  "Hind Siliguri",
  "Nirmala UI",
  "SolaimanLipi",
  "Nikosh",
  "Siyam Rupali",
] as const;

const THEME_CATEGORIES: ("All" | ThemeCategory)[] = [
  "All",
  "Glass & Modern",
  "OS Native",
  "Editorial & Expressive",
  "Retro & Avant-Garde",
];

const WINDOW_TABS: { kind: WindowKind; label: string; shortDesc: string }[] = [
  {
    kind: "Main",
    label: "Main Studio",
    shortDesc: "Settings & configuration studio window",
  },
  {
    kind: "TopBar",
    label: "Floating Top Bar",
    shortDesc: "Always-on-top compact mode & layout bar",
  },
  {
    kind: "Candidate",
    label: "Candidate Popup",
    shortDesc: "Fast phonetic & prediction suggestion list",
  },
  {
    kind: "Voice",
    label: "Voice Pill",
    shortDesc: "Floating live speech transcription pill",
  },
  {
    kind: "OnScreenKeyboard",
    label: "On-Screen Keyboard",
    shortDesc: "Interactive visual Bangla keyboard overlay",
  },
];

function hasWindowOverride(override?: WindowAppearanceOverride): boolean {
  if (!override) return false;
  return (
    override.theme_id != null ||
    override.color_mode != null ||
    override.accent_color != null ||
    override.transparency != null ||
    override.blur_enabled != null ||
    override.border_radius != null ||
    override.shadow_intensity != null
  );
}

function triggerJsonDownload(filename: string, content: string): void {
  if (typeof document === "undefined" || typeof URL === "undefined") return;
  try {
    const blob = new Blob([content], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
  } catch {
    // Headless test environments may omit Blob/createObjectURL
  }
}

export function AppearanceSettingsView({
  config,
  isSaving,
  onUpdateConfig,
  onPresetImported,
  onResetConfig,
}: AppearanceSettingsViewProps) {
  const { appearance } = config;
  const themes = getRegisteredThemes();
  const activeTheme = getThemeDefinition(appearance.active_theme);

  const [selectedCategory, setSelectedCategory] = useState<
    "All" | ThemeCategory
  >("All");
  const [selectedWindow, setSelectedWindow] = useState<WindowKind>("Candidate");
  const [customBgHexInput, setCustomBgHexInput] = useState(() =>
    isValidHexColor(appearance.custom_background ?? "")
      ? appearance.custom_background
      : "#141824",
  );
  const [customBgError, setCustomBgError] = useState<string | null>(null);

  const [exportedJson, setExportedJson] = useState<string | null>(null);
  const [exportNotice, setExportNotice] = useState<string | null>(null);
  const [importOpen, setImportOpen] = useState(false);
  const [importJsonInput, setImportJsonInput] = useState("");
  const [importError, setImportError] = useState<string | null>(null);
  const [isImporting, setIsImporting] = useState(false);

  const [windowAccentInput, setWindowAccentInput] = useState("");

  const filteredThemes =
    selectedCategory === "All"
      ? themes
      : themes.filter((t) => t.category === selectedCategory);

  const currentWindowOverride: WindowAppearanceOverride =
    appearance.window_overrides?.[selectedWindow] ?? {};

  const customBgPresetValue = isValidHexColor(
    appearance.custom_background ?? "",
  )
    ? "custom-hex"
    : (appearance.custom_background ?? "");

  function updateAppearance(
    patch: Partial<ArunConfig["appearance"]>,
    label: string,
  ) {
    onUpdateConfig(
      {
        ...config,
        appearance: {
          ...appearance,
          ...patch,
        },
      },
      label,
    );
  }

  function updateWindowOverride(
    kind: WindowKind,
    patch: Partial<WindowAppearanceOverride>,
    label: string,
  ) {
    const existing = appearance.window_overrides?.[kind] ?? {};
    const merged: WindowAppearanceOverride = {
      ...existing,
      ...patch,
    };

    const nextOverrides = { ...(appearance.window_overrides ?? {}) };
    if (hasWindowOverride(merged)) {
      nextOverrides[kind] = merged;
    } else {
      delete nextOverrides[kind];
    }

    updateAppearance({ window_overrides: nextOverrides }, label);
  }

  function clearWindowOverride(kind: WindowKind) {
    const nextOverrides = { ...(appearance.window_overrides ?? {}) };
    delete nextOverrides[kind];
    setWindowAccentInput("");
    updateAppearance(
      { window_overrides: nextOverrides },
      `Cleared visual overrides for ${kind} window.`,
    );
  }

  async function handleExportPreset() {
    try {
      const json = await exportThemePreset(activeTheme.name);
      setExportedJson(json);
      triggerJsonDownload(
        `${activeTheme.id}.arun-theme.json`,
        json,
      );
      if (
        typeof navigator !== "undefined" &&
        navigator.clipboard?.writeText
      ) {
        await navigator.clipboard.writeText(json).catch(() => {});
      }
      setExportNotice(
        `Exported "${activeTheme.name}" preset JSON.`,
      );
    } catch (error) {
      setExportNotice(
        error instanceof Error ? error.message : "Failed to export preset.",
      );
    }
  }

  async function handleImportFile(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      setImportJsonInput(text);
      setImportError(null);
    } catch {
      setImportError("Could not read selected preset file.");
    }
  }

  async function handleApplyImportedPreset() {
    setImportError(null);
    setIsImporting(true);
    try {
      const importedConfig = await importThemePreset(importJsonInput);
      if (onPresetImported) {
        onPresetImported(
          importedConfig,
          `Imported theme preset "${getThemeDefinition(importedConfig.appearance.active_theme).name}".`,
        );
      } else {
        onUpdateConfig(
          importedConfig,
          `Imported theme preset "${getThemeDefinition(importedConfig.appearance.active_theme).name}".`,
        );
      }
      setImportOpen(false);
      setImportJsonInput("");
    } catch (error) {
      setImportError(
        error instanceof Error
          ? error.message
          : "Invalid theme preset JSON.",
      );
    } finally {
      setIsImporting(false);
    }
  }

  return (
    <div
      data-testid="appearance-settings-view"
      className="flex flex-col gap-4"
    >
      {/* Header + Preset Actions + Theme Gallery */}
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Palette className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Appearance Studio — 13-Theme Engine
              </h2>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Choose a design language, customize surfaces, per-window themes, and export presets
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={isSaving}
              onClick={() => void handleExportPreset()}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              <Download className="h-3.5 w-3.5" />
              Export Preset JSON
            </button>

            <button
              type="button"
              disabled={isSaving}
              onClick={() => {
                setImportOpen((prev) => !prev);
                setImportError(null);
              }}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              <Upload className="h-3.5 w-3.5" />
              Import Preset JSON
            </button>

            <button
              type="button"
              disabled={isSaving}
              onClick={onResetConfig}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-60"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Restore Defaults
            </button>
          </div>
        </div>

        <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3.5 py-2 text-xs text-[var(--arun-text-secondary)]">
          <span className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 shrink-0 text-[var(--arun-accent)]" />
            <span>
              Active Theme:{" "}
              <strong data-testid="active-theme-name">
                {activeTheme.name}
              </strong>{" "}
              <span className="text-[var(--arun-text-muted)]">
                ({activeTheme.category} — {activeTheme.tagline})
              </span>
            </span>
          </span>
          <span className="font-mono-code text-[11px] text-[var(--arun-text-muted)]">
            {themes.length} themes registered
          </span>
        </div>

        {exportNotice && (
          <div
            role="status"
            className="mt-3 rounded-xl border border-[var(--arun-border-strong)] bg-[var(--arun-bg-elevated)] p-3 text-xs"
          >
            <div className="flex items-center justify-between gap-2">
              <span className="font-semibold text-[var(--arun-text-primary)]">
                {exportNotice}
              </span>
              <button
                type="button"
                onClick={() => {
                  setExportNotice(null);
                  setExportedJson(null);
                }}
                className="text-[11px] text-[var(--arun-text-muted)] hover:text-[var(--arun-text-primary)]"
              >
                Close
              </button>
            </div>
            {exportedJson && (
              <pre
                data-testid="exported-preset-json"
                className="font-mono-code mt-2 max-h-36 overflow-auto rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-2 text-[11px] text-[var(--arun-text-secondary)]"
              >
                {exportedJson}
              </pre>
            )}
          </div>
        )}

        {importOpen && (
          <div
            data-testid="import-preset-panel"
            className="mt-3 rounded-xl border border-[var(--arun-border-strong)] bg-[var(--arun-bg-elevated)] p-4"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h3 className="text-xs font-bold text-[var(--arun-text-primary)]">
                  Import ARUN Theme Preset (.arun-theme.json)
                </h3>
                <p className="text-[11px] text-[var(--arun-text-muted)]">
                  Select a preset file or paste JSON below. All values are strictly validated.
                </p>
              </div>
              <label className="cursor-pointer rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)]">
                Choose JSON File
                <input
                  type="file"
                  accept=".json,.arun-theme.json,application/json"
                  onChange={(e) => void handleImportFile(e)}
                  className="sr-only"
                />
              </label>
            </div>

            <textarea
              aria-label="Preset JSON Input"
              rows={5}
              value={importJsonInput}
              onChange={(e) => setImportJsonInput(e.target.value)}
              placeholder='{"schema_version": 1, "name": "My Theme", "appearance": { ... }}'
              className="font-mono-code mt-2.5 w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-2.5 text-xs text-[var(--arun-text-primary)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            />

            {importError && (
              <p
                role="alert"
                data-testid="import-preset-error"
                className="mt-2 flex items-center gap-1.5 text-xs font-semibold text-[var(--arun-status-err)]"
              >
                <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                <span>{importError}</span>
              </p>
            )}

            <div className="mt-3 flex justify-end gap-2">
              <button
                type="button"
                onClick={() => {
                  setImportOpen(false);
                  setImportError(null);
                }}
                className="rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-secondary)]"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={isImporting || isSaving}
                onClick={() => void handleApplyImportedPreset()}
                className="arun-accent-pill rounded-lg px-3.5 py-1.5 text-xs font-semibold disabled:opacity-60"
              >
                {isImporting ? "Applying..." : "Apply Preset"}
              </button>
            </div>
          </div>
        )}

        {/* Theme Category Filter */}
        <div className="mt-4 flex flex-wrap items-center justify-between gap-2">
          <span className="text-xs font-bold tracking-wide text-[var(--arun-text-secondary)] uppercase">
            Design Language Gallery ({filteredThemes.length})
          </span>
          <div
            role="group"
            aria-label="Filter themes by category"
            className="flex flex-wrap gap-1.5"
          >
            {THEME_CATEGORIES.map((category) => {
              const active = selectedCategory === category;
              return (
                <button
                  key={category}
                  type="button"
                  aria-pressed={active}
                  onClick={() => setSelectedCategory(category)}
                  className={`rounded-lg px-2.5 py-1 text-[11px] font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
                    active
                      ? "arun-accent-pill"
                      : "border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-[var(--arun-text-secondary)] hover:text-[var(--arun-text-primary)]"
                  }`}
                >
                  {category}
                </button>
              );
            })}
          </div>
        </div>

        {/* 13-Theme Visual Mini-Preview Grid */}
        <div
          data-testid="theme-gallery-grid"
          className="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3"
        >
          {filteredThemes.map((theme) => {
            const isSelected = appearance.active_theme === theme.id;
            const p = theme.preview;
            return (
              <button
                key={theme.id}
                type="button"
                data-testid={`theme-card-${theme.id}`}
                aria-pressed={isSelected}
                disabled={isSaving}
                onClick={() =>
                  updateAppearance(
                    {
                      active_theme: theme.id,
                      accent_color: theme.defaultAccent,
                      border_radius: theme.defaultRadius,
                      blur_intensity: theme.defaultBlur,
                      shadow_intensity: theme.defaultShadowIntensity,
                    },
                    `Theme switched to ${theme.name}.`,
                  )
                }
                className={`group flex flex-col overflow-hidden rounded-2xl border text-left transition-all focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] ${
                  isSelected
                    ? "border-[var(--arun-accent)] ring-2 ring-[var(--arun-accent)]/35"
                    : "border-[var(--arun-border)] hover:border-[var(--arun-border-strong)]"
                } bg-[var(--arun-bg-elevated)] p-2.5`}
              >
                {/* Live Mini-Preview Surface */}
                <div
                  className="relative flex h-24 w-full flex-col justify-between overflow-hidden p-2.5"
                  style={{
                    backgroundColor: p.canvasBg,
                    backgroundImage: p.gradientCss,
                    borderRadius: `${Math.min(14, p.radiusPx)}px`,
                    border: `${p.borderWidth}px solid ${p.borderColor}`,
                    boxShadow: p.shadowCss,
                    color: p.textPrimary,
                    fontFamily: theme.fontUi,
                  }}
                >
                  {/* Mini window header bar */}
                  <div className="flex items-center justify-between gap-2">
                    <span
                      className="inline-flex items-center gap-1 px-2 py-0.5 text-[10px] font-bold"
                      style={{
                        backgroundColor: p.accent,
                        color: p.isDarkDefault && p.accent === "#00F0FF" ? "#041318" : "#ffffff",
                        borderRadius: `${Math.min(999, p.radiusPx)}px`,
                      }}
                    >
                      <span className="font-bangla">{theme.banglaSample}</span>
                    </span>
                    <span
                      className="px-1.5 py-0.5 text-[9px] font-semibold uppercase"
                      style={{
                        backgroundColor: p.elevatedBg,
                        color: p.textMuted,
                        borderRadius: `${Math.min(6, p.radiusPx)}px`,
                        border: `1px solid ${p.borderColor}`,
                      }}
                    >
                      {p.badgeLabel}
                    </span>
                  </div>

                  {/* Mini candidate card preview */}
                  <div
                    className="flex items-center justify-between px-2 py-1"
                    style={{
                      backgroundColor: p.surfaceBg,
                      border: `${Math.max(1, p.borderWidth)}px solid ${p.borderColor}`,
                      borderRadius: `${Math.min(10, p.radiusPx)}px`,
                    }}
                  >
                    <span className="font-bangla text-xs font-semibold">
                      ১. আমি বাংলা
                    </span>
                    <span
                      className="h-2 w-6"
                      style={{
                        background: `linear-gradient(90deg, ${p.accent}, ${p.accent2})`,
                        borderRadius: `${Math.min(999, p.radiusPx)}px`,
                      }}
                    />
                  </div>
                </div>

                {/* Metadata row */}
                <div className="mt-2.5 flex items-start justify-between gap-2 px-0.5">
                  <div className="min-w-0">
                    <p className="truncate text-xs font-bold text-[var(--arun-text-primary)]">
                      {theme.name}
                    </p>
                    <p className="mt-0.5 line-clamp-2 text-[11px] leading-snug text-[var(--arun-text-muted)]">
                      {theme.tagline}
                    </p>
                  </div>
                  {isSelected && (
                    <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[var(--arun-accent)] text-white">
                      <Check className="h-3 w-3" />
                    </span>
                  )}
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* Color Mode, Accent & Custom Background */}
      <section className="arun-glass rounded-2xl p-5">
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {/* Color Mode */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
            <span className="block text-sm font-semibold text-[var(--arun-text-primary)]">
              Color Mode
            </span>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Follow Windows theme or lock Light / Dark palette
            </p>
            <div
              role="radiogroup"
              aria-label="Appearance Studio Color Mode"
              className="mt-3 inline-flex rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-0.5"
            >
              {COLOR_MODES.map((modeOption) => {
                const selected = appearance.color_mode === modeOption.value;
                return (
                  <button
                    key={modeOption.value}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    disabled={isSaving}
                    onClick={() =>
                      updateAppearance(
                        { color_mode: modeOption.value },
                        `Color mode set to ${modeOption.label}.`,
                      )
                    }
                    className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
                      selected
                        ? "arun-accent-pill"
                        : "text-[var(--arun-text-secondary)] hover:text-[var(--arun-text-primary)]"
                    }`}
                  >
                    {modeOption.label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Accent Color */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
            <span className="block text-sm font-semibold text-[var(--arun-text-primary)]">
              Accent Color
            </span>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Select a curated swatch, color picker, or custom hex accent
            </p>
            <div className="mt-3 flex flex-wrap items-center gap-2">
              {SUNRISE_SWATCHES.map((swatch) => {
                const active =
                  appearance.accent_color.toUpperCase() ===
                  swatch.hex.toUpperCase();
                return (
                  <button
                    key={swatch.hex}
                    type="button"
                    aria-label={`Accent ${swatch.name}`}
                    aria-pressed={active}
                    disabled={isSaving}
                    onClick={() =>
                      updateAppearance(
                        { accent_color: swatch.hex },
                        `Accent color updated to ${swatch.name}.`,
                      )
                    }
                    style={{ backgroundColor: swatch.hex }}
                    className={`h-7 w-7 rounded-full border-2 transition-transform focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] ${
                      active
                        ? "scale-110 border-[var(--arun-text-primary)]"
                        : "border-white/70 hover:scale-105"
                    }`}
                    title={`${swatch.name} (${swatch.hex})`}
                  />
                );
              })}
              <input
                type="color"
                aria-label="Accent Color Picker"
                value={
                  /^#[0-9a-fA-F]{6}$/.test(appearance.accent_color)
                    ? appearance.accent_color
                    : "#FF6B35"
                }
                disabled={isSaving}
                onChange={(e) =>
                  updateAppearance(
                    { accent_color: e.target.value.toUpperCase() },
                    `Accent color set to ${e.target.value.toUpperCase()}.`,
                  )
                }
                className="h-7 w-8 cursor-pointer rounded-lg border border-[var(--arun-border)] bg-transparent p-0.5"
              />
              <input
                type="text"
                aria-label="Custom Accent Hex"
                value={appearance.accent_color}
                onChange={(e) => {
                  const val = e.target.value;
                  if (/^#[0-9a-fA-F]{6}$/.test(val)) {
                    updateAppearance(
                      { accent_color: val.toUpperCase() },
                      `Accent color set to ${val.toUpperCase()}.`,
                    );
                  }
                }}
                onBlur={(e) => {
                  const val = e.target.value.trim();
                  if (/^#[0-9a-fA-F]{6}$/.test(val)) {
                    updateAppearance(
                      { accent_color: val.toUpperCase() },
                      `Accent color set to ${val.toUpperCase()}.`,
                    );
                  }
                }}
                className="font-mono-code w-24 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2 py-1 text-xs font-semibold text-[var(--arun-text-primary)]"
              />
            </div>
          </div>

          {/* Custom Background */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4 md:col-span-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <label
                  htmlFor="appearance-custom-bg"
                  className="block text-sm font-semibold text-[var(--arun-text-primary)]"
                >
                  Custom Background Canvas
                </label>
                <p className="text-xs text-[var(--arun-text-muted)]">
                  Safe preset gradient/mesh or a custom solid hex color (disabled automatically in Low Performance Mode)
                </p>
              </div>
            </div>

            <div className="mt-3 flex flex-wrap items-center gap-3">
              <select
                id="appearance-custom-bg"
                aria-label="Custom Background Preset"
                value={customBgPresetValue}
                disabled={isSaving}
                onChange={(e) => {
                  setCustomBgError(null);
                  const val = e.target.value;
                  if (val === "custom-hex") {
                    const hex = isValidHexColor(customBgHexInput)
                      ? customBgHexInput.toUpperCase()
                      : "#141824";
                    updateAppearance(
                      { custom_background: hex },
                      `Custom background set to ${hex}.`,
                    );
                  } else {
                    updateAppearance(
                      { custom_background: val },
                      `Background canvas updated to ${val || "Theme Default"}.`,
                    );
                  }
                }}
                className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)]"
              >
                {SAFE_BACKGROUND_OPTIONS.map((opt) => (
                  <option key={opt.id || "default"} value={opt.id}>
                    {opt.label}
                  </option>
                ))}
                <option value="custom-hex">Custom Solid Hex (#RRGGBB)</option>
              </select>

              <div className="flex items-center gap-2">
                <input
                  type="text"
                  aria-label="Custom Background Hex"
                  value={customBgHexInput}
                  onChange={(e) => {
                    setCustomBgHexInput(e.target.value);
                    setCustomBgError(null);
                  }}
                  placeholder="#141824"
                  className="font-mono-code w-28 rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)]"
                />
                <button
                  type="button"
                  disabled={isSaving}
                  onClick={() => {
                    const cleaned = customBgHexInput.trim().toUpperCase();
                    if (!isValidHexColor(cleaned)) {
                      setCustomBgError(
                        "Enter a valid #RRGGBB or #RRGGBBAA hex color.",
                      );
                      return;
                    }
                    setCustomBgError(null);
                    updateAppearance(
                      { custom_background: cleaned },
                      `Custom background color set to ${cleaned}.`,
                    );
                  }}
                  className="rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)] hover:border-[var(--arun-border-strong)]"
                >
                  Apply Hex
                </button>
              </div>
            </div>

            {customBgError && (
              <p
                role="alert"
                data-testid="custom-bg-error"
                className="mt-2 text-xs font-semibold text-[var(--arun-status-err)]"
              >
                {customBgError}
              </p>
            )}
          </div>
        </div>
      </section>

      {/* Surface Sliders, Blur, Animation, Typography & Performance */}
      <section className="arun-glass rounded-2xl p-5">
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
            <div className="flex items-center justify-between">
              <label
                htmlFor="appearance-transparency"
                className="text-sm font-semibold text-[var(--arun-text-primary)]"
              >
                Surface Opacity
              </label>
              <span className="font-mono-code text-xs font-semibold text-[var(--arun-accent)]">
                {Math.round((appearance.transparency / 255) * 100)}%
              </span>
            </div>
            <input
              id="appearance-transparency"
              type="range"
              min={120}
              max={255}
              value={appearance.transparency}
              disabled={isSaving}
              onChange={(e) =>
                updateAppearance(
                  { transparency: Number(e.target.value) },
                  "Surface transparency updated.",
                )
              }
              className="mt-2 w-full accent-[var(--arun-accent)]"
            />
          </div>

          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
            <div className="flex items-center justify-between">
              <label
                htmlFor="appearance-blur-intensity"
                className="text-sm font-semibold text-[var(--arun-text-primary)]"
              >
                Blur Intensity
              </label>
              <span className="font-mono-code text-xs font-semibold text-[var(--arun-accent)]">
                {appearance.blur_intensity} px
              </span>
            </div>
            <input
              id="appearance-blur-intensity"
              type="range"
              min={0}
              max={32}
              value={appearance.blur_intensity}
              disabled={isSaving || !appearance.blur_enabled}
              onChange={(e) =>
                updateAppearance(
                  { blur_intensity: Number(e.target.value) },
                  "Backdrop blur intensity updated.",
                )
              }
              className="mt-2 w-full accent-[var(--arun-accent)]"
            />
          </div>

          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
            <div className="flex items-center justify-between">
              <label
                htmlFor="appearance-radius"
                className="text-sm font-semibold text-[var(--arun-text-primary)]"
              >
                Corner Radius
              </label>
              <span className="font-mono-code text-xs font-semibold text-[var(--arun-accent)]">
                {appearance.border_radius} px
              </span>
            </div>
            <input
              id="appearance-radius"
              type="range"
              min={0}
              max={32}
              value={appearance.border_radius}
              disabled={isSaving}
              onChange={(e) =>
                updateAppearance(
                  { border_radius: Number(e.target.value) },
                  "Corner radius updated.",
                )
              }
              className="mt-2 w-full accent-[var(--arun-accent)]"
            />
          </div>

          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
            <div className="flex items-center justify-between">
              <label
                htmlFor="appearance-shadow"
                className="text-sm font-semibold text-[var(--arun-text-primary)]"
              >
                Shadow Intensity
              </label>
              <span className="font-mono-code text-xs font-semibold text-[var(--arun-accent)]">
                {appearance.shadow_intensity}%
              </span>
            </div>
            <input
              id="appearance-shadow"
              type="range"
              min={0}
              max={100}
              value={appearance.shadow_intensity}
              disabled={isSaving}
              onChange={(e) =>
                updateAppearance(
                  { shadow_intensity: Number(e.target.value) },
                  "Shadow intensity updated.",
                )
              }
              className="mt-2 w-full accent-[var(--arun-accent)]"
            />
          </div>

          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
            <div className="flex items-center justify-between">
              <label
                htmlFor="appearance-animation-intensity"
                className="text-sm font-semibold text-[var(--arun-text-primary)]"
              >
                Animation Intensity
              </label>
              <span className="font-mono-code text-xs font-semibold text-[var(--arun-accent)]">
                {appearance.animation_intensity}%
              </span>
            </div>
            <input
              id="appearance-animation-intensity"
              type="range"
              min={0}
              max={100}
              value={appearance.animation_intensity}
              disabled={isSaving || appearance.reduced_motion}
              onChange={(e) =>
                updateAppearance(
                  { animation_intensity: Number(e.target.value) },
                  "Animation intensity updated.",
                )
              }
              className="mt-2 w-full accent-[var(--arun-accent)]"
            />
          </div>

          {/* Bangla Font */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-4">
            <label
              htmlFor="appearance-bangla-font"
              className="block text-sm font-semibold text-[var(--arun-text-primary)]"
            >
              Bangla Display Font
            </label>
            <select
              id="appearance-bangla-font"
              value={appearance.bangla_font}
              disabled={isSaving}
              onChange={(e) =>
                updateAppearance(
                  { bangla_font: e.target.value },
                  `Bangla font set to ${e.target.value}.`,
                )
              }
              className="mt-2 w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)]"
            >
              {BANGLA_FONTS.map((font) => (
                <option key={font} value={font}>
                  {font}
                </option>
              ))}
            </select>
            <p className="font-bangla mt-2 text-sm text-[var(--arun-text-secondary)]">
              আমার সোনার বাংলা, আমি তোমায় ভালোবাসি।
            </p>
          </div>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-3 md:grid-cols-2">
          <SettingsSwitchRow
            id="appearance-blur"
            label="Backdrop Glass Blur"
            description="Enable frosted glass blur on Studio cards (never applied to floating overlays)"
            checked={appearance.blur_enabled}
            disabled={isSaving}
            onChange={(checked) =>
              updateAppearance(
                { blur_enabled: checked },
                "Backdrop blur preference updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="appearance-low-perf"
            label="Low Performance Mode"
            description="Use solid crisp surfaces with zero blur or ambient glow"
            checked={appearance.low_performance_mode}
            disabled={isSaving}
            onChange={(checked) =>
              updateAppearance(
                { low_performance_mode: checked },
                "Low performance mode updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="appearance-no-transparency"
            label="No Transparency Mode"
            description="Force fully opaque surfaces for high contrast"
            checked={appearance.no_transparency_mode}
            disabled={isSaving}
            onChange={(checked) =>
              updateAppearance(
                { no_transparency_mode: checked },
                "No transparency mode updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="appearance-reduced-motion"
            label="Reduced Motion"
            description="Disable transitions and animations across all ARUN windows"
            checked={appearance.reduced_motion}
            disabled={isSaving}
            onChange={(checked) =>
              updateAppearance(
                { reduced_motion: checked },
                "Reduced motion preference updated.",
              )
            }
          />
        </div>
      </section>

      {/* Independent Per-Window Theme Overrides */}
      <section
        data-testid="per-window-overrides-section"
        className="arun-glass rounded-2xl p-5"
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Monitor className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Independent Per-Window Themes
              </h3>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Assign a distinct theme, color mode, accent, or surface tuning to any ARUN window
              </p>
            </div>
          </div>

          {hasWindowOverride(currentWindowOverride) && (
            <button
              type="button"
              data-testid="clear-window-override"
              disabled={isSaving}
              onClick={() => clearWindowOverride(selectedWindow)}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--arun-status-err)]/35 bg-[var(--arun-status-err-bg)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-status-err)] hover:opacity-90"
            >
              <Trash2 className="h-3.5 w-3.5" />
              Clear Override
            </button>
          )}
        </div>

        {/* Window Tabs */}
        <div
          role="tablist"
          aria-label="Per-window theme overrides"
          className="mt-4 flex flex-wrap gap-1.5"
        >
          {WINDOW_TABS.map((tab) => {
            const active = selectedWindow === tab.kind;
            const customized = hasWindowOverride(
              appearance.window_overrides?.[tab.kind],
            );
            return (
              <button
                key={tab.kind}
                type="button"
                role="tab"
                aria-selected={active}
                data-testid={`window-tab-${tab.kind}`}
                onClick={() => {
                  setSelectedWindow(tab.kind);
                  setWindowAccentInput(
                    appearance.window_overrides?.[tab.kind]?.accent_color ?? "",
                  );
                }}
                className={`inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
                  active
                    ? "arun-accent-pill"
                    : "border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-secondary)] hover:text-[var(--arun-text-primary)]"
                }`}
              >
                <span>{tab.label}</span>
                {customized && (
                  <span
                    className={`h-1.5 w-1.5 rounded-full ${
                      active ? "bg-white" : "bg-[var(--arun-accent)]"
                    }`}
                    title="Customized"
                  />
                )}
              </button>
            );
          })}
        </div>

        <p className="mt-2 text-xs text-[var(--arun-text-muted)]">
          {WINDOW_TABS.find((t) => t.kind === selectedWindow)?.shortDesc}
        </p>

        <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
          {/* Per-Window Theme */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5">
            <label
              htmlFor="window-override-theme"
              className="block text-xs font-semibold text-[var(--arun-text-primary)]"
            >
              Window Theme
            </label>
            <select
              id="window-override-theme"
              aria-label="Window Theme Override"
              value={currentWindowOverride.theme_id ?? ""}
              disabled={isSaving}
              onChange={(e) =>
                updateWindowOverride(
                  selectedWindow,
                  { theme_id: e.target.value || null },
                  `${selectedWindow} window theme ${e.target.value ? `set to ${e.target.value}` : "set to Inherit Global"}.`,
                )
              }
              className="mt-2 w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)]"
            >
              <option value="">Inherit Global ({activeTheme.name})</option>
              {themes.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name}
                </option>
              ))}
            </select>
          </div>

          {/* Per-Window Color Mode */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5">
            <label
              htmlFor="window-override-mode"
              className="block text-xs font-semibold text-[var(--arun-text-primary)]"
            >
              Window Color Mode
            </label>
            <select
              id="window-override-mode"
              aria-label="Window Color Mode Override"
              value={currentWindowOverride.color_mode ?? ""}
              disabled={isSaving}
              onChange={(e) =>
                updateWindowOverride(
                  selectedWindow,
                  {
                    color_mode: (e.target.value || null) as ColorMode | null,
                  },
                  `${selectedWindow} color mode updated.`,
                )
              }
              className="mt-2 w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)]"
            >
              <option value="">Inherit Global ({appearance.color_mode})</option>
              <option value="system">System</option>
              <option value="light">Light</option>
              <option value="dark">Dark</option>
            </select>
          </div>

          {/* Per-Window Accent */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5">
            <label
              htmlFor="window-override-accent"
              className="block text-xs font-semibold text-[var(--arun-text-primary)]"
            >
              Window Accent Hex
            </label>
            <div className="mt-2 flex items-center gap-2">
              <input
                id="window-override-accent"
                aria-label="Window Accent Color Override"
                type="text"
                value={
                  windowAccentInput || currentWindowOverride.accent_color || ""
                }
                placeholder={`Inherit (${appearance.accent_color})`}
                disabled={isSaving}
                onChange={(e) => {
                  const val = e.target.value;
                  setWindowAccentInput(val);
                  if (val.trim() === "") {
                    updateWindowOverride(
                      selectedWindow,
                      { accent_color: null },
                      `${selectedWindow} accent reset to Inherit.`,
                    );
                  } else if (/^#[0-9a-fA-F]{6}$/.test(val.trim())) {
                    updateWindowOverride(
                      selectedWindow,
                      { accent_color: val.trim().toUpperCase() },
                      `${selectedWindow} accent set to ${val.trim().toUpperCase()}.`,
                    );
                  }
                }}
                className="font-mono-code w-full rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)]"
              />
              {currentWindowOverride.accent_color && (
                <button
                  type="button"
                  onClick={() => {
                    setWindowAccentInput("");
                    updateWindowOverride(
                      selectedWindow,
                      { accent_color: null },
                      `${selectedWindow} accent reset to Inherit.`,
                    );
                  }}
                  className="rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2 py-1 text-[11px] text-[var(--arun-text-muted)]"
                >
                  Inherit
                </button>
              )}
            </div>
          </div>

          {/* Per-Window Opacity */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5">
            <div className="flex items-center justify-between">
              <label
                htmlFor="window-override-transparency"
                className="text-xs font-semibold text-[var(--arun-text-primary)]"
              >
                Window Opacity
              </label>
              <span className="font-mono-code text-[11px] font-semibold text-[var(--arun-accent)]">
                {currentWindowOverride.transparency != null
                  ? `${Math.round((currentWindowOverride.transparency / 255) * 100)}%`
                  : "Inherit"}
              </span>
            </div>
            <input
              id="window-override-transparency"
              aria-label="Window Opacity Override"
              type="range"
              min={120}
              max={255}
              value={
                currentWindowOverride.transparency ?? appearance.transparency
              }
              disabled={isSaving}
              onChange={(e) =>
                updateWindowOverride(
                  selectedWindow,
                  { transparency: Number(e.target.value) },
                  `${selectedWindow} opacity updated.`,
                )
              }
              className="mt-2 w-full accent-[var(--arun-accent)]"
            />
          </div>

          {/* Per-Window Corner Radius */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5">
            <div className="flex items-center justify-between">
              <label
                htmlFor="window-override-radius"
                className="text-xs font-semibold text-[var(--arun-text-primary)]"
              >
                Window Radius
              </label>
              <span className="font-mono-code text-[11px] font-semibold text-[var(--arun-accent)]">
                {currentWindowOverride.border_radius != null
                  ? `${currentWindowOverride.border_radius} px`
                  : "Inherit"}
              </span>
            </div>
            <input
              id="window-override-radius"
              aria-label="Window Radius Override"
              type="range"
              min={0}
              max={32}
              value={
                currentWindowOverride.border_radius ?? appearance.border_radius
              }
              disabled={isSaving}
              onChange={(e) =>
                updateWindowOverride(
                  selectedWindow,
                  { border_radius: Number(e.target.value) },
                  `${selectedWindow} corner radius updated.`,
                )
              }
              className="mt-2 w-full accent-[var(--arun-accent)]"
            />
          </div>

          {/* Per-Window Blur & Shadow */}
          <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3.5">
            <div className="flex items-center justify-between">
              <label
                htmlFor="window-override-shadow"
                className="text-xs font-semibold text-[var(--arun-text-primary)]"
              >
                Window Shadow & Blur
              </label>
              <span className="font-mono-code text-[11px] font-semibold text-[var(--arun-accent)]">
                {currentWindowOverride.shadow_intensity != null
                  ? `${currentWindowOverride.shadow_intensity}%`
                  : "Inherit"}
              </span>
            </div>
            <input
              id="window-override-shadow"
              aria-label="Window Shadow Override"
              type="range"
              min={0}
              max={100}
              value={
                currentWindowOverride.shadow_intensity ??
                appearance.shadow_intensity
              }
              disabled={isSaving}
              onChange={(e) =>
                updateWindowOverride(
                  selectedWindow,
                  { shadow_intensity: Number(e.target.value) },
                  `${selectedWindow} shadow intensity updated.`,
                )
              }
              className="mt-2 w-full accent-[var(--arun-accent)]"
            />
            <select
              id="window-override-blur"
              aria-label="Window Blur Override"
              value={
                currentWindowOverride.blur_enabled == null
                  ? ""
                  : currentWindowOverride.blur_enabled
                    ? "true"
                    : "false"
              }
              disabled={isSaving}
              onChange={(e) =>
                updateWindowOverride(
                  selectedWindow,
                  {
                    blur_enabled:
                      e.target.value === ""
                        ? null
                        : e.target.value === "true",
                  },
                  `${selectedWindow} blur override updated.`,
                )
              }
              className="mt-2 w-full rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2 py-1 text-[11px] font-semibold text-[var(--arun-text-primary)]"
            >
              <option value="">
                Blur: Inherit ({appearance.blur_enabled ? "On" : "Off"})
              </option>
              <option value="true">Blur: Enabled</option>
              <option value="false">Blur: Disabled</option>
            </select>
          </div>
        </div>
      </section>
    </div>
  );
}
