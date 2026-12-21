//! Native Windows system tray icon, menu actions, and status synchronization for অরুণ : ARUN.

use std::sync::Arc;

use arun_runtime::services::{format_tray_status_label, format_tray_tooltip};
use arun_runtime::TypingStatus;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// Identifier of the primary ARUN system tray icon.
pub const TRAY_ICON_ID: &str = "arun-tray";

/// Stable Windows shell notification GUID for the ARUN tray icon.
const TRAY_ICON_GUID: u128 = 0x4152_554E_4241_4E47_4C41_0000_0000_0001;

const MENU_ID_STATUS: &str = "active-status";
const MENU_ID_TOGGLE_LANGUAGE: &str = "toggle-language";
const MENU_ID_TOPBAR: &str = "floating-topbar";
const MENU_ID_OSK: &str = "on-screen-keyboard";
const MENU_ID_VOICE_TYPING: &str = "voice-typing";
const MENU_ID_SHOW_MAIN: &str = "show-main";
const MENU_ID_EXIT: &str = "exit";

const ARUN_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/arun-icon.png");

/// Semantic actions emitted by the ARUN system tray icon and context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleLanguage,
    ToggleTopBar,
    ToggleOsk,
    VoiceTyping,
    ShowMainWindow,
    Exit,
}

/// Decodes the embedded `arun-icon.png` asset into a `tray_icon::Icon`.
pub fn load_tray_icon() -> Result<Icon, String> {
    let decoded = image::load_from_memory(ARUN_ICON_PNG)
        .map_err(|e| format!("failed to decode tray icon PNG: {e}"))?;
    let rgba = decoded.into_rgba8();
    let (width, height) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), width, height)
        .map_err(|e| format!("failed to build tray icon from RGBA: {e}"))
}

/// Maps a tray context menu item ID to its corresponding [`TrayAction`].
pub fn tray_action_for_menu_id(id: &str) -> Option<TrayAction> {
    match id {
        MENU_ID_TOGGLE_LANGUAGE => Some(TrayAction::ToggleLanguage),
        MENU_ID_TOPBAR => Some(TrayAction::ToggleTopBar),
        MENU_ID_OSK => Some(TrayAction::ToggleOsk),
        MENU_ID_VOICE_TYPING => Some(TrayAction::VoiceTyping),
        MENU_ID_SHOW_MAIN => Some(TrayAction::ShowMainWindow),
        MENU_ID_EXIT => Some(TrayAction::Exit),
        _ => None,
    }
}

/// Owns the Win32 system tray icon and mutable status menu item.
///
/// Must be created and kept alive on the GPUI main/UI thread.
pub struct ArunTray {
    tray_icon: TrayIcon,
    status_item: MenuItem,
}

impl ArunTray {
    /// Creates the system tray icon, attaches ARUN's context menu, and routes tray/menu
    /// events into `action_tx` without polling.
    pub fn new(
        initial_status: &TypingStatus,
        action_tx: async_channel::Sender<TrayAction>,
    ) -> Result<Self, String> {
        let status_item = MenuItem::with_id(
            MENU_ID_STATUS,
            format_tray_status_label(initial_status),
            false,
            None,
        );
        let separator_top = PredefinedMenuItem::separator();
        let toggle_item = MenuItem::with_id(MENU_ID_TOGGLE_LANGUAGE, "Toggle বাংলা / EN", true, None);
        let topbar_item = MenuItem::with_id(MENU_ID_TOPBAR, "Floating Top Bar", true, None);
        let osk_item =
            MenuItem::with_id(MENU_ID_OSK, "On-Screen Keyboard (Ctrl+Shift+K)", true, None);
        let voice_item = MenuItem::with_id(
            MENU_ID_VOICE_TYPING,
            "Voice Typing (Ctrl+Shift+V)",
            true,
            None,
        );
        let separator_bottom = PredefinedMenuItem::separator();
        let show_item = MenuItem::with_id(MENU_ID_SHOW_MAIN, "Settings Studio", true, None);
        let exit_item = MenuItem::with_id(MENU_ID_EXIT, "Exit", true, None);

        let menu = Menu::with_items(&[
            &status_item,
            &separator_top,
            &toggle_item,
            &topbar_item,
            &osk_item,
            &voice_item,
            &separator_bottom,
            &show_item,
            &exit_item,
        ])
        .map_err(|e| format!("failed to construct tray context menu: {e}"))?;

        let icon = load_tray_icon()?;

        let icon_tx = action_tx.clone();
        TrayIconEvent::set_event_handler(Some(move |event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                let _ = icon_tx.try_send(TrayAction::ShowMainWindow);
            }
            _ => {}
        }));

        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if let Some(action) = tray_action_for_menu_id(event.id().as_ref()) {
                let _ = action_tx.try_send(action);
            }
        })));

        let tray_icon = TrayIconBuilder::new()
            .with_id(TRAY_ICON_ID)
            .with_guid(TRAY_ICON_GUID)
            .with_menu(Box::new(menu))
            .with_tooltip(format_tray_tooltip(initial_status))
            .with_menu_on_left_click(false)
            .with_icon(icon)
            .build()
            .map_err(|e| format!("failed to create system tray icon: {e}"))?;

        Ok(Self {
            tray_icon,
            status_item,
        })
    }

    /// Synchronizes the tray tooltip and disabled language status menu item with `status`.
    pub fn sync_state(&self, status: &TypingStatus) {
        let _ = self
            .tray_icon
            .set_tooltip(Some(format_tray_tooltip(status)));
        self.status_item.set_text(format_tray_status_label(status));
    }

    /// Returns the underlying `tray_icon::TrayIcon` handle.
    pub fn tray_icon(&self) -> &TrayIcon {
        &self.tray_icon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_tray_icon_decodes_to_rgba() {
        let _icon = load_tray_icon().expect("embedded arun-icon.png should decode cleanly");
    }

    #[test]
    fn menu_ids_map_to_expected_tray_actions() {
        assert_eq!(
            tray_action_for_menu_id(MENU_ID_TOGGLE_LANGUAGE),
            Some(TrayAction::ToggleLanguage)
        );
        assert_eq!(
            tray_action_for_menu_id(MENU_ID_TOPBAR),
            Some(TrayAction::ToggleTopBar)
        );
        assert_eq!(
            tray_action_for_menu_id(MENU_ID_OSK),
            Some(TrayAction::ToggleOsk)
        );
        assert_eq!(
            tray_action_for_menu_id(MENU_ID_VOICE_TYPING),
            Some(TrayAction::VoiceTyping)
        );
        assert_eq!(
            tray_action_for_menu_id(MENU_ID_SHOW_MAIN),
            Some(TrayAction::ShowMainWindow)
        );
        assert_eq!(
            tray_action_for_menu_id(MENU_ID_EXIT),
            Some(TrayAction::Exit)
        );
        assert_eq!(tray_action_for_menu_id(MENU_ID_STATUS), None);
        assert_eq!(tray_action_for_menu_id("unknown-id"), None);
    }
}
