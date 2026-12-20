import type { ArunConfig } from "../types/arun";

const DEFAULT_BANGLA_FONT_FALLBACK =
  '"Kalpurush", "Noto Sans Bengali", "Nirmala UI", "Vrinda", sans-serif';

function parseHexRgb(hex: string): [number, number, number] | null {
  const cleaned = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(cleaned)) {
    return null;
  }
  const r = Number.parseInt(cleaned.slice(0, 2), 16);
  const g = Number.parseInt(cleaned.slice(2, 4), 16);
  const b = Number.parseInt(cleaned.slice(4, 6), 16);
  return [r, g, b];
}

function getWindowParam(): string | null {
  if (typeof window === "undefined") return null;
  const params = new URLSearchParams(window.location.search);
  return params.get("window");
}

/**
 * Returns true when the current WebView/browser location targets the candidate popup window.
 */
export function isCandidateWindow(): boolean {
  return getWindowParam() === "candidate";
}

/**
 * Returns true when the current WebView/browser location targets the floating voice pill window.
 */
export function isVoiceWindow(): boolean {
  return getWindowParam() === "voice";
}

/**
 * Returns true when the current WebView/browser location targets the floating top bar window.
 */
export function isTopBarWindow(): boolean {
  return getWindowParam() === "topbar";
}

/**
 * Returns true when the current WebView/browser location targets the on-screen keyboard window.
 */
export function isOskWindow(): boolean {
  return getWindowParam() === "osk";
}

/**
 * Applies ARUN Sunrise Glass appearance data attributes, accent color, radius, blur, and font
 * preferences to the document root.
 */
export function applyDocumentAppearance(config: ArunConfig): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  const { appearance } = config;

  root.dataset.theme = appearance.active_theme || "liquid-glass";
  root.dataset.mode = appearance.color_mode || "system";
  root.dataset.lowPerf = String(appearance.low_performance_mode);
  root.dataset.noTransparency = String(appearance.no_transparency_mode);
  root.dataset.reducedMotion = String(appearance.reduced_motion);

  const preferredFont = appearance.bangla_font?.trim();
  if (preferredFont && preferredFont !== "Kalpurush") {
    root.style.setProperty(
      "--arun-font-bangla",
      `"${preferredFont.replace(/"/g, "")}", ${DEFAULT_BANGLA_FONT_FALLBACK}`,
    );
  } else {
    root.style.setProperty("--arun-font-bangla", DEFAULT_BANGLA_FONT_FALLBACK);
  }

  const accentHex = appearance.accent_color?.trim() || "#FF6B35";
  const rgb = parseHexRgb(accentHex);
  if (rgb) {
    const [r, g, b] = rgb;
    root.style.setProperty("--arun-accent", accentHex);
    root.style.setProperty("--arun-accent-soft", `rgba(${r}, ${g}, ${b}, 0.14)`);
    root.style.setProperty(
      "--arun-border-strong",
      `rgba(${r}, ${g}, ${b}, 0.38)`,
    );
    root.style.setProperty(
      "--arun-accent-gradient",
      `linear-gradient(135deg, ${accentHex} 0%, #f59e0b 100%)`,
    );
  }

  const radius = Math.min(24, Math.max(0, Math.round(appearance.border_radius ?? 12)));
  root.style.setProperty("--arun-radius-sm", `${Math.max(4, radius - 4)}px`);
  root.style.setProperty("--arun-radius-md", `${radius}px`);
  root.style.setProperty("--arun-radius-lg", `${radius + 4}px`);

  const blurActive =
    appearance.blur_enabled &&
    !appearance.low_performance_mode &&
    !appearance.no_transparency_mode;
  root.style.setProperty("--arun-blur", blurActive ? "14px" : "0px");

  const shadowScale = Math.min(100, Math.max(0, appearance.shadow_intensity ?? 50)) / 100;
  const shadowAlpha = (0.04 + shadowScale * 0.2).toFixed(2);
  root.style.setProperty(
    "--arun-shadow",
    `0 10px 30px -12px rgba(28, 25, 23, ${shadowAlpha}), 0 2px 6px -1px rgba(28, 25, 23, 0.06)`,
  );

  const clampedAlpha = Math.min(255, Math.max(120, Math.round(appearance.transparency ?? 220)));
  const surfaceOpacity =
    appearance.low_performance_mode || appearance.no_transparency_mode
      ? 1
      : Number((clampedAlpha / 255).toFixed(2));
  root.style.setProperty("--arun-surface-opacity", String(surfaceOpacity));
}

function setOverlayWindowSurface(
  windowKind: "candidate" | "voice" | "topbar" | "osk",
  bodyClass: string,
  enabled: boolean,
): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  if (enabled) {
    root.dataset.window = windowKind;
    document.body.classList.add(bodyClass);
  } else {
    if (root.dataset.window === windowKind) {
      delete root.dataset.window;
    }
    document.body.classList.remove(bodyClass);
  }
}

/**
 * Marks or clears the transparent candidate surface attribute on the root and body elements.
 */
export function setCandidateWindowSurface(enabled: boolean): void {
  setOverlayWindowSurface("candidate", "arun-candidate-body", enabled);
}

/**
 * Marks or clears the transparent floating voice pill surface attribute on the root and body elements.
 */
export function setVoiceWindowSurface(enabled: boolean): void {
  setOverlayWindowSurface("voice", "arun-voice-body", enabled);
}

/**
 * Marks or clears the transparent floating top bar surface attribute on the root and body elements.
 */
export function setTopBarWindowSurface(enabled: boolean): void {
  setOverlayWindowSurface("topbar", "arun-topbar-body", enabled);
}

/**
 * Marks or clears the transparent on-screen keyboard surface attribute on the root and body elements.
 */
export function setOskWindowSurface(enabled: boolean): void {
  setOverlayWindowSurface("osk", "arun-osk-body", enabled);
}
