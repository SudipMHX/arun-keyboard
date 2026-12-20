import { useEffect, useState, type ChangeEvent, type FormEvent } from "react";
import { Check, FileUp, Keyboard, Layers } from "lucide-react";
import {
  AVRO_PHONETIC_REFERENCE_KEYS,
  KEYBOARD_ROWS,
  PREVIEW_BUILTIN_LAYOUTS,
  resolveKeySlotOutput,
} from "../lib/keyboardLayout";
import {
  getLayoutDefinition,
  importAvrolayoutXml,
  listLayouts,
} from "../lib/tauri";
import {
  type ArunConfig,
  type InputMethodMode,
  keyToInputMode,
  type LayoutDefinition,
  type LayoutSummary,
} from "../types/arun";
import { SettingsSwitchRow } from "./SettingsSwitchRow";

interface LayoutsSettingsViewProps {
  config: ArunConfig;
  isSaving: boolean;
  onUpdateConfig: (nextConfig: ArunConfig, actionLabel: string) => void;
  onChangeInputMode: (mode: InputMethodMode) => void;
  onLayoutsChanged?: (nextLayouts: LayoutSummary[]) => void;
}

type KeyLayer = "normal" | "shift" | "alt_gr" | "shift_alt_gr";

const LAYER_OPTIONS: { value: KeyLayer; label: string }[] = [
  { value: "normal", label: "Normal" },
  { value: "shift", label: "Shift" },
  { value: "alt_gr", label: "AltGr" },
  { value: "shift_alt_gr", label: "Shift + AltGr" },
];

export function LayoutsSettingsView({
  config,
  isSaving,
  onUpdateConfig,
  onChangeInputMode,
  onLayoutsChanged,
}: LayoutsSettingsViewProps) {
  const [layouts, setLayouts] = useState<LayoutSummary[]>(
    PREVIEW_BUILTIN_LAYOUTS,
  );
  const [inspectedLayoutId, setInspectedLayoutId] = useState(
    config.layouts.active_layout_id || "avrophonetic",
  );
  const [layoutDef, setLayoutDef] = useState<LayoutDefinition | null>(null);
  const [activeLayer, setActiveLayer] = useState<KeyLayer>("normal");
  const [xmlFileName, setXmlFileName] = useState("custom_layout.avrolayout");
  const [xmlContent, setXmlContent] = useState("");
  const [importStatus, setImportStatus] = useState<{
    kind: "success" | "error";
    message: string;
  } | null>(null);

  useEffect(() => {
    let active = true;
    async function load() {
      try {
        const list = await listLayouts();
        if (active && list.length > 0) {
          setLayouts(list);
        }
      } catch {
        // Keep preview built-ins if IPC unavailable
      }
    }
    void load();
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    setInspectedLayoutId(config.layouts.active_layout_id || "avrophonetic");
  }, [config.layouts.active_layout_id]);

  useEffect(() => {
    let active = true;
    async function loadDef() {
      try {
        const def = await getLayoutDefinition(inspectedLayoutId);
        if (active) setLayoutDef(def);
      } catch {
        if (active) setLayoutDef(null);
      }
    }
    void loadDef();
    return () => {
      active = false;
    };
  }, [inspectedLayoutId]);

  async function processImport(fileName: string, content: string) {
    setImportStatus(null);
    try {
      const summary = await importAvrolayoutXml(fileName, content);
      const updatedList = await listLayouts();
      setLayouts(updatedList);
      onLayoutsChanged?.(updatedList);
      setInspectedLayoutId(summary.id);
      setXmlContent("");
      setImportStatus({
        kind: "success",
        message: `Imported layout "${summary.name}" (${summary.id}).`,
      });
    } catch (error) {
      setImportStatus({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to import .avrolayout XML.",
      });
    }
  }

  async function handleFileUpload(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (!file) return;
    const text = await file.text();
    setXmlFileName(file.name);
    await processImport(file.name, text);
    event.target.value = "";
  }

  async function handlePasteImport(event: FormEvent) {
    event.preventDefault();
    if (!xmlContent.trim()) {
      setImportStatus({
        kind: "error",
        message: "Paste .avrolayout XML content or select a file first.",
      });
      return;
    }
    await processImport(xmlFileName, xmlContent);
  }

  function updateLayoutOptions(
    patch: Partial<ArunConfig["layouts"]>,
    label: string,
  ) {
    onUpdateConfig(
      {
        ...config,
        layouts: {
          ...config.layouts,
          ...patch,
        },
      },
      label,
    );
  }

  const shiftActive = activeLayer === "shift" || activeLayer === "shift_alt_gr";
  const altGrActive = activeLayer === "alt_gr" || activeLayer === "shift_alt_gr";
  const isPhonetic = inspectedLayoutId === "avrophonetic";
  const keyMap = isPhonetic
    ? AVRO_PHONETIC_REFERENCE_KEYS
    : layoutDef?.keys ?? {};

  return (
    <div data-testid="layouts-settings-view" className="flex flex-col gap-4">
      {/* Layout Gallery */}
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
            <Layers className="h-4 w-4" />
          </div>
          <div>
            <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
              Keyboard Layouts Gallery
            </h2>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Switch active Bangla input method or inspect keymaps across built-in & imported layouts
            </p>
          </div>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
          {layouts.map((layout) => {
            const isActive = config.layouts.active_layout_id === layout.id;
            const isInspected = inspectedLayoutId === layout.id;
            return (
              <div
                key={layout.id}
                data-testid={`layout-card-${layout.id}`}
                className={`flex flex-col justify-between rounded-xl border p-3.5 transition-colors ${
                  isActive
                    ? "border-[var(--arun-border-strong)] bg-[var(--arun-accent-soft)]"
                    : isInspected
                      ? "border-[var(--arun-border-strong)] bg-[var(--arun-bg-elevated)]"
                      : "border-[var(--arun-border)] bg-[var(--arun-bg-elevated)]"
                }`}
              >
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <h3 className="text-xs font-bold text-[var(--arun-text-primary)]">
                      {layout.name}
                    </h3>
                    <span className="rounded-full border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2 py-0.5 text-[10px] font-semibold text-[var(--arun-text-muted)]">
                      {layout.is_phonetic
                        ? "Phonetic"
                        : layout.is_builtin
                          ? "Built-in"
                          : "Custom"}
                    </span>
                  </div>
                  <p className="mt-1 line-clamp-2 text-[11px] text-[var(--arun-text-muted)]">
                    {layout.comment || `By ${layout.developer || "ARUN"}`}
                  </p>
                </div>

                <div className="mt-3 flex items-center gap-1.5">
                  <button
                    type="button"
                    disabled={isSaving || isActive}
                    onClick={() => {
                      setInspectedLayoutId(layout.id);
                      onChangeInputMode(keyToInputMode(layout.id));
                    }}
                    className={`inline-flex flex-1 items-center justify-center gap-1 rounded-lg px-2.5 py-1 text-[11px] font-semibold focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] disabled:opacity-75 ${
                      isActive
                        ? "arun-accent-pill"
                        : "border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
                    }`}
                  >
                    {isActive && <Check className="h-3 w-3" />}
                    {isActive ? "Active" : "Activate"}
                  </button>
                  <button
                    type="button"
                    onClick={() => setInspectedLayoutId(layout.id)}
                    className="rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2.5 py-1 text-[11px] font-semibold text-[var(--arun-text-secondary)] hover:bg-[var(--arun-bg-hover)] focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
                  >
                    Preview
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Interactive Keymap Preview */}
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <Keyboard className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Keymap Preview —{" "}
                {layoutDef?.metadata.name || inspectedLayoutId}
              </h3>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Switch modifier layers to inspect Normal, Shift, and AltGr Bangla outputs
              </p>
            </div>
          </div>

          <div
            role="radiogroup"
            aria-label="Keymap Preview Layer"
            className="inline-flex rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] p-0.5"
          >
            {LAYER_OPTIONS.map((layer) => {
              const selected = activeLayer === layer.value;
              return (
                <button
                  key={layer.value}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  onClick={() => setActiveLayer(layer.value)}
                  className={`rounded-lg px-2.5 py-1 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)] ${
                    selected
                      ? "arun-accent-pill"
                      : "text-[var(--arun-text-secondary)] hover:text-[var(--arun-text-primary)]"
                  }`}
                >
                  {layer.label}
                </button>
              );
            })}
          </div>
        </div>

        <div
          data-testid="layout-keymap-preview"
          className="mt-4 flex flex-col gap-1.5 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3"
        >
          {KEYBOARD_ROWS.map((row, rowIdx) => (
            <div key={rowIdx} className="flex justify-center gap-1">
              {row.map((keySpec) => {
                const output = resolveKeySlotOutput(
                  keyMap[keySpec.code],
                  shiftActive,
                  altGrActive,
                );
                return (
                  <div
                    key={keySpec.code}
                    className="relative flex h-10 min-w-[36px] flex-1 items-center justify-center rounded-lg border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-1"
                  >
                    <span className="font-mono-code absolute top-0.5 left-1 text-[9px] text-[var(--arun-text-muted)]">
                      {keySpec.label}
                    </span>
                    <span className="font-bangla mt-1.5 text-sm font-semibold text-[var(--arun-text-primary)]">
                      {output ?? "·"}
                    </span>
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      </section>

      {/* .avrolayout Importer & Fixed Layout Options */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <section className="arun-glass rounded-2xl p-5">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <FileUp className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Import .avrolayout XML
              </h3>
              <p className="text-xs text-[var(--arun-text-muted)]">
                Import custom Avro v5 layout XML files safely
              </p>
            </div>
          </div>

          <div className="mt-4 flex flex-col gap-3">
            <div>
              <label
                htmlFor="avrolayout-file-input"
                className="mb-1 block text-xs font-semibold text-[var(--arun-text-secondary)]"
              >
                Upload .avrolayout File
              </label>
              <input
                id="avrolayout-file-input"
                type="file"
                accept=".avrolayout,.xml"
                onChange={(e) => void handleFileUpload(e)}
                className="block w-full rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-xs text-[var(--arun-text-primary)] file:mr-3 file:rounded-lg file:border-0 file:bg-[var(--arun-accent-soft)] file:px-2.5 file:py-1 file:text-xs file:font-semibold file:text-[var(--arun-accent)]"
              />
            </div>

            <form
              onSubmit={(e) => void handlePasteImport(e)}
              className="flex flex-col gap-2"
            >
              <label
                htmlFor="avrolayout-filename"
                className="text-xs font-semibold text-[var(--arun-text-secondary)]"
              >
                Or Paste XML Payload
              </label>
              <input
                id="avrolayout-filename"
                type="text"
                value={xmlFileName}
                onChange={(e) => setXmlFileName(e.target.value)}
                placeholder="my_layout.avrolayout"
                className="font-mono-code rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-1.5 text-xs text-[var(--arun-text-primary)]"
              />
              <textarea
                aria-label="Paste .avrolayout XML content"
                rows={3}
                value={xmlContent}
                onChange={(e) => setXmlContent(e.target.value)}
                placeholder="<Layout><LayoutName>My Layout</LayoutName>...</Layout>"
                className="font-mono-code rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-3 py-2 text-xs text-[var(--arun-text-primary)]"
              />
              <button
                type="submit"
                className="arun-accent-pill self-start rounded-xl px-4 py-1.5 text-xs font-semibold focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
              >
                Import Layout XML
              </button>
            </form>

            {importStatus && (
              <p
                role={importStatus.kind === "error" ? "alert" : "status"}
                data-testid="layout-import-status"
                className={`rounded-xl px-3 py-2 text-xs font-semibold ${
                  importStatus.kind === "error"
                    ? "bg-[var(--arun-status-err-bg)] text-[var(--arun-status-err)]"
                    : "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
                }`}
              >
                {importStatus.message}
              </p>
            )}
          </div>
        </section>

        <section className="arun-glass flex flex-col gap-3 rounded-2xl p-5">
          <div>
            <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
              Fixed Layout Behavior
            </h3>
            <p className="text-xs text-[var(--arun-text-muted)]">
              Configure Kar ordering, Reph placement, and numpad numerals
            </p>
          </div>

          <SettingsSwitchRow
            id="layout-full-old-style"
            label="Full Old-Style Typing"
            description="Buffer pre-base Kars (ি, ে, ৈ) before consonant entry"
            checked={config.layouts.full_old_style}
            disabled={isSaving}
            onChange={(checked) =>
              updateLayoutOptions(
                { full_old_style: checked },
                "Full old-style typing updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="layout-old-style-reph"
            label="Old-Style Reph"
            description="Automatically reorder Reph (র্) after consonant clusters"
            checked={config.layouts.old_style_reph}
            disabled={isSaving}
            onChange={(checked) =>
              updateLayoutOptions(
                { old_style_reph: checked },
                "Old-style Reph preference updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="layout-vowel-formatting"
            label="Automatic Vowel Formatting"
            description="Normalize independent vowels and Kars automatically"
            checked={config.layouts.vowel_formatting}
            disabled={isSaving}
            onChange={(checked) =>
              updateLayoutOptions(
                { vowel_formatting: checked },
                "Vowel formatting preference updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="layout-fix-chandrabindu"
            label="Fix Chandrabindu Position"
            description="Move Chandrabindu (ঁ) after vowel Kar signs"
            checked={config.layouts.fix_chandrabindu}
            disabled={isSaving}
            onChange={(checked) =>
              updateLayoutOptions(
                { fix_chandrabindu: checked },
                "Chandrabindu positioning updated.",
              )
            }
          />

          <SettingsSwitchRow
            id="layout-numpad-bangla"
            label="Bangla Digits on Numpad"
            description="Type ০–৯ when pressing numeric keypad keys"
            checked={config.layouts.numpad_bangla}
            disabled={isSaving}
            onChange={(checked) =>
              updateLayoutOptions(
                { numpad_bangla: checked },
                "Numpad Bangla digits preference updated.",
              )
            }
          />
        </section>
      </div>
    </div>
  );
}
