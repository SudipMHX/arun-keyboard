import { useEffect, useState } from "react";
import { FolderOpen, Info, Keyboard, Shield, Sun } from "lucide-react";
import { getDiagnosticInfo } from "../lib/tauri";
import type { AppInfo, ArunConfig, DiagnosticInfo } from "../types/arun";

interface AboutViewProps {
  appInfo: AppInfo;
  config: ArunConfig;
}

export function AboutView({ appInfo, config }: AboutViewProps) {
  const [diagnostics, setDiagnostics] = useState<DiagnosticInfo | null>(null);

  useEffect(() => {
    let active = true;
    async function load() {
      try {
        const info = await getDiagnosticInfo();
        if (active) setDiagnostics(info);
      } catch {
        // Keep view resilient if diagnostics call fails
      }
    }
    void load();
    return () => {
      active = false;
    };
  }, []);

  const shortcutItems = [
    {
      label: "Toggle বাংলা / English",
      binding: config.shortcuts.toggle_language,
    },
    {
      label: "Toggle Unicode / Bijoy ANSI",
      binding: config.shortcuts.toggle_output_encoding,
    },
    {
      label: "Voice Typing Pill",
      binding: config.shortcuts.voice_typing,
    },
    {
      label: "On-Screen Keyboard (Avro Mouse)",
      binding: config.shortcuts.on_screen_keyboard,
    },
    {
      label: "Cycle Candidates / Accept Prediction",
      binding: "↑ / ↓ / Tab",
    },
    {
      label: "Commit / Dismiss Candidate",
      binding: "Space / Enter / Esc",
    },
  ];

  return (
    <div data-testid="about-view" className="flex flex-col gap-4">
      <section className="arun-glass rounded-2xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <div className="arun-accent-pill flex h-12 w-12 items-center justify-center rounded-2xl">
              <Sun className="h-6 w-6 text-white" />
            </div>
            <div>
              <h2 className="text-lg font-bold text-[var(--arun-text-primary)]">
                <span className="font-bangla">{appInfo.bangla_name}</span> :{" "}
                {appInfo.name}
              </h2>
              <p className="text-xs font-medium text-[var(--arun-text-secondary)]">
                Bangla Typing, Reimagined — Privacy-first Phonetic, Fixed-Layout,
                Next-Word Prediction & Voice Input for Windows
              </p>
            </div>
          </div>

          <div className="font-mono-code rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-1.5 text-xs font-semibold text-[var(--arun-text-primary)]">
            v{diagnostics?.version ?? appInfo.version} ·{" "}
            {diagnostics?.platform ?? appInfo.platform}
          </div>
        </div>
      </section>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        {/* Diagnostic Paths */}
        <section className="arun-glass rounded-2xl p-5">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
              <FolderOpen className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Diagnostics & Local Storage Paths
              </h3>
              <p className="text-xs text-[var(--arun-text-muted)]">
                All personal learning and configuration data stay 100% local
              </p>
            </div>
          </div>

          <dl
            data-testid="about-diagnostics"
            className="mt-4 flex flex-col gap-2 text-xs"
          >
            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2">
              <dt className="font-semibold text-[var(--arun-text-muted)]">
                Config File
              </dt>
              <dd className="font-mono-code mt-0.5 break-all text-[var(--arun-text-primary)]">
                {diagnostics?.config_path ?? "Loading…"}
              </dd>
            </div>
            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2">
              <dt className="font-semibold text-[var(--arun-text-muted)]">
                Learning SQLite Database
              </dt>
              <dd className="font-mono-code mt-0.5 break-all text-[var(--arun-text-primary)]">
                {diagnostics?.learning_db_path ?? "In-memory / Not configured"}
              </dd>
            </div>
            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2">
              <dt className="font-semibold text-[var(--arun-text-muted)]">
                Personal Dictionary
              </dt>
              <dd className="font-mono-code mt-0.5 break-all text-[var(--arun-text-primary)]">
                {diagnostics?.personal_dict_path ?? "Not configured"}
              </dd>
            </div>
            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2">
              <dt className="font-semibold text-[var(--arun-text-muted)]">
                Custom Layouts & Voice Models
              </dt>
              <dd className="font-mono-code mt-0.5 break-all text-[var(--arun-text-primary)]">
                {diagnostics
                  ? `${diagnostics.layouts_dir} | ${diagnostics.models_dir}`
                  : "Loading…"}
              </dd>
            </div>
            <div className="flex items-center justify-between rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2">
              <dt className="font-semibold text-[var(--arun-text-muted)]">
                Loaded Bangla Dictionary Words
              </dt>
              <dd className="font-mono-code font-bold text-[var(--arun-accent)]">
                {diagnostics
                  ? diagnostics.dictionary_word_count.toLocaleString()
                  : "—"}
              </dd>
            </div>
          </dl>
        </section>

        {/* Shortcuts Cheat Sheet & Licensing */}
        <div className="flex flex-col gap-4">
          <section className="arun-glass rounded-2xl p-5">
            <div className="flex items-center gap-2.5">
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
                <Keyboard className="h-4 w-4" />
              </div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Keyboard Shortcuts Cheat Sheet
              </h3>
            </div>

            <ul className="mt-3 flex flex-col gap-1.5 text-xs">
              {shortcutItems.map((item) => (
                <li
                  key={item.label}
                  className="flex items-center justify-between gap-2 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2"
                >
                  <span className="text-[var(--arun-text-secondary)]">
                    {item.label}
                  </span>
                  <kbd className="font-mono-code rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-solid)] px-2 py-0.5 text-[11px] font-bold text-[var(--arun-accent)]">
                    {item.binding}
                  </kbd>
                </li>
              ))}
            </ul>
          </section>

          <section className="arun-glass rounded-2xl p-5">
            <div className="flex items-center gap-2.5">
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
                <Shield className="h-4 w-4" />
              </div>
              <h3 className="text-sm font-bold text-[var(--arun-text-primary)]">
                Open-Source Attribution & Licenses
              </h3>
            </div>
            <div className="mt-3 flex flex-col gap-1.5 text-xs text-[var(--arun-text-secondary)]">
              <p className="flex items-start gap-1.5">
                <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--arun-accent)]" />
                <span>
                  <strong>MPL 2.0</strong> — অরুণ : ARUN core IME, Rust
                  transliteration & Avro-compatible rules/layouts inspired by
                  OmicronLab Avro Keyboard.
                </span>
              </p>
              <p className="flex items-start gap-1.5">
                <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--arun-accent)]" />
                <span>
                  <strong>OFL 1.0</strong> — Kalpurush, Noto Sans Bengali, and
                  open Bangla typographic font families.
                </span>
              </p>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
}
