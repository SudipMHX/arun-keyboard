import { getThemeDefinition, type ThemeDefinition } from "../themes/registry";
import type { ArunConfig, ColorMode, WindowKind } from "../types/arun";

const DEFAULT_BANGLA_FONT_FALLBACK =
  '"Kalpurush", "Noto Sans Bengali", "Nirmala UI", "Vrinda", sans-serif';

export const SAFE_CUSTOM_BACKGROUND_PRESETS = [
  "",
  "none",
  "sunrise-mesh",
  "warm-paper",
  "midnight-aurora",
  "slate-grid",
] as const;

let appliedCustomCssVarKeys: string[] = [];

export function isValidThemeSlug(slug: string): boolean {
  const trimmed = slug.trim();
  return (
    trimmed.length > 0 &&
    trimmed.length <= 48 &&
    /^[a-z0-9-]+$/.test(trimmed)
  );
}

export function isValidHexColor(value: string): boolean {
  const trimmed = value.trim();
  return /^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(trimmed);
}

export function isSafeCustomBackground(value: string): boolean {
  const trimmed = value.trim();
  return (
    (SAFE_CUSTOM_BACKGROUND_PRESETS as readonly string[]).includes(trimmed) ||
    isValidHexColor(trimmed)
  );
}

export function isSafeFontName(value: string): boolean {
  const trimmed = value.trim();
  return (
    trimmed.length > 0 &&
    trimmed.length <= 64 &&
    !/[\u0000-\u001f\u007f;{}<>'"]/.test(trimmed)
  );
}

function parseHexRgb(hex: string): [number, number, number] | null {
  const cleaned = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/.test(cleaned)) {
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

export function inferWindowKindFromLocation(): WindowKind {
  switch (getWindowParam()) {
    case "candidate":
      return "Candidate";
    case "voice":
      return "Voice";
    case "topbar":
      return "TopBar";
    case "osk":
      return "OnScreenKeyboard";
    default:
      return "Main";
  }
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

export interface ResolvedWindowAppearance {
  windowKind: WindowKind;
  theme: ThemeDefinition;
  themeId: string;
  colorMode: ColorMode;
  accentColor: string;
  customBackground: string;
  transparency: number;
  blurEnabled: boolean;
  blurIntensity: number;
  borderRadius: number;
  shadowIntensity: number;
  animationIntensity: number;
  banglaFont: string;
  lowPerformanceMode: boolean;
  noTransparencyMode: boolean;
  reducedMotion: boolean;
}

/**
 * Resolves effective visual settings for a specific `WindowKind` by merging
 * global `config.appearance` with `config.appearance.window_overrides[windowKind]`.
 */
export function resolveWindowAppearance(
  config: ArunConfig,
  windowKind?: WindowKind,
): ResolvedWindowAppearance {
  const resolvedWindowKind = windowKind ?? inferWindowKindFromLocation();
  const { appearance } = config;
  const override = appearance.window_overrides?.[resolvedWindowKind];

  const overrideThemeId = override?.theme_id?.trim();
  const hasThemeOverride = Boolean(
    overrideThemeId && overrideThemeId !== appearance.active_theme,
  );
  const rawThemeId =
    overrideThemeId || appearance.active_theme || "liquid-glass";
  const theme = getThemeDefinition(rawThemeId);

  const colorMode: ColorMode =
    override?.color_mode || appearance.color_mode || "system";

  const rawOverrideAccent = override?.accent_color?.trim();
  const rawGlobalAccent = appearance.accent_color?.trim();
  const accentColor =
    rawOverrideAccent && isValidHexColor(rawOverrideAccent)
      ? rawOverrideAccent
      : hasThemeOverride
        ? theme.defaultAccent
        : rawGlobalAccent && isValidHexColor(rawGlobalAccent)
          ? rawGlobalAccent
          : theme.defaultAccent;

  const transparency = Math.min(
    255,
    Math.max(
      120,
      Math.round(override?.transparency ?? appearance.transparency ?? 220),
    ),
  );

  const blurEnabled =
    override?.blur_enabled ?? appearance.blur_enabled ?? true;

  const blurIntensity = Math.min(
    32,
    Math.max(0, Math.round(appearance.blur_intensity ?? theme.defaultBlur ?? 14)),
  );

  const borderRadius = Math.min(
    32,
    Math.max(
      0,
      Math.round(
        override?.border_radius ??
          (hasThemeOverride
            ? theme.defaultRadius
            : (appearance.border_radius ?? theme.defaultRadius)),
      ),
    ),
  );

  const shadowIntensity = Math.min(
    100,
    Math.max(
      0,
      Math.round(
        override?.shadow_intensity ??
          (hasThemeOverride
            ? theme.defaultShadowIntensity
            : (appearance.shadow_intensity ?? theme.defaultShadowIntensity)),
      ),
    ),
  );

  const animationIntensity = Math.min(
    100,
    Math.max(0, Math.round(appearance.animation_intensity ?? 70)),
  );

  const customBackground = isSafeCustomBackground(
    appearance.custom_background ?? "",
  )
    ? (appearance.custom_background ?? "").trim()
    : "";

  const banglaFont = isSafeFontName(appearance.bangla_font ?? "")
    ? appearance.bangla_font.trim()
    : "Kalpurush";

  return {
    windowKind: resolvedWindowKind,
    theme,
    themeId: theme.id,
    colorMode,
    accentColor,
    customBackground,
    transparency,
    blurEnabled,
    blurIntensity,
    borderRadius,
    shadowIntensity,
    animationIntensity,
    banglaFont,
    lowPerformanceMode: Boolean(appearance.low_performance_mode),
    noTransparencyMode: Boolean(appearance.no_transparency_mode),
    reducedMotion:
      Boolean(appearance.reduced_motion) || animationIntensity === 0,
  };
}

function clearAppliedCustomCssVars(root: HTMLElement): void {
  for (const key of appliedCustomCssVarKeys) {
    root.style.removeProperty(key);
  }
  appliedCustomCssVarKeys = [];
}

function isDarkModeActive(colorMode: ColorMode): boolean {
  if (colorMode === "dark") return true;
  if (colorMode === "light") return false;
  if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  }
  return false;
}

/**
 * Applies ARUN 13-Theme Engine tokens, per-window overrides, custom background,
 * blur, animation scaling, and Bangla font preferences to the document root.
 */
export function applyDocumentAppearance(
  config: ArunConfig,
  windowKind?: WindowKind,
): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  const resolved = resolveWindowAppearance(config, windowKind);

  root.dataset.theme = resolved.themeId;
  root.dataset.mode = resolved.colorMode;
  root.dataset.windowKind = resolved.windowKind;
  root.dataset.lowPerf = String(resolved.lowPerformanceMode);
  root.dataset.noTransparency = String(resolved.noTransparencyMode);
  root.dataset.reducedMotion = String(resolved.reducedMotion);
  root.dataset.animationIntensity = String(resolved.animationIntensity);

  // Support custom themes registered declaratively via registerTheme()
  clearAppliedCustomCssVars(root);
  if (resolved.theme.cssVars) {
    const modeVars = isDarkModeActive(resolved.colorMode)
      ? (resolved.theme.cssVars.dark ?? resolved.theme.cssVars.light)
      : (resolved.theme.cssVars.light ?? resolved.theme.cssVars.dark);
    if (modeVars) {
      for (const [varName, varValue] of Object.entries(modeVars)) {
        if (varName.startsWith("--arun-")) {
          root.style.setProperty(varName, varValue);
          appliedCustomCssVarKeys.push(varName);
        }
      }
    }
  }

  // Bangla typography preservation
  if (resolved.banglaFont && resolved.banglaFont !== "Kalpurush") {
    root.style.setProperty(
      "--arun-font-bangla",
      `"${resolved.banglaFont}", ${DEFAULT_BANGLA_FONT_FALLBACK}`,
    );
  } else {
    root.style.setProperty("--arun-font-bangla", DEFAULT_BANGLA_FONT_FALLBACK);
  }

  // Accent color & gradient
  const rgb = parseHexRgb(resolved.accentColor);
  if (rgb) {
    const [r, g, b] = rgb;
    const isFlatTheme =
      resolved.themeId === "minimalist-swiss" ||
      resolved.themeId === "brutalist";
    root.style.setProperty("--arun-accent", resolved.accentColor);
    root.style.setProperty("--arun-accent-2", resolved.theme.secondaryAccent);
    root.style.setProperty(
      "--arun-accent-soft",
      `rgba(${r}, ${g}, ${b}, 0.14)`,
    );
    root.style.setProperty(
      "--arun-border-strong",
      `rgba(${r}, ${g}, ${b}, 0.38)`,
    );
    root.style.setProperty(
      "--arun-accent-gradient",
      isFlatTheme
        ? `linear-gradient(135deg, ${resolved.accentColor} 0%, ${resolved.accentColor} 100%)`
        : `linear-gradient(135deg, ${resolved.accentColor} 0%, ${resolved.theme.secondaryAccent} 100%)`,
    );
  }

  // Border radius (preserve sharp 0px for brutalist/retro-pixel/0px configs)
  const radius = resolved.borderRadius;
  root.style.setProperty(
    "--arun-radius-sm",
    `${radius === 0 ? 0 : Math.max(2, radius - 4)}px`,
  );
  root.style.setProperty("--arun-radius-md", `${radius}px`);
  root.style.setProperty(
    "--arun-radius-lg",
    `${radius === 0 ? 0 : radius + 4}px`,
  );

  // Blur intensity (disabled on low-perf or no-transparency mode)
  const blurActive =
    resolved.blurEnabled &&
    !resolved.lowPerformanceMode &&
    !resolved.noTransparencyMode;
  root.style.setProperty(
    "--arun-blur",
    blurActive ? `${resolved.blurIntensity}px` : "0px",
  );

  // Shadow scaling (unless flat/no-shadow theme with 0 shadowIntensity)
  const shadowScale = resolved.shadowIntensity / 100;
  if (shadowScale === 0) {
    root.style.setProperty("--arun-shadow", "none");
  } else if (resolved.themeId === "brutalist") {
    const px = Math.max(2, Math.round(shadowScale * 5));
    const brutalShadowColor = isDarkModeActive(resolved.colorMode)
      ? "#ffffff"
      : "#000000";
    root.style.setProperty(
      "--arun-shadow",
      `${px}px ${px}px 0px ${brutalShadowColor}`,
    );
  } else if (resolved.themeId === "retro-pixel") {
    const px = Math.max(2, Math.round(shadowScale * 4));
    root.style.setProperty("--arun-shadow", `${px}px ${px}px 0px #1a1c2c`);
  } else if (resolved.themeId === "neumorphism") {
    const dist = Math.max(2, Math.round(shadowScale * 10));
    const blur = Math.max(4, Math.round(shadowScale * 22));
    if (isDarkModeActive(resolved.colorMode)) {
      root.style.setProperty(
        "--arun-shadow",
        `${dist}px ${dist}px ${blur}px rgba(11, 13, 18, 0.75), -${dist}px -${dist}px ${blur}px rgba(52, 58, 72, 0.55)`,
      );
    } else {
      root.style.setProperty(
        "--arun-shadow",
        `${dist}px ${dist}px ${blur}px rgba(163, 177, 198, 0.55), -${dist}px -${dist}px ${blur}px rgba(255, 255, 255, 0.92)`,
      );
    }
  } else {
    const shadowAlpha = (0.04 + shadowScale * 0.22).toFixed(2);
    root.style.setProperty(
      "--arun-shadow",
      `0 10px 30px -12px rgba(28, 25, 23, ${shadowAlpha}), 0 2px 6px -1px rgba(28, 25, 23, 0.06)`,
    );
  }

  // Surface opacity
  const surfaceOpacity =
    resolved.lowPerformanceMode || resolved.noTransparencyMode
      ? 1
      : Number((resolved.transparency / 255).toFixed(2));
  root.style.setProperty("--arun-surface-opacity", String(surfaceOpacity));

  // Motion timing scaled by animation_intensity & reduced_motion
  if (resolved.reducedMotion) {
    root.style.setProperty("--arun-motion-fast", "0ms");
    root.style.setProperty("--arun-motion-normal", "0ms");
  } else {
    const motionScale = resolved.animationIntensity / 100;
    root.style.setProperty(
      "--arun-motion-fast",
      `${Math.max(20, Math.round(140 * motionScale))}ms`,
    );
    root.style.setProperty(
      "--arun-motion-normal",
      `${Math.max(40, Math.round(220 * motionScale))}ms`,
    );
  }

  // Safe custom background
  if (!resolved.customBackground) {
    delete root.dataset.customBg;
    root.style.removeProperty("--arun-custom-bg-color");
  } else if (isValidHexColor(resolved.customBackground)) {
    root.dataset.customBg = "solid-hex";
    root.style.setProperty("--arun-custom-bg-color", resolved.customBackground);
  } else {
    root.dataset.customBg = resolved.customBackground;
    root.style.removeProperty("--arun-custom-bg-color");
  }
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
