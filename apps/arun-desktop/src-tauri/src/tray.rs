//! System tray icon, menu actions, and window activation helpers.

use arun_core::TypingLanguage;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager, Wry};

use crate::state::{AppState, TypingStatus, EVENT_TYPING_STATUS_CHANGED};

/// Identifier of the primary ARUN system tray icon.
pub const TRAY_ICON_ID: &str = "arun-tray";

const MENU_ID_STATUS: &str = "active-status";
const MENU_ID_TOGGLE_LANGUAGE: &str = "toggle-language";
const MENU_ID_TOPBAR: &str = "floating-topbar";
const MENU_ID_OSK: &str = "on-screen-keyboard";
const MENU_ID_VOICE_TYPING: &str = "voice-typing";
const MENU_ID_SHOW_MAIN: &str = "show-main";
const MENU_ID_EXIT: &str = "exit";

struct TrayMenuHandles {
    status_item: MenuItem<Wry>,
}

/// Formats the tray tooltip for the current [`TypingStatus`].
pub fn format_tray_tooltip(status: &TypingStatus) -> &'static str {
    match status.language {
        TypingLanguage::Bangla => "অরুণ : ARUN — বাংলা Mode",
        TypingLanguage::English => "অরুণ : ARUN — English Mode",
    }
}

/// Formats the active language status menu item label for the current [`TypingStatus`].
pub fn format_tray_status_label(status: &TypingStatus) -> &'static str {
    match status.language {
        TypingLanguage::Bangla => "● বাংলা Active",
        TypingLanguage::English => "● English Active",
    }
}

/// Updates both the system tray tooltip and the active language status menu item.
pub fn sync_tray_state(app: &AppHandle, status: &TypingStatus) {
    if let Some(tray) = app.tray_by_id(TRAY_ICON_ID) {
        let _ = tray.set_tooltip(Some(format_tray_tooltip(status)));
    }
    if let Some(handles) = app.try_state::<TrayMenuHandles>() {
        let _ = handles
            .status_item
            .set_text(format_tray_status_label(status));
    }
}

/// Updates the system tray tooltip and active language status menu item if registered.
pub fn update_tray_tooltip(app: &AppHandle, status: &TypingStatus) {
    sync_tray_state(app, status);
}

/// Brings the main Settings Studio window to the foreground.
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Creates and attaches the Tauri 2 system tray icon and context menu.
pub fn setup_tray(app: &App, initial_status: &TypingStatus) -> tauri::Result<()> {
    let status_item = MenuItem::with_id(
        app,
        MENU_ID_STATUS,
        format_tray_status_label(initial_status),
        false,
        None::<&str>,
    )?;
    let separator_top = PredefinedMenuItem::separator(app)?;
    let toggle_item = MenuItem::with_id(
        app,
        MENU_ID_TOGGLE_LANGUAGE,
        "Toggle বাংলা / EN",
        true,
        None::<&str>,
    )?;
    let topbar_item =
        MenuItem::with_id(app, MENU_ID_TOPBAR, "Floating Top Bar", true, None::<&str>)?;
    let osk_item = MenuItem::with_id(
        app,
        MENU_ID_OSK,
        "On-Screen Keyboard (Ctrl+Shift+K)",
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
    let separator_bottom = PredefinedMenuItem::separator(app)?;
    let show_item = MenuItem::with_id(
        app,
        MENU_ID_SHOW_MAIN,
        "Settings Studio",
        true,
        None::<&str>,
    )?;
    let exit_item = MenuItem::with_id(app, MENU_ID_EXIT, "Exit", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &status_item,
            &separator_top,
            &toggle_item,
            &topbar_item,
            &osk_item,
            &voice_item,
            &separator_bottom,
            &show_item,
            &exit_item,
        ],
    )?;

    app.manage(TrayMenuHandles { status_item });

    let mut builder = TrayIconBuilder::with_id(TRAY_ICON_ID)
        .menu(&menu)
        .tooltip(format_tray_tooltip(initial_status))
        .show_menu_on_left_click(false)
        .on_menu_event(|app_handle, event| match event.id.as_ref() {
            MENU_ID_TOGGLE_LANGUAGE => {
                let status = app_handle.state::<AppState>().toggle_typing_language();
                let _ = app_handle.emit(EVENT_TYPING_STATUS_CHANGED, &status);
                sync_tray_state(app_handle, &status);
            }
            MENU_ID_TOPBAR => {
                let state = app_handle.state::<AppState>();
                let _ = crate::desktop_services::toggle_topbar_window(app_handle, &state);
            }
            MENU_ID_OSK => {
                let state = app_handle.state::<AppState>();
                let _ = crate::desktop_services::toggle_osk_window(app_handle, &state);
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
