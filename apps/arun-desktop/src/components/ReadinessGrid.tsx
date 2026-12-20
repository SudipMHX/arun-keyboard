import { Activity, Cpu, Mic, ShieldCheck } from "lucide-react";
import {
  type AppInfo,
  formatInputModeLabel,
  type TypingStatus,
} from "../types/arun";

interface ReadinessGridProps {
  appInfo: AppInfo;
  typingStatus: TypingStatus;
}

function StatusBadge({
  ready,
  readyText,
  pendingText,
}: {
  ready: boolean;
  readyText: string;
  pendingText: string;
}) {
  return (
    <span
      className={`inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-semibold ${
        ready
          ? "bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
          : "bg-[var(--arun-status-warn-bg)] text-[var(--arun-status-warn)]"
      }`}
    >
      {ready ? readyText : pendingText}
    </span>
  );
}

export function ReadinessGrid({ appInfo, typingStatus }: ReadinessGridProps) {
  return (
    <section aria-label="System Readiness and Live Status">
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <article className="arun-glass rounded-2xl p-5">
          <div className="flex items-start justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
                <Cpu className="h-4 w-4" />
              </div>
              <div>
                <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
                  System Readiness
                </h2>
                <p className="text-xs text-[var(--arun-text-muted)]">
                  Native Windows & subsystem diagnostics
                </p>
              </div>
            </div>
            <span className="font-mono-code rounded-md border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-2 py-0.5 text-xs text-[var(--arun-text-secondary)]">
              v{appInfo.version}
            </span>
          </div>

          <dl className="mt-4 grid grid-cols-2 gap-3 text-sm">
            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3">
              <dt className="flex items-center gap-1.5 text-xs font-medium text-[var(--arun-text-muted)]">
                <ShieldCheck className="h-3.5 w-3.5" />
                Keyboard Hook
              </dt>
              <dd className="mt-1.5">
                <StatusBadge
                  ready={appInfo.hook_ready}
                  readyText="Ready"
                  pendingText="Standby"
                />
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3">
              <dt className="flex items-center gap-1.5 text-xs font-medium text-[var(--arun-text-muted)]">
                <Mic className="h-3.5 w-3.5" />
                Voice Pipeline
              </dt>
              <dd className="mt-1.5">
                <StatusBadge
                  ready={appInfo.voice_ready}
                  readyText="Ready"
                  pendingText="Phase 5"
                />
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
                Platform
              </dt>
              <dd className="mt-0.5 font-semibold capitalize text-[var(--arun-text-primary)]">
                {appInfo.platform}
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
                Identity
              </dt>
              <dd className="font-bangla mt-0.5 font-semibold text-[var(--arun-text-primary)]">
                {appInfo.bangla_name} ({appInfo.name})
              </dd>
            </div>
          </dl>
        </article>

        <article className="arun-glass rounded-2xl p-5">
          <div className="flex items-start justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--arun-accent-soft)] text-[var(--arun-accent)]">
                <Activity className="h-4 w-4" />
              </div>
              <div>
                <h2 className="text-sm font-bold text-[var(--arun-text-primary)]">
                  Live Typing Status
                </h2>
                <p className="text-xs text-[var(--arun-text-muted)]">
                  Synchronized with Rust AppState
                </p>
              </div>
            </div>
            <span
              data-testid="active-language-pill"
              className="rounded-full bg-[var(--arun-accent-soft)] px-2.5 py-0.5 text-xs font-semibold text-[var(--arun-accent)]"
            >
              {typingStatus.language}
            </span>
          </div>

          <dl className="mt-4 grid grid-cols-2 gap-3 text-sm">
            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
                Active Method
              </dt>
              <dd
                data-testid="active-input-mode"
                className="mt-0.5 font-semibold text-[var(--arun-text-primary)]"
              >
                {formatInputModeLabel(typingStatus.input_mode)}
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
                Preview Mode
              </dt>
              <dd className="mt-0.5 font-semibold text-[var(--arun-text-primary)]">
                {typingStatus.preview_mode === "ClassicPreview"
                  ? "Classic Preview"
                  : "Live Inline"}
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
                Output Encoding
              </dt>
              <dd className="mt-0.5 font-semibold text-[var(--arun-text-primary)]">
                {typingStatus.output_encoding === "Unicode"
                  ? "Unicode (UTF-8)"
                  : "Bijoy ANSI"}
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
                Voice State
              </dt>
              <dd className="mt-0.5 font-semibold text-[var(--arun-text-primary)]">
                {typingStatus.voice_state}
              </dd>
            </div>
          </dl>
        </article>
      </div>
    </section>
  );
}
