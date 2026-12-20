//! Tauri 2 IPC commands exposed to the ARUN React frontend.

use arun_core::{ArunConfig, CandidateItem, InputMethodMode, TypingPreviewMode};
use arun_layouts::LayoutDefinition;
use arun_voice::AudioDeviceInfo;
use tauri::{AppHandle, Emitter, State, WebviewWindow};

use crate::autostart;
use crate::desktop_services::{
    self, AutoCorrectEntryDto, DiagnosticInfo, LayoutSummary, SpellCheckReport,
};
use crate::state::{
    AppInfo, AppState, CandidatePopupState, HookEnvironmentStatus, PredictionStats, TypingStatus,
    EVENT_CONFIG_UPDATED, EVENT_TYPING_STATUS_CHANGED,
};
use crate::tray::{self, update_tray_tooltip};
use crate::voice_runtime::{
    self, VoicePillState, VoiceProviderSummary, EVENT_VOICE_STATUS_CHANGED,
};

/// Validates that an IPC caller window label is `"main"`, rejecting overlay or unknown windows.
pub fn ensure_main_window_label(label: &str) -> Result<(), String> {
    if label == "main" {
        Ok(())
    } else {
        Err(format!(
            "unauthorized window '{label}': this command is restricted to the main window"
        ))
    }
}

fn ensure_main_window(window: &WebviewWindow) -> Result<(), String> {
    ensure_main_window_label(window.label())
}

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
    window: WebviewWindow,
    state: State<'_, AppState>,
    app: AppHandle,
    config: ArunConfig,
) -> Result<ArunConfig, String> {
    ensure_main_window(&window)?;
    let prev_autostart = state.get_config().general.start_with_windows;
    let updated = state.update_config(config)?;
    if updated.general.start_with_windows != prev_autostart || updated.general.start_with_windows {
        autostart::sync_autostart(updated.general.start_with_windows, state.is_portable())?;
    }
    let _ = app.emit(EVENT_CONFIG_UPDATED, &updated);
    let status = state.get_typing_status();
    let _ = app.emit(EVENT_TYPING_STATUS_CHANGED, &status);
    update_tray_tooltip(&app, &status);
    Ok(updated)
}

/// Resets configuration to defaults, persists atomically, and broadcasts the update.
#[tauri::command]
pub fn reset_config(
    window: WebviewWindow,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<ArunConfig, String> {
    ensure_main_window(&window)?;
    let prev_autostart = state.get_config().general.start_with_windows;
    let reset = state.reset_config()?;
    if reset.general.start_with_windows != prev_autostart || reset.general.start_with_windows {
        autostart::sync_autostart(reset.general.start_with_windows, state.is_portable())?;
    }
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
pub fn clear_learned_history(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<PredictionStats, String> {
    ensure_main_window(&window)?;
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
    window: WebviewWindow,
    state: State<'_, AppState>,
    app: AppHandle,
    paused: bool,
) -> Result<ArunConfig, String> {
    ensure_main_window(&window)?;
    let updated = state.set_learning_paused(paused)?;
    let _ = app.emit(EVENT_CONFIG_UPDATED, &updated);
    Ok(updated)
}

/// Starts voice typing using the configured STT provider.
#[tauri::command]
pub fn start_voice_typing(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VoicePillState, String> {
    voice_runtime::start_voice_typing(&state, Some(&app))
}

/// Stops voice typing, closing microphone capture and flushing any pending Push-to-Talk speech.
#[tauri::command]
pub fn stop_voice_typing(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VoicePillState, String> {
    voice_runtime::stop_voice_typing(&state, Some(&app))
}

/// Toggles voice typing between listening and idle states.
#[tauri::command]
pub fn toggle_voice_typing(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VoicePillState, String> {
    voice_runtime::toggle_voice_typing(&state, Some(&app))
}

/// Enumerates connected audio input devices via `cpal`.
#[tauri::command]
pub fn list_voice_microphones() -> Result<Vec<AudioDeviceInfo>, String> {
    voice_runtime::list_voice_microphones()
}

/// Returns all registered STT providers with readiness, licensing, and privacy details.
#[tauri::command]
pub fn list_voice_providers(state: State<'_, AppState>) -> Vec<VoiceProviderSummary> {
    voice_runtime::list_voice_providers(&state)
}

/// Returns the current [`VoicePillState`] snapshot.
#[tauri::command]
pub fn get_voice_status(state: State<'_, AppState>) -> VoicePillState {
    state.voice_runtime.get_status()
}

/// Stores or clears the runtime-only Cloud Whisper API key in RAM (never saved to disk or logged).
#[tauri::command]
pub fn set_voice_api_key(
    window: WebviewWindow,
    state: State<'_, AppState>,
    app: AppHandle,
    api_key: Option<String>,
) -> Result<VoicePillState, String> {
    ensure_main_window(&window)?;
    let pill = state.voice_runtime.set_api_key(api_key);
    let _ = app.emit(EVENT_VOICE_STATUS_CHANGED, &pill);
    Ok(pill)
}

/// Submits an interim or finalized transcript from the Web Speech API bridge.
#[tauri::command]
pub fn submit_voice_transcript(
    state: State<'_, AppState>,
    app: AppHandle,
    text: String,
    is_final: bool,
) -> Result<VoicePillState, String> {
    voice_runtime::submit_voice_transcript(&state, Some(&app), text, is_final)
}

/// Reports a recoverable voice error from the Web Speech API bridge.
#[tauri::command]
pub fn report_voice_error(
    state: State<'_, AppState>,
    app: AppHandle,
    message: String,
) -> VoicePillState {
    voice_runtime::report_voice_error(&state, Some(&app), message)
}

/// Dismisses any visible voice error state and hides the Voice Pill.
#[tauri::command]
pub fn dismiss_voice_error(state: State<'_, AppState>, app: AppHandle) -> VoicePillState {
    voice_runtime::dismiss_voice_error(&state, Some(&app))
}

/// Shows the floating TopBar overlay without stealing focus.
#[tauri::command]
pub fn show_topbar(state: State<'_, AppState>, app: AppHandle) {
    desktop_services::show_topbar_window(&app, &state);
}

/// Hides the floating TopBar overlay without altering focus.
#[tauri::command]
pub fn hide_topbar(state: State<'_, AppState>, app: AppHandle) {
    desktop_services::hide_topbar_window(&app, &state);
}

/// Toggles the floating TopBar overlay without stealing focus and returns the new visible state.
#[tauri::command]
pub fn toggle_topbar(state: State<'_, AppState>, app: AppHandle) -> bool {
    desktop_services::toggle_topbar_window(&app, &state)
}

/// Positions the floating TopBar at physical `(x, y)` clamped to monitor work area.
#[tauri::command]
pub fn set_topbar_position(state: State<'_, AppState>, app: AppHandle, x: i32, y: i32) {
    desktop_services::set_topbar_position_window(&app, &state, x, y);
}

/// Drags the floating TopBar by `(dx, dy)` physical pixels clamped to monitor work area.
#[tauri::command]
pub fn move_topbar_by(state: State<'_, AppState>, app: AppHandle, dx: i32, dy: i32) {
    desktop_services::move_topbar_by_window(&app, &state, dx, dy);
}

/// Docks the floating TopBar to `"top-center"`, `"top-left"`, `"top-right"`, or `"bottom-center"`.
#[tauri::command]
pub fn dock_topbar(state: State<'_, AppState>, app: AppHandle, dock: String) {
    let show = state
        .topbar_visible
        .load(std::sync::atomic::Ordering::Acquire);
    desktop_services::dock_topbar_window(&app, &state, &dock, show);
}

/// Shows the On-Screen Keyboard overlay without stealing focus.
#[tauri::command]
pub fn show_osk(state: State<'_, AppState>, app: AppHandle) {
    desktop_services::show_osk_window(&app, &state);
}

/// Hides the On-Screen Keyboard overlay without altering focus.
#[tauri::command]
pub fn hide_osk(state: State<'_, AppState>, app: AppHandle) {
    desktop_services::hide_osk_window(&app, &state);
}

/// Toggles the On-Screen Keyboard overlay without stealing focus and returns the new visible state.
#[tauri::command]
pub fn toggle_osk(state: State<'_, AppState>, app: AppHandle) -> bool {
    desktop_services::toggle_osk_window(&app, &state)
}

/// Injects text from the On-Screen Keyboard after password-field check, active composition commit,
/// and output encoding conversion.
#[tauri::command]
pub fn osk_inject_text(
    state: State<'_, AppState>,
    app: AppHandle,
    text: String,
) -> Result<(), String> {
    desktop_services::process_osk_inject_text(&state, Some(&app), &text).map(|_| ())
}

/// Sends a virtual key (`"backspace"`, `"space"`, `"enter"`, `"tab"`) from the On-Screen Keyboard.
#[tauri::command]
pub fn osk_send_key(state: State<'_, AppState>, app: AppHandle, key: String) -> Result<(), String> {
    desktop_services::process_osk_send_key(&state, Some(&app), &key).map(|_| ())
}

/// Shows and focuses the main Settings Studio window.
#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    tray::show_main_window(&app);
}

/// Hides the main Settings Studio window.
#[tauri::command]
pub fn hide_main_window(app: AppHandle) {
    desktop_services::hide_main_window(&app);
}

/// Lists `"avrophonetic"`, all 5 built-in fixed layouts, and imported custom layouts.
#[tauri::command]
pub fn list_layouts(state: State<'_, AppState>) -> Vec<LayoutSummary> {
    desktop_services::list_layouts(&state)
}

/// Returns the parsed [`LayoutDefinition`] for `layout_id`.
#[tauri::command]
pub fn get_layout_definition(
    state: State<'_, AppState>,
    layout_id: String,
) -> Result<LayoutDefinition, String> {
    desktop_services::get_layout_definition(&state, &layout_id)
}

/// Validates and imports an `.avrolayout` XML layout safely into `config_dir/layouts/`.
#[tauri::command]
pub fn import_avrolayout_xml(
    window: WebviewWindow,
    state: State<'_, AppState>,
    file_name: String,
    xml_content: String,
) -> Result<LayoutSummary, String> {
    ensure_main_window(&window)?;
    desktop_services::import_avrolayout_xml(&state, &file_name, &xml_content)
}

/// Performs non-mutating phonetic transliteration and candidate generation for `input`.
#[tauri::command]
pub fn preview_phonetic(state: State<'_, AppState>, input: String) -> Vec<CandidateItem> {
    desktop_services::preview_phonetic(&state, &input)
}

/// Validates a global shortcut binding string and returns its canonical representation.
#[tauri::command]
pub fn validate_hotkey(binding: String) -> Result<String, String> {
    desktop_services::validate_hotkey(&binding)
}

/// Searches the active autocorrect dictionary by key or replacement.
#[tauri::command]
pub fn search_autocorrect(
    state: State<'_, AppState>,
    query: String,
    limit: usize,
) -> Vec<AutoCorrectEntryDto> {
    desktop_services::search_autocorrect(&state, &query, limit)
}

/// Adds or updates a custom autocorrect entry and persists it atomically.
#[tauri::command]
pub fn upsert_autocorrect_entry(
    window: WebviewWindow,
    state: State<'_, AppState>,
    key: String,
    replacement: String,
) -> Result<(), String> {
    ensure_main_window(&window)?;
    desktop_services::upsert_autocorrect_entry(&state, &key, &replacement)
}

/// Removes an autocorrect entry and persists custom updates if modified.
#[tauri::command]
pub fn remove_autocorrect_entry(
    window: WebviewWindow,
    state: State<'_, AppState>,
    key: String,
) -> Result<bool, String> {
    ensure_main_window(&window)?;
    desktop_services::remove_autocorrect_entry(&state, &key)
}

/// Lists all words stored in the user's personal Bangla dictionary.
#[tauri::command]
pub fn list_personal_words(state: State<'_, AppState>) -> Vec<String> {
    desktop_services::list_personal_words(&state)
}

/// Adds a Bangla word to the personal dictionary, predictor, and spell custom dictionary.
#[tauri::command]
pub fn add_personal_word(
    window: WebviewWindow,
    state: State<'_, AppState>,
    word: String,
) -> Result<bool, String> {
    ensure_main_window(&window)?;
    desktop_services::add_personal_word(&state, &word)
}

/// Removes a Bangla word from the personal dictionary, predictor, and spell custom dictionary.
#[tauri::command]
pub fn remove_personal_word(
    window: WebviewWindow,
    state: State<'_, AppState>,
    word: String,
) -> Result<bool, String> {
    ensure_main_window(&window)?;
    desktop_services::remove_personal_word(&state, &word)
}

/// Converts Unicode Bangla text to legacy Bijoy ANSI encoding.
#[tauri::command]
pub fn convert_unicode_to_bijoy(text: String) -> String {
    desktop_services::convert_unicode_to_bijoy(&text)
}

/// Converts legacy Bijoy ANSI text to Unicode Bangla.
#[tauri::command]
pub fn convert_bijoy_to_unicode(text: String) -> String {
    desktop_services::convert_bijoy_to_unicode(&text)
}

/// Checks Bangla spelling across `text` and returns misspelled tokens with ranked suggestions.
#[tauri::command]
pub fn check_spelling(
    window: WebviewWindow,
    state: State<'_, AppState>,
    text: String,
) -> Result<SpellCheckReport, String> {
    ensure_main_window(&window)?;
    desktop_services::check_spelling(&state, &text)
}

/// Returns application diagnostics, paths, and loaded dictionary word count.
#[tauri::command]
pub fn get_diagnostic_info(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<DiagnosticInfo, String> {
    ensure_main_window(&window)?;
    Ok(desktop_services::get_diagnostic_info(&state))
}

/// Exports the active Appearance Studio configuration as a versioned JSON preset string.
#[tauri::command]
pub fn export_theme_preset(
    window: WebviewWindow,
    state: State<'_, AppState>,
    name: Option<String>,
) -> Result<String, String> {
    ensure_main_window(&window)?;
    desktop_services::export_theme_preset(&state, name.as_deref())
}

/// Validates and imports a JSON theme preset, persisting and broadcasting the updated config.
#[tauri::command]
pub fn import_theme_preset(
    window: WebviewWindow,
    state: State<'_, AppState>,
    app: AppHandle,
    json_content: String,
) -> Result<ArunConfig, String> {
    ensure_main_window(&window)?;
    let updated = desktop_services::import_theme_preset(&state, &json_content)?;
    let _ = app.emit(EVENT_CONFIG_UPDATED, &updated);
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::ensure_main_window_label;

    #[test]
    fn ensure_main_window_label_allows_main_and_rejects_overlays() {
        assert!(ensure_main_window_label("main").is_ok());
        for label in ["candidate", "voice", "topbar", "osk", "other", ""] {
            assert!(
                ensure_main_window_label(label).is_err(),
                "expected window label {label:?} to be rejected"
            );
        }
    }
}
