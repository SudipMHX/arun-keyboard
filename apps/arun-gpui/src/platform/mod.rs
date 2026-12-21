//! Platform integration helpers for অরুণ : ARUN GPUI.

#[cfg(windows)]
pub mod windows;

#[cfg(windows)]
pub use windows::{
    apply_dwm_backdrop, configure_main_window_chrome_and_icon, extract_hwnd, hide_window,
    show_and_focus_window, system_prefers_dark_mode, DwmBackdropMode, SingleInstanceGuard,
    SingleInstanceOutcome, MAIN_WINDOW_TITLE, SINGLE_INSTANCE_MUTEX_NAME,
};

#[cfg(not(windows))]
mod fallback {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub const SINGLE_INSTANCE_MUTEX_NAME: &str = "Local\\ARUN_Bangla_Keyboard_SingleInstance";
    pub const MAIN_WINDOW_TITLE: &str = "Arun — Bangla Keyboard";

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum DwmBackdropMode {
        #[default]
        None = 1,
        Mica = 2,
        Acrylic = 3,
    }

    impl DwmBackdropMode {
        pub const fn as_dwm_value(self) -> i32 {
            self as i32
        }
    }

    #[derive(Debug, Default)]
    pub struct SingleInstanceGuard;

    #[derive(Debug)]
    pub enum SingleInstanceOutcome {
        Primary(SingleInstanceGuard),
        AlreadyRunning,
    }

    impl SingleInstanceGuard {
        pub fn acquire() -> Result<SingleInstanceOutcome, String> {
            Ok(SingleInstanceOutcome::Primary(Self))
        }
    }

    pub fn extract_hwnd(window: &gpui::Window) -> isize {
        match HasWindowHandle::window_handle(window) {
            Ok(handle) => match handle.as_raw() {
                RawWindowHandle::Win32(win32) => win32.hwnd.get(),
                _ => 0,
            },
            Err(_) => 0,
        }
    }

    pub fn show_and_focus_window(_hwnd: isize) {}

    pub fn hide_window(_hwnd: isize) {}

    pub fn apply_dwm_backdrop(_hwnd: isize, _is_dark: bool, _mode: DwmBackdropMode) {}

    pub fn configure_main_window_chrome_and_icon(_hwnd: isize) {}

    pub fn system_prefers_dark_mode() -> bool {
        false
    }
}

#[cfg(not(windows))]
pub use fallback::{
    apply_dwm_backdrop, configure_main_window_chrome_and_icon, extract_hwnd, hide_window,
    show_and_focus_window, system_prefers_dark_mode, DwmBackdropMode, SingleInstanceGuard,
    SingleInstanceOutcome, MAIN_WINDOW_TITLE, SINGLE_INSTANCE_MUTEX_NAME,
};
