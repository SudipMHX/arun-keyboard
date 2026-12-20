import type { BuiltinThemeId, ColorMode } from "../types/arun";

export const BUILTIN_THEME_IDS: readonly BuiltinThemeId[] = [
  "liquid-glass",
  "windows-fluent",
  "glassmorphism",
  "material-expressive",
  "minimalist-swiss",
  "aurora-gradient",
  "neumorphism",
  "cyberpunk",
  "macos-inspired",
  "windows-11-light",
  "windows-11-dark",
  "brutalist",
  "retro-pixel",
] as const;

export type ThemeCategory =
  | "Glass & Modern"
  | "OS Native"
  | "Editorial & Expressive"
  | "Retro & Avant-Garde";

export interface ThemePreviewSpec {
  canvasBg: string;
  elevatedBg: string;
  surfaceBg: string;
  borderColor: string;
  borderWidth: number;
  textPrimary: string;
  textMuted: string;
  accent: string;
  accent2: string;
  radiusPx: number;
  shadowCss: string;
  gradientCss: string;
  badgeLabel: string;
  isDarkDefault: boolean;
}

export interface ThemeDefinition {
  id: string;
  name: string;
  banglaSample: string;
  tagline: string;
  category: ThemeCategory;
  defaultColorMode: ColorMode;
  defaultAccent: string;
  secondaryAccent: string;
  defaultRadius: number;
  defaultBlur: number;
  defaultShadowIntensity: number;
  fontUi: string;
  fontMono: string;
  surfaceVariant: string;
  motionCurve: string;
  preview: ThemePreviewSpec;
  /** Optional CSS variable maps for dynamically registered custom themes. */
  cssVars?: {
    light?: Record<string, string>;
    dark?: Record<string, string>;
  };
}

export interface SafeBackgroundOption {
  id: string;
  label: string;
  description: string;
}

export const SAFE_BACKGROUND_OPTIONS: readonly SafeBackgroundOption[] = [
  {
    id: "",
    label: "Theme Default",
    description: "Use the active design language's ambient canvas",
  },
  {
    id: "none",
    label: "None (Flat Canvas)",
    description: "Pure solid canvas without ambient gradients",
  },
  {
    id: "sunrise-mesh",
    label: "Sunrise Mesh",
    description: "Warm coral and golden amber dawn glow",
  },
  {
    id: "warm-paper",
    label: "Warm Paper",
    description: "Subtle editorial ivory grain tint",
  },
  {
    id: "midnight-aurora",
    label: "Midnight Aurora",
    description: "Deep emerald-to-violet northern sky gradient",
  },
  {
    id: "slate-grid",
    label: "Slate Grid",
    description: "Crisp architectural 24px technical grid",
  },
] as const;

const BUILTIN_THEMES: ThemeDefinition[] = [
  {
    id: "liquid-glass",
    name: "ARUN Sunrise Glass",
    banglaSample: "অরুণ",
    tagline: "Warm ivory & obsidian glass with coral-amber dawn glow",
    category: "Glass & Modern",
    defaultColorMode: "system",
    defaultAccent: "#FF6B35",
    secondaryAccent: "#F59E0B",
    defaultRadius: 12,
    defaultBlur: 14,
    defaultShadowIntensity: 50,
    fontUi:
      '"Segoe UI Variable", "Segoe UI", system-ui, -apple-system, sans-serif',
    fontMono: '"Cascadia Code", "JetBrains Mono", Consolas, monospace',
    surfaceVariant: "liquid-glass",
    motionCurve: "cubic-bezier(0.22, 1, 0.36, 1)",
    preview: {
      canvasBg: "#FFFBF7",
      elevatedBg: "#F8F3EC",
      surfaceBg: "rgba(255, 251, 247, 0.88)",
      borderColor: "rgba(255, 107, 53, 0.30)",
      borderWidth: 1,
      textPrimary: "#1C1917",
      textMuted: "#78716C",
      accent: "#FF6B35",
      accent2: "#F59E0B",
      radiusPx: 12,
      shadowCss: "0 8px 20px -8px rgba(255, 107, 53, 0.25)",
      gradientCss:
        "radial-gradient(circle at 18% 15%, rgba(255, 107, 53, 0.18), transparent 60%)",
      badgeLabel: "Default",
      isDarkDefault: false,
    },
  },
  {
    id: "windows-fluent",
    name: "Windows Fluent / Mica",
    banglaSample: "ফ্লুয়েন্ট",
    tagline: "Calm Mica tint, Azure accent, 1px hairline & top reveal",
    category: "OS Native",
    defaultColorMode: "system",
    defaultAccent: "#0067C0",
    secondaryAccent: "#0078D4",
    defaultRadius: 8,
    defaultBlur: 18,
    defaultShadowIntensity: 35,
    fontUi: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif',
    fontMono: '"Cascadia Mono", Consolas, monospace',
    surfaceVariant: "mica",
    motionCurve: "cubic-bezier(0.16, 1, 0.3, 1)",
    preview: {
      canvasBg: "#F3F6FA",
      elevatedBg: "#EAEFF5",
      surfaceBg: "rgba(255, 255, 255, 0.82)",
      borderColor: "rgba(15, 23, 42, 0.12)",
      borderWidth: 1,
      textPrimary: "#1A1F26",
      textMuted: "#5B6472",
      accent: "#0067C0",
      accent2: "#0078D4",
      radiusPx: 8,
      shadowCss: "0 4px 14px -4px rgba(0, 32, 80, 0.14)",
      gradientCss:
        "linear-gradient(180deg, rgba(0, 103, 192, 0.08) 0%, transparent 55%)",
      badgeLabel: "Mica",
      isDarkDefault: false,
    },
  },
  {
    id: "glassmorphism",
    name: "Glassmorphism",
    banglaSample: "স্বচ্ছ",
    tagline: "Vibrant frosted multi-layer cards with specular white rims",
    category: "Glass & Modern",
    defaultColorMode: "system",
    defaultAccent: "#0EA5E9",
    secondaryAccent: "#6366F1",
    defaultRadius: 16,
    defaultBlur: 24,
    defaultShadowIntensity: 60,
    fontUi: '"Plus Jakarta Sans", "Segoe UI", system-ui, sans-serif',
    fontMono: '"JetBrains Mono", "Cascadia Code", monospace',
    surfaceVariant: "frosted",
    motionCurve: "cubic-bezier(0.22, 1, 0.36, 1)",
    preview: {
      canvasBg: "#E6F4FA",
      elevatedBg: "rgba(255, 255, 255, 0.45)",
      surfaceBg: "rgba(255, 255, 255, 0.62)",
      borderColor: "rgba(255, 255, 255, 0.85)",
      borderWidth: 1,
      textPrimary: "#0F172A",
      textMuted: "#475569",
      accent: "#0EA5E9",
      accent2: "#6366F1",
      radiusPx: 16,
      shadowCss: "0 12px 26px -10px rgba(14, 165, 233, 0.32)",
      gradientCss:
        "linear-gradient(135deg, rgba(14, 165, 233, 0.22), rgba(99, 102, 241, 0.18))",
      badgeLabel: "Frost",
      isDarkDefault: false,
    },
  },
  {
    id: "material-expressive",
    name: "Material 3 Expressive",
    banglaSample: "ম্যাটেরিয়াল",
    tagline: "Tonal plum-terracotta containers, pill surfaces & bold 20px curves",
    category: "Editorial & Expressive",
    defaultColorMode: "system",
    defaultAccent: "#9A4D6D",
    secondaryAccent: "#C85A32",
    defaultRadius: 20,
    defaultBlur: 6,
    defaultShadowIntensity: 45,
    fontUi: '"Google Sans", "Segoe UI", system-ui, sans-serif',
    fontMono: '"Roboto Mono", "Cascadia Code", monospace',
    surfaceVariant: "tonal-pill",
    motionCurve: "cubic-bezier(0.2, 0, 0, 1)",
    preview: {
      canvasBg: "#FDF6F8",
      elevatedBg: "#F4E5EB",
      surfaceBg: "#F9EFF3",
      borderColor: "rgba(154, 77, 109, 0.24)",
      borderWidth: 1,
      textPrimary: "#2B1620",
      textMuted: "#6F4E5C",
      accent: "#9A4D6D",
      accent2: "#C85A32",
      radiusPx: 20,
      shadowCss: "0 6px 18px -6px rgba(154, 77, 109, 0.25)",
      gradientCss:
        "linear-gradient(135deg, rgba(154, 77, 109, 0.14), rgba(200, 90, 50, 0.12))",
      badgeLabel: "M3",
      isDarkDefault: false,
    },
  },
  {
    id: "minimalist-swiss",
    name: "Minimalist / Swiss",
    banglaSample: "সুইস",
    tagline: "Stark editorial paper, sharp grid rules & International Crimson",
    category: "Editorial & Expressive",
    defaultColorMode: "light",
    defaultAccent: "#DC2626",
    secondaryAccent: "#111111",
    defaultRadius: 2,
    defaultBlur: 0,
    defaultShadowIntensity: 0,
    fontUi: '"Helvetica Neue", "Inter", "Segoe UI", Arial, sans-serif',
    fontMono: '"IBM Plex Mono", Consolas, monospace',
    surfaceVariant: "swiss-grid",
    motionCurve: "cubic-bezier(0.4, 0, 0.2, 1)",
    preview: {
      canvasBg: "#FFFFFF",
      elevatedBg: "#F5F5F5",
      surfaceBg: "#FFFFFF",
      borderColor: "#111111",
      borderWidth: 1,
      textPrimary: "#111111",
      textMuted: "#525252",
      accent: "#DC2626",
      accent2: "#111111",
      radiusPx: 2,
      shadowCss: "none",
      gradientCss: "none",
      badgeLabel: "Swiss",
      isDarkDefault: false,
    },
  },
  {
    id: "aurora-gradient",
    name: "Aurora / Gradient",
    banglaSample: "অরোরা",
    tagline: "Emerald-to-violet northern lights glow & luminous twilight edges",
    category: "Glass & Modern",
    defaultColorMode: "dark",
    defaultAccent: "#10B981",
    secondaryAccent: "#8B5CF6",
    defaultRadius: 16,
    defaultBlur: 18,
    defaultShadowIntensity: 65,
    fontUi: '"Segoe UI Variable", "Inter", system-ui, sans-serif',
    fontMono: '"JetBrains Mono", "Cascadia Code", monospace',
    surfaceVariant: "aurora",
    motionCurve: "cubic-bezier(0.22, 1, 0.36, 1)",
    preview: {
      canvasBg: "#090D1A",
      elevatedBg: "#11182C",
      surfaceBg: "rgba(17, 24, 44, 0.86)",
      borderColor: "rgba(16, 185, 129, 0.38)",
      borderWidth: 1,
      textPrimary: "#ECFDF5",
      textMuted: "#94A3B8",
      accent: "#10B981",
      accent2: "#8B5CF6",
      radiusPx: 16,
      shadowCss: "0 12px 28px -10px rgba(16, 185, 129, 0.32)",
      gradientCss:
        "linear-gradient(135deg, rgba(16, 185, 129, 0.25), rgba(139, 92, 246, 0.25))",
      badgeLabel: "Aurora",
      isDarkDefault: true,
    },
  },
  {
    id: "neumorphism",
    name: "Neumorphism",
    banglaSample: "মৃৎ",
    tagline: "Soft extruded clay surfaces with dual light & dark outer shadows",
    category: "Editorial & Expressive",
    defaultColorMode: "system",
    defaultAccent: "#4F46E5",
    secondaryAccent: "#06B6D4",
    defaultRadius: 16,
    defaultBlur: 0,
    defaultShadowIntensity: 70,
    fontUi: '"Nunito Sans", "Segoe UI", system-ui, sans-serif',
    fontMono: '"Cascadia Code", monospace',
    surfaceVariant: "clay",
    motionCurve: "cubic-bezier(0.25, 0.8, 0.25, 1)",
    preview: {
      canvasBg: "#E8ECEF",
      elevatedBg: "#E8ECEF",
      surfaceBg: "#E8ECEF",
      borderColor: "rgba(255, 255, 255, 0.65)",
      borderWidth: 1,
      textPrimary: "#1E293B",
      textMuted: "#64748B",
      accent: "#4F46E5",
      accent2: "#06B6D4",
      radiusPx: 16,
      shadowCss:
        "6px 6px 12px rgba(163, 177, 198, 0.55), -6px -6px 12px rgba(255, 255, 255, 0.9)",
      gradientCss: "none",
      badgeLabel: "Clay",
      isDarkDefault: false,
    },
  },
  {
    id: "cyberpunk",
    name: "Cyberpunk",
    banglaSample: "সাইবার",
    tagline: "Obsidian void, neon cyan & electric magenta HUD borders",
    category: "Retro & Avant-Garde",
    defaultColorMode: "dark",
    defaultAccent: "#00F0FF",
    secondaryAccent: "#FF2A85",
    defaultRadius: 4,
    defaultBlur: 8,
    defaultShadowIntensity: 80,
    fontUi: '"Rajdhani", "Segoe UI", system-ui, sans-serif',
    fontMono: '"Cascadia Code", "JetBrains Mono", Consolas, monospace',
    surfaceVariant: "cyber-hud",
    motionCurve: "cubic-bezier(0.16, 1, 0.3, 1)",
    preview: {
      canvasBg: "#07080F",
      elevatedBg: "#0F1222",
      surfaceBg: "#0D101D",
      borderColor: "#00F0FF",
      borderWidth: 2,
      textPrimary: "#E2F8FF",
      textMuted: "#7DD3FC",
      accent: "#00F0FF",
      accent2: "#FF2A85",
      radiusPx: 4,
      shadowCss: "0 0 18px -4px rgba(0, 240, 255, 0.45)",
      gradientCss:
        "linear-gradient(135deg, rgba(0, 240, 255, 0.14), rgba(255, 42, 133, 0.14))",
      badgeLabel: "HUD",
      isDarkDefault: true,
    },
  },
  {
    id: "macos-inspired",
    name: "macOS-inspired",
    banglaSample: "ম্যাক",
    tagline: "Cool neutral frosted vibrancy, System Blue & squircle strokes",
    category: "OS Native",
    defaultColorMode: "system",
    defaultAccent: "#007AFF",
    secondaryAccent: "#5856D6",
    defaultRadius: 11,
    defaultBlur: 20,
    defaultShadowIntensity: 40,
    fontUi: '-apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", sans-serif',
    fontMono: '"SF Mono", "JetBrains Mono", Consolas, monospace',
    surfaceVariant: "squircle-vibrancy",
    motionCurve: "cubic-bezier(0.25, 0.1, 0.25, 1)",
    preview: {
      canvasBg: "#F5F5F7",
      elevatedBg: "#ECECEE",
      surfaceBg: "rgba(255, 255, 255, 0.80)",
      borderColor: "rgba(0, 0, 0, 0.10)",
      borderWidth: 1,
      textPrimary: "#1D1D1F",
      textMuted: "#6E6E73",
      accent: "#007AFF",
      accent2: "#5856D6",
      radiusPx: 11,
      shadowCss: "0 8px 22px -8px rgba(0, 0, 0, 0.16)",
      gradientCss: "none",
      badgeLabel: "Apple",
      isDarkDefault: false,
    },
  },
  {
    id: "windows-11-light",
    name: "Windows 11 Light",
    banglaSample: "উইন্ডোজ",
    tagline: "Clean #F3F3F3 Mica-alt backdrop with crisp #FFFFFF cards",
    category: "OS Native",
    defaultColorMode: "light",
    defaultAccent: "#005FB8",
    secondaryAccent: "#0078D4",
    defaultRadius: 8,
    defaultBlur: 12,
    defaultShadowIntensity: 30,
    fontUi: '"Segoe UI Variable", "Segoe UI", system-ui, sans-serif',
    fontMono: '"Cascadia Code", Consolas, monospace',
    surfaceVariant: "win11-light",
    motionCurve: "cubic-bezier(0.16, 1, 0.3, 1)",
    preview: {
      canvasBg: "#F3F3F3",
      elevatedBg: "#F9F9F9",
      surfaceBg: "#FFFFFF",
      borderColor: "#E5E5E5",
      borderWidth: 1,
      textPrimary: "#1B1B1B",
      textMuted: "#5F5F5F",
      accent: "#005FB8",
      accent2: "#0078D4",
      radiusPx: 8,
      shadowCss: "0 4px 12px -4px rgba(0, 0, 0, 0.08)",
      gradientCss: "none",
      badgeLabel: "Win11",
      isDarkDefault: false,
    },
  },
  {
    id: "windows-11-dark",
    name: "Windows 11 Dark",
    banglaSample: "রাত্রি",
    tagline: "Deep #202020 / #2C2C2C elevated Win11 cards & #60CDFF accent",
    category: "OS Native",
    defaultColorMode: "dark",
    defaultAccent: "#60CDFF",
    secondaryAccent: "#0078D4",
    defaultRadius: 8,
    defaultBlur: 12,
    defaultShadowIntensity: 55,
    fontUi: '"Segoe UI Variable", "Segoe UI", system-ui, sans-serif',
    fontMono: '"Cascadia Code", Consolas, monospace',
    surfaceVariant: "win11-dark",
    motionCurve: "cubic-bezier(0.16, 1, 0.3, 1)",
    preview: {
      canvasBg: "#202020",
      elevatedBg: "#272727",
      surfaceBg: "#2C2C2C",
      borderColor: "rgba(255, 255, 255, 0.09)",
      borderWidth: 1,
      textPrimary: "#FFFFFF",
      textMuted: "#A6A6A6",
      accent: "#60CDFF",
      accent2: "#0078D4",
      radiusPx: 8,
      shadowCss: "0 10px 24px -8px rgba(0, 0, 0, 0.52)",
      gradientCss: "none",
      badgeLabel: "Win11",
      isDarkDefault: true,
    },
  },
  {
    id: "brutalist",
    name: "Brutalist",
    banglaSample: "ব্রুটাল",
    tagline: "Raw bone paper, thick 2px ink borders, 0px corners & 4px hard offset",
    category: "Retro & Avant-Garde",
    defaultColorMode: "light",
    defaultAccent: "#FF3B00",
    secondaryAccent: "#000000",
    defaultRadius: 0,
    defaultBlur: 0,
    defaultShadowIntensity: 100,
    fontUi: '"Space Grotesk", "Arial Black", "Segoe UI", sans-serif',
    fontMono: '"Space Mono", "Cascadia Code", Consolas, monospace',
    surfaceVariant: "brutal-slab",
    motionCurve: "linear",
    preview: {
      canvasBg: "#F5F2EB",
      elevatedBg: "#EAE5D9",
      surfaceBg: "#FFFFFF",
      borderColor: "#000000",
      borderWidth: 2,
      textPrimary: "#000000",
      textMuted: "#333333",
      accent: "#FF3B00",
      accent2: "#000000",
      radiusPx: 0,
      shadowCss: "4px 4px 0px #000000",
      gradientCss: "none",
      badgeLabel: "RAW",
      isDarkDefault: false,
    },
  },
  {
    id: "retro-pixel",
    name: "Retro Pixel",
    banglaSample: "পিক্সেল",
    tagline: "Classic 16-bit beveled desktop & CRT phosphor stepped shadows",
    category: "Retro & Avant-Garde",
    defaultColorMode: "system",
    defaultAccent: "#00A86B",
    secondaryAccent: "#F59E0B",
    defaultRadius: 0,
    defaultBlur: 0,
    defaultShadowIntensity: 90,
    fontUi: '"Cascadia Mono", "Consolas", "Segoe UI", monospace',
    fontMono: '"Cascadia Mono", Consolas, monospace',
    surfaceVariant: "pixel-bevel",
    motionCurve: "steps(4, end)",
    preview: {
      canvasBg: "#C0C0C0",
      elevatedBg: "#D4D4D4",
      surfaceBg: "#DFDFDF",
      borderColor: "#262626",
      borderWidth: 2,
      textPrimary: "#111111",
      textMuted: "#404040",
      accent: "#00A86B",
      accent2: "#F59E0B",
      radiusPx: 0,
      shadowCss: "3px 3px 0px #1A1C2C",
      gradientCss: "none",
      badgeLabel: "16-BIT",
      isDarkDefault: false,
    },
  },
];

const registeredThemes: ThemeDefinition[] = [...BUILTIN_THEMES];

/**
 * Snapshot of all registered themes (13 built-ins plus any declaratively registered themes).
 */
export const THEME_REGISTRY: readonly ThemeDefinition[] = registeredThemes;

/**
 * Registers a new theme or updates an existing custom theme declaratively
 * without modifying any UI component code.
 */
export function registerTheme(definition: ThemeDefinition): ThemeDefinition {
  const normalizedId = definition.id.trim().toLowerCase();
  const entry: ThemeDefinition = {
    ...definition,
    id: normalizedId,
  };
  const idx = registeredThemes.findIndex((t) => t.id === normalizedId);
  if (idx >= 0) {
    registeredThemes[idx] = entry;
  } else {
    registeredThemes.push(entry);
  }
  return entry;
}

/**
 * Returns a fresh array of all currently registered theme definitions.
 */
export function getRegisteredThemes(): ThemeDefinition[] {
  return [...registeredThemes];
}

/**
 * Resolves a theme definition by ID, falling back cleanly to ARUN Sunrise Glass (`liquid-glass`).
 */
export function getThemeDefinition(themeId?: string | null): ThemeDefinition {
  const normalized = themeId?.trim().toLowerCase();
  if (normalized) {
    const found = registeredThemes.find((t) => t.id === normalized);
    if (found) return found;
  }
  return registeredThemes[0];
}

/**
 * Returns the human-readable display name for a theme ID.
 */
export function getThemeDisplayName(themeId?: string | null): string {
  return getThemeDefinition(themeId).name;
}
