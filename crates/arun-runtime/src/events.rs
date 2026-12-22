//! UI-agnostic runtime event and overlay command contracts for অরুণ : ARUN.

use std::sync::atomic::{AtomicIsize, Ordering};

use arun_core::{ArunConfig, VoiceEvent};
use arun_voice::WhisperDownloadProgress;

use crate::state::{CandidatePopupState, HookEnvironmentStatus, TypingStatus};
use crate::voice_runtime::VoicePillState;

/// Registered Win32 window handles (`HWND` as `isize`) across all 5 ARUN windows.
#[derive(Debug, Default)]
pub struct WindowHandles {
    pub main: AtomicIsize,
    pub candidate: AtomicIsize,
    pub voice: AtomicIsize,
    pub topbar: AtomicIsize,
    pub osk: AtomicIsize,
}

impl WindowHandles {
    /// Registers all non-zero HWNDs with `arun_hook::HookFilterState`.
    pub fn register_with_filter(&self, filter: &arun_hook::HookFilterState) {
        for slot in [
            &self.candidate,
            &self.voice,
            &self.main,
            &self.topbar,
            &self.osk,
        ] {
            let hwnd = slot.load(Ordering::Acquire);
            if hwnd != 0 {
                filter.register_arun_hwnd(hwnd);
            }
        }
    }
}

/// High-level state update events emitted by `arun-runtime` to any UI host (GPUI, tray, tests).
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum RuntimeEvent {
    ConfigUpdated(ArunConfig),
    TypingStatusChanged(TypingStatus),
    CandidatesUpdated(CandidatePopupState),
    HookEnvironmentChanged(HookEnvironmentStatus),
    VoiceEvent(VoiceEvent),
    VoiceStatusChanged(VoicePillState),
    WhisperDownloadUpdated(WhisperDownloadProgress),
    OverlayVisibilityChanged {
        topbar_visible: bool,
        osk_visible: bool,
    },
    ShowMainWindow,
    HideMainWindow,
    ExitRequested,
}

/// Non-blocking Win32/GPUI overlay positioning and visibility commands dispatched onto the UI thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayCommand {
    PositionCandidate {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        show: bool,
    },
    HideCandidate,
    PositionVoice {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        show: bool,
    },
    HideVoice,
    PositionTopBar {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        show: bool,
    },
    HideTopBar,
    PositionOsk {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        show: bool,
    },
    HideOsk,
    ShowMainWindow,
    HideMainWindow,
    ExitApp,
}

/// Sink implemented by the desktop UI shell (GPUI) or headless test harnesses to receive runtime updates.
pub trait RuntimeEventSink: Send + Sync + 'static {
    /// Emits a [`RuntimeEvent`] without blocking the caller thread.
    fn emit(&self, event: RuntimeEvent);

    /// Dispatches an [`OverlayCommand`] onto the UI window thread without blocking the IME worker.
    fn dispatch_overlay(&self, cmd: OverlayCommand);
}

/// Default no-op sink used by unit tests and headless runs.
#[derive(Debug, Default)]
pub struct NoopEventSink;

impl RuntimeEventSink for NoopEventSink {
    fn emit(&self, _event: RuntimeEvent) {}

    fn dispatch_overlay(&self, _cmd: OverlayCommand) {}
}
