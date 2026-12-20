import type { ArunConfig } from "../types/arun";

const DEFAULT_BANGLA_FONT_FALLBACK =
  '"Kalpurush", "Noto Sans Bengali", "Nirmala UI", "Vrinda", sans-serif';

/**
 * Returns true when the current WebView/browser location targets the candidate popup window.
 */
export function isCandidateWindow(): boolean {
  if (typeof window === "undefined") return false;
  const params = new URLSearchParams(window.location.search);
  return params.get("window") === "candidate";
}

/**
 * Applies ARUN Sunrise Glass appearance data attributes and font preferences to the document root.
 */
export function applyDocumentAppearance(config: ArunConfig): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  root.dataset.theme = config.appearance.active_theme || "liquid-glass";
  root.dataset.mode = config.appearance.color_mode || "system";
  root.dataset.lowPerf = String(config.appearance.low_performance_mode);
  root.dataset.noTransparency = String(config.appearance.no_transparency_mode);
  root.dataset.reducedMotion = String(config.appearance.reduced_motion);

  const preferredFont = config.appearance.bangla_font?.trim();
  if (preferredFont && preferredFont !== "Kalpurush") {
    root.style.setProperty(
      "--arun-font-bangla",
      `"${preferredFont.replace(/"/g, "")}", ${DEFAULT_BANGLA_FONT_FALLBACK}`,
    );
  } else {
    root.style.setProperty("--arun-font-bangla", DEFAULT_BANGLA_FONT_FALLBACK);
  }
}

/**
 * Marks or clears the transparent candidate surface attribute on the root and body elements.
 */
export function setCandidateWindowSurface(enabled: boolean): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  if (enabled) {
    root.dataset.window = "candidate";
    document.body.classList.add("arun-candidate-body");
  } else {
    delete root.dataset.window;
    document.body.classList.remove("arun-candidate-body");
  }
}
