import { useEffect, useState } from "react";
import { AlertCircle, CheckCircle2 } from "lucide-react";
import { AboutView } from "./components/AboutView";
import { AppearanceSettingsView } from "./components/AppearanceSettingsView";
import { CandidatePopup } from "./components/CandidatePopup";
import { DictionaryView } from "./components/DictionaryView";
import { FloatingTopBar } from "./components/FloatingTopBar";
import { GeneralSettingsView } from "./components/GeneralSettingsView";
import { LayoutsSettingsView } from "./components/LayoutsSettingsView";
import { OnScreenKeyboard } from "./components/OnScreenKeyboard";
import { PhoneticSettingsView } from "./components/PhoneticSettingsView";
import { PredictionSettingsView } from "./components/PredictionSettingsView";
import { QuickSettingsCard } from "./components/QuickSettingsCard";
import { ReadinessGrid } from "./components/ReadinessGrid";
import { ShortcutsSettingsView } from "./components/ShortcutsSettingsView";
import { SidebarNav } from "./components/SidebarNav";
import { StudioHeader } from "./components/StudioHeader";
import { ToolsView } from "./components/ToolsView";
import { VoicePill } from "./components/VoicePill";
import { VoiceSettingsView } from "./components/VoiceSettingsView";
import {
  applyDocumentAppearance,
  isCandidateWindow,
  isOskWindow,
  isTopBarWindow,
  isVoiceWindow,
} from "./lib/appearance";
import { PREVIEW_BUILTIN_LAYOUTS } from "./lib/keyboardLayout";
import {
  clearLearnedHistory,
  getAppInfo,
  getConfig,
  getHookStatus,
  getPredictionStats,
  getTypingStatus,
  isTauriRuntime,
  listLayouts,
  resetConfig,
  setInputMode,
  setLearningPaused,
  setPreviewMode,
  subscribeConfigUpdated,
  subscribeHookEnvironmentChanged,
  subscribeTypingStatusChanged,
  subscribeVoiceStatusChanged,
  toggleOsk,
  toggleOutputEncoding,
  toggleTopbar,
  toggleTypingLanguage,
  updateConfig,
} from "./lib/tauri";
import {
  type AppInfo,
  type ArunConfig,
  createDefaultConfig,
  createDefaultPredictionStats,
  type HookEnvironmentStatus,
  type InputMethodMode,
  type LayoutSummary,
  type PredictionStats,
  type StudioSectionId,
  type TypingPreviewMode,
  type TypingStatus,
} from "./types/arun";

interface FeedbackBanner {
  kind: "success" | "error";
  message: string;
}

function MainStudioApp() {
  const [activeSection, setActiveSection] =
    useState<StudioSectionId>("dashboard");
  const [appInfo, setAppInfo] = useState<AppInfo>({
    name: "ARUN",
    bangla_name: "অরুণ",
    version: "0.1.0",
    platform: "windows",
    hook_ready: false,
    voice_ready: false,
  });
  const [config, setConfig] = useState<ArunConfig>(() => createDefaultConfig());
  const [typingStatus, setTypingStatus] = useState<TypingStatus>({
    language: "Bangla",
    input_mode: "Phonetic",
    preview_mode: "ClassicPreview",
    output_encoding: "Unicode",
    voice_state: "Idle",
  });
  const [layouts, setLayouts] = useState<LayoutSummary[]>(
    PREVIEW_BUILTIN_LAYOUTS,
  );
  const [hookStatus, setHookStatus] = useState<HookEnvironmentStatus>({
    hook_installed: false,
    target_elevated: false,
    target_process: null,
    caret_available: true,
  });
  const [predictionStats, setPredictionStats] = useState<PredictionStats>(() =>
    createDefaultPredictionStats(),
  );
  const [isLoading, setIsLoading] = useState(true);
  const [isUpdating, setIsUpdating] = useState(false);
  const [feedback, setFeedback] = useState<FeedbackBanner | null>(null);

  const tauriHost = isTauriRuntime();

  useEffect(() => {
    let active = true;
    const unlisteners: Array<() => void> = [];

    async function bootstrap() {
      try {
        const [
          loadedInfo,
          loadedConfig,
          loadedStatus,
          loadedHookStatus,
          loadedPredictionStats,
          loadedLayouts,
        ] = await Promise.all([
          getAppInfo(),
          getConfig(),
          getTypingStatus(),
          getHookStatus(),
          getPredictionStats(),
          listLayouts().catch(() => PREVIEW_BUILTIN_LAYOUTS),
        ]);

        if (!active) return;
        setAppInfo(loadedInfo);
        setConfig(loadedConfig);
        setTypingStatus(loadedStatus);
        setHookStatus(loadedHookStatus);
        setPredictionStats(loadedPredictionStats);
        if (Array.isArray(loadedLayouts) && loadedLayouts.length > 0) {
          setLayouts(loadedLayouts);
        }
        applyDocumentAppearance(loadedConfig, "Main");

        const [unlistenConfig, unlistenStatus, unlistenHook, unlistenVoice] =
          await Promise.all([
            subscribeConfigUpdated((nextConfig) => {
              if (!active) return;
              setConfig(nextConfig);
              setPredictionStats((prev) => ({
                ...prev,
                learning_paused: nextConfig.prediction.learning_paused,
                learn_locally: nextConfig.prediction.learn_locally,
                enabled: nextConfig.prediction.enabled,
                max_suggestions: nextConfig.prediction.max_suggestions,
              }));
              applyDocumentAppearance(nextConfig, "Main");
            }),
            subscribeTypingStatusChanged((nextStatus) => {
              if (!active) return;
              setTypingStatus(nextStatus);
              setConfig((prev) => ({
                ...prev,
                phonetic: {
                  ...prev.phonetic,
                  show_preview_window:
                    nextStatus.preview_mode === "ClassicPreview",
                },
              }));
            }),
            subscribeHookEnvironmentChanged((nextHookStatus) => {
              if (!active) return;
              setHookStatus(nextHookStatus);
            }),
            subscribeVoiceStatusChanged((nextVoiceStatus) => {
              if (!active) return;
              setTypingStatus((prev) => ({
                ...prev,
                voice_state: nextVoiceStatus.state,
              }));
            }),
          ]);

        if (!active) {
          unlistenConfig();
          unlistenStatus();
          unlistenHook();
          unlistenVoice();
          return;
        }
        unlisteners.push(
          unlistenConfig,
          unlistenStatus,
          unlistenHook,
          unlistenVoice,
        );
      } catch (error) {
        if (!active) return;
        setFeedback({
          kind: "error",
          message:
            error instanceof Error
              ? error.message
              : "Failed to load ARUN state.",
        });
      } finally {
        if (active) {
          setIsLoading(false);
        }
      }
    }

    void bootstrap();

    return () => {
      active = false;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  async function handleToggleLanguage() {
    setIsUpdating(true);
    try {
      const nextStatus = await toggleTypingLanguage();
      setTypingStatus(nextStatus);
      setFeedback({
        kind: "success",
        message: `Typing language switched to ${nextStatus.language}.`,
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to toggle typing language.",
      });
    } finally {
      setIsUpdating(false);
    }
  }

  async function handleChangeInputMode(mode: InputMethodMode) {
    setIsUpdating(true);
    try {
      const nextStatus = await setInputMode(mode);
      setTypingStatus(nextStatus);
      const refreshedConfig = await getConfig();
      setConfig(refreshedConfig);
      setFeedback({
        kind: "success",
        message: "Input method updated.",
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to update input mode.",
      });
    } finally {
      setIsUpdating(false);
    }
  }

  async function handleToggleOutputEncoding() {
    setIsUpdating(true);
    try {
      const nextStatus = await toggleOutputEncoding();
      setTypingStatus(nextStatus);
      setFeedback({
        kind: "success",
        message: `Output encoding switched to ${
          nextStatus.output_encoding === "Unicode"
            ? "Unicode (UTF-8)"
            : "Bijoy ANSI"
        }.`,
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to toggle output encoding.",
      });
    } finally {
      setIsUpdating(false);
    }
  }

  async function handleChangePreviewMode(mode: TypingPreviewMode) {
    setIsUpdating(true);
    try {
      const nextStatus = await setPreviewMode(mode);
      setTypingStatus(nextStatus);
      setConfig((prev) => ({
        ...prev,
        phonetic: {
          ...prev.phonetic,
          show_preview_window: nextStatus.preview_mode === "ClassicPreview",
        },
      }));
      setFeedback({
        kind: "success",
        message: `Preview mode switched to ${
          nextStatus.preview_mode === "ClassicPreview"
            ? "Classic Preview"
            : "Live Inline"
        }.`,
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to change preview mode.",
      });
    } finally {
      setIsUpdating(false);
    }
  }

  async function handleUpdateConfig(
    nextConfig: ArunConfig,
    actionLabel: string,
  ) {
    setIsUpdating(true);
    try {
      const saved = await updateConfig(nextConfig);
      setConfig(saved);
      applyDocumentAppearance(saved, "Main");
      const [nextStatus, nextStats] = await Promise.all([
        getTypingStatus(),
        getPredictionStats(),
      ]);
      setTypingStatus(nextStatus);
      setPredictionStats(nextStats);
      setFeedback({
        kind: "success",
        message: actionLabel,
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to persist configuration.",
      });
    } finally {
      setIsUpdating(false);
    }
  }

  async function handleResetConfig() {
    setIsUpdating(true);
    try {
      const defaults = await resetConfig();
      setConfig(defaults);
      applyDocumentAppearance(defaults, "Main");
      const [nextStatus, nextStats] = await Promise.all([
        getTypingStatus(),
        getPredictionStats(),
      ]);
      setTypingStatus(nextStatus);
      setPredictionStats(nextStats);
      setFeedback({
        kind: "success",
        message: "Settings restored to ARUN defaults.",
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to reset configuration.",
      });
    } finally {
      setIsUpdating(false);
    }
  }

  async function handleSetLearningPaused(paused: boolean) {
    setIsUpdating(true);
    try {
      const saved = await setLearningPaused(paused);
      setConfig(saved);
      const nextStats = await getPredictionStats();
      setPredictionStats(nextStats);
      setFeedback({
        kind: "success",
        message: paused
          ? "Local word learning paused."
          : "Local word learning resumed.",
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to update learning pause state.",
      });
    } finally {
      setIsUpdating(false);
    }
  }

  async function handleClearLearnedHistory() {
    setIsUpdating(true);
    try {
      const nextStats = await clearLearnedHistory();
      setPredictionStats(nextStats);
      setFeedback({
        kind: "success",
        message: "Cleared locally learned prediction history.",
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to clear learned history.",
      });
    } finally {
      setIsUpdating(false);
    }
  }

  async function handleToggleTopbar() {
    try {
      const visible = await toggleTopbar();
      setFeedback({
        kind: "success",
        message: visible
          ? "Floating Top Bar shown."
          : "Floating Top Bar hidden.",
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to toggle Floating Top Bar.",
      });
    }
  }

  async function handleToggleOsk() {
    try {
      const visible = await toggleOsk();
      setFeedback({
        kind: "success",
        message: visible
          ? "On-Screen Keyboard shown."
          : "On-Screen Keyboard hidden.",
      });
    } catch (error) {
      setFeedback({
        kind: "error",
        message:
          error instanceof Error
            ? error.message
            : "Failed to toggle On-Screen Keyboard.",
      });
    }
  }

  function handlePresetImported(imported: ArunConfig, actionLabel: string) {
    setConfig(imported);
    applyDocumentAppearance(imported, "Main");
    setFeedback({
      kind: "success",
      message: actionLabel,
    });
  }

  return (
    <div className="mx-auto flex h-full max-w-6xl gap-4 p-4">
      <SidebarNav
        activeSection={activeSection}
        onSelectSection={setActiveSection}
        activeThemeId={config.appearance.active_theme}
      />

      <main className="flex min-w-0 flex-1 flex-col gap-4 overflow-y-auto pr-1">
        <StudioHeader
          appInfo={appInfo}
          typingStatus={typingStatus}
          layouts={layouts}
          isTauriHost={tauriHost}
          isUpdating={isUpdating || isLoading}
          onToggleLanguage={() => void handleToggleLanguage()}
          onChangeInputMode={(mode) => void handleChangeInputMode(mode)}
        />

        {feedback && (
          <div
            role={feedback.kind === "error" ? "alert" : "status"}
            className={`flex items-center justify-between gap-3 rounded-xl border px-4 py-2.5 text-xs font-semibold ${
              feedback.kind === "error"
                ? "border-[var(--arun-status-err)]/30 bg-[var(--arun-status-err-bg)] text-[var(--arun-status-err)]"
                : "border-[var(--arun-status-ok)]/30 bg-[var(--arun-status-ok-bg)] text-[var(--arun-status-ok)]"
            }`}
          >
            <span className="flex items-center gap-2">
              {feedback.kind === "error" ? (
                <AlertCircle className="h-4 w-4 shrink-0" />
              ) : (
                <CheckCircle2 className="h-4 w-4 shrink-0" />
              )}
              <span>{feedback.message}</span>
            </span>
            <button
              type="button"
              onClick={() => setFeedback(null)}
              className="rounded px-1.5 py-0.5 text-[11px] opacity-80 hover:opacity-100 focus-visible:outline-2 focus-visible:outline-[var(--arun-accent)]"
            >
              Dismiss
            </button>
          </div>
        )}

        {isLoading ? (
          <section className="arun-glass flex flex-1 items-center justify-center rounded-2xl p-8 text-sm text-[var(--arun-text-muted)]">
            Initializing অরুণ : ARUN workspace…
          </section>
        ) : activeSection === "dashboard" ? (
          <>
            <ReadinessGrid
              appInfo={appInfo}
              typingStatus={typingStatus}
              hookStatus={hookStatus}
            />
            <QuickSettingsCard
              config={config}
              typingStatus={typingStatus}
              predictionStats={predictionStats}
              isSaving={isUpdating}
              onUpdateConfig={(next, label) =>
                void handleUpdateConfig(next, label)
              }
              onResetConfig={() => void handleResetConfig()}
              onToggleOutputEncoding={() => void handleToggleOutputEncoding()}
              onChangePreviewMode={(mode) =>
                void handleChangePreviewMode(mode)
              }
              onSetLearningPaused={(paused) =>
                void handleSetLearningPaused(paused)
              }
              onClearLearnedHistory={() => void handleClearLearnedHistory()}
              onOpenPredictionSettings={() => setActiveSection("prediction")}
              onToggleTopbar={() => void handleToggleTopbar()}
              onToggleOsk={() => void handleToggleOsk()}
            />
          </>
        ) : activeSection === "general" ? (
          <GeneralSettingsView
            config={config}
            isSaving={isUpdating}
            onUpdateConfig={(next, label) =>
              void handleUpdateConfig(next, label)
            }
          />
        ) : activeSection === "phonetic" ? (
          <PhoneticSettingsView
            config={config}
            isSaving={isUpdating}
            onUpdateConfig={(next, label) =>
              void handleUpdateConfig(next, label)
            }
          />
        ) : activeSection === "layouts" ? (
          <LayoutsSettingsView
            config={config}
            isSaving={isUpdating}
            onUpdateConfig={(next, label) =>
              void handleUpdateConfig(next, label)
            }
            onChangeInputMode={(mode) => void handleChangeInputMode(mode)}
            onLayoutsChanged={setLayouts}
          />
        ) : activeSection === "prediction" ? (
          <PredictionSettingsView
            config={config}
            predictionStats={predictionStats}
            isSaving={isUpdating}
            onUpdateConfig={(next, label) =>
              void handleUpdateConfig(next, label)
            }
            onSetLearningPaused={(paused) =>
              void handleSetLearningPaused(paused)
            }
            onClearLearnedHistory={() => void handleClearLearnedHistory()}
          />
        ) : activeSection === "voice" ? (
          <VoiceSettingsView
            config={config}
            isSaving={isUpdating}
            onUpdateConfig={(next, label) =>
              void handleUpdateConfig(next, label)
            }
          />
        ) : activeSection === "appearance" ? (
          <AppearanceSettingsView
            config={config}
            isSaving={isUpdating}
            onUpdateConfig={(next, label) =>
              void handleUpdateConfig(next, label)
            }
            onPresetImported={handlePresetImported}
            onResetConfig={() => void handleResetConfig()}
          />
        ) : activeSection === "shortcuts" ? (
          <ShortcutsSettingsView
            config={config}
            isSaving={isUpdating}
            onUpdateConfig={(next, label) =>
              void handleUpdateConfig(next, label)
            }
          />
        ) : activeSection === "dictionary" ? (
          <DictionaryView />
        ) : activeSection === "tools" ? (
          <ToolsView />
        ) : (
          <AboutView appInfo={appInfo} config={config} />
        )}
      </main>
    </div>
  );
}

export function App() {
  if (isCandidateWindow()) {
    return <CandidatePopup />;
  }
  if (isVoiceWindow()) {
    return <VoicePill />;
  }
  if (isTopBarWindow()) {
    return <FloatingTopBar />;
  }
  if (isOskWindow()) {
    return <OnScreenKeyboard />;
  }
  return <MainStudioApp />;
}

export default App;
