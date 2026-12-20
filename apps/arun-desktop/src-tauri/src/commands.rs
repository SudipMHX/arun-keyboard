//! Tauri 2 IPC commands exposed to the ARUN React frontend.

use arun_core::{ArunConfig, InputMethodMode};
use tauri::{AppHandle, Emitter, State};

use crate::state::{
    AppInfo, AppState, TypingStatus, EVENT_CONFIG_UPDATED, EVENT_TYPING_STATUS_CHANGED,
};
use crate::tray::update_tray_tooltip;

/// Returns application metadata and subsystem readiness flags.
#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> AppInfo {
    state.app_info()
}

/// Returns the current [`ArunConfig`].
#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> Result<ArunConfig, String> {
    Ok(state.get_config())
}

/// Validates, persists atomically, and broadcasts an updated [`ArunConfig`].
#[tauri::command]
pub fn update_config(
    state: State<'_, AppState>,
    app: AppHandle,
    config: ArunConfig,
) -> Result<ArunConfig, String> {
    let updated = state.update_config(config)?;
    let _ = app.emit(EVENT_CONFIG_UPDATED, &updated);
    let status = state.get_typing_status();
    let _ = app.emit(EVENT_TYPING_STATUS_CHANGED, &status);
    update_tray_tooltip(&app, &status);
    Ok(updated)
}

/// Resets configuration to defaults, persists atomically, and broadcasts the update.
#[tauri::command]
pub fn reset_config(state: State<'_, AppState>, app: AppHandle) -> Result<ArunConfig, String> {
    let reset = state.reset_config()?;
    let _ = app.emit(EVENT_CONFIG_UPDATED, &reset);
    let status = state.get_typing_status();
    let _ = app.emit(EVENT_TYPING_STATUS_CHANGED, &status);
    update_tray_tooltip(&app, &status);
    Ok(reset)
}

/// Returns the active [`TypingStatus`].
#[tauri::command]
pub fn get_typing_status(state: State<'_, AppState>) -> TypingStatus {
    state.get_typing_status()
}

/// Toggles active typing language (`Bangla` <-> `English`), emits status event, and updates tray.
#[tauri::command]
pub fn toggle_typing_language(state: State<'_, AppState>, app: AppHandle) -> TypingStatus {
    let status = state.toggle_typing_language();
    let _ = app.emit(EVENT_TYPING_STATUS_CHANGED, &status);
    update_tray_tooltip(&app, &status);
    status
}

/// Sets the active [`InputMethodMode`] (`Phonetic` or `FixedLayout`) and emits status event.
#[tauri::command]
pub fn set_input_mode(
    state: State<'_, AppState>,
    app: AppHandle,
    mode: InputMethodMode,
) -> TypingStatus {
    let status = state.set_input_mode(mode);
    let _ = app.emit(EVENT_TYPING_STATUS_CHANGED, &status);
    update_tray_tooltip(&app, &status);
    status
}
