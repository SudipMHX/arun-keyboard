import type {
  KeyCode,
  KeySlot,
  LayoutDefinition,
  LayoutSummary,
} from "../types/arun";

export interface PhysicalKeySpec {
  code: KeyCode;
  label: string;
  shiftLabel?: string;
  width?: number;
}

/**
 * Standard 47-key QWERTY main matrix matching `arun_layouts::KeyCode`.
 */
export const KEYBOARD_ROWS: readonly (readonly PhysicalKeySpec[])[] = [
  [
    { code: "Oem3", label: "`", shiftLabel: "~" },
    { code: "Digit1", label: "1", shiftLabel: "!" },
    { code: "Digit2", label: "2", shiftLabel: "@" },
    { code: "Digit3", label: "3", shiftLabel: "#" },
    { code: "Digit4", label: "4", shiftLabel: "$" },
    { code: "Digit5", label: "5", shiftLabel: "%" },
    { code: "Digit6", label: "6", shiftLabel: "^" },
    { code: "Digit7", label: "7", shiftLabel: "&" },
    { code: "Digit8", label: "8", shiftLabel: "*" },
    { code: "Digit9", label: "9", shiftLabel: "(" },
    { code: "Digit0", label: "0", shiftLabel: ")" },
    { code: "Minus", label: "-", shiftLabel: "_" },
    { code: "Plus", label: "=", shiftLabel: "+" },
  ],
  [
    { code: "Q", label: "Q" },
    { code: "W", label: "W" },
    { code: "E", label: "E" },
    { code: "R", label: "R" },
    { code: "T", label: "T" },
    { code: "Y", label: "Y" },
    { code: "U", label: "U" },
    { code: "I", label: "I" },
    { code: "O", label: "O" },
    { code: "P", label: "P" },
    { code: "Oem4", label: "[", shiftLabel: "{" },
    { code: "Oem6", label: "]", shiftLabel: "}" },
    { code: "Oem5", label: "\\", shiftLabel: "|" },
  ],
  [
    { code: "A", label: "A" },
    { code: "S", label: "S" },
    { code: "D", label: "D" },
    { code: "F", label: "F" },
    { code: "G", label: "G" },
    { code: "H", label: "H" },
    { code: "J", label: "J" },
    { code: "K", label: "K" },
    { code: "L", label: "L" },
    { code: "Oem1", label: ";", shiftLabel: ":" },
    { code: "Oem7", label: "'", shiftLabel: '"' },
  ],
  [
    { code: "Z", label: "Z" },
    { code: "X", label: "X" },
    { code: "C", label: "C" },
    { code: "V", label: "V" },
    { code: "B", label: "B" },
    { code: "N", label: "N" },
    { code: "M", label: "M" },
    { code: "Comma", label: ",", shiftLabel: "<" },
    { code: "Period", label: ".", shiftLabel: ">" },
    { code: "Oem2", label: "/", shiftLabel: "?" },
  ],
];

export const NUMPAD_KEYS: readonly { code: KeyCode; label: string }[] = [
  { code: "Num7", label: "Num 7" },
  { code: "Num8", label: "Num 8" },
  { code: "Num9", label: "Num 9" },
  { code: "NumDivide", label: "Num /" },
  { code: "Num4", label: "Num 4" },
  { code: "Num5", label: "Num 5" },
  { code: "Num6", label: "Num 6" },
  { code: "NumMultiply", label: "Num *" },
  { code: "Num1", label: "Num 1" },
  { code: "Num2", label: "Num 2" },
  { code: "Num3", label: "Num 3" },
  { code: "NumSubtract", label: "Num -" },
  { code: "Num0", label: "Num 0" },
  { code: "NumDecimal", label: "Num ." },
  { code: "NumAdd", label: "Num +" },
];

export const BANGA_KARS: readonly { char: string; label: string }[] = [
  { char: "া", label: "া (আ-কার)" },
  { char: "ি", label: "ি (ই-কার)" },
  { char: "ী", label: "ী (ঈ-কার)" },
  { char: "ু", label: "ু (উ-কার)" },
  { char: "ূ", label: "ূ (ঊ-কার)" },
  { char: "ৃ", label: "ৃ (ঋ-কার)" },
  { char: "ে", label: "ে (এ-কার)" },
  { char: "ৈ", label: "ৈ (ঐ-কার)" },
  { char: "ো", label: "ো (ও-কার)" },
  { char: "ৌ", label: "ৌ (ঔ-কার)" },
];

export const BANGLA_FALAS_AND_MARKS: readonly {
  char: string;
  label: string;
}[] = [
  { char: "্য", label: "জ-ফলা" },
  { char: "্র", label: "র-ফলা" },
  { char: "্ব", label: "ব-ফলা" },
  { char: "্ম", label: "ম-ফলা" },
  { char: "্ল", label: "ল-ফলা" },
  { char: "র্", label: "রেফ" },
  { char: "্", label: "হসন্ত" },
  { char: "ং", label: "অনুস্বার" },
  { char: "ঃ", label: "বিসর্গ" },
  { char: "ঁ", label: "চন্দ্রবিন্দু" },
  { char: "ৎ", label: "খণ্ড ত" },
  { char: "৳", label: "টাকা" },
  { char: "।", label: "দাঁড়ি" },
];

function slot(
  normal: string | null,
  shift: string | null = null,
  alt_gr: string | null = null,
  shift_alt_gr: string | null = null,
): KeySlot {
  return { normal, shift, alt_gr, shift_alt_gr };
}

/**
 * Resolves the mapped output string for a given modifier combination.
 */
export function resolveKeySlotOutput(
  keySlot: KeySlot | undefined,
  shift: boolean,
  altGr: boolean,
): string | null {
  if (!keySlot) return null;
  let value: string | null = null;
  if (!shift && !altGr) value = keySlot.normal;
  else if (shift && !altGr) value = keySlot.shift;
  else if (!shift && altGr) value = keySlot.alt_gr;
  else value = keySlot.shift_alt_gr;
  return value && value.length > 0 ? value : null;
}

/**
 * Interactive Avro Phonetic reference map for OSK and Layout Preview when `avrophonetic` is active.
 */
export const AVRO_PHONETIC_REFERENCE_KEYS: Partial<Record<KeyCode, KeySlot>> = {
  Oem3: slot("`", "~"),
  Digit1: slot("১", "!"),
  Digit2: slot("২", "@"),
  Digit3: slot("৩", "#"),
  Digit4: slot("৪", "৳"),
  Digit5: slot("৫", "%"),
  Digit6: slot("৬", "^"),
  Digit7: slot("৭", "&"),
  Digit8: slot("৮", "*"),
  Digit9: slot("৯", "("),
  Digit0: slot("০", ")"),
  Minus: slot("-", "_"),
  Plus: slot("=", "+"),
  Q: slot("ক", "ক"),
  W: slot("ও", "ও"),
  E: slot("ে", "এ"),
  R: slot("র", "ড়"),
  T: slot("ত", "ট"),
  Y: slot("য়", "য"),
  U: slot("ু", "উ"),
  I: slot("ি", "ই"),
  O: slot("ো", "ও"),
  P: slot("প", "ফ"),
  Oem4: slot("[", "{"),
  Oem6: slot("]", "}"),
  Oem5: slot("\\", "|"),
  A: slot("া", "আ"),
  S: slot("স", "শ"),
  D: slot("দ", "ড"),
  F: slot("ফ", "ফ"),
  G: slot("গ", "ঘ"),
  H: slot("হ", "ঃ"),
  J: slot("জ", "ঝ"),
  K: slot("ক", "খ"),
  L: slot("ল", "ল"),
  Oem1: slot(";", ":"),
  Oem7: slot("'", '"'),
  Z: slot("য", "জ"),
  X: slot("ক্স", "ক্স"),
  C: slot("চ", "ছ"),
  V: slot("ভ", "ভ"),
  B: slot("ব", "ভ"),
  N: slot("ন", "ণ"),
  M: slot("ম", "ম"),
  Comma: slot(",", "<"),
  Period: slot("।", ">"),
  Oem2: slot("/", "?"),
};

const PROBHAT_PREVIEW_KEYS: Partial<Record<KeyCode, KeySlot>> = {
  Oem3: slot("‍", "~"),
  Digit1: slot("১", "!", "৴"),
  Digit2: slot("২", "@", "৵"),
  Digit3: slot("৩", "#", "৶"),
  Digit4: slot("৪", "৳", "৷", "৲"),
  Digit5: slot("৫", "%", "৸"),
  Digit6: slot("৬", "^", "৹"),
  Digit7: slot("৭", "ঞ"),
  Digit8: slot("৮", "ৎ"),
  Digit9: slot("৯", "("),
  Digit0: slot("০", ")"),
  Minus: slot("-", "_"),
  Plus: slot("=", "+"),
  Q: slot("দ", "ধ"),
  W: slot("ূ", "ঊ"),
  E: slot("ী", "ঈ"),
  R: slot("র", "ড়"),
  T: slot("ট", "ঠ"),
  Y: slot("এ", "ঐ"),
  U: slot("ু", "উ"),
  I: slot("ি", "ই"),
  O: slot("ও", "ঔ"),
  P: slot("প", "ফ"),
  Oem4: slot("ে", "ৈ"),
  Oem6: slot("ো", "ৌ"),
  Oem5: slot("‌", "॥"),
  A: slot("া", "অ", "ঌ", "ৠ"),
  S: slot("স", "শ"),
  D: slot("ড", "ঢ"),
  F: slot("ত", "থ"),
  G: slot("গ", "ঘ"),
  H: slot("হ", "ঃ"),
  J: slot("জ", "ঝ"),
  K: slot("ক", "খ"),
  L: slot("ল", "ং"),
  Oem1: slot(";", ":"),
  Oem7: slot("'", '"'),
  Z: slot("য়", "য"),
  X: slot("ষ", "ঢ়"),
  C: slot("চ", "ছ"),
  V: slot("আ", "ঋ"),
  B: slot("ব", "ভ"),
  N: slot("ন", "ণ"),
  M: slot("ম", "ঙ"),
  Comma: slot(",", "ৃ"),
  Period: slot("।", "ঁ"),
  Oem2: slot("্", "?"),
  Num0: slot("০"),
  Num1: slot("১"),
  Num2: slot("২"),
  Num3: slot("৩"),
  Num4: slot("৪"),
  Num5: slot("৫"),
  Num6: slot("৬"),
  Num7: slot("৭"),
  Num8: slot("৮"),
  Num9: slot("৯"),
};

const NATIONAL_PREVIEW_KEYS: Partial<Record<KeyCode, KeySlot>> = {
  Digit1: slot("১", "!"),
  Digit2: slot("২", "@"),
  Digit3: slot("৩", "#"),
  Digit4: slot("৪", "৳"),
  Digit5: slot("৫", "%"),
  Digit6: slot("৬", "^"),
  Digit7: slot("৭", "ং"),
  Digit8: slot("৮", "*"),
  Digit9: slot("৯", "("),
  Digit0: slot("০", ")"),
  Q: slot("ঙ", "ং"),
  W: slot("য", "য়"),
  E: slot("ড", "ঢ"),
  R: slot("প", "ফ"),
  T: slot("ট", "ঠ"),
  Y: slot("চ", "ছ"),
  U: slot("জ", "ঝ"),
  I: slot("হ", "ঞ"),
  O: slot("গ", "ঘ"),
  P: slot("ড়", "ঢ়"),
  A: slot("ৃ", "র্"),
  S: slot("ু", "ূ"),
  D: slot("ি", "ী"),
  F: slot("া", "অ"),
  G: slot("্", "।"),
  H: slot("ব", "ভ"),
  J: slot("ক", "খ"),
  K: slot("ত", "থ"),
  L: slot("দ", "ধ"),
  Z: slot("্র", "্য"),
  X: slot("ও", "ৌ"),
  C: slot("ে", "ৈ"),
  V: slot("র", "ল"),
  B: slot("ন", "ণ"),
  N: slot("স", "ষ"),
  M: slot("ম", "শ"),
};

export const PREVIEW_BUILTIN_LAYOUTS: LayoutSummary[] = [
  {
    id: "avrophonetic",
    name: "Avro Phonetic",
    version: "1.0",
    developer: "ARUN / OmicronLab",
    comment: "English-to-Bangla phonetic transliteration",
    is_builtin: true,
    is_phonetic: true,
  },
  {
    id: "probhat",
    name: "Probhat",
    version: "1.0",
    developer: "Shabab Mustafa",
    comment: "One of the popular fixed Bangla keyboard layouts.",
    is_builtin: true,
    is_phonetic: false,
  },
  {
    id: "national",
    name: "National (Jatiya)",
    version: "1.0",
    developer: "Bangladesh Computer Council",
    comment: "Official Bangladesh national Bangla keyboard layout.",
    is_builtin: true,
    is_phonetic: false,
  },
  {
    id: "munir_optima",
    name: "Munir Optima",
    version: "1.0",
    developer: "Munir Chowdhury / OmicronLab",
    comment: "Classic Bangla typewriter-inspired layout.",
    is_builtin: true,
    is_phonetic: false,
  },
  {
    id: "avro_easy",
    name: "Avro Easy",
    version: "1.0",
    developer: "OmicronLab",
    comment: "Easy-to-learn fixed phonetic-inspired Bangla layout.",
    is_builtin: true,
    is_phonetic: false,
  },
  {
    id: "bornona",
    name: "Bornona",
    version: "1.0",
    developer: "OmicronLab",
    comment: "Simplified Bangla keyboard layout for fast adoption.",
    is_builtin: true,
    is_phonetic: false,
  },
];

export function getPreviewLayoutDefinition(
  layoutId: string,
): LayoutDefinition | null {
  const normalized = layoutId.trim().toLowerCase();
  const summary = PREVIEW_BUILTIN_LAYOUTS.find((l) => l.id === normalized);
  if (!summary) return null;

  let keys: Partial<Record<KeyCode, KeySlot>> = {};
  if (normalized === "avrophonetic") keys = AVRO_PHONETIC_REFERENCE_KEYS;
  else if (normalized === "probhat") keys = PROBHAT_PREVIEW_KEYS;
  else if (normalized === "national") keys = NATIONAL_PREVIEW_KEYS;
  else keys = PROBHAT_PREVIEW_KEYS;

  return {
    id: summary.id,
    metadata: {
      name: summary.name,
      version: summary.version,
      developer: summary.developer,
      comment: summary.comment,
      avro_version: 5,
    },
    keys,
  };
}

const XML_STEM_TO_KEYCODE: Record<string, KeyCode> = {
  Key_OEM3: "Oem3",
  Key_1: "Digit1",
  Key_2: "Digit2",
  Key_3: "Digit3",
  Key_4: "Digit4",
  Key_5: "Digit5",
  Key_6: "Digit6",
  Key_7: "Digit7",
  Key_8: "Digit8",
  Key_9: "Digit9",
  Key_0: "Digit0",
  Key_MINUS: "Minus",
  Key_PLUS: "Plus",
  Key_Q: "Q",
  Key_W: "W",
  Key_E: "E",
  Key_R: "R",
  Key_T: "T",
  Key_Y: "Y",
  Key_U: "U",
  Key_I: "I",
  Key_O: "O",
  Key_P: "P",
  Key_OEM4: "Oem4",
  Key_OEM6: "Oem6",
  Key_OEM5: "Oem5",
  Key_A: "A",
  Key_S: "S",
  Key_D: "D",
  Key_F: "F",
  Key_G: "G",
  Key_H: "H",
  Key_J: "J",
  Key_K: "K",
  Key_L: "L",
  Key_OEM1: "Oem1",
  Key_OEM7: "Oem7",
  Key_Z: "Z",
  Key_X: "X",
  Key_C: "C",
  Key_V: "V",
  Key_B: "B",
  Key_N: "N",
  Key_M: "M",
  Key_COMMA: "Comma",
  Key_PERIOD: "Period",
  Key_OEM2: "Oem2",
};

/**
 * Lightweight browser-preview `.avrolayout` XML parser used when Tauri is absent.
 * Real desktop imports always validate and persist via Rust `import_avrolayout_xml`.
 */
export function parseAvroLayoutXmlPreview(
  fileName: string,
  xmlContent: string,
): LayoutDefinition {
  const cleanId = fileName
    .trim()
    .toLowerCase()
    .replace(/\.(avrolayout|xml)$/i, "")
    .replace(/[^a-z0-9_-]+/g, "_")
    .replace(/^[_-]+|[_-]+$/g, "");

  if (!cleanId) {
    throw new Error("Layout file name must contain ASCII letters or digits.");
  }
  if (/<!DOCTYPE|<!ENTITY/i.test(xmlContent)) {
    throw new Error("XML DOCTYPE/ENTITY declarations are rejected for security.");
  }

  const doc = new DOMParser().parseFromString(xmlContent, "application/xml");
  const parseError = doc.querySelector("parsererror");
  if (parseError || !doc.querySelector("Layout")) {
    throw new Error("Invalid .avrolayout XML: missing <Layout> root element.");
  }

  const readTag = (tag: string) =>
    doc.querySelector(tag)?.textContent?.trim() ?? "";

  const keys: Partial<Record<KeyCode, KeySlot>> = {};
  const keyData = doc.querySelector("KeyData");
  if (keyData) {
    for (const child of Array.from(keyData.children)) {
      const tag = child.tagName;
      const val = child.textContent ?? "";
      if (tag in XML_STEM_TO_KEYCODE) continue;
      let stem = "";
      let slotField: keyof KeySlot | null = null;
      if (tag.endsWith("_ShiftAltGr")) {
        stem = tag.slice(0, -"_ShiftAltGr".length);
        slotField = "shift_alt_gr";
      } else if (tag.endsWith("_AltGr")) {
        stem = tag.slice(0, -"_AltGr".length);
        slotField = "alt_gr";
      } else if (tag.endsWith("_Shift")) {
        stem = tag.slice(0, -"_Shift".length);
        slotField = "shift";
      } else if (tag.endsWith("_Normal")) {
        stem = tag.slice(0, -"_Normal".length);
        slotField = "normal";
      }
      const keyCode = XML_STEM_TO_KEYCODE[stem];
      if (keyCode && slotField) {
        if (!keys[keyCode]) {
          keys[keyCode] = {
            normal: null,
            shift: null,
            alt_gr: null,
            shift_alt_gr: null,
          };
        }
        keys[keyCode]![slotField] = val.length > 0 ? val : null;
      }
    }
  }

  return {
    id: cleanId,
    metadata: {
      name: readTag("LayoutName") || cleanId,
      version: readTag("LayoutVersion") || "1.0",
      developer: readTag("DeveloperName") || "Custom Author",
      comment: readTag("DeveloperComment"),
      avro_version: Number(readTag("AvroKeyboardVersion")) || 5,
    },
    keys,
  };
}
