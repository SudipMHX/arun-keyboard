//! Desktop overlay management, layout import, phonetic preview, dictionary editors,
//! Bangla conversion/spell-check tools, theme presets, and diagnostics for অরুণ : ARUN.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use arun_core::{
    bijoy_to_unicode, unicode_to_bijoy, CandidateItem, TextEditDelta, TypingLanguage, DARI,
    DOUBLE_DARI, ZWJ, ZWNJ,
};
use arun_hook::HotkeyBinding;
use arun_layouts::{
    list_builtins, load_builtin, load_builtin_by_id, parse_avrolayout_xml, BuiltInLayout,
    LayoutDefinition, LayoutMetadata,
};
use arun_phonetic::{AutoCorrectDict, PhoneticSession, MAX_RAW_BUFFER_CHARS};
use arun_predict::{PhoneticSearchEngine, SpellChecker, WordDictionary};
use arun_voice::LocalWhisperProvider;
use serde::{Deserialize, Serialize};

use crate::events::{OverlayCommand, RuntimeEvent};
use crate::ime_worker::encode_output;
use crate::state::{AppState, TypingStatus};

const TOPBAR_LOGICAL_WIDTH: i32 = 174;
const TOPBAR_LOGICAL_HEIGHT: i32 = 42;
const TOPBAR_DOCK_MARGIN: i32 = 12;

const OSK_LOGICAL_WIDTH: i32 = 780;
const OSK_LOGICAL_HEIGHT: i32 = 320;
const OSK_BOTTOM_MARGIN: i32 = 24;

const SPELL_MAX_SUGGESTIONS: usize = 10;

/// Maximum number of Unicode scalar values accepted by [`check_spelling`] per call.
pub const MAX_SPELL_CHECK_INPUT_CHARS: usize = 100_000;

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Summary metadata for a keyboard layout returned by `list_layouts` and `import_avrolayout_xml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutSummary {
    pub id: String,
    pub name: String,
    pub version: String,
    pub developer: String,
    pub comment: String,
    pub is_builtin: bool,
    pub is_phonetic: bool,
}

/// Serializable autocorrect entry returned by `search_autocorrect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoCorrectEntryDto {
    pub key: String,
    pub replacement: String,
}

/// Misspelled token and ranked suggestions returned by `check_spelling`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MisspelledTokenDto {
    pub word: String,
    pub start_char: usize,
    pub end_char: usize,
    pub suggestions: Vec<String>,
}

/// Bangla spell-check report returned by `check_spelling`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellCheckReport {
    pub total_tokens: usize,
    pub misspelled: Vec<MisspelledTokenDto>,
}

/// Runtime paths and dictionary diagnostics returned by `get_diagnostic_info`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticInfo {
    pub version: String,
    pub platform: String,
    pub config_path: String,
    pub learning_db_path: Option<String>,
    pub personal_dict_path: Option<String>,
    pub layouts_dir: String,
    pub models_dir: String,
    pub dictionary_word_count: usize,
}

/// Formats the system tray tooltip for the current [`TypingStatus`].
pub fn format_tray_tooltip(status: &TypingStatus) -> &'static str {
    match status.language {
        TypingLanguage::Bangla => "Arun — বাংলা Mode",
        TypingLanguage::English => "Arun — English Mode",
    }
}

/// Formats the active language status menu item label for the current [`TypingStatus`].
pub fn format_tray_status_label(status: &TypingStatus) -> &'static str {
    match status.language {
        TypingLanguage::Bangla => "● বাংলা Active",
        TypingLanguage::English => "● English Active",
    }
}

/// Resolves the default voice models root directory (`%LOCALAPPDATA%/arun/models` on Windows).
pub fn default_models_root_dir() -> PathBuf {
    let whisper_dir = LocalWhisperProvider::default().models_dir().to_path_buf();
    whisper_dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or(whisper_dir)
}

/// Resolves an asset path relative to `resource_dir` (if provided), executable directory,
/// workspace root, or current working directory.
pub fn resolve_asset_with_resource_dir(
    resource_dir: Option<&Path>,
    relative: &str,
) -> Option<PathBuf> {
    if let Some(res_dir) = resource_dir {
        let direct = res_dir.join(relative);
        if direct.exists() {
            return Some(direct);
        }
        let stripped = relative.strip_prefix("assets/").unwrap_or(relative);
        let under_res = res_dir.join(stripped);
        if under_res.exists() {
            return Some(under_res);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(relative);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    // `crates/arun-runtime` is two levels below the workspace root.
    let workspace_asset = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative);
    if workspace_asset.exists() {
        return Some(workspace_asset);
    }

    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join(relative);
        if candidate.exists() {
            return Some(candidate);
        }
    }

    None
}

/// Resolves an asset path relative to the executable, workspace root, or current working directory.
pub fn resolve_workspace_or_cwd_asset(relative: &str) -> Option<PathBuf> {
    resolve_asset_with_resource_dir(None, relative)
}

/// Atomically writes UTF-8 text to `path` via a temporary file and rename.
pub fn write_text_atomic(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("failed to create directory: {e}"))?;
        }
    }

    let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("arun-tmp");
    let tmp_name = format!(".{file_name}.{}.{seq}.tmp", std::process::id());
    let tmp_path = match path.parent() {
        Some(parent) => parent.join(tmp_name),
        None => PathBuf::from(tmp_name),
    };

    let write_res = (|| -> std::io::Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("failed to write {}: {err}", path.display()));
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("failed to save {}: {err}", path.display()));
    }

    Ok(())
}

fn is_arun_window_hwnd(state: &AppState, hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    if hwnd == state.topbar_hwnd.load(Ordering::Acquire)
        || hwnd == state.osk_hwnd.load(Ordering::Acquire)
        || hwnd == state.voice_runtime.voice_hwnd()
    {
        return true;
    }
    if let Some(handles) = state.window_handles() {
        for slot in [
            &handles.main,
            &handles.candidate,
            &handles.voice,
            &handles.topbar,
            &handles.osk,
        ] {
            if slot.load(Ordering::Acquire) == hwnd {
                return true;
            }
        }
    }
    false
}

/// Computes physical screen `(x, y)` for docking an overlay inside `work_area`.
pub fn compute_dock_position(
    dock: &str,
    width: i32,
    height: i32,
    work_area: (i32, i32, i32, i32),
    margin: i32,
) -> (i32, i32) {
    let (wa_left, wa_top, wa_right, wa_bottom) = work_area;
    let w = width.max(0);
    let h = height.max(0);
    let m = margin.max(0);

    let (raw_x, raw_y) = match dock.trim().to_ascii_lowercase().as_str() {
        "top-left" => (wa_left + m, wa_top + m),
        "top-right" => (wa_right - w - m, wa_top + m),
        "bottom-center" => (wa_left + ((wa_right - wa_left - w) / 2), wa_bottom - h - m),
        _ => (wa_left + ((wa_right - wa_left - w) / 2), wa_top + m),
    };

    let max_x = (wa_right - w).max(wa_left);
    let max_y = (wa_bottom - h).max(wa_top);
    (raw_x.clamp(wa_left, max_x), raw_y.clamp(wa_top, max_y))
}

#[cfg(windows)]
fn resolve_overlay_size_and_dpi(hwnd: isize, logical_w: i32, logical_h: i32) -> (i32, i32, u32) {
    let dpi = if hwnd != 0 {
        arun_hook::caret::window_dpi(hwnd)
    } else {
        96
    };
    let (w, h) = match arun_hook::window::window_size(hwnd) {
        Some((pw, ph)) if pw > 0 && ph > 0 => (pw, ph),
        _ => arun_hook::CaretPosition::logical_size_to_physical(logical_w, logical_h, dpi),
    };
    (w, h, dpi)
}

/// Docks the floating TopBar window to `"top-center"`, `"top-left"`, `"top-right"`, or `"bottom-center"`.
pub fn dock_topbar_window(state: &AppState, dock: &str, show: bool) {
    #[cfg(windows)]
    let (x, y, w, h) = {
        let hwnd = state.topbar_hwnd.load(Ordering::Acquire);
        let (w, h, dpi) =
            resolve_overlay_size_and_dpi(hwnd, TOPBAR_LOGICAL_WIDTH, TOPBAR_LOGICAL_HEIGHT);
        let scale = arun_hook::CaretPosition::scale_factor_for_dpi(dpi);
        let margin = ((f64::from(TOPBAR_DOCK_MARGIN)) * scale).round() as i32;

        let work_area = if hwnd != 0 && state.topbar_positioned.load(Ordering::Acquire) {
            arun_hook::window::get_window_rect(hwnd)
                .and_then(|(l, t, r, b)| {
                    arun_hook::monitor_work_area_for_point((l + r) / 2, (t + b) / 2)
                })
                .or_else(|| arun_hook::monitor_work_area_for_point(0, 0))
        } else {
            arun_hook::monitor_work_area_for_point(0, 0)
        }
        .unwrap_or((0, 0, 1920, 1040));

        let (x, y) = compute_dock_position(dock, w, h, work_area, margin);
        (x, y, w, h)
    };
    #[cfg(not(windows))]
    let (x, y, w, h) = {
        let (x, y) = compute_dock_position(
            dock,
            TOPBAR_LOGICAL_WIDTH,
            TOPBAR_LOGICAL_HEIGHT,
            (0, 0, 1920, 1040),
            TOPBAR_DOCK_MARGIN,
        );
        (x, y, TOPBAR_LOGICAL_WIDTH, TOPBAR_LOGICAL_HEIGHT)
    };

    state
        .event_sink()
        .dispatch_overlay(OverlayCommand::PositionTopBar {
            x,
            y,
            width: w,
            height: h,
            show,
        });
    state.topbar_positioned.store(true, Ordering::Release);

    if show {
        state.set_topbar_visible(true);
    }
}

/// Shows the floating TopBar without stealing focus.
pub fn show_topbar_window(state: &AppState) {
    if !state.topbar_positioned.load(Ordering::Acquire) {
        dock_topbar_window(state, "top-center", true);
        return;
    }

    #[cfg(windows)]
    let (x, y, w, h) = {
        let hwnd = state.topbar_hwnd.load(Ordering::Acquire);
        if hwnd != 0 {
            if let Some((l, t, r, b)) = arun_hook::window::get_window_rect(hwnd) {
                let w = (r - l).max(1);
                let h = (b - t).max(1);
                let (cx, cy) = if let Some(work_area) =
                    arun_hook::monitor_work_area_for_point(l + w / 2, t + h / 2)
                        .or_else(|| arun_hook::monitor_work_area_for_point(0, 0))
                {
                    arun_hook::window::clamp_overlay_to_work_area(l, t, w, h, work_area)
                } else {
                    (l, t)
                };
                (cx, cy, w, h)
            } else {
                (24, 24, TOPBAR_LOGICAL_WIDTH, TOPBAR_LOGICAL_HEIGHT)
            }
        } else {
            (24, 24, TOPBAR_LOGICAL_WIDTH, TOPBAR_LOGICAL_HEIGHT)
        }
    };
    #[cfg(not(windows))]
    let (x, y, w, h) = (24, 24, TOPBAR_LOGICAL_WIDTH, TOPBAR_LOGICAL_HEIGHT);

    state
        .event_sink()
        .dispatch_overlay(OverlayCommand::PositionTopBar {
            x,
            y,
            width: w,
            height: h,
            show: true,
        });
    state.set_topbar_visible(true);
}

/// Hides the floating TopBar without altering foreground focus.
pub fn hide_topbar_window(state: &AppState) {
    state
        .event_sink()
        .dispatch_overlay(OverlayCommand::HideTopBar);
    state.set_topbar_visible(false);
}

/// Toggles TopBar visibility without stealing focus and returns the new visible flag.
pub fn toggle_topbar_window(state: &AppState) -> bool {
    if state.is_topbar_visible() {
        hide_topbar_window(state);
        false
    } else {
        show_topbar_window(state);
        true
    }
}

/// Moves the TopBar to physical `(x, y)` clamped within the nearest monitor work area.
pub fn set_topbar_position_window(state: &AppState, x: i32, y: i32) {
    #[cfg(windows)]
    let (cx, cy, w, h) = {
        let hwnd = state.topbar_hwnd.load(Ordering::Acquire);
        let (w, h, _) =
            resolve_overlay_size_and_dpi(hwnd, TOPBAR_LOGICAL_WIDTH, TOPBAR_LOGICAL_HEIGHT);
        let (cx, cy) = if let Some(work_area) =
            arun_hook::monitor_work_area_for_point(x + w / 2, y + h / 2)
                .or_else(|| arun_hook::monitor_work_area_for_point(0, 0))
        {
            arun_hook::window::clamp_overlay_to_work_area(x, y, w, h, work_area)
        } else {
            (x, y)
        };
        (cx, cy, w, h)
    };
    #[cfg(not(windows))]
    let (cx, cy, w, h) = (x, y, TOPBAR_LOGICAL_WIDTH, TOPBAR_LOGICAL_HEIGHT);

    let show = state.is_topbar_visible();
    state
        .event_sink()
        .dispatch_overlay(OverlayCommand::PositionTopBar {
            x: cx,
            y: cy,
            width: w,
            height: h,
            show,
        });
    state.topbar_positioned.store(true, Ordering::Release);
}

/// Drags the TopBar by `(dx, dy)` physical pixels, clamped to monitor work area.
pub fn move_topbar_by_window(state: &AppState, dx: i32, dy: i32) {
    #[cfg(windows)]
    {
        let hwnd = state.topbar_hwnd.load(Ordering::Acquire);
        if let Some((left, top, right, bottom)) = arun_hook::window::get_window_rect(hwnd) {
            let width = (right - left).max(1);
            let height = (bottom - top).max(1);
            let target_x = left.saturating_add(dx);
            let target_y = top.saturating_add(dy);
            let center_x = target_x.saturating_add(width / 2);
            let center_y = target_y.saturating_add(height / 2);
            let (clamped_x, clamped_y) = if let Some(work_area) =
                arun_hook::monitor_work_area_for_point(center_x, center_y)
                    .or_else(|| arun_hook::monitor_work_area_for_point(left, top))
            {
                arun_hook::window::clamp_overlay_to_work_area(
                    target_x, target_y, width, height, work_area,
                )
            } else {
                (target_x, target_y)
            };
            let show = state.is_topbar_visible();
            state
                .event_sink()
                .dispatch_overlay(OverlayCommand::PositionTopBar {
                    x: clamped_x,
                    y: clamped_y,
                    width,
                    height,
                    show,
                });
            state.topbar_positioned.store(true, Ordering::Release);
            return;
        }
    }
    let _ = (dx, dy);
}

/// Shows the On-Screen Keyboard overlay without stealing focus.
pub fn show_osk_window(state: &AppState) {
    #[cfg(windows)]
    let (x, y, w, h) = {
        let hwnd = state.osk_hwnd.load(Ordering::Acquire);
        if !state.osk_positioned.load(Ordering::Acquire) {
            let (w, h, dpi) =
                resolve_overlay_size_and_dpi(hwnd, OSK_LOGICAL_WIDTH, OSK_LOGICAL_HEIGHT);
            let scale = arun_hook::CaretPosition::scale_factor_for_dpi(dpi);
            let margin = ((f64::from(OSK_BOTTOM_MARGIN)) * scale).round() as i32;
            let fg = arun_hook::caret::foreground_window_hwnd();
            let work_area = arun_hook::caret::resolve_caret_and_work_area(fg)
                .fallback_rect
                .and_then(|(l, t, r, b)| {
                    arun_hook::monitor_work_area_for_point((l + r) / 2, (t + b) / 2)
                })
                .or_else(|| arun_hook::monitor_work_area_for_point(0, 0))
                .unwrap_or((0, 0, 1920, 1040));
            let (x, y) = compute_dock_position("bottom-center", w, h, work_area, margin);
            state.osk_positioned.store(true, Ordering::Release);
            (x, y, w, h)
        } else if hwnd != 0 {
            if let Some((l, t, r, b)) = arun_hook::window::get_window_rect(hwnd) {
                let w = (r - l).max(1);
                let h = (b - t).max(1);
                let (cx, cy) = if let Some(work_area) =
                    arun_hook::monitor_work_area_for_point(l + w / 2, t + h / 2)
                        .or_else(|| arun_hook::monitor_work_area_for_point(0, 0))
                {
                    arun_hook::window::clamp_overlay_to_work_area(l, t, w, h, work_area)
                } else {
                    (l, t)
                };
                (cx, cy, w, h)
            } else {
                (48, 48, OSK_LOGICAL_WIDTH, OSK_LOGICAL_HEIGHT)
            }
        } else {
            (48, 48, OSK_LOGICAL_WIDTH, OSK_LOGICAL_HEIGHT)
        }
    };
    #[cfg(not(windows))]
    let (x, y, w, h) = {
        if !state.osk_positioned.load(Ordering::Acquire) {
            state.osk_positioned.store(true, Ordering::Release);
            let (x, y) = compute_dock_position(
                "bottom-center",
                OSK_LOGICAL_WIDTH,
                OSK_LOGICAL_HEIGHT,
                (0, 0, 1920, 1040),
                OSK_BOTTOM_MARGIN,
            );
            (x, y, OSK_LOGICAL_WIDTH, OSK_LOGICAL_HEIGHT)
        } else {
            (48, 48, OSK_LOGICAL_WIDTH, OSK_LOGICAL_HEIGHT)
        }
    };

    state
        .event_sink()
        .dispatch_overlay(OverlayCommand::PositionOsk {
            x,
            y,
            width: w,
            height: h,
            show: true,
        });
    state.set_osk_visible(true);
}

/// Hides the On-Screen Keyboard overlay without altering foreground focus.
pub fn hide_osk_window(state: &AppState) {
    state.event_sink().dispatch_overlay(OverlayCommand::HideOsk);
    state.set_osk_visible(false);
}

/// Toggles On-Screen Keyboard visibility without stealing focus and returns the new visible flag.
pub fn toggle_osk_window(state: &AppState) -> bool {
    if state.is_osk_visible() {
        hide_osk_window(state);
        false
    } else {
        show_osk_window(state);
        true
    }
}

/// Requests showing and focusing the main Settings Studio window.
pub fn show_main_window(state: &AppState) {
    let sink = state.event_sink();
    sink.dispatch_overlay(OverlayCommand::ShowMainWindow);
    sink.emit(RuntimeEvent::ShowMainWindow);
}

/// Requests hiding the main Settings Studio window.
pub fn hide_main_window(state: &AppState) {
    let sink = state.event_sink();
    sink.dispatch_overlay(OverlayCommand::HideMainWindow);
    sink.emit(RuntimeEvent::HideMainWindow);
}

/// Requests clean application shutdown and exit.
pub fn request_exit(state: &AppState) {
    let sink = state.event_sink();
    sink.dispatch_overlay(OverlayCommand::ExitApp);
    sink.emit(RuntimeEvent::ExitRequested);
}

/// Processes OSK text injection: enforces password-field guard, commits active composition if
/// needed, encodes via active [`arun_core::OutputEncoding`], and sends via `SendInput` when live.
pub fn process_osk_inject_text(state: &AppState, text: &str) -> Result<TextEditDelta, String> {
    let config = state.get_config();
    let status = state.get_typing_status();

    #[cfg(windows)]
    let live_password_field = {
        let fg = arun_hook::caret::foreground_window_hwnd();
        if fg != 0 && !is_arun_window_hwnd(state, fg) {
            arun_hook::caret::foreground_app_info(fg).is_password_field
        } else {
            false
        }
    };
    #[cfg(not(windows))]
    let live_password_field = {
        let _ = is_arun_window_hwnd(state, 0);
        false
    };

    let (delta, committed_popup) = {
        let mut ime = state
            .ime_composition
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if ime.is_password_field || live_password_field {
            return Err(
                "On-screen keyboard text injection is blocked in password fields for your privacy."
                    .into(),
            );
        }

        if text.is_empty() {
            return Ok(TextEditDelta::default());
        }

        let mut phonetic = state
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut layout = state
            .layout_engine
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let learning = state
            .learning_store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut predictor = state
            .predictor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let had_composition = ime.is_composing(&phonetic, &layout, &status.input_mode)
            || !ime.candidates.is_empty()
            || !ime.predictions.is_empty();
        let committed_popup = if had_composition {
            ime.process_commit_candidate(
                &mut phonetic,
                &mut layout,
                &learning,
                &status,
                &config,
                &mut predictor,
            );
            ime.dismiss_predictions();
            Some(ime.snapshot_popup(&phonetic, &status))
        } else {
            None
        };

        let encoded = encode_output(text, status.output_encoding);
        let delta = TextEditDelta {
            backspaces: 0,
            insert: encoded,
        };
        (delta, committed_popup)
    };

    if let Some(popup) = committed_popup {
        {
            let mut guard = state
                .candidate_state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = popup.clone();
        }
        let sink = state.event_sink();
        if !popup.visible {
            sink.dispatch_overlay(OverlayCommand::HideCandidate);
        }
        sink.emit(RuntimeEvent::CandidatesUpdated(popup));
        state.sync_live_filter(&config, &status);
    }

    if state.is_live() {
        #[cfg(windows)]
        arun_hook::injector::apply_text_delta(&delta).map_err(|e| e.to_string())?;
    }

    Ok(delta)
}

/// Maps an OSK key name (`"backspace"`, `"space"`, `"enter"`, `"tab"`) to its Win32 virtual-key
/// code and dispatches it via `SendInput` when running live.
pub fn process_osk_send_key(state: &AppState, key: &str) -> Result<u16, String> {
    let vk: u16 = match key.trim().to_ascii_lowercase().as_str() {
        "backspace" => 0x08,
        "space" => 0x20,
        "enter" => 0x0D,
        "tab" => 0x09,
        _ => return Err(format!("unsupported OSK key: {key:?}")),
    };

    if vk != 0x08 {
        let config = state.get_config();
        let status = state.get_typing_status();
        let committed_popup = {
            let mut ime = state
                .ime_composition
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut phonetic = state
                .phonetic
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut layout = state
                .layout_engine
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let learning = state
                .learning_store
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut predictor = state
                .predictor
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let had_composition = ime.is_composing(&phonetic, &layout, &status.input_mode)
                || !ime.candidates.is_empty()
                || !ime.predictions.is_empty();
            if had_composition {
                ime.process_commit_candidate(
                    &mut phonetic,
                    &mut layout,
                    &learning,
                    &status,
                    &config,
                    &mut predictor,
                );
                ime.dismiss_predictions();
                Some(ime.snapshot_popup(&phonetic, &status))
            } else {
                None
            }
        };

        if let Some(popup) = committed_popup {
            {
                let mut guard = state
                    .candidate_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                *guard = popup.clone();
            }
            let sink = state.event_sink();
            if !popup.visible {
                sink.dispatch_overlay(OverlayCommand::HideCandidate);
            }
            sink.emit(RuntimeEvent::CandidatesUpdated(popup));
            state.sync_live_filter(&config, &status);
        }
    }

    if state.is_live() {
        #[cfg(windows)]
        arun_hook::injector::send_virtual_key(vk).map_err(|e| e.to_string())?;
    }

    Ok(vk)
}

/// Sanitizes a layout identifier or `.avrolayout` file stem to `[a-z0-9_-]`.
pub fn sanitize_layout_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains('\0')
    {
        return Err("invalid layout identifier: path traversal is not allowed".into());
    }

    let lower = trimmed.to_ascii_lowercase();
    let stem = lower
        .strip_suffix(".avrolayout")
        .or_else(|| lower.strip_suffix(".xml"))
        .unwrap_or(&lower);

    let mut sanitized = String::with_capacity(stem.len());
    for ch in stem.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-' {
            sanitized.push(ch);
        } else if (ch.is_whitespace() || ch == '.') && !sanitized.ends_with('_') {
            sanitized.push('_');
        }
    }
    let clean = sanitized.trim_matches(['_', '-']).to_owned();
    if clean.is_empty() {
        return Err("layout identifier must contain ASCII letters or digits".into());
    }
    Ok(clean)
}

/// Loads a custom `.avrolayout` definition from `layouts_dir/<sanitized_id>.avrolayout`.
pub fn load_custom_layout_by_id(layouts_dir: &Path, id: &str) -> Result<LayoutDefinition, String> {
    let clean_id = sanitize_layout_id(id)?;
    let path = layouts_dir.join(format!("{clean_id}.avrolayout"));
    if !path.is_file() {
        return Err(format!("layout '{id}' not found"));
    }
    let xml = fs::read_to_string(&path).map_err(|e| format!("failed to read layout: {e}"))?;
    parse_avrolayout_xml(&clean_id, &xml).map_err(|e| e.to_string())
}

fn phonetic_layout_summary() -> LayoutSummary {
    LayoutSummary {
        id: "avrophonetic".into(),
        name: "Avro Phonetic".into(),
        version: "1.0".into(),
        developer: "ARUN / OmicronLab".into(),
        comment: "English-to-Bangla phonetic transliteration".into(),
        is_builtin: true,
        is_phonetic: true,
    }
}

fn phonetic_layout_definition() -> LayoutDefinition {
    LayoutDefinition {
        id: "avrophonetic".into(),
        metadata: LayoutMetadata {
            name: "Avro Phonetic".into(),
            version: "1.0".into(),
            developer: "ARUN / OmicronLab".into(),
            comment: "English-to-Bangla phonetic transliteration".into(),
            avro_version: 5,
        },
        keys: BTreeMap::new(),
    }
}

fn summary_from_definition(def: &LayoutDefinition, is_builtin: bool) -> LayoutSummary {
    let name = if def.metadata.name.trim().is_empty() {
        def.id.clone()
    } else {
        def.metadata.name.clone()
    };
    LayoutSummary {
        id: def.id.clone(),
        name,
        version: def.metadata.version.clone(),
        developer: def.metadata.developer.clone(),
        comment: def.metadata.comment.clone(),
        is_builtin,
        is_phonetic: false,
    }
}

/// Lists `"avrophonetic"`, all 5 built-in fixed layouts, and any imported custom layouts.
pub fn list_layouts(state: &AppState) -> Vec<LayoutSummary> {
    let mut out = vec![phonetic_layout_summary()];

    for builtin in list_builtins() {
        match load_builtin(*builtin) {
            Ok(def) => out.push(summary_from_definition(&def, true)),
            Err(err) => {
                tracing::warn!(layout = builtin.id(), error = %err, "failed to load built-in layout")
            }
        }
    }

    if state.layouts_dir.is_dir() {
        if let Ok(read_dir) = fs::read_dir(&state.layouts_dir) {
            let mut files: Vec<PathBuf> = read_dir
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("avrolayout"))
                })
                .collect();
            files.sort();

            for path in files {
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let Ok(clean_id) = sanitize_layout_id(stem) else {
                    continue;
                };
                if clean_id == "avrophonetic" || BuiltInLayout::from_id(&clean_id).is_some() {
                    continue;
                }
                match fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|xml| {
                        parse_avrolayout_xml(&clean_id, &xml).map_err(|e| e.to_string())
                    }) {
                    Ok(def) => out.push(summary_from_definition(&def, false)),
                    Err(err) => {
                        tracing::warn!(path = %path.display(), error = %err, "skipping invalid custom layout");
                    }
                }
            }
        }
    }

    out
}

/// Returns the parsed [`LayoutDefinition`] for `"avrophonetic"`, a built-in layout, or a custom layout.
pub fn get_layout_definition(
    state: &AppState,
    layout_id: &str,
) -> Result<LayoutDefinition, String> {
    let trimmed = layout_id.trim();
    if trimmed.is_empty() {
        return Err("layout_id must not be empty".into());
    }
    if trimmed.eq_ignore_ascii_case("avrophonetic") {
        return Ok(phonetic_layout_definition());
    }
    if let Ok(def) = load_builtin_by_id(trimmed) {
        return Ok(def);
    }
    load_custom_layout_by_id(&state.layouts_dir, trimmed)
}

/// Validates an `.avrolayout` XML payload, prevents path traversal / XXE, and persists it to
/// `config_dir/layouts/<sanitized_id>.avrolayout`.
pub fn import_avrolayout_xml(
    state: &AppState,
    file_name: &str,
    xml_content: &str,
) -> Result<LayoutSummary, String> {
    let clean_id = sanitize_layout_id(file_name)?;
    if clean_id == "avrophonetic" || BuiltInLayout::from_id(&clean_id).is_some() {
        return Err(format!(
            "cannot overwrite built-in layout '{clean_id}'; choose a distinct file name"
        ));
    }

    let def = parse_avrolayout_xml(&clean_id, xml_content).map_err(|e| e.to_string())?;
    let target = state.layouts_dir.join(format!("{clean_id}.avrolayout"));
    write_text_atomic(&target, xml_content)?;
    Ok(summary_from_definition(&def, false))
}

/// Performs non-mutating phonetic transliteration and candidate generation for `input`.
pub fn preview_phonetic(state: &AppState, input: &str) -> Vec<CandidateItem> {
    if input.is_empty() {
        return Vec::new();
    }

    let (options, autocorrect, personal_dict) = {
        let phonetic = state
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (
            phonetic.options().clone(),
            phonetic.autocorrect().clone(),
            phonetic.personal_dict().clone(),
        )
    };

    let mut temp = PhoneticSession::with_dictionaries(options, autocorrect, personal_dict);
    if let Some(dict) = state.word_dictionary() {
        temp.set_suggestion_provider(Some(Box::new(PhoneticSearchEngine::new(dict))));
    }

    for ch in input.chars().take(MAX_RAW_BUFFER_CHARS) {
        if temp.push_char(ch).is_err() {
            break;
        }
    }

    temp.candidates()
}

/// Validates a global shortcut string via [`HotkeyBinding::parse`] and returns its canonical form.
pub fn validate_hotkey(binding: &str) -> Result<String, String> {
    let parsed = HotkeyBinding::parse(binding).ok_or_else(|| {
        format!(
            "Invalid hotkey binding {binding:?}. Use modifiers (Ctrl, Shift, Alt, Win) plus a key (e.g. \"F12\", \"Shift+F12\", \"Ctrl+Shift+K\")."
        )
    })?;

    let key_name = format_vk_token(parsed.vk_code)
        .ok_or_else(|| format!("unsupported virtual key code {:#x}", parsed.vk_code))?;

    let mut parts: Vec<&str> = Vec::with_capacity(5);
    if parsed.ctrl {
        parts.push("Ctrl");
    }
    if parsed.shift {
        parts.push("Shift");
    }
    if parsed.alt {
        parts.push("Alt");
    }
    if parsed.win {
        parts.push("Win");
    }
    parts.push(&key_name);
    Ok(parts.join("+"))
}

fn format_vk_token(vk: u32) -> Option<String> {
    if (0x41..=0x5A).contains(&vk) || (0x30..=0x39).contains(&vk) {
        return Some((vk as u8 as char).to_string());
    }
    if (0x70..=0x87).contains(&vk) {
        return Some(format!("F{}", vk - 0x70 + 1));
    }

    let name = match vk {
        0x20 => "Space",
        0x09 => "Tab",
        0x0D => "Enter",
        0x1B => "Esc",
        0x08 => "Backspace",
        0x2D => "Insert",
        0x2E => "Delete",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x26 => "Up",
        0x28 => "Down",
        0x25 => "Left",
        0x27 => "Right",
        0x14 => "CapsLock",
        0x91 => "ScrollLock",
        0x13 => "Pause",
        0x2C => "PrintScreen",
        0xC0 => "`",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        _ => return None,
    };
    Some(name.to_owned())
}

/// Searches the active autocorrect dictionary for entries matching `query`.
pub fn search_autocorrect(state: &AppState, query: &str, limit: usize) -> Vec<AutoCorrectEntryDto> {
    if limit == 0 {
        return Vec::new();
    }

    let q = query.trim().to_ascii_lowercase();
    let phonetic = state
        .phonetic
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if q.is_empty() {
        return phonetic
            .autocorrect()
            .entries()
            .take(limit)
            .map(|(k, v)| AutoCorrectEntryDto {
                key: k.to_owned(),
                replacement: v.to_owned(),
            })
            .collect();
    }

    let mut prefix_matches = Vec::new();
    let mut other_matches = Vec::new();

    for (k, v) in phonetic.autocorrect().entries() {
        let k_lower = k.to_ascii_lowercase();
        let v_lower = v.to_lowercase();
        if k_lower.starts_with(&q) {
            prefix_matches.push(AutoCorrectEntryDto {
                key: k.to_owned(),
                replacement: v.to_owned(),
            });
        } else if k_lower.contains(&q) || v_lower.contains(&q) {
            other_matches.push(AutoCorrectEntryDto {
                key: k.to_owned(),
                replacement: v.to_owned(),
            });
        }
    }

    prefix_matches.extend(other_matches);
    prefix_matches.truncate(limit);
    prefix_matches
}

/// Adds or updates an autocorrect entry in memory and persists custom entries atomically.
pub fn upsert_autocorrect_entry(
    state: &AppState,
    key: &str,
    replacement: &str,
) -> Result<(), String> {
    let clean_key = key.trim();
    let clean_replacement = replacement.trim();
    if clean_key.is_empty()
        || clean_key.starts_with('/')
        || clean_key.chars().any(char::is_whitespace)
    {
        return Err(
            "autocorrect key must be non-empty, must not contain whitespace, and cannot start with '/'"
                .into(),
        );
    }
    if clean_replacement.is_empty() || clean_replacement.contains(['\r', '\n']) {
        return Err("autocorrect replacement must be non-empty and single-line".into());
    }

    {
        let mut phonetic = state
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        phonetic
            .autocorrect_mut()
            .add_entry(clean_key, clean_replacement);
    }

    {
        let mut custom = state
            .custom_autocorrect
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        custom.add_entry(clean_key, clean_replacement);
        write_text_atomic(&state.autocorrect_custom_path, &custom.save_to_string())?;
    }

    Ok(())
}

/// Removes an autocorrect entry by key and persists updated custom entries if modified.
pub fn remove_autocorrect_entry(state: &AppState, key: &str) -> Result<bool, String> {
    let clean_key = key.trim();
    if clean_key.is_empty() {
        return Err("autocorrect key must not be empty".into());
    }

    let removed_session = {
        let mut phonetic = state
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        phonetic.autocorrect_mut().remove_entry(clean_key)
    };

    let removed_custom = {
        let mut custom = state
            .custom_autocorrect
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let removed = custom.remove_entry(clean_key);
        if removed {
            write_text_atomic(&state.autocorrect_custom_path, &custom.save_to_string())?;
        }
        removed
    };

    Ok(removed_session || removed_custom)
}

/// Returns all words in the user's personal Bangla dictionary in sorted order.
pub fn list_personal_words(state: &AppState) -> Vec<String> {
    state
        .phonetic
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .personal_dict()
        .words()
        .map(str::to_owned)
        .collect()
}

/// Adds a Bangla word to [`arun_phonetic::PersonalDictionary`], [`arun_predict::NextWordPredictor`],
/// and [`CustomDictionary`], persisting atomically to `data_dir/personal_dict.txt` when configured.
pub fn add_personal_word(state: &AppState, word: &str) -> Result<bool, String> {
    let clean = word.trim();
    let inserted = {
        let mut phonetic = state
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let inserted = phonetic
            .personal_dict_mut()
            .add(clean)
            .map_err(|e| e.to_string())?;
        if inserted {
            if let Some(path) = &state.personal_dict_path {
                phonetic
                    .personal_dict()
                    .save_atomic(path)
                    .map_err(|e| e.to_string())?;
            }
        }
        inserted
    };

    if inserted {
        state
            .predictor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .add_user_word(clean);
        state
            .custom_spell_dict
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .add(clean);
    }

    Ok(inserted)
}

/// Removes a Bangla word from [`arun_phonetic::PersonalDictionary`], [`arun_predict::NextWordPredictor`],
/// and [`CustomDictionary`], persisting atomically to `data_dir/personal_dict.txt` when configured.
pub fn remove_personal_word(state: &AppState, word: &str) -> Result<bool, String> {
    let clean = word.trim();
    if clean.is_empty() {
        return Ok(false);
    }

    let removed = {
        let mut phonetic = state
            .phonetic
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let removed = phonetic.personal_dict_mut().remove(clean);
        if removed {
            if let Some(path) = &state.personal_dict_path {
                phonetic
                    .personal_dict()
                    .save_atomic(path)
                    .map_err(|e| e.to_string())?;
            }
        }
        removed
    };

    state
        .predictor
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .remove_user_word(clean);
    state
        .custom_spell_dict
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .remove(clean);

    Ok(removed)
}

/// Converts Unicode Bangla text to legacy Bijoy ANSI encoding.
pub fn convert_unicode_to_bijoy(text: &str) -> String {
    unicode_to_bijoy(text)
}

/// Converts legacy Bijoy ANSI text to Unicode Bangla.
pub fn convert_bijoy_to_unicode(text: &str) -> String {
    bijoy_to_unicode(text)
}

fn is_bangla_word_char(c: char) -> bool {
    ('\u{0980}'..='\u{09EF}').contains(&c)
        || matches!(c, '\u{09F0}' | '\u{09F1}')
        || c == ZWJ
        || c == ZWNJ
}

fn is_bangla_token_boundary_char(c: char) -> bool {
    c == DARI || c == DOUBLE_DARI || ('\u{09F2}'..='\u{09FB}').contains(&c)
}

/// Extracts `(word, start_char, end_char)` tokens for Bangla words in `text`.
fn extract_bangla_tokens(text: &str) -> Vec<(String, usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if !is_bangla_word_char(c) || c == ZWJ || c == ZWNJ || is_bangla_token_boundary_char(c) {
            i += 1;
            continue;
        }

        let start = i;
        let mut end = i + 1;
        while end < chars.len() {
            let next = chars[end];
            if is_bangla_token_boundary_char(next) {
                break;
            }
            if next == ZWJ || next == ZWNJ {
                if end + 1 < chars.len()
                    && is_bangla_word_char(chars[end + 1])
                    && chars[end + 1] != ZWJ
                    && chars[end + 1] != ZWNJ
                {
                    end += 1;
                    continue;
                }
                break;
            }
            if is_bangla_word_char(next) {
                end += 1;
            } else {
                break;
            }
        }

        let word: String = chars[start..end].iter().collect();
        tokens.push((word, start, end));
        i = end;
    }

    tokens
}

fn ensure_word_dictionary(state: &AppState) -> Result<Arc<WordDictionary>, String> {
    if let Some(dict) = state.word_dictionary() {
        return Ok(dict);
    }

    let resource_dir = state.resource_dir();
    let path = resolve_asset_with_resource_dir(
        resource_dir.as_deref(),
        "assets/dictionaries/Database.db3",
    )
    .ok_or_else(|| "Bangla dictionary (Database.db3) could not be located".to_owned())?;
    let dict = Arc::new(WordDictionary::load_from_sqlite(&path).map_err(|e| e.to_string())?);
    state.set_word_dictionary(Arc::clone(&dict));
    Ok(dict)
}

/// Checks Bangla spelling across `text` using [`SpellChecker`], [`WordDictionary`], and [`CustomDictionary`].
pub fn check_spelling(state: &AppState, text: &str) -> Result<SpellCheckReport, String> {
    if text.chars().count() > MAX_SPELL_CHECK_INPUT_CHARS {
        return Err(format!(
            "spell-check input exceeds maximum length of {MAX_SPELL_CHECK_INPUT_CHARS} characters"
        ));
    }

    let dict = ensure_word_dictionary(state)?;
    let custom_dict = state
        .custom_spell_dict
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();

    let checker = SpellChecker::with_custom_dict(dict, custom_dict);
    let tokens = extract_bangla_tokens(text);
    let total_tokens = tokens.len();
    let mut misspelled = Vec::new();

    for (word, start_char, end_char) in tokens {
        if !checker.is_word_correct(&word) {
            let mut suggestions = checker.suggest_corrections(&word);
            suggestions.truncate(SPELL_MAX_SUGGESTIONS);
            misspelled.push(MisspelledTokenDto {
                word,
                start_char,
                end_char,
                suggestions,
            });
        }
    }

    Ok(SpellCheckReport {
        total_tokens,
        misspelled,
    })
}

/// Returns application diagnostics, paths, and loaded dictionary word count.
pub fn get_diagnostic_info(state: &AppState) -> DiagnosticInfo {
    let dictionary_word_count = state
        .word_dictionary()
        .map_or(0, |dict| dict.stats().total_words);

    DiagnosticInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        platform: std::env::consts::OS.to_owned(),
        config_path: state.config_path.display().to_string(),
        learning_db_path: state
            .learning_db_path
            .as_ref()
            .map(|p| p.display().to_string()),
        personal_dict_path: state
            .personal_dict_path
            .as_ref()
            .map(|p| p.display().to_string()),
        layouts_dir: state.layouts_dir.display().to_string(),
        models_dir: state.models_dir.display().to_string(),
        dictionary_word_count,
    }
}

/// Loads `assets/dictionaries/autodict.dct` (if found via `resource_dir` or workspace/exe/cwd)
/// and overlays `autocorrect_custom.dct` into a fresh [`AutoCorrectDict`] and custom cache.
pub fn load_initial_autocorrect_with_resource_dir(
    custom_path: &Path,
    resource_dir: Option<&Path>,
) -> (AutoCorrectDict, AutoCorrectDict) {
    let mut combined =
        resolve_asset_with_resource_dir(resource_dir, "assets/dictionaries/autodict.dct")
            .and_then(|p| AutoCorrectDict::load_from_file(&p).ok())
            .unwrap_or_default();

    let custom = if custom_path.is_file() {
        AutoCorrectDict::load_from_file(custom_path).unwrap_or_else(|err| {
            tracing::warn!(path = %custom_path.display(), error = %err, "failed to load custom autocorrect dict");
            AutoCorrectDict::new()
        })
    } else {
        AutoCorrectDict::new()
    };

    for (k, v) in custom.entries() {
        combined.add_entry(k, v);
    }

    (combined, custom)
}

/// Loads `assets/dictionaries/autodict.dct` (if found) and overlays `autocorrect_custom.dct`
/// into a fresh [`AutoCorrectDict`] and [`AutoCorrectDict`] custom cache.
pub fn load_initial_autocorrect(custom_path: &Path) -> (AutoCorrectDict, AutoCorrectDict) {
    load_initial_autocorrect_with_resource_dir(custom_path, None)
}

const MAX_THEME_PRESET_BYTES: usize = 128 * 1024;

/// Versioned JSON wrapper for exporting and importing ARUN Appearance Studio presets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePresetPackage {
    pub schema_version: u8,
    pub name: String,
    pub appearance: arun_core::AppearanceConfig,
}

/// Exports the active [`arun_core::AppearanceConfig`] as a pretty-printed JSON preset.
pub fn export_theme_preset(state: &AppState, name: Option<&str>) -> Result<String, String> {
    let config = state.get_config();
    let preset_name = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("ARUN Preset ({})", config.appearance.active_theme));

    let pkg = ThemePresetPackage {
        schema_version: 1,
        name: preset_name,
        appearance: config.appearance,
    };
    serde_json::to_string_pretty(&pkg).map_err(|e| format!("failed to serialize theme preset: {e}"))
}

/// Validates and imports a JSON theme preset package (or raw [`arun_core::AppearanceConfig`]),
/// persisting it atomically to `config.json`.
pub fn import_theme_preset(
    state: &AppState,
    json_content: &str,
) -> Result<arun_core::ArunConfig, String> {
    if json_content.len() > MAX_THEME_PRESET_BYTES {
        return Err("theme preset JSON exceeds 128 KiB safety limit".into());
    }
    let trimmed = json_content.trim();
    if trimmed.is_empty() {
        return Err("theme preset JSON must not be empty".into());
    }

    let value: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|e| format!("invalid theme preset JSON: {e}"))?;
    let obj = value
        .as_object()
        .ok_or_else(|| "theme preset JSON must be a JSON object".to_owned())?;

    let appearance = if obj.contains_key("schema_version") || obj.contains_key("appearance") {
        let pkg: ThemePresetPackage = serde_json::from_value(value)
            .map_err(|e| format!("invalid theme preset package: {e}"))?;
        if pkg.schema_version != 1 {
            return Err(format!(
                "unsupported theme preset schema_version {} (expected 1)",
                pkg.schema_version
            ));
        }
        pkg.appearance
    } else {
        const KNOWN_APPEARANCE_KEYS: [&str; 20] = [
            "active_theme",
            "color_mode",
            "accent_color",
            "backdrop_mode",
            "border_style",
            "motion_style",
            "motion_speed",
            "custom_background",
            "transparency",
            "blur_enabled",
            "blur_intensity",
            "border_radius",
            "shadow_intensity",
            "animation_intensity",
            "ui_font",
            "bangla_font",
            "low_performance_mode",
            "no_transparency_mode",
            "reduced_motion",
            "window_overrides",
        ];
        if !KNOWN_APPEARANCE_KEYS.iter().any(|k| obj.contains_key(*k)) {
            return Err(
                "JSON object does not contain any valid ARUN appearance preset fields".into(),
            );
        }
        serde_json::from_value::<arun_core::AppearanceConfig>(value)
            .map_err(|e| format!("invalid appearance configuration JSON: {e}"))?
    };

    appearance.validate().map_err(|e| e.to_string())?;

    let mut next_config = state.get_config();
    next_config.appearance = appearance;
    state.update_config(next_config)
}
