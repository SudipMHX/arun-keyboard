//! System tray icon, menu actions, and window activation helpers.

use arun_core::TypingLanguage;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager};

use crate::state::{AppState, TypingStatus, EVENT_TYPING_STATUS_CHANGED};

/// Identifier of the primary ARUN system tray icon.
pub const TRAY_ICON_ID: &str = "arun-tray";

const MENU_ID_TOGGLE_LANGUAGE: &str = "toggle-language";
const MENU_ID_VOICE_TYPING: &str = "voice-typing";
const MENU_ID_SHOW_MAIN: &str = "show-main";
const MENU_ID_EXIT: &str = "exit";

/// Formats the tray tooltip for the current [`TypingStatus`].
pub fn format_tray_tooltip(status: &TypingStatus) -> &'static str {
    match status.language {
        TypingLanguage::Bangla => "অরুণ : ARUN — বাংলা Mode",
        TypingLanguage::English => "অরুণ : ARUN — English Mode",
    }
}

/// Updates the system tray tooltip if the tray icon has been registered.
pub fn update_tray_tooltip(app: &AppHandle, status: &TypingStatus) {
    if let Some(tray) = app.tray_by_id(TRAY_ICON_ID) {
        let _ = tray.set_tooltip(Some(format_tray_tooltip(status)));
    }
}

/// Brings the main settings/hub window to the foreground.
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Creates and attaches the Tauri 2 system tray icon and context menu.
pub fn setup_tray(app: &App, initial_status: &TypingStatus) -> tauri::Result<()> {
    let toggle_item = MenuItem::with_id(
        app,
        MENU_ID_TOGGLE_LANGUAGE,
        "Toggle বাংলা / EN",
        true,
        None::<&str>,
    )?;
    let voice_item = MenuItem::with_id(
        app,
        MENU_ID_VOICE_TYPING,
        "Voice Typing (Ctrl+Shift+V)",
        true,
        None::<&str>,
    )?;
    let show_item = MenuItem::with_id(app, MENU_ID_SHOW_MAIN, "Show ARUN", true, None::<&str>)?;
    let exit_item = MenuItem::with_id(app, MENU_ID_EXIT, "Exit", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&toggle_item, &voice_item, &show_item, &exit_item])?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ICON_ID)
        .menu(&menu)
        .tooltip(format_tray_tooltip(initial_status))
        .show_menu_on_left_click(false)
        .on_menu_event(|app_handle, event| match event.id.as_ref() {
            MENU_ID_TOGGLE_LANGUAGE => {
                let status = app_handle.state::<AppState>().toggle_typing_language();
                let _ = app_handle.emit(EVENT_TYPING_STATUS_CHANGED, &status);
                update_tray_tooltip(app_handle, &status);
            }
            MENU_ID_VOICE_TYPING => {
                let state = app_handle.state::<AppState>();
                crate::voice_runtime::handle_tray_voice_typing(app_handle, &state);
            }
            MENU_ID_SHOW_MAIN => {
                show_main_window(app_handle);
            }
            MENU_ID_EXIT => {
                app_handle.state::<AppState>().shutdown_live_hooks();
                app_handle.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                show_main_window(tray.app_handle());
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}
