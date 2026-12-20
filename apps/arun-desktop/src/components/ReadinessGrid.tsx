import {
  Activity,
  AlertTriangle,
  Cpu,
  Crosshair,
  Mic,
  Monitor,
  ShieldCheck,
} from "lucide-react";
import {
  type AppInfo,
  formatInputModeLabel,
  type HookEnvironmentStatus,
  type TypingStatus,
} from "../types/arun";

interface ReadinessGridProps {
  appInfo: AppInfo;
  typingStatus: TypingStatus;
  hookStatus: HookEnvironmentStatus;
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

function VoicePipelineBadge({
  voiceReady,
  voiceState,
}: {
  voiceReady: boolean;
  voiceState: TypingStatus["voice_state"];
}) {
  if (voiceState === "Listening") {
    return (
      <span className="inline-flex items-center rounded-full bg-[var(--arun-status-ok-bg)] px-2.5 py-0.5 text-xs font-semibold text-[var(--arun-status-ok)]">
        Listening
      </span>
    );
  }
  if (voiceState === "Processing") {
    return (
      <span className="inline-flex items-center rounded-full bg-[var(--arun-status-warn-bg)] px-2.5 py-0.5 text-xs font-semibold text-[var(--arun-status-warn)]">
        Processing
      </span>
    );
  }
  if (voiceState === "Error") {
    return (
      <span className="inline-flex items-center rounded-full bg-[var(--arun-status-err-bg)] px-2.5 py-0.5 text-xs font-semibold text-[var(--arun-status-err)]">
        Error
      </span>
    );
  }
  return (
    <StatusBadge
      ready={voiceReady}
      readyText="Ready"
      pendingText="Setup Needed"
    />
  );
}

export function ReadinessGrid({
  appInfo,
  typingStatus,
  hookStatus,
}: ReadinessGridProps) {
  const hookLive = hookStatus.hook_installed;

  return (
    <section
      aria-label="System Readiness and Live Status"
      className="flex flex-col gap-4"
    >
      {hookStatus.target_elevated && (
        <div
          role="alert"
          data-testid="uipi-elevation-warning"
          className="flex items-start gap-3 rounded-2xl border border-[var(--arun-status-warn)]/35 bg-[var(--arun-status-warn-bg)] px-4 py-3 text-xs text-[var(--arun-status-warn)]"
        >
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
          <div>
            <p className="font-bold">
              Elevated target window detected
              {hookStatus.target_process
                ? ` (${hookStatus.target_process})`
                : ""}
            </p>
            <p className="mt-0.5 opacity-90">
              Windows UIPI restricts standard desktop apps from injecting
              Bangla keystrokes into elevated/Administrator windows. Focus a
              standard application or run ARUN with matching privileges.
            </p>
          </div>
        </div>
      )}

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
                  Win32 hook, caret & foreground target diagnostics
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
              <dd className="mt-1.5" data-testid="hook-installed-status">
                <StatusBadge
                  ready={hookLive || appInfo.hook_ready}
                  readyText={hookLive ? "Installed" : "Ready"}
                  pendingText="Standby"
                />
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] p-3">
              <dt className="flex items-center gap-1.5 text-xs font-medium text-[var(--arun-text-muted)]">
                <Mic className="h-3.5 w-3.5" />
                Voice Pipeline
              </dt>
              <dd className="mt-1.5" data-testid="voice-pipeline-status">
                <VoicePipelineBadge
                  voiceReady={appInfo.voice_ready}
                  voiceState={typingStatus.voice_state}
                />
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="flex items-center gap-1.5 text-xs font-medium text-[var(--arun-text-muted)]">
                <Monitor className="h-3.5 w-3.5" />
                Focused Target
              </dt>
              <dd
                data-testid="hook-target-process"
                className="font-mono-code mt-0.5 truncate text-xs font-semibold text-[var(--arun-text-primary)]"
                title={hookStatus.target_process ?? "No foreground target"}
              >
                {hookStatus.target_process ?? "No active target"}
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="flex items-center gap-1.5 text-xs font-medium text-[var(--arun-text-muted)]">
                <Crosshair className="h-3.5 w-3.5" />
                Caret & Elevation
              </dt>
              <dd
                data-testid="hook-caret-status"
                className="mt-0.5 flex flex-wrap items-center gap-1.5 text-xs font-semibold text-[var(--arun-text-primary)]"
              >
                <span>
                  {hookStatus.caret_available
                    ? "Native Caret"
                    : "Window Fallback"}
                </span>
                {hookStatus.target_elevated && (
                  <span className="rounded bg-[var(--arun-status-warn-bg)] px-1.5 py-0.5 text-[10px] font-bold text-[var(--arun-status-warn)]">
                    UIPI
                  </span>
                )}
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
              <dd
                data-testid="active-preview-mode"
                className="mt-0.5 font-semibold text-[var(--arun-text-primary)]"
              >
                {typingStatus.preview_mode === "ClassicPreview"
                  ? "Classic Preview"
                  : "Live Inline"}
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
                Output Encoding
              </dt>
              <dd
                data-testid="active-output-encoding"
                className="mt-0.5 font-semibold text-[var(--arun-text-primary)]"
              >
                {typingStatus.output_encoding === "Unicode"
                  ? "Unicode (UTF-8)"
                  : "Bijoy ANSI"}
              </dd>
            </div>

            <div className="rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5">
              <dt className="text-xs font-medium text-[var(--arun-text-muted)]">
                Platform
              </dt>
              <dd className="mt-0.5 font-semibold capitalize text-[var(--arun-text-primary)]">
                {appInfo.platform} · {typingStatus.voice_state}
              </dd>
            </div>
          </dl>
        </article>
      </div>
    </section>
  );
}
