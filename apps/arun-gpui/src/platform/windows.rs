//! Win32 single-instance, window lifecycle, DWM backdrop, and theme detection helpers.

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, SetLastError, BOOL, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HANDLE,
    HWND,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    REG_DWORD, REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    INFINITE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW,
};

/// Named Win32 mutex used to enforce a single running desktop instance of অরুণ : ARUN.
pub const SINGLE_INSTANCE_MUTEX_NAME: &str = "Local\\ARUN_Bangla_Keyboard_SingleInstance";

/// Named Win32 auto-reset event signaled when a second launch asks the running instance to show `main`.
pub const SHOW_MAIN_EVENT_NAME: &str = "Local\\ARUN_ShowMainWindow_Event";

/// Main Studio window title matched when activating an already-running ARUN instance.
pub const MAIN_WINDOW_TITLE: &str = "অরুণ : ARUN — Bangla Keyboard";

const PERSONALIZE_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const APPS_USE_LIGHT_THEME_VALUE: &str = "AppsUseLightTheme";

/// Windows 11 DWM system backdrop material mapped to `DWMWA_SYSTEMBACKDROP_TYPE` (`38`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum DwmBackdropMode {
    /// `DWMSBT_NONE` (`1`) — disables system backdrop material.
    #[default]
    None = 1,
    /// `DWMSBT_MAINWINDOW` (`2`) — Windows 11 Mica backdrop.
    Mica = 2,
    /// `DWMSBT_TRANSIENTWINDOW` (`3`) — Windows 11 Acrylic backdrop.
    Acrylic = 3,
}

impl DwmBackdropMode {
    /// Returns the Win32 `DWM_SYSTEMBACKDROP_TYPE` integer value (`1`, `2`, or `3`).
    pub const fn as_dwm_value(self) -> i32 {
        self as i32
    }
}

/// RAII guard holding the named Win32 single-instance mutex and wake event handles.
#[derive(Debug)]
pub struct SingleInstanceGuard {
    handle: HANDLE,
    wake_event: HANDLE,
    stopped: Arc<AtomicBool>,
}

// SAFETY: Win32 mutex/event `HANDLE`s can be safely closed from any thread via `CloseHandle`.
unsafe impl Send for SingleInstanceGuard {}
// SAFETY: `SingleInstanceGuard` only reads/closes its immutable handles on `Drop`.
unsafe impl Sync for SingleInstanceGuard {}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        if !self.wake_event.is_invalid() {
            let _ = unsafe { SetEvent(self.wake_event) };
            let _ = unsafe { CloseHandle(self.wake_event) };
            self.wake_event = HANDLE::default();
        }
        if !self.handle.is_invalid() {
            // SAFETY: `self.handle` was returned by `CreateMutexW` and has not been closed yet.
            let _ = unsafe { CloseHandle(self.handle) };
            self.handle = HANDLE::default();
        }
    }
}

/// Outcome of acquiring the ARUN single-instance mutex.
#[derive(Debug)]
pub enum SingleInstanceOutcome {
    /// This process is the primary ARUN instance and owns the mutex guard.
    Primary(SingleInstanceGuard),
    /// Another ARUN instance already owns the mutex (its window was focused or signaled).
    AlreadyRunning,
}

impl SingleInstanceGuard {
    /// Attempts to acquire [`SINGLE_INSTANCE_MUTEX_NAME`].
    ///
    /// If another instance is already running (`ERROR_ALREADY_EXISTS`), attempts to restore
    /// and focus the existing [`MAIN_WINDOW_TITLE`] window (and signals [`SHOW_MAIN_EVENT_NAME`]
    /// in case `main` was deferred under `--autostart`), returning [`SingleInstanceOutcome::AlreadyRunning`].
    pub fn acquire() -> Result<SingleInstanceOutcome, String> {
        Self::acquire_named(
            SINGLE_INSTANCE_MUTEX_NAME,
            SHOW_MAIN_EVENT_NAME,
            MAIN_WINDOW_TITLE,
        )
    }

    /// Acquires a named Win32 mutex and activates `window_title` / `event_name` if already held.
    pub fn acquire_named(
        mutex_name: &str,
        event_name: &str,
        window_title: &str,
    ) -> Result<SingleInstanceOutcome, String> {
        let wide_name = to_wide_null(mutex_name);

        // SAFETY: Clear any stale thread-local error before `CreateMutexW`.
        unsafe { SetLastError(ERROR_SUCCESS) };
        // SAFETY: `wide_name` is null-terminated UTF-16.
        let handle = unsafe { CreateMutexW(None, false, PCWSTR::from_raw(wide_name.as_ptr())) }
            .map_err(|e| format!("CreateMutexW({mutex_name}) failed: {e}"))?;

        // SAFETY: Inspect the immediate Win32 status from `CreateMutexW`.
        let last_err = unsafe { GetLastError() };
        if last_err == ERROR_ALREADY_EXISTS {
            // SAFETY: `handle` is a valid handle to the existing mutex; close our duplicate reference.
            let _ = unsafe { CloseHandle(handle) };
            activate_existing_window_by_title(window_title);
            signal_named_event(event_name);
            return Ok(SingleInstanceOutcome::AlreadyRunning);
        }

        let wide_event = to_wide_null(event_name);
        let wake_event =
            unsafe { CreateEventW(None, false, false, PCWSTR::from_raw(wide_event.as_ptr())) }
                .unwrap_or_default();

        Ok(SingleInstanceOutcome::Primary(Self {
            handle,
            wake_event,
            stopped: Arc::new(AtomicBool::new(false)),
        }))
    }

    /// Spawns a zero-CPU Win32 wait thread calling `on_activate` whenever another launch signals.
    pub fn spawn_activation_listener<F>(&self, on_activate: F)
    where
        F: Fn() + Send + 'static,
    {
        if self.wake_event.is_invalid() {
            return;
        }
        let raw_event = self.wake_event.0 as isize;
        let stopped = Arc::clone(&self.stopped);
        let _ = std::thread::Builder::new()
            .name("arun-instance-wake".into())
            .spawn(move || {
                let evt = HANDLE(raw_event as *mut c_void);
                loop {
                    let res = unsafe { WaitForSingleObject(evt, INFINITE) };
                    if res.0 != 0 || stopped.load(Ordering::Acquire) {
                        break;
                    }
                    on_activate();
                }
            });
    }
}

/// Extracts the Win32 `HWND` (`isize`) from a GPUI [`gpui::Window`], returning `0` on failure.
pub fn extract_hwnd(window: &gpui::Window) -> isize {
    match HasWindowHandle::window_handle(window) {
        Ok(handle) => match handle.as_raw() {
            RawWindowHandle::Win32(win32) => win32.hwnd.get(),
            _ => 0,
        },
        Err(_) => 0,
    }
}

/// Restores/shows a Win32 window and brings it to the foreground. No-op for `hwnd == 0`.
pub fn show_and_focus_window(hwnd: isize) {
    if hwnd == 0 {
        return;
    }

    let hwnd_win = HWND(hwnd as *mut c_void);
    // SAFETY: Caller provides a valid Win32 `HWND` (or 0, guarded above).
    unsafe {
        if IsIconic(hwnd_win).as_bool() {
            let _ = ShowWindow(hwnd_win, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd_win, SW_SHOW);
        }
        let _ = SetForegroundWindow(hwnd_win);
    }
}

/// Hides a Win32 window (e.g., minimize-to-tray). No-op for `hwnd == 0`.
pub fn hide_window(hwnd: isize) {
    if hwnd == 0 {
        return;
    }

    let hwnd_win = HWND(hwnd as *mut c_void);
    // SAFETY: Caller provides a valid Win32 `HWND` (or 0, guarded above).
    unsafe {
        let _ = ShowWindow(hwnd_win, SW_HIDE);
    }
}

/// Applies Win32 DWM dark-mode frame (`DWMWA_USE_IMMERSIVE_DARK_MODE = 20`) and
/// Windows 11 system backdrop (`DWMWA_SYSTEMBACKDROP_TYPE = 38`: `1 = None`, `2 = Mica`, `3 = Acrylic`).
///
/// Safely no-ops for `hwnd == 0` and ignores unsupported attribute errors on Windows 10.
pub fn apply_dwm_backdrop(hwnd: isize, is_dark: bool, mode: DwmBackdropMode) {
    if hwnd == 0 {
        return;
    }

    let hwnd_win = HWND(hwnd as *mut c_void);
    let dark_flag = BOOL::from(is_dark);
    // SAFETY: `dark_flag` is a stack-allocated `BOOL` matching `size_of::<BOOL>()`.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd_win,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_flag as *const BOOL).cast::<c_void>(),
            size_of::<BOOL>() as u32,
        )
    };

    let backdrop_type: i32 = mode.as_dwm_value();
    // SAFETY: `backdrop_type` is a stack-allocated `i32` matching `size_of::<i32>()`.
    // Ignored on Windows 10 or older builds where attribute 38 is unsupported.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd_win,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&backdrop_type as *const i32).cast::<c_void>(),
            size_of::<i32>() as u32,
        )
    };
}

/// Reads Windows' `AppsUseLightTheme` registry setting (`0` => dark mode, fallback `false`).
pub fn system_prefers_dark_mode() -> bool {
    struct OwnedHkey(HKEY);
    impl Drop for OwnedHkey {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was opened by `RegOpenKeyExW` and has not been closed.
                let _ = unsafe { RegCloseKey(self.0) };
            }
        }
    }

    let subkey = to_wide_null(PERSONALIZE_SUBKEY);
    let value_name = to_wide_null(APPS_USE_LIGHT_THEME_VALUE);

    let mut raw_hkey = HKEY::default();
    // SAFETY: `subkey` is null-terminated UTF-16 and `raw_hkey` is a valid out-pointer.
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR::from_raw(subkey.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut raw_hkey,
        )
    };
    if open_status != ERROR_SUCCESS {
        return false;
    }
    let _owned_key = OwnedHkey(raw_hkey);

    let mut reg_type = REG_VALUE_TYPE::default();
    let mut data: u32 = 1;
    let mut data_len = size_of::<u32>() as u32;
    // SAFETY: `raw_hkey` is open with `KEY_QUERY_VALUE`, `value_name` is null-terminated UTF-16,
    // and `data` has capacity `data_len` (`4` bytes).
    let query_status = unsafe {
        RegQueryValueExW(
            raw_hkey,
            PCWSTR::from_raw(value_name.as_ptr()),
            None,
            Some(&mut reg_type),
            Some((&mut data as *mut u32).cast::<u8>()),
            Some(&mut data_len),
        )
    };

    if query_status == ERROR_SUCCESS && reg_type == REG_DWORD && data_len == size_of::<u32>() as u32
    {
        data == 0
    } else {
        false
    }
}

fn signal_named_event(event_name: &str) {
    let wide_event = to_wide_null(event_name);
    if let Ok(evt) = unsafe {
        OpenEventW(
            EVENT_MODIFY_STATE,
            false,
            PCWSTR::from_raw(wide_event.as_ptr()),
        )
    } {
        if !evt.is_invalid() {
            let _ = unsafe { SetEvent(evt) };
            let _ = unsafe { CloseHandle(evt) };
        }
    }
}

fn activate_existing_window_by_title(title: &str) {
    let wide_title = to_wide_null(title);
    // SAFETY: `wide_title` is null-terminated UTF-16.
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR::from_raw(wide_title.as_ptr())) }
    {
        if !hwnd.0.is_null() {
            // SAFETY: `hwnd` was returned by `FindWindowW` and is non-null.
            unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

fn to_wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_hwnd_guards_are_safe_noops() {
        show_and_focus_window(0);
        hide_window(0);
        apply_dwm_backdrop(0, false, DwmBackdropMode::None);
        apply_dwm_backdrop(0, true, DwmBackdropMode::Mica);
        apply_dwm_backdrop(0, true, DwmBackdropMode::Acrylic);
    }

    #[test]
    fn nonzero_invalid_hwnd_does_not_panic() {
        // Invalid non-zero HWND should be safely ignored by Win32 calls without panicking.
        let bogus_hwnd = -1isize;
        apply_dwm_backdrop(bogus_hwnd, true, DwmBackdropMode::Mica);
        hide_window(bogus_hwnd);
        show_and_focus_window(bogus_hwnd);
    }

    #[test]
    fn dwm_backdrop_mode_values_match_win32_constants() {
        assert_eq!(DwmBackdropMode::default(), DwmBackdropMode::None);
        assert_eq!(DwmBackdropMode::None.as_dwm_value(), 1);
        assert_eq!(DwmBackdropMode::Mica.as_dwm_value(), 2);
        assert_eq!(DwmBackdropMode::Acrylic.as_dwm_value(), 3);
    }

    #[test]
    fn single_instance_guard_detects_second_instance_and_releases_on_drop() {
        let test_mutex = format!("Local\\ARUN_Test_Mutex_{}", std::process::id());
        let test_event = format!("Local\\ARUN_Test_Event_{}", std::process::id());
        let first =
            SingleInstanceGuard::acquire_named(&test_mutex, &test_event, "NonExistentTestWindow")
                .expect("first mutex acquire");
        let guard = match first {
            SingleInstanceOutcome::Primary(g) => g,
            SingleInstanceOutcome::AlreadyRunning => panic!("expected primary instance"),
        };

        let second =
            SingleInstanceGuard::acquire_named(&test_mutex, &test_event, "NonExistentTestWindow")
                .expect("second mutex acquire");
        assert!(matches!(second, SingleInstanceOutcome::AlreadyRunning));

        drop(guard);

        let third =
            SingleInstanceGuard::acquire_named(&test_mutex, &test_event, "NonExistentTestWindow")
                .expect("re-acquire after drop");
        assert!(matches!(third, SingleInstanceOutcome::Primary(_)));
    }

    #[test]
    fn system_prefers_dark_mode_returns_bool_without_panicking() {
        let _ = system_prefers_dark_mode();
    }
}
