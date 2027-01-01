//! Platform integration helpers for অরুণ : ARUN GPUI.

pub mod wallpaper;
#[cfg(windows)]
pub mod windows;

pub use wallpaper::{load_blurred_wallpaper, WallpaperSnapshot};
#[cfg(windows)]
pub use windows::{
    apply_dwm_backdrop, apply_overlay_dwm_backdrop, capture_window_mouse,
    configure_main_window_chrome_and_icon, extract_hwnd, hide_window,
    is_left_mouse_button_down, monitor_full_rect_for_window, read_system_look,
    release_window_mouse_capture, show_and_focus_window, spawn_system_look_watcher,
    system_accent_color, system_animations_enabled, system_high_contrast,
    system_prefers_dark_mode, system_transparency_enabled, window_screen_rect, ContrastColors,
    DwmBackdropMode, SingleInstanceGuard, SingleInstanceOutcome, SystemLook, SystemWatchEvent,
    MAIN_WINDOW_TITLE, SINGLE_INSTANCE_MUTEX_NAME,
};

#[cfg(not(windows))]
mod fallback {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub const SINGLE_INSTANCE_MUTEX_NAME: &str = "Local\\ARUN_Bangla_Keyboard_SingleInstance";
    pub const MAIN_WINDOW_TITLE: &str = "Arun - Bangla Keyboard";

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum DwmBackdropMode {
        #[default]
        None = 1,
        Mica = 2,
        Acrylic = 3,
        Tabbed = 4,
    }

    impl DwmBackdropMode {
        pub const fn as_dwm_value(self) -> i32 {
            self as i32
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ContrastColors {
        pub background: u32,
        pub text: u32,
        pub accent: u32,
        pub on_accent: u32,
        pub disabled: u32,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SystemLook {
        pub dark: bool,
        pub transparency: bool,
        pub animations: bool,
        pub accent_rgb: Option<u32>,
        pub contrast: Option<ContrastColors>,
    }

    impl Default for SystemLook {
        fn default() -> Self {
            Self {
                dark: false,
                transparency: true,
                animations: true,
                accent_rgb: None,
                contrast: None,
            }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SystemWatchEvent {
        LookChanged,
        WallpaperChanged,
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

    pub fn apply_overlay_dwm_backdrop(_hwnd: isize, _is_dark: bool, _enable_acrylic: bool) {}

    pub fn capture_window_mouse(_hwnd: isize) {}

    pub fn release_window_mouse_capture() {}

    pub fn is_left_mouse_button_down() -> bool {
        false
    }

    pub fn window_screen_rect(_hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        None
    }

    pub fn monitor_full_rect_for_window(_hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        None
    }

    pub fn configure_main_window_chrome_and_icon(_hwnd: isize) {}

    pub fn system_prefers_dark_mode() -> bool {
        false
    }

    pub fn system_transparency_enabled() -> bool {
        true
    }

    pub fn system_animations_enabled() -> bool {
        true
    }

    pub fn system_accent_color() -> Option<u32> {
        None
    }

    pub fn system_high_contrast() -> Option<ContrastColors> {
        None
    }

    pub fn read_system_look() -> SystemLook {
        SystemLook::default()
    }

    pub fn spawn_system_look_watcher(_sender: async_channel::Sender<SystemWatchEvent>) {}
}

#[cfg(not(windows))]
pub use fallback::{
    apply_dwm_backdrop, apply_overlay_dwm_backdrop, capture_window_mouse,
    configure_main_window_chrome_and_icon, extract_hwnd, hide_window,
    is_left_mouse_button_down, monitor_full_rect_for_window, read_system_look,
    release_window_mouse_capture, show_and_focus_window, spawn_system_look_watcher,
    system_accent_color, system_animations_enabled, system_high_contrast,
    system_prefers_dark_mode, system_transparency_enabled, window_screen_rect, ContrastColors,
    DwmBackdropMode, SingleInstanceGuard, SingleInstanceOutcome, SystemLook, SystemWatchEvent,
    MAIN_WINDOW_TITLE, SINGLE_INSTANCE_MUTEX_NAME,
};
