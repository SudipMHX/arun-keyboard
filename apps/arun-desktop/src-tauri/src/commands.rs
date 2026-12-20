//! Tauri 2 IPC commands exposed to the ARUN React frontend.

use arun_core::{ArunConfig, InputMethodMode, TypingPreviewMode};
use tauri::{AppHandle, Emitter, State};

use crate::state::{
    AppInfo, AppState, CandidatePopupState, HookEnvironmentStatus, PredictionStats, TypingStatus,
    EVENT_CONFIG_UPDATED, EVENT_TYPING_STATUS_CHANGED,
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

/// Toggles output character encoding (`Unicode` <-> `BijoyAnsi`) and emits status event.
#[tauri::command]
pub fn toggle_output_encoding(state: State<'_, AppState>, app: AppHandle) -> TypingStatus {
    let status = state.toggle_output_encoding();
    let _ = app.emit(EVENT_TYPING_STATUS_CHANGED, &status);
    update_tray_tooltip(&app, &status);
    status
}

/// Sets the active [`TypingPreviewMode`] (`ClassicPreview` or `LiveInline`) and emits status event.
#[tauri::command]
pub fn set_preview_mode(
    state: State<'_, AppState>,
    app: AppHandle,
    mode: TypingPreviewMode,
) -> TypingStatus {
    let status = state.set_preview_mode(mode);
    let _ = app.emit(EVENT_TYPING_STATUS_CHANGED, &status);
    update_tray_tooltip(&app, &status);
    status
}

/// Returns the current candidate popup state snapshot.
#[tauri::command]
pub fn get_candidate_state(state: State<'_, AppState>) -> CandidatePopupState {
    state.get_candidate_state()
}

/// Selects candidate `index` in the active phonetic composition and applies its live text delta.
#[tauri::command]
pub fn select_candidate(state: State<'_, AppState>, index: usize) -> Result<(), String> {
    state.select_candidate(index)
}

/// Commits the active phonetic candidate and hides the candidate popup.
#[tauri::command]
pub fn commit_candidate(state: State<'_, AppState>) -> Result<(), String> {
    state.commit_candidate()
}

/// Dismisses/cancels the candidate popup and resets active composition.
#[tauri::command]
pub fn dismiss_candidate(state: State<'_, AppState>) -> Result<(), String> {
    state.dismiss_candidate()
}

/// Returns the live hook and foreground target environment status.
#[tauri::command]
pub fn get_hook_status(state: State<'_, AppState>) -> HookEnvironmentStatus {
    state.get_hook_status()
}

/// Selects and commits next-word prediction `index` (+ trailing space).
#[tauri::command]
pub fn select_prediction(state: State<'_, AppState>, index: usize) -> Result<(), String> {
    state.select_prediction(index)
}

/// Clears all locally learned unigrams, bigrams, and trigrams and returns updated stats.
#[tauri::command]
pub fn clear_learned_history(state: State<'_, AppState>) -> Result<PredictionStats, String> {
    state.clear_learned_history()
}

/// Returns aggregated local learning counts, predictor memory footprint, and settings.
#[tauri::command]
pub fn get_prediction_stats(state: State<'_, AppState>) -> Result<PredictionStats, String> {
    state.get_prediction_stats()
}

/// Toggles `prediction.learning_paused`, persists config atomically, and broadcasts the update.
#[tauri::command]
pub fn set_learning_paused(
    state: State<'_, AppState>,
    app: AppHandle,
    paused: bool,
) -> Result<ArunConfig, String> {
    let updated = state.set_learning_paused(paused)?;
    let _ = app.emit(EVENT_CONFIG_UPDATED, &updated);
    Ok(updated)
}
