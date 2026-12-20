import { Palette, RotateCcw, Sparkles } from "lucide-react";
import type { ArunConfig, ColorMode } from "../types/arun";
import { SettingsSwitchRow } from "./SettingsSwitchRow";

interface AppearanceSettingsViewProps {
  config: ArunConfig;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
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
  "SolaimanLipi",
  "Nikosh",
  "Nirmala UI",
  "Siyam Rupali",
] as const;

export function AppearanceSettingsView({
  config,
  isSaving,
  onUpdateConfig,
  onResetConfig,
}: AppearanceSettingsViewProps) {
  const { appearance } = config;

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

  return (
    <div
      data-testid="appearance-settings-view"
      className="flex flex-col gap-4"
    >
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Palette className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Appearance Studio — Sunrise Glass Foundation
              </h2>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Customize color mode, accent, surface glass, radius, and crisp Bangla typography
              </p>
            </div>
          </div>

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

        <div className="mt-3 flex items-center gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3.5 py-2 text-xs text-[var(--arun-text-secondary)]">
          <Sparkles className="h-4 w-4 shrink-0 text-[var(--arun-accent)]" />
          <span>
            Active Preset: <strong>Sunrise Glass</strong>. Additional theme
            presets and per-window overrides coming in the Advanced Theme Engine
            update.
          </span>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-4 md:grid-cols-2">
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
              Sunrise Accent Color
            </span>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Select a curated swatch or enter a custom hex accent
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

          {/* Sliders */}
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
              max={24}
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
            description="Enable frosted glass blur on Studio cards"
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
    </div>
  );
}
