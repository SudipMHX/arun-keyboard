//! Non-blocking bridge between `arun-runtime`, Windows system tray, and GPUI `Entity<ArunStore>`.

use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use arun_core::{
    ArunConfig, InputMethodMode, TextEditDelta, TypingLanguage, TypingPreviewMode, VoiceEvent,
    VoiceState, WindowKind as ArunWindowKind,
};
use arun_runtime::services::{
    dock_topbar_window, hide_main_window, hide_osk_window, hide_topbar_window,
    move_topbar_by_window, process_osk_inject_text, process_osk_send_key, request_exit,
    show_main_window, show_osk_window, show_topbar_window, toggle_osk_window, toggle_topbar_window,
};
use arun_runtime::voice_runtime::{
    cancel_whisper_download, dismiss_voice_error, get_whisper_download_progress,
    handle_tray_voice_typing, open_whisper_models_folder, remove_whisper_model, set_voice_api_key,
    start_voice_typing, start_whisper_download, stop_voice_typing, toggle_voice_typing,
};
use arun_runtime::{
    check_for_github_update, download_and_verify_installer, launch_downloaded_installer, AppState,
    AvailableUpdate, CandidatePopupState, HookEnvironmentStatus, OverlayCommand,
    PredictionDbOverview, PredictionStats, RuntimeEvent, RuntimeEventSink, TypingStatus,
    UpdateCheckOutcome, UpdateStatus, VoicePillState, WindowHandles,
};
use arun_voice::WhisperDownloadProgress;
use gpui::{App, AsyncApp, Context, Entity};

use crate::platform::{
    hide_window, read_system_look, show_and_focus_window, system_prefers_dark_mode,
    SingleInstanceGuard, SystemLook, SystemWatchEvent, WallpaperSnapshot,
};
use crate::tray::{ArunTray, TrayAction};
use crate::ui::windows::{
    ensure_main_window_and_focus, ensure_overlay_and_position, OverlayBounds,
};

enum Win32WindowOp {
    SetOverlay {
        hwnd: isize,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        show: bool,
    },
    HideOverlay(isize),
    ShowMain(isize),
    HideMain(isize),
}

impl Win32WindowOp {
    fn execute(self) {
        match self {
            Self::SetOverlay {
                hwnd,
                x,
                y,
                width,
                height,
                show,
            } => set_overlay_bounds(hwnd, x, y, width, height, show),
            Self::HideOverlay(hwnd) => hide_overlay_window(hwnd),
            Self::ShowMain(hwnd) => show_and_focus_window(hwnd),
            Self::HideMain(hwnd) => hide_window(hwnd),
        }
    }
}

/// Navigation tabs in the Settings Studio main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StudioTab {
    #[default]
    Dashboard,
    General,
    Phonetic,
    Layouts,
    Prediction,
    Voice,
    Appearance,
    Shortcuts,
    Dictionary,
    Tools,
    About,
}

impl StudioTab {
    /// All Settings Studio tabs in sidebar display order.
    pub const ALL: [StudioTab; 11] = [
        StudioTab::Dashboard,
        StudioTab::General,
        StudioTab::Phonetic,
        StudioTab::Layouts,
        StudioTab::Prediction,
        StudioTab::Voice,
        StudioTab::Appearance,
        StudioTab::Shortcuts,
        StudioTab::Dictionary,
        StudioTab::Tools,
        StudioTab::About,
    ];

    /// Human-readable sidebar label.
    pub const fn label(self) -> &'static str {
        match self {
            StudioTab::Dashboard => "Dashboard",
            StudioTab::General => "General",
            StudioTab::Phonetic => "Phonetic",
            StudioTab::Layouts => "Layouts",
            StudioTab::Prediction => "Prediction",
            StudioTab::Voice => "Voice",
            StudioTab::Appearance => "Appearance",
            StudioTab::Shortcuts => "Shortcuts",
            StudioTab::Dictionary => "Dictionary",
            StudioTab::Tools => "Tools",
            StudioTab::About => "About",
        }
    }
}

/// Updater notification dispatched onto the GPUI UI thread.
#[derive(Debug, Clone)]
pub enum UpdateBridgeEvent {
    Status {
        status: UpdateStatus,
        automatic: bool,
    },
    ReadyToInstall {
        version: String,
        installer_path: std::path::PathBuf,
    },
}

/// Unified message delivered onto the GPUI UI thread without polling.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum BridgeMessage {
    Runtime(RuntimeEvent),
    Overlay(OverlayCommand),
    Tray(TrayAction),
    SystemWatch(SystemWatchEvent),
    WallpaperLoaded(Option<WallpaperSnapshot>),
    Update(UpdateBridgeEvent),
}

/// Non-blocking [`RuntimeEventSink`] forwarding runtime events and overlay commands to GPUI.
#[derive(Debug, Clone)]
pub struct GpuiRuntimeSink {
    tx: async_channel::Sender<BridgeMessage>,
}

impl GpuiRuntimeSink {
    /// Creates a new [`GpuiRuntimeSink`] sending into `tx`.
    pub fn new(tx: async_channel::Sender<BridgeMessage>) -> Self {
        Self { tx }
    }

    /// Returns the underlying non-blocking channel sender.
    pub fn sender(&self) -> &async_channel::Sender<BridgeMessage> {
        &self.tx
    }
}

impl RuntimeEventSink for GpuiRuntimeSink {
    fn emit(&self, event: RuntimeEvent) {
        // `try_send` never blocks the IME worker, audio relay, or hook thread.
        let _ = self.tx.try_send(BridgeMessage::Runtime(event));
    }

    fn dispatch_overlay(&self, cmd: OverlayCommand) {
        // `try_send` ensures Win32 overlay commands marshal onto the GPUI thread without blocking.
        let _ = self.tx.try_send(BridgeMessage::Overlay(cmd));
    }
}

/// Reactive GPUI state store wrapping [`arun_runtime::AppState`] and all window snapshots.
pub struct ArunStore {
    pub state: Arc<AppState>,
    pub handles: Arc<WindowHandles>,
    pub config: ArunConfig,
    pub typing_status: TypingStatus,
    pub candidate_state: CandidatePopupState,
    pub hook_status: HookEnvironmentStatus,
    pub voice_pill: VoicePillState,
    pub voice_level: f32,
    pub voice_speech_active: bool,
    pub whisper_download: WhisperDownloadProgress,
    pub topbar_visible: bool,
    pub osk_visible: bool,
    pub system_is_dark: bool,
    pub system_look: SystemLook,
    pub wallpaper: Option<WallpaperSnapshot>,
    pub active_tab: StudioTab,
    pub feedback: Option<(bool, String)>,
    pub update_status: UpdateStatus,
    pub last_available_update: Option<AvailableUpdate>,
    pub update_prompt_open: bool,
    bridge_tx: Option<async_channel::Sender<BridgeMessage>>,
    instance_guard: Option<Arc<Mutex<Option<SingleInstanceGuard>>>>,
    tray: Option<Rc<ArunTray>>,
}

impl ArunStore {
    /// Configures `VoiceRuntime::set_webview_available(false)` (no embedded WebView2) and enables
    /// the native loopback browser Web Speech bridge (`set_browser_bridge_enabled(true)`).
    pub fn new(state: Arc<AppState>, handles: Arc<WindowHandles>, system_is_dark: bool) -> Self {
        state.voice_runtime.set_webview_available(false);
        state.voice_runtime.set_browser_bridge_enabled(true);
        let config = state.get_config();
        let typing_status = state.get_typing_status();
        let candidate_state = state.get_candidate_state();
        let hook_status = state.get_hook_status();
        let voice_pill = state.voice_runtime.get_status();
        let voice_level = voice_pill.level;
        let voice_speech_active = voice_pill.speech_active;
        let whisper_download = get_whisper_download_progress(&state);
        let topbar_visible = state.is_topbar_visible();
        let osk_visible = state.is_osk_visible();

        Self {
            state,
            handles,
            config,
            typing_status,
            candidate_state,
            hook_status,
            voice_pill,
            voice_level,
            voice_speech_active,
            whisper_download,
            topbar_visible,
            osk_visible,
            system_is_dark,
            system_look: SystemLook {
                dark: system_is_dark,
                ..SystemLook::default()
            },
            wallpaper: None,
            active_tab: StudioTab::Dashboard,
            feedback: None,
            update_status: UpdateStatus::Idle,
            last_available_update: None,
            update_prompt_open: false,
            bridge_tx: None,
            instance_guard: None,
            tray: None,
        }
    }

    /// Attaches or replaces the Windows system tray handle for immediate synchronization.
    pub fn set_tray(&mut self, tray: Option<Rc<ArunTray>>) {
        self.tray = tray;
        self.sync_tray();
    }

    /// Binds the GPUI bridge channel sender for triggering background update tasks.
    pub fn set_bridge_sender(&mut self, tx: async_channel::Sender<BridgeMessage>) {
        self.bridge_tx = Some(tx);
    }

    /// Stores the process single-instance guard so unattended upgrades can release it prior to relaunch.
    pub fn set_instance_guard(&mut self, guard: Option<Arc<Mutex<Option<SingleInstanceGuard>>>>) {
        self.instance_guard = guard;
    }

    /// Triggers a manual GitHub Releases check from About or General Settings.
    pub fn check_for_updates_now(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.update_status,
            UpdateStatus::Checking | UpdateStatus::Downloading { .. }
        ) {
            return;
        }
        let Some(tx) = self.bridge_tx.clone() else {
            return;
        };
        self.update_status = UpdateStatus::Checking;
        self.feedback = None;
        cx.notify();
        spawn_update_check(tx, self.state.is_portable(), None, false);
    }

    /// Starts downloading and SHA-256 verifying the latest available GitHub installer.
    pub fn install_available_update(&mut self, cx: &mut Context<Self>) {
        if matches!(self.update_status, UpdateStatus::Downloading { .. }) {
            return;
        }
        let info = match &self.update_status {
            UpdateStatus::Available(u) => Some(u.clone()),
            _ => self.last_available_update.clone(),
        };
        let Some(update) = info else {
            return;
        };
        let Some(tx) = self.bridge_tx.clone() else {
            return;
        };
        let version = update.latest_version.clone();
        self.update_prompt_open = true;
        self.update_status = UpdateStatus::Downloading {
            version: version.clone(),
            downloaded_bytes: 0,
            total_bytes: None,
        };
        cx.notify();

        let _ = std::thread::Builder::new()
            .name("arun-update-download".into())
            .spawn(move || {
                let mut last_sent = 0u64;
                let tx_prog = tx.clone();
                let ver_prog = version.clone();
                let res = download_and_verify_installer(&update, move |downloaded, total| {
                    if downloaded == 0 || downloaded.saturating_sub(last_sent) >= 128 * 1024 || total.is_some_and(|t| downloaded >= t) {
                        last_sent = downloaded;
                        let _ = tx_prog.try_send(BridgeMessage::Update(UpdateBridgeEvent::Status {
                            status: UpdateStatus::Downloading {
                                version: ver_prog.clone(),
                                downloaded_bytes: downloaded,
                                total_bytes: total,
                            },
                            automatic: false,
                        }));
                    }
                });

                match res {
                    Ok(installer_path) => {
                        let _ = tx.send_blocking(BridgeMessage::Update(
                            UpdateBridgeEvent::ReadyToInstall {
                                version,
                                installer_path,
                            },
                        ));
                    }
                    Err(err) => {
                        let _ = tx.send_blocking(BridgeMessage::Update(
                            UpdateBridgeEvent::Status {
                                status: UpdateStatus::Error(err),
                                automatic: false,
                            },
                        ));
                    }
                }
            });
    }

    /// Dismisses the centered update prompt overlay without discarding header/About availability status.
    pub fn dismiss_update_prompt(&mut self, cx: &mut Context<Self>) {
        if self.update_prompt_open {
            self.update_prompt_open = false;
            cx.notify();
        }
    }

    /// Reopens the update prompt modal when an update is available or failed mid-download.
    pub fn open_update_prompt(&mut self, cx: &mut Context<Self>) {
        if !self.update_prompt_open {
            self.update_prompt_open = true;
            cx.notify();
        }
    }

    fn sync_tray(&self) {
        if let Some(tray) = &self.tray {
            tray.sync_state(&self.typing_status);
        }
    }

    /// Switches the active Settings Studio sidebar tab and notifies observers.
    pub fn set_active_tab(&mut self, tab: StudioTab, cx: &mut Context<Self>) {
        if self.active_tab != tab {
            self.active_tab = tab;
            cx.notify();
        }
    }

    /// Records a status (`ok = true`) or error (`ok = false`) feedback banner.
    pub fn set_feedback(&mut self, ok: bool, message: impl Into<String>, cx: &mut Context<Self>) {
        self.feedback = Some((ok, message.into()));
        cx.notify();
    }

    /// Clears the active feedback banner.
    pub fn clear_feedback(&mut self, cx: &mut Context<Self>) {
        if self.feedback.take().is_some() {
            cx.notify();
        }
    }

    /// Returns `true` when motion/spring transitions should be skipped due to user or Windows settings.
    pub fn effective_reduce_motion(&self) -> bool {
        self.config.appearance.reduced_motion
            || self.config.appearance.animation_intensity == 0
            || self.config.appearance.low_performance_mode
            || !self.system_look.animations
    }

    fn sync_gpui_reduce_motion(&self, cx: &mut Context<Self>) {
        cx.set_reduce_motion(self.effective_reduce_motion());
    }

    /// Applies an initial or updated Windows personalization snapshot.
    pub fn apply_system_look(&mut self, look: SystemLook, cx: &mut Context<Self>) {
        let changed = self.system_look != look || self.system_is_dark != look.dark;
        self.system_look = look;
        self.system_is_dark = look.dark;
        self.sync_gpui_reduce_motion(cx);
        if changed {
            cx.notify();
        }
    }

    /// Re-reads all Windows personalization settings (dark mode, transparency, animations, accent, High Contrast).
    pub fn refresh_system_look(&mut self, cx: &mut Context<Self>) {
        let look = read_system_look();
        self.apply_system_look(look, cx);
    }

    /// Updates cached desktop wallpaper backdrop and dominant accent color.
    pub fn set_wallpaper(&mut self, snapshot: Option<WallpaperSnapshot>, cx: &mut Context<Self>) {
        let same = match (&self.wallpaper, &snapshot) {
            (Some(a), Some(b)) => a.signature == b.signature && a.dominant_rgb == b.dominant_rgb,
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.wallpaper = snapshot;
            cx.notify();
        }
    }

    /// Re-reads the Windows `AppsUseLightTheme` preference and updates `system_is_dark`.
    pub fn refresh_system_dark_mode(&mut self, cx: &mut Context<Self>) {
        let dark = system_prefers_dark_mode();
        if self.system_is_dark != dark || self.system_look.dark != dark {
            self.system_is_dark = dark;
            self.system_look.dark = dark;
            cx.notify();
        }
    }

    /// Refreshes all snapshot fields from [`AppState`], syncs the tray, and notifies GPUI views.
    pub fn sync_from_runtime(&mut self, cx: &mut Context<Self>) {
        self.config = self.state.get_config();
        self.typing_status = self.state.get_typing_status();
        self.candidate_state = self.state.get_candidate_state();
        self.hook_status = self.state.get_hook_status();
        self.voice_pill = self.state.voice_runtime.get_status();
        self.voice_level = self.voice_pill.level;
        self.voice_speech_active = self.voice_pill.speech_active;
        self.topbar_visible = self.state.is_topbar_visible();
        self.osk_visible = self.state.is_osk_visible();
        self.sync_gpui_reduce_motion(cx);
        self.sync_tray();
        cx.notify();
    }

    /// Toggles active typing language (`Bangla` <-> `English`), syncs Voice recognition language,
    /// syncs tray, and notifies views.
    pub fn toggle_language(&mut self, cx: &mut Context<Self>) -> TypingStatus {
        let status = self.state.toggle_typing_language();
        self.typing_status = status.clone();
        self.config = self.state.get_config();
        self.voice_pill = self.state.voice_runtime.get_status();
        self.sync_tray();
        cx.notify();
        status
    }

    /// Sets active typing language (`Bangla` or `English`), syncs Voice recognition language,
    /// persists `voice.language`, syncs tray, and notifies views.
    pub fn set_language(&mut self, lang: TypingLanguage, cx: &mut Context<Self>) -> TypingStatus {
        let status = self.state.set_typing_language(lang);
        let mut next = self.state.get_config();
        next.voice.language = AppState::voice_language_for_typing(lang).to_string();
        if let Ok(saved) = self.state.update_config(next) {
            self.config = saved;
        } else {
            self.config = self.state.get_config();
        }
        self.typing_status = status.clone();
        self.voice_pill = self.state.voice_runtime.get_status();
        self.sync_tray();
        cx.notify();
        status
    }

    /// Switches the Speech-to-Text provider from quick menus (stops active capture cleanly first).
    pub fn set_voice_provider(
        &mut self,
        provider_id: &str,
        provider_name: &str,
        cx: &mut Context<Self>,
    ) {
        let was_active = matches!(
            self.voice_pill.state,
            VoiceState::Listening | VoiceState::Processing
        );
        if was_active {
            let _ = stop_voice_typing(&self.state);
        }
        let mut next = self.state.get_config();
        next.voice.provider = provider_id.to_string();
        if self.update_config(next, cx).is_ok() {
            if was_active {
                let _ = self.start_voice(cx);
            }
            self.set_feedback(
                true,
                format!("Switched STT provider to {provider_name}."),
                cx,
            );
        }
    }

    /// Switches active input method (`Phonetic` or `FixedLayout`), syncs tray, and notifies views.
    pub fn set_input_mode(
        &mut self,
        mode: InputMethodMode,
        cx: &mut Context<Self>,
    ) -> TypingStatus {
        let status = self.state.set_input_mode(mode);
        self.typing_status = status.clone();
        self.config = self.state.get_config();
        self.sync_tray();
        cx.notify();
        status
    }

    /// Toggles output character encoding (`Unicode` <-> `BijoyAnsi`), syncs tray, and notifies views.
    pub fn toggle_output_encoding(&mut self, cx: &mut Context<Self>) -> TypingStatus {
        let status = self.state.toggle_output_encoding();
        self.typing_status = status.clone();
        self.sync_tray();
        cx.notify();
        status
    }

    /// Sets candidate preview mode (`ClassicPreview` or `LiveInline`) and notifies views.
    pub fn set_preview_mode(
        &mut self,
        mode: TypingPreviewMode,
        cx: &mut Context<Self>,
    ) -> TypingStatus {
        let status = self.state.set_preview_mode(mode);
        self.typing_status = status.clone();
        self.config = self.state.get_config();
        self.sync_tray();
        cx.notify();
        status
    }

    /// Persists and applies `new_config` across all subsystems, updating store state and tray.
    pub fn update_config(
        &mut self,
        new_config: ArunConfig,
        cx: &mut Context<Self>,
    ) -> Result<ArunConfig, String> {
        match self.state.update_config(new_config) {
            Ok(saved) => {
                self.config = saved.clone();
                self.typing_status = self.state.get_typing_status();
                self.voice_pill = self.state.voice_runtime.get_status();
                self.voice_level = self.voice_pill.level;
                self.voice_speech_active = self.voice_pill.speech_active;
                self.sync_gpui_reduce_motion(cx);
                self.sync_tray();
                cx.notify();
                Ok(saved)
            }
            Err(err) => {
                self.feedback = Some((false, err.clone()));
                cx.notify();
                Err(err)
            }
        }
    }

    /// Resets configuration to [`ArunConfig::default()`], persists atomically, and notifies views.
    pub fn reset_config(&mut self, cx: &mut Context<Self>) -> Result<ArunConfig, String> {
        match self.state.reset_config() {
            Ok(saved) => {
                self.config = saved.clone();
                self.typing_status = self.state.get_typing_status();
                self.voice_pill = self.state.voice_runtime.get_status();
                self.voice_level = self.voice_pill.level;
                self.voice_speech_active = self.voice_pill.speech_active;
                self.feedback = Some((true, "Settings reset to defaults.".into()));
                self.sync_gpui_reduce_motion(cx);
                self.sync_tray();
                cx.notify();
                Ok(saved)
            }
            Err(err) => {
                self.feedback = Some((false, err.clone()));
                cx.notify();
                Err(err)
            }
        }
    }

    /// Selects phonetic candidate `index` and updates `candidate_state`.
    pub fn select_candidate(&mut self, index: usize, cx: &mut Context<Self>) -> Result<(), String> {
        let res = self.state.select_candidate(index);
        self.candidate_state = self.state.get_candidate_state();
        if let Err(err) = &res {
            self.feedback = Some((false, err.clone()));
        }
        cx.notify();
        res
    }

    /// Commits the currently selected candidate and updates `candidate_state`.
    pub fn commit_candidate(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let res = self.state.commit_candidate();
        self.candidate_state = self.state.get_candidate_state();
        if let Err(err) = &res {
            self.feedback = Some((false, err.clone()));
        }
        cx.notify();
        res
    }

    /// Dismisses active composition/prediction popup and updates `candidate_state`.
    pub fn dismiss_candidate(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let res = self.state.dismiss_candidate();
        self.candidate_state = self.state.get_candidate_state();
        if let Err(err) = &res {
            self.feedback = Some((false, err.clone()));
        }
        cx.notify();
        res
    }

    /// Commits prediction `index` (+ trailing space) and refreshes `candidate_state`.
    pub fn select_prediction(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let res = self.state.select_prediction(index);
        self.candidate_state = self.state.get_candidate_state();
        if let Err(err) = &res {
            self.feedback = Some((false, err.clone()));
        }
        cx.notify();
        res
    }

    /// Clears all learned n-gram history from SQLite and resets the in-memory predictor.
    pub fn clear_learned_history(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Result<PredictionStats, String> {
        let res = self.state.clear_learned_history();
        self.candidate_state = self.state.get_candidate_state();
        match &res {
            Ok(_) => self.feedback = Some((true, "Cleared learned typing history.".into())),
            Err(err) => self.feedback = Some((false, err.clone())),
        }
        cx.notify();
        res
    }

    /// Seeds the curated Bangla starter corpus into `learning.db`.
    pub fn seed_starter_prediction_db(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Result<PredictionStats, String> {
        let res = self.state.seed_starter_prediction_db();
        match &res {
            Ok(stats) => {
                self.feedback = Some((
                    true,
                    format!(
                        "Seeded Next-Word DB: {} words, {} bigrams, {} trigrams.",
                        stats.word_count, stats.bigram_count, stats.trigram_count
                    ),
                ));
            }
            Err(err) => self.feedback = Some((false, err.clone())),
        }
        cx.notify();
        res
    }

    /// Trains `learning.db` from pasted Bangla sentences/text.
    pub fn train_prediction_db_text(
        &mut self,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Result<(PredictionStats, usize), String> {
        let res = self.state.train_prediction_db_text(text);
        match &res {
            Ok((stats, count)) => {
                self.feedback = Some((
                    true,
                    format!(
                        "Trained {count} Bangla tokens into Next-Word DB ({} bigrams, {} trigrams total).",
                        stats.bigram_count, stats.trigram_count
                    ),
                ));
            }
            Err(err) => self.feedback = Some((false, err.clone())),
        }
        cx.notify();
        res
    }

    /// Imports a UTF-8 `.txt`/`.csv`/`.tsv` Bangla corpus file into `learning.db`.
    pub fn import_prediction_db_file(
        &mut self,
        path: &Path,
        cx: &mut Context<Self>,
    ) -> Result<(PredictionStats, usize), String> {
        let res = self.state.import_prediction_db_file(path);
        match &res {
            Ok((stats, count)) => {
                self.feedback = Some((
                    true,
                    format!(
                        "Imported {count} Bangla tokens from file ({} bigrams, {} trigrams total).",
                        stats.bigram_count, stats.trigram_count
                    ),
                ));
            }
            Err(err) => self.feedback = Some((false, err.clone())),
        }
        cx.notify();
        res
    }

    /// Adds a custom `(context -> next_word)` prediction rule into `learning.db`.
    pub fn add_custom_prediction_rule(
        &mut self,
        context: &str,
        next_word: &str,
        cx: &mut Context<Self>,
    ) -> Result<PredictionStats, String> {
        let res = self.state.add_custom_prediction_rule(context, next_word);
        match &res {
            Ok(_) => {
                self.feedback = Some((true, "Added custom next-word rule to DB.".into()));
            }
            Err(err) => self.feedback = Some((false, err.clone())),
        }
        cx.notify();
        res
    }

    /// Removes a learned unigram, bigram, or trigram entry from `learning.db`.
    pub fn remove_prediction_db_entry(
        &mut self,
        kind: &str,
        w1: &str,
        w2: &str,
        w3: &str,
        cx: &mut Context<Self>,
    ) -> Result<PredictionStats, String> {
        let res = self.state.remove_prediction_db_entry(kind, w1, w2, w3);
        match &res {
            Ok(_) => self.feedback = Some((true, "Removed entry from Next-Word DB.".into())),
            Err(err) => self.feedback = Some((false, err.clone())),
        }
        cx.notify();
        res
    }

    /// Lists top Next-Word DB entries and the SQLite DB path.
    pub fn list_prediction_db_entries(&self, limit: usize) -> Result<PredictionDbOverview, String> {
        self.state.list_prediction_db_entries(limit)
    }

    /// Opens the folder containing `learning.db` in File Explorer.
    pub fn open_prediction_db_folder(&self) -> Result<(), String> {
        self.state.open_prediction_db_folder()
    }

    /// Updates `prediction.learning_paused`, persists config, and notifies views.
    pub fn set_learning_paused(
        &mut self,
        paused: bool,
        cx: &mut Context<Self>,
    ) -> Result<ArunConfig, String> {
        match self.state.set_learning_paused(paused) {
            Ok(saved) => {
                self.config = saved.clone();
                self.typing_status = self.state.get_typing_status();
                self.sync_tray();
                cx.notify();
                Ok(saved)
            }
            Err(err) => {
                self.feedback = Some((false, err.clone()));
                cx.notify();
                Err(err)
            }
        }
    }

    /// Toggles the floating TopBar overlay without stealing foreground focus.
    pub fn toggle_topbar(&mut self, cx: &mut Context<Self>) -> bool {
        let visible = toggle_topbar_window(&self.state);
        self.topbar_visible = visible;
        cx.notify();
        visible
    }

    /// Shows the floating TopBar overlay without stealing focus.
    pub fn show_topbar(&mut self, cx: &mut Context<Self>) {
        show_topbar_window(&self.state);
        self.topbar_visible = self.state.is_topbar_visible();
        cx.notify();
    }

    /// Hides the floating TopBar overlay without stealing focus.
    pub fn hide_topbar(&mut self, cx: &mut Context<Self>) {
        hide_topbar_window(&self.state);
        self.topbar_visible = self.state.is_topbar_visible();
        cx.notify();
    }

    /// Docks the floating TopBar to `"top-center"`, `"top-left"`, `"top-right"`, or `"bottom-center"`.
    pub fn dock_topbar(&mut self, dock: &str, show: bool, cx: &mut Context<Self>) {
        dock_topbar_window(&self.state, dock, show);
        self.topbar_visible = self.state.is_topbar_visible();
        cx.notify();
    }

    /// Drags the floating TopBar by `(dx, dy)` physical pixels, clamped to the nearest monitor.
    pub fn move_topbar_by(&mut self, dx: i32, dy: i32, _cx: &mut Context<Self>) {
        move_topbar_by_window(&self.state, dx, dy);
    }

    /// Toggles the On-Screen Keyboard overlay without stealing foreground focus.
    pub fn toggle_osk(&mut self, cx: &mut Context<Self>) -> bool {
        let visible = toggle_osk_window(&self.state);
        self.osk_visible = visible;
        cx.notify();
        visible
    }

    /// Shows the On-Screen Keyboard overlay without stealing focus.
    pub fn show_osk(&mut self, cx: &mut Context<Self>) {
        show_osk_window(&self.state);
        self.osk_visible = self.state.is_osk_visible();
        cx.notify();
    }

    /// Hides the On-Screen Keyboard overlay without stealing focus.
    pub fn hide_osk(&mut self, cx: &mut Context<Self>) {
        hide_osk_window(&self.state);
        self.osk_visible = self.state.is_osk_visible();
        cx.notify();
    }

    /// Injects Bangla/English text from the On-Screen Keyboard into the foreground target.
    pub fn osk_inject_text(
        &mut self,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Result<TextEditDelta, String> {
        let res = process_osk_inject_text(&self.state, text);
        self.candidate_state = self.state.get_candidate_state();
        if let Err(err) = &res {
            self.feedback = Some((false, err.clone()));
        }
        cx.notify();
        res
    }

    /// Sends a virtual key (`"backspace"`, `"space"`, `"enter"`, `"tab"`) from the OSK.
    pub fn osk_send_key(&mut self, key: &str, cx: &mut Context<Self>) -> Result<u16, String> {
        let res = process_osk_send_key(&self.state, key);
        self.candidate_state = self.state.get_candidate_state();
        if let Err(err) = &res {
            self.feedback = Some((false, err.clone()));
        }
        cx.notify();
        res
    }

    /// Starts voice typing capture and shows the floating Voice Pill.
    pub fn start_voice(&mut self, cx: &mut Context<Self>) -> Result<VoicePillState, String> {
        if !self.config.voice.enabled {
            let mut next = self.config.clone();
            next.voice.enabled = true;
            let _ = self.update_config(next, cx);
        }
        let res = start_voice_typing(&self.state);
        self.sync_voice_snapshot(&res);
        cx.notify();
        res
    }

    /// Stops voice typing capture, flushes pending Push-to-Talk audio, and hides the Voice Pill.
    pub fn stop_voice(&mut self, cx: &mut Context<Self>) -> Result<VoicePillState, String> {
        let res = stop_voice_typing(&self.state);
        self.sync_voice_snapshot(&res);
        cx.notify();
        res
    }

    /// Toggles voice typing between listening and idle.
    pub fn toggle_voice(&mut self, cx: &mut Context<Self>) -> Result<VoicePillState, String> {
        if !self.config.voice.enabled {
            let mut next = self.config.clone();
            next.voice.enabled = true;
            let _ = self.update_config(next, cx);
        }
        let res = toggle_voice_typing(&self.state);
        self.sync_voice_snapshot(&res);
        cx.notify();
        res
    }

    /// Starts downloading `whisper-cli.exe` runtime (if missing) and/or a GGML Whisper model.
    pub fn start_whisper_download(
        &mut self,
        model_id: Option<String>,
        include_runtime: bool,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let res = start_whisper_download(&self.state, model_id, include_runtime);
        self.whisper_download = get_whisper_download_progress(&self.state);
        cx.notify();
        res
    }

    /// Cancels any active local Whisper model/runtime download.
    pub fn cancel_whisper_download(&mut self, cx: &mut Context<Self>) {
        cancel_whisper_download(&self.state);
        self.whisper_download = get_whisper_download_progress(&self.state);
        cx.notify();
    }

    /// Deletes a downloaded GGML Whisper model file from the local models directory.
    pub fn delete_whisper_model(
        &mut self,
        filename: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let res = remove_whisper_model(&self.state, filename);
        self.config = self.state.get_config();
        cx.notify();
        res
    }

    /// Opens the local Whisper models folder in File Explorer.
    pub fn open_whisper_models_folder(&self) -> Result<(), String> {
        open_whisper_models_folder(&self.state)
    }

    /// Dismisses any visible voice error banner and resets voice state to `Idle`.
    pub fn dismiss_voice_error(&mut self, cx: &mut Context<Self>) -> VoicePillState {
        let pill = dismiss_voice_error(&self.state);
        self.voice_level = pill.level;
        self.voice_speech_active = pill.speech_active;
        self.voice_pill = pill.clone();
        self.typing_status = self.state.get_typing_status();
        self.sync_tray();
        cx.notify();
        pill
    }

    /// Stores or clears the runtime-only Cloud Whisper API key in RAM (never written to disk).
    pub fn set_voice_api_key(
        &mut self,
        api_key: Option<String>,
        cx: &mut Context<Self>,
    ) -> VoicePillState {
        let pill = set_voice_api_key(&self.state, api_key);
        self.voice_pill = pill.clone();
        cx.notify();
        pill
    }

    /// Requests showing and focusing the main Settings Studio window.
    pub fn show_main_window(&self) {
        show_main_window(&self.state);
    }

    /// Requests hiding the main Settings Studio window (minimize to tray).
    pub fn hide_main_window(&self) {
        hide_main_window(&self.state);
    }

    /// Requests clean application shutdown and exit.
    pub fn request_exit(&self) {
        request_exit(&self.state);
    }

    fn sync_voice_snapshot(&mut self, res: &Result<VoicePillState, String>) {
        match res {
            Ok(pill) => {
                self.voice_level = pill.level;
                self.voice_speech_active = pill.speech_active;
                self.voice_pill = pill.clone();
            }
            Err(err) => {
                let pill = self.state.voice_runtime.get_status();
                self.voice_level = pill.level;
                self.voice_speech_active = pill.speech_active;
                self.voice_pill = pill;
                self.feedback = Some((false, err.clone()));
            }
        }
        self.typing_status = self.state.get_typing_status();
        self.sync_tray();
    }

    /// Applies an incoming [`RuntimeEvent`] onto this store and notifies GPUI views.
    fn apply_runtime_event(
        &mut self,
        event: RuntimeEvent,
        tray: Option<&ArunTray>,
        cx: &mut Context<Self>,
    ) {
        match event {
            RuntimeEvent::ConfigUpdated(cfg) => {
                self.config = cfg;
                self.voice_pill = self.state.voice_runtime.get_status();
                self.voice_level = self.voice_pill.level;
                self.voice_speech_active = self.voice_pill.speech_active;
                cx.notify();
            }
            RuntimeEvent::TypingStatusChanged(status) => {
                self.typing_status = status;
                if let Some(t) = tray.or(self.tray.as_deref()) {
                    t.sync_state(&self.typing_status);
                }
                cx.notify();
            }
            RuntimeEvent::CandidatesUpdated(popup) => {
                self.candidate_state = popup;
                cx.notify();
            }
            RuntimeEvent::HookEnvironmentChanged(hook_status) => {
                self.hook_status = hook_status;
                cx.notify();
            }
            RuntimeEvent::VoiceEvent(voice_event) => {
                match voice_event {
                    VoiceEvent::StateChanged { state } => {
                        self.voice_pill.state = state;
                        self.typing_status.voice_state = state;
                    }
                    VoiceEvent::AudioLevel {
                        level,
                        speech_active,
                    } => {
                        self.voice_level = level;
                        self.voice_speech_active = speech_active;
                        self.voice_pill.level = level;
                        self.voice_pill.speech_active = speech_active;
                    }
                    VoiceEvent::TranscriptInterim { text } => {
                        self.voice_pill.interim_text = text;
                    }
                    VoiceEvent::TranscriptFinal { text } => {
                        self.voice_pill.interim_text.clear();
                        self.voice_pill.final_text = text;
                        self.voice_pill.error_message = None;
                    }
                    VoiceEvent::Error { message } => {
                        self.voice_pill.state = VoiceState::Error;
                        self.voice_pill.error_message = Some(message);
                        self.typing_status.voice_state = VoiceState::Error;
                    }
                }
                cx.notify();
            }
            RuntimeEvent::VoiceStatusChanged(pill) => {
                self.voice_level = pill.level;
                self.voice_speech_active = pill.speech_active;
                self.voice_pill = pill;
                cx.notify();
            }
            RuntimeEvent::WhisperDownloadUpdated(progress) => {
                self.whisper_download = progress;
                self.config = self.state.get_config();
                cx.notify();
            }
            RuntimeEvent::OverlayVisibilityChanged {
                topbar_visible,
                osk_visible,
            } => {
                self.topbar_visible = topbar_visible;
                self.osk_visible = osk_visible;
                cx.notify();
            }
            RuntimeEvent::ShowMainWindow
            | RuntimeEvent::HideMainWindow
            | RuntimeEvent::ExitRequested => {}
        }
    }
}

/// Executes a Win32/GPUI [`OverlayCommand`] on the GPUI UI thread without activating overlays.
pub fn apply_overlay_command(
    cmd: OverlayCommand,
    handles: &WindowHandles,
    store: &Entity<ArunStore>,
    cx: &mut App,
) {
    if let Some(op) = apply_overlay_command_deferred(cmd, handles, store, cx) {
        op.execute();
    }
}

fn apply_overlay_command_deferred(
    cmd: OverlayCommand,
    handles: &WindowHandles,
    store: &Entity<ArunStore>,
    cx: &mut App,
) -> Option<Win32WindowOp> {
    match cmd {
        OverlayCommand::PositionCandidate {
            x,
            y,
            width,
            height,
            show,
        } => {
            let hwnd = handles.candidate.load(Ordering::Acquire);
            Some(Win32WindowOp::SetOverlay {
                hwnd,
                x,
                y,
                width,
                height,
                show,
            })
        }
        OverlayCommand::HideCandidate => {
            let hwnd = handles.candidate.load(Ordering::Acquire);
            Some(Win32WindowOp::HideOverlay(hwnd))
        }
        OverlayCommand::PositionVoice {
            x,
            y,
            width,
            height,
            show,
        } => {
            let hwnd = handles.voice.load(Ordering::Acquire);
            if hwnd != 0 {
                return Some(Win32WindowOp::SetOverlay {
                    hwnd,
                    x,
                    y,
                    width,
                    height,
                    show,
                });
            }
            ensure_overlay_and_position(
                ArunWindowKind::Voice,
                store,
                OverlayBounds {
                    x,
                    y,
                    width,
                    height,
                    show,
                },
                cx,
            );
            None
        }
        OverlayCommand::HideVoice => {
            let hwnd = handles.voice.load(Ordering::Acquire);
            Some(Win32WindowOp::HideOverlay(hwnd))
        }
        OverlayCommand::PositionTopBar {
            x,
            y,
            width,
            height,
            show,
        } => {
            if show {
                store.update(cx, |s, cx| {
                    if !s.topbar_visible {
                        s.topbar_visible = true;
                        cx.notify();
                    }
                });
            }
            let hwnd = handles.topbar.load(Ordering::Acquire);
            if hwnd != 0 {
                return Some(Win32WindowOp::SetOverlay {
                    hwnd,
                    x,
                    y,
                    width,
                    height,
                    show,
                });
            }
            ensure_overlay_and_position(
                ArunWindowKind::TopBar,
                store,
                OverlayBounds {
                    x,
                    y,
                    width,
                    height,
                    show,
                },
                cx,
            );
            None
        }
        OverlayCommand::HideTopBar => {
            let hwnd = handles.topbar.load(Ordering::Acquire);
            store.update(cx, |s, cx| {
                if s.topbar_visible {
                    s.topbar_visible = false;
                    cx.notify();
                }
            });
            Some(Win32WindowOp::HideOverlay(hwnd))
        }
        OverlayCommand::PositionOsk {
            x,
            y,
            width,
            height,
            show,
        } => {
            if show {
                store.update(cx, |s, cx| {
                    if !s.osk_visible {
                        s.osk_visible = true;
                        cx.notify();
                    }
                });
            }
            let hwnd = handles.osk.load(Ordering::Acquire);
            if hwnd != 0 {
                return Some(Win32WindowOp::SetOverlay {
                    hwnd,
                    x,
                    y,
                    width,
                    height,
                    show,
                });
            }
            ensure_overlay_and_position(
                ArunWindowKind::OnScreenKeyboard,
                store,
                OverlayBounds {
                    x,
                    y,
                    width,
                    height,
                    show,
                },
                cx,
            );
            None
        }
        OverlayCommand::HideOsk => {
            let hwnd = handles.osk.load(Ordering::Acquire);
            store.update(cx, |s, cx| {
                if s.osk_visible {
                    s.osk_visible = false;
                    cx.notify();
                }
            });
            Some(Win32WindowOp::HideOverlay(hwnd))
        }
        OverlayCommand::ShowMainWindow => {
            let hwnd = handles.main.load(Ordering::Acquire);
            if hwnd != 0 {
                Some(Win32WindowOp::ShowMain(hwnd))
            } else {
                ensure_main_window_and_focus(store, cx);
                None
            }
        }
        OverlayCommand::HideMainWindow => {
            let hwnd = handles.main.load(Ordering::Acquire);
            Some(Win32WindowOp::HideMain(hwnd))
        }
        OverlayCommand::ExitApp => {
            let state = store.read(cx).state.clone();
            state.shutdown_live_hooks();
            cx.quit();
            None
        }
    }
}

/// Forwards tray actions from `tray_rx` into the unified `bridge_tx` without polling.
pub fn spawn_tray_forwarder(
    tray_rx: async_channel::Receiver<TrayAction>,
    bridge_tx: async_channel::Sender<BridgeMessage>,
    cx: &mut App,
) {
    cx.spawn(async move |_cx: &mut AsyncApp| {
        while let Ok(action) = tray_rx.recv().await {
            if bridge_tx.send(BridgeMessage::Tray(action)).await.is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Triggers an asynchronous off-thread load of the Windows desktop wallpaper.
pub fn spawn_wallpaper_refresh(bridge_tx: async_channel::Sender<BridgeMessage>) {
    let _ = std::thread::Builder::new()
        .name("arun-wallpaper-load".into())
        .spawn(move || {
            let snap = crate::platform::load_blurred_wallpaper();
            let _ = bridge_tx.send_blocking(BridgeMessage::WallpaperLoaded(snap));
        });
}

/// Schedules an automatic background GitHub Release check on startup after a short delay
/// so Windows login networking settles first without delaying app startup.
pub fn spawn_startup_update_check(bridge_tx: async_channel::Sender<BridgeMessage>, is_portable: bool) {
    spawn_update_check(bridge_tx, is_portable, Some(Duration::from_secs(3)), true);
}

fn spawn_update_check(
    bridge_tx: async_channel::Sender<BridgeMessage>,
    is_portable: bool,
    delay: Option<Duration>,
    automatic: bool,
) {
    let _ = std::thread::Builder::new()
        .name("arun-update-check".into())
        .spawn(move || {
            if let Some(wait) = delay {
                std::thread::sleep(wait);
            }
            let status = match check_for_github_update(is_portable) {
                Ok(UpdateCheckOutcome::UpToDate {
                    current_version, ..
                }) => UpdateStatus::UpToDate { current_version },
                Ok(UpdateCheckOutcome::Available(info)) => UpdateStatus::Available(info),
                Err(err) => UpdateStatus::Error(err),
            };
            let _ = bridge_tx.send_blocking(BridgeMessage::Update(UpdateBridgeEvent::Status {
                status,
                automatic,
            }));
        });
}

/// Spawns the event-driven GPUI bridge loop consuming [`BridgeMessage`] without idle polling.
pub fn start_bridge_loop(
    rx: async_channel::Receiver<BridgeMessage>,
    bridge_tx: async_channel::Sender<BridgeMessage>,
    store: Entity<ArunStore>,
    tray: Option<Rc<ArunTray>>,
    cx: &mut App,
) {
    let bridge_tx_for_store = bridge_tx.clone();
    if let Some(tray_ref) = &tray {
        let tray_clone = Rc::clone(tray_ref);
        store.update(cx, |s, cx| {
            s.set_bridge_sender(bridge_tx_for_store);
            s.set_tray(Some(tray_clone));
            s.sync_gpui_reduce_motion(cx);
        });
    } else {
        store.update(cx, |s, cx| {
            s.set_bridge_sender(bridge_tx_for_store);
            s.sync_gpui_reduce_motion(cx);
        });
    }

    let handles = store.read(cx).handles.clone();
    cx.spawn(async move |cx: &mut AsyncApp| {
        while let Ok(msg) = rx.recv().await {
            let handles_ref = Arc::clone(&handles);
            let tray_opt = tray.clone();
            let store_ref = store.clone();
            let tx_ref = bridge_tx.clone();
            let (should_exit, pending_op) = cx.update(|cx| match msg {
                BridgeMessage::Runtime(event) => {
                    let is_exit = matches!(event, RuntimeEvent::ExitRequested);
                    store_ref.update(cx, |s, cx| {
                        s.apply_runtime_event(event, tray_opt.as_deref(), cx);
                    });
                    (is_exit, None)
                }
                BridgeMessage::Overlay(cmd) => {
                    let is_exit = matches!(cmd, OverlayCommand::ExitApp);
                    let op = apply_overlay_command_deferred(cmd, &handles_ref, &store_ref, cx);
                    (is_exit, op)
                }
                BridgeMessage::Tray(action) => {
                    apply_tray_action(action, &handles_ref, &store_ref, tray_opt.as_deref(), cx)
                }
                BridgeMessage::SystemWatch(event) => {
                    match event {
                        SystemWatchEvent::LookChanged => {
                            store_ref.update(cx, |s, cx| s.refresh_system_look(cx));
                        }
                        SystemWatchEvent::WallpaperChanged => {
                            spawn_wallpaper_refresh(tx_ref);
                        }
                    }
                    (false, None)
                }
                BridgeMessage::WallpaperLoaded(snap) => {
                    store_ref.update(cx, |s, cx| s.set_wallpaper(snap, cx));
                    (false, None)
                }
                BridgeMessage::Update(evt) => {
                    apply_update_bridge_event(evt, &handles_ref, &store_ref, cx)
                }
            });
            if let Some(op) = pending_op {
                op.execute();
            }
            if should_exit {
                break;
            }
        }
    })
    .detach();
}

fn apply_update_bridge_event(
    evt: UpdateBridgeEvent,
    handles: &WindowHandles,
    store: &Entity<ArunStore>,
    cx: &mut App,
) -> (bool, Option<Win32WindowOp>) {
    match evt {
        UpdateBridgeEvent::Status { status, automatic } => match status {
            UpdateStatus::Available(info) => {
                let version_label = info.latest_version.clone();
                store.update(cx, |s, cx| {
                    s.last_available_update = Some(info.clone());
                    s.update_status = UpdateStatus::Available(info);
                    s.update_prompt_open = true;
                    s.feedback = Some((
                        true,
                        format!("ARUN v{version_label} is available on GitHub."),
                    ));
                    cx.notify();
                });
                if automatic {
                    let hwnd = handles.main.load(Ordering::Acquire);
                    if hwnd != 0 {
                        return (false, Some(Win32WindowOp::ShowMain(hwnd)));
                    }
                    ensure_main_window_and_focus(store, cx);
                }
                (false, None)
            }
            UpdateStatus::UpToDate { current_version } => {
                store.update(cx, |s, cx| {
                    s.last_available_update = None;
                    s.update_status = UpdateStatus::UpToDate {
                        current_version: current_version.clone(),
                    };
                    if !automatic {
                        s.feedback = Some((
                            true,
                            format!("ARUN v{current_version} is up to date."),
                        ));
                    }
                    cx.notify();
                });
                (false, None)
            }
            UpdateStatus::Error(err) => {
                if automatic {
                    tracing::debug!(error = %err, "startup background update check skipped");
                    store.update(cx, |s, cx| {
                        if matches!(s.update_status, UpdateStatus::Checking) {
                            s.update_status = UpdateStatus::Idle;
                            cx.notify();
                        }
                    });
                } else {
                    store.update(cx, |s, cx| {
                        s.update_status = UpdateStatus::Error(err.clone());
                        s.feedback = Some((false, err));
                        cx.notify();
                    });
                }
                (false, None)
            }
            other => {
                store.update(cx, |s, cx| {
                    s.update_status = other;
                    cx.notify();
                });
                (false, None)
            }
        },
        UpdateBridgeEvent::ReadyToInstall {
            version,
            installer_path,
        } => {
            let (state, guard_arc) = {
                let s = store.read(cx);
                (s.state.clone(), s.instance_guard.clone())
            };
            state.shutdown_live_hooks();
            if let Some(lock) = guard_arc {
                if let Ok(mut slot) = lock.lock() {
                    slot.take();
                }
            }
            match launch_downloaded_installer(&installer_path) {
                Ok(()) => {
                    store.update(cx, |s, cx| {
                        s.update_status = UpdateStatus::ReadyToInstall {
                            version,
                            installer_path,
                        };
                        cx.notify();
                    });
                    cx.quit();
                    (true, None)
                }
                Err(err) => {
                    store.update(cx, |s, cx| {
                        s.update_status = UpdateStatus::Error(err.clone());
                        s.feedback = Some((false, err));
                        cx.notify();
                    });
                    (false, None)
                }
            }
        }
    }
}

fn apply_tray_action(
    action: TrayAction,
    handles: &WindowHandles,
    store: &Entity<ArunStore>,
    tray: Option<&ArunTray>,
    cx: &mut App,
) -> (bool, Option<Win32WindowOp>) {
    match action {
        TrayAction::ToggleLanguage => {
            let status = store.update(cx, |s, cx| s.toggle_language(cx));
            if let Some(t) = tray {
                t.sync_state(&status);
            }
            (false, None)
        }
        TrayAction::ToggleTopBar => {
            store.update(cx, |s, cx| {
                s.toggle_topbar(cx);
            });
            (false, None)
        }
        TrayAction::ToggleOsk => {
            store.update(cx, |s, cx| {
                s.toggle_osk(cx);
            });
            (false, None)
        }
        TrayAction::VoiceTyping => {
            let state = store.read(cx).state.clone();
            handle_tray_voice_typing(&state);
            let status = store.update(cx, |s, cx| {
                s.sync_from_runtime(cx);
                s.typing_status.clone()
            });
            if let Some(t) = tray {
                t.sync_state(&status);
            }
            (false, None)
        }
        TrayAction::ShowMainWindow => {
            let hwnd = handles.main.load(Ordering::Acquire);
            if hwnd != 0 {
                (false, Some(Win32WindowOp::ShowMain(hwnd)))
            } else {
                ensure_main_window_and_focus(store, cx);
                (false, None)
            }
        }
        TrayAction::Exit => {
            let state = store.read(cx).state.clone();
            state.shutdown_live_hooks();
            cx.quit();
            (true, None)
        }
    }
}

fn set_overlay_bounds(hwnd: isize, x: i32, y: i32, width: i32, height: i32, show: bool) {
    #[cfg(windows)]
    arun_hook::window::set_overlay_bounds_no_activate(hwnd, x, y, width, height, show);
    #[cfg(not(windows))]
    let _ = (hwnd, x, y, width, height, show);
}

fn hide_overlay_window(hwnd: isize) {
    #[cfg(windows)]
    arun_hook::window::hide_overlay(hwnd);
    #[cfg(not(windows))]
    let _ = hwnd;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_sink_try_send_never_blocks_and_preserves_order() {
        let (tx, rx) = async_channel::unbounded();
        let sink = GpuiRuntimeSink::new(tx);

        sink.emit(RuntimeEvent::ShowMainWindow);
        sink.dispatch_overlay(OverlayCommand::HideCandidate);
        sink.emit(RuntimeEvent::ExitRequested);

        assert!(matches!(
            rx.try_recv().unwrap(),
            BridgeMessage::Runtime(RuntimeEvent::ShowMainWindow)
        ));
        assert!(matches!(
            rx.try_recv().unwrap(),
            BridgeMessage::Overlay(OverlayCommand::HideCandidate)
        ));
        assert!(matches!(
            rx.try_recv().unwrap(),
            BridgeMessage::Runtime(RuntimeEvent::ExitRequested)
        ));
    }

    #[test]
    fn studio_tabs_cover_all_11_panels() {
        assert_eq!(StudioTab::ALL.len(), 11);
        assert_eq!(StudioTab::default(), StudioTab::Dashboard);
        for tab in StudioTab::ALL {
            assert!(!tab.label().is_empty());
        }
    }

    #[test]
    fn arun_store_new_disables_webview_and_mirrors_initial_state() {
        let dir = std::env::temp_dir().join(format!("arun_gpui_store_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let state = Arc::new(AppState::initialize(dir.join("config.json"), None).unwrap());
        let handles = Arc::new(WindowHandles::default());
        let store = ArunStore::new(Arc::clone(&state), handles, true);

        assert!(!state.voice_runtime.is_webview_available());
        assert!(store.system_is_dark);
        assert_eq!(store.active_tab, StudioTab::Dashboard);
        assert_eq!(store.typing_status, state.get_typing_status());
        assert_eq!(store.config, state.get_config());
        assert!(!store.topbar_visible);
        assert!(!store.osk_visible);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
