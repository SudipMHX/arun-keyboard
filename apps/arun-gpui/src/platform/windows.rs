//! Win32 single-instance, window lifecycle, DWM backdrop, and theme detection helpers.

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, SetLastError, BOOL, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HANDLE,
    HWND, LPARAM, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, GetSysColor, MonitorFromWindow, COLOR_GRAYTEXT, COLOR_HIGHLIGHT,
    COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    SYS_COLOR_INDEX,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::{
    RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW, RegQueryValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_NOTIFY, KEY_QUERY_VALUE, REG_DWORD, REG_NOTIFY_CHANGE_LAST_SET,
    REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
    EVENT_MODIFY_STATE, INFINITE,
};
use windows::Win32::UI::Accessibility::{
    HCF_HIGHCONTRASTON, HIGHCONTRASTW, HIGHCONTRASTW_FLAGS,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON,
};
use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_FLUSHNOWAIT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, FindWindowW, GetWindowLongPtrW, GetWindowRect, IsIconic,
    SendMessageW, SetClassLongPtrW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, SystemParametersInfoW, GCLP_HICON, GCLP_HICONSM, GWL_STYLE, HICON, ICON_BIG,
    ICON_SMALL, LR_DEFAULTCOLOR, SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_RESTORE,
    SW_SHOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_SETICON, WS_CAPTION, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_SYSMENU,
};

/// Named Win32 mutex used to enforce a single running desktop instance of অরুণ : ARUN.
pub const SINGLE_INSTANCE_MUTEX_NAME: &str = "Local\\ARUN_Bangla_Keyboard_SingleInstance";

/// Named Win32 auto-reset event signaled when a second launch asks the running instance to show `main`.
pub const SHOW_MAIN_EVENT_NAME: &str = "Local\\ARUN_ShowMainWindow_Event";

/// Main Studio window title matched when activating an already-running Arun instance.
pub const MAIN_WINDOW_TITLE: &str = "Arun — Bangla Keyboard";

const PERSONALIZE_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const APPS_USE_LIGHT_THEME_VALUE: &str = "AppsUseLightTheme";
const ENABLE_TRANSPARENCY_VALUE: &str = "EnableTransparency";
const DWM_SUBKEY: &str = r"Software\Microsoft\Windows\DWM";
const DWM_ACCENT_COLOR_VALUE: &str = "AccentColor";
const DESKTOP_SUBKEY: &str = r"Control Panel\Desktop";

/// First Windows 11 build (`21H2`).
const WIN11_BUILD: u32 = 22000;
/// First Windows build supporting `DWMWA_SYSTEMBACKDROP_TYPE` (Windows 11 `22H2`).
const SYSTEM_BACKDROP_BUILD: u32 = 22621;
/// First Windows 10 build supporting `ACCENT_ENABLE_ACRYLICBLURBEHIND` (`1809`).
const WIN10_ACRYLIC_BUILD: u32 = 17763;

/// Windows 11 DWM system backdrop material mapped to `DWMWA_SYSTEMBACKDROP_TYPE` (`38`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum DwmBackdropMode {
    /// `DWMSBT_NONE` (`1`) — disables system backdrop material.
    #[default]
    None = 1,
    /// `DWMSBT_MAINWINDOW` (`2`) — Windows 11 Mica backdrop.
    Mica = 2,
    /// `DWMSBT_TRANSIENTWINDOW` (`3`) — Windows 11 native Acrylic blur backdrop.
    Acrylic = 3,
    /// `DWMSBT_TABBEDWINDOW` (`4`) — Windows 11 Mica Alt backdrop.
    Tabbed = 4,
}

impl DwmBackdropMode {
    /// Returns the Win32 `DWM_SYSTEMBACKDROP_TYPE` integer value (`1`, `2`, `3`, or `4`).
    pub const fn as_dwm_value(self) -> i32 {
        self as i32
    }
}

/// Returns the running Windows build number from HKLM registry, or `0` on failure.
///
/// Build-detection pattern inspired by RustyFiles (`crates/rf-win/src/osver.rs`, MIT License).
pub fn windows_build_number() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| read_dword_or_sz_build().unwrap_or(0))
}

/// Returns `true` when the build supports Windows 11 `DWMWA_SYSTEMBACKDROP_TYPE`.
pub const fn supports_dwm_system_backdrop(build: u32) -> bool {
    build == 0 || build >= SYSTEM_BACKDROP_BUILD
}

fn read_dword_or_sz_build() -> Option<u32> {
    struct OwnedHkey(HKEY);
    impl Drop for OwnedHkey {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was opened cleanly and has not yet been closed.
                let _ = unsafe { RegCloseKey(self.0) };
            }
        }
    }

    let subkey = to_wide_null(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let value_name = to_wide_null("CurrentBuildNumber");
    let mut raw_hkey = HKEY::default();
    // SAFETY: `subkey` is null-terminated UTF-16 and `raw_hkey` is stack-allocated.
    let status = unsafe {
        RegOpenKeyExW(
            windows::Win32::System::Registry::HKEY_LOCAL_MACHINE,
            PCWSTR::from_raw(subkey.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut raw_hkey,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let _owned = OwnedHkey(raw_hkey);

    let mut reg_type = REG_VALUE_TYPE::default();
    let mut buf = [0u16; 32];
    let mut byte_len = (buf.len() * size_of::<u16>()) as u32;
    // SAFETY: `buf` is valid writable UTF-16 storage matching `byte_len`.
    let q = unsafe {
        RegQueryValueExW(
            raw_hkey,
            PCWSTR::from_raw(value_name.as_ptr()),
            None,
            Some(&mut reg_type),
            Some(buf.as_mut_ptr().cast::<u8>()),
            Some(&mut byte_len),
        )
    };
    if q != ERROR_SUCCESS {
        return None;
    }
    let u16_len = (byte_len as usize / 2).min(buf.len());
    let end = buf[..u16_len]
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(u16_len);
    String::from_utf16_lossy(&buf[..end]).trim().parse().ok()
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

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

/// Sets or clears undocumented `SetWindowCompositionAttribute` (`WCA_ACCENT_POLICY = 19`)
/// for Windows 10 Acrylic blur fallback (`state = 4`) or disabling legacy accent (`state = 0`).
unsafe fn set_window_composition_accent(hwnd: HWND, state: u32, abgr_tint: u32) {
    type SetWindowCompositionAttributeFn =
        unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

    let user32_name = to_wide_null("user32.dll");
    // SAFETY: `user32_name` is null-terminated UTF-16.
    let Ok(user32) = GetModuleHandleW(PCWSTR::from_raw(user32_name.as_ptr())) else {
        return;
    };
    let Some(proc_addr) = GetProcAddress(
        user32,
        PCSTR::from_raw(c"SetWindowCompositionAttribute".as_ptr().cast::<u8>()),
    ) else {
        return;
    };

    // SAFETY: `SetWindowCompositionAttribute` matches the Win32 signature above.
    let func: SetWindowCompositionAttributeFn = std::mem::transmute(proc_addr);
    let mut accent = AccentPolicy {
        accent_state: state,
        accent_flags: if state == 4 { 2 } else { 0 },
        gradient_color: abgr_tint,
        animation_id: 0,
    };
    let mut data = WindowCompositionAttribData {
        attrib: 19, // WCA_ACCENT_POLICY
        pv_data: (&mut accent as *mut AccentPolicy).cast::<c_void>(),
        cb_data: size_of::<AccentPolicy>(),
    };
    let _ = func(hwnd, &mut data);
}

const ARUN_ICON_ICO: &[u8] = include_bytes!("../../../../assets/icons/arun-icon.ico");

fn extract_ico_frame_bytes(ico: &[u8], target_dim: u8) -> Option<&[u8]> {
    if ico.len() < 6 || u16::from_le_bytes([ico[2], ico[3]]) != 1 {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut best: Option<(u32, &[u8])> = None;

    for idx in 0..count {
        let off = 6 + idx * 16;
        if off + 16 > ico.len() {
            break;
        }
        let dim = if ico[off] == 0 {
            256u32
        } else {
            u32::from(ico[off])
        };
        let size =
            u32::from_le_bytes([ico[off + 8], ico[off + 9], ico[off + 10], ico[off + 11]]) as usize;
        let data_off =
            u32::from_le_bytes([ico[off + 12], ico[off + 13], ico[off + 14], ico[off + 15]])
                as usize;
        if data_off.saturating_add(size) > ico.len() || size == 0 {
            continue;
        }
        let slice = &ico[data_off..data_off + size];
        if dim == u32::from(target_dim) {
            return Some(slice);
        }
        let diff = dim.abs_diff(u32::from(target_dim));
        if best.is_none_or(|(best_diff, _)| diff < best_diff) {
            best = Some((diff, slice));
        }
    }

    best.map(|(_, slice)| slice)
}

fn cached_window_hicons() -> (isize, isize) {
    static HICONS: OnceLock<(isize, isize)> = OnceLock::new();
    *HICONS.get_or_init(|| {
        let make_icon = |dim: u8| -> isize {
            let Some(frame) = extract_ico_frame_bytes(ARUN_ICON_ICO, dim) else {
                return 0;
            };
            // SAFETY: `frame` points to valid embedded PNG/ICO image bytes for process lifetime.
            let handle = unsafe {
                CreateIconFromResourceEx(
                    frame,
                    true,
                    0x0003_0000,
                    i32::from(dim),
                    i32::from(dim),
                    LR_DEFAULTCOLOR,
                )
            };
            handle.map_or(0, |h| h.0 as isize)
        };
        (make_icon(48), make_icon(16))
    })
}

/// Strips OS titlebar & native caption buttons (`WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX`)
/// while preserving resize borders (`WS_THICKFRAME`) and taskbar identity (`WS_EX_APPWINDOW`),
/// and explicitly binds the updated ARUN taskbar/window icons (`WM_SETICON` + class icon).
///
/// Safely no-ops for `hwnd == 0` or invalid handles.
pub fn configure_main_window_chrome_and_icon(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    let hwnd_win = HWND(hwnd as *mut c_void);

    // Strip caption/system menu bits so Windows DWM does not draw ghost `— □ ×` caption buttons
    // on top of the borderless client canvas when `DwmExtendFrameIntoClientArea` is active.
    let style = unsafe { GetWindowLongPtrW(hwnd_win, GWL_STYLE) } as u32;
    let strip_mask = WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
    let next_style = style & !strip_mask;
    if style != 0 && next_style != style {
        // SAFETY: Updating window style bits with `SetWindowPos(SWP_FRAMECHANGED)` on `hwnd_win`.
        unsafe {
            SetWindowLongPtrW(hwnd_win, GWL_STYLE, next_style as isize);
            let _ = SetWindowPos(
                hwnd_win,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    let (big_icon, small_icon) = cached_window_hicons();
    if big_icon != 0 {
        // SAFETY: `big_icon` is a process-lifetime `HICON` handle created by `CreateIconFromResourceEx`.
        unsafe {
            let _ = SendMessageW(
                hwnd_win,
                WM_SETICON,
                WPARAM(ICON_BIG as usize),
                LPARAM(big_icon),
            );
            let _ = SetClassLongPtrW(hwnd_win, GCLP_HICON, big_icon);
        }
    }
    if small_icon != 0 {
        // SAFETY: `small_icon` is a process-lifetime `HICON` handle created by `CreateIconFromResourceEx`.
        unsafe {
            let _ = SendMessageW(
                hwnd_win,
                WM_SETICON,
                WPARAM(ICON_SMALL as usize),
                LPARAM(small_icon),
            );
            let _ = SetClassLongPtrW(hwnd_win, GCLP_HICONSM, small_icon);
        }
    }

    let _ = HICON::default();
    static SHELL_NOTIFIED: AtomicBool = AtomicBool::new(false);
    if !SHELL_NOTIFIED.swap(true, Ordering::AcqRel) {
        // Ask Explorer to drop any stale path-cached taskbar icon without blocking.
        // SAFETY: Null pointers are documented for `SHCNE_ASSOCCHANGED`.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSHNOWAIT, None, None) };
    }
}

/// Applies Win32 DWM dark-mode frame (`DWMWA_USE_IMMERSIVE_DARK_MODE = 20`), extends the
/// glass sheet across the full client area (`DwmExtendFrameIntoClientArea`), preserves Windows 11
/// rounded window corners (`DWMWCP_ROUND`), and configures native background blur:
/// - Windows 11 (`>= 22621`): `DWMWA_SYSTEMBACKDROP_TYPE` (`None = 1`, `Mica = 2`, `Acrylic = 3`, `Tabbed = 4`).
/// - Windows 10 (`>= 17763`): `SetWindowCompositionAttribute` Acrylic blur-behind fallback.
///
/// Safely no-ops for `hwnd == 0` and invalid window handles.
pub fn apply_dwm_backdrop(hwnd: isize, is_dark: bool, mode: DwmBackdropMode) {
    if hwnd == 0 {
        return;
    }

    let hwnd_win = HWND(hwnd as *mut c_void);
    let build = windows_build_number();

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

    if build == 0 || build >= WIN11_BUILD {
        let corner = DWMWCP_ROUND.0;
        // SAFETY: `corner` is a stack-allocated `i32` matching `size_of::<i32>()`.
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd_win,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner as *const i32).cast::<c_void>(),
                size_of::<i32>() as u32,
            )
        };
    }

    if mode == DwmBackdropMode::None {
        // SAFETY: Clears legacy composition accent and restores standard non-extended frame margins.
        unsafe { set_window_composition_accent(hwnd_win, 0, 0) };
        let reset_margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 0,
            cyBottomHeight: 0,
        };
        let _ = unsafe { DwmExtendFrameIntoClientArea(hwnd_win, &reset_margins) };
        if supports_dwm_system_backdrop(build) {
            let none_val = DwmBackdropMode::None.as_dwm_value();
            let _ = unsafe {
                DwmSetWindowAttribute(
                    hwnd_win,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    (&none_val as *const i32).cast::<c_void>(),
                    size_of::<i32>() as u32,
                )
            };
        }
        return;
    }

    // Extend DWM sheet across the entire client area so Acrylic/Mica shows behind transparent GPUI layers.
    let full_sheet = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    // SAFETY: `full_sheet` is a stack-allocated `MARGINS` struct.
    let _ = unsafe { DwmExtendFrameIntoClientArea(hwnd_win, &full_sheet) };

    if supports_dwm_system_backdrop(build) {
        // Clear any AccentPolicy set by GPUI's `Transparent`/`Blurred` background state before setting DWM backdrop.
        // SAFETY: `hwnd_win` is checked non-zero and `set_window_composition_accent` ignores invalid handles safely.
        unsafe { set_window_composition_accent(hwnd_win, 0, 0) };
        let backdrop_type: i32 = mode.as_dwm_value();
        // SAFETY: `backdrop_type` is a stack-allocated `i32` matching `size_of::<i32>()`.
        let dwm_res = unsafe {
            DwmSetWindowAttribute(
                hwnd_win,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&backdrop_type as *const i32).cast::<c_void>(),
                size_of::<i32>() as u32,
            )
        };
        if dwm_res.is_ok() {
            return;
        }
    }

    if build == 0 || build >= WIN10_ACRYLIC_BUILD {
        // Windows 10 Acrylic blur-behind (`ACCENT_ENABLE_ACRYLICBLURBEHIND = 4`), ABGR color format.
        let abgr_tint: u32 = if is_dark {
            0x9E_16_12_10
        } else {
            0xB8_FA_F6_F2
        };
        // SAFETY: `state = 4` enables OS compositor Acrylic blur behind translucent client regions.
        unsafe { set_window_composition_accent(hwnd_win, 4, abgr_tint) };
    }
}

/// Applies or clears Acrylic blur for non-activating popup overlays without breaking `WS_EX_NOACTIVATE`.
///
/// When enabled, rounds the HWND corners with `DWMWCP_ROUND` so DWM Acrylic aligns cleanly with
/// overlay surfaces; when disabled, restores `DWMWCP_DONOTROUND` and clears DWM margins.
pub fn apply_overlay_dwm_backdrop(hwnd: isize, is_dark: bool, enable_acrylic: bool) {
    if hwnd == 0 {
        return;
    }
    if enable_acrylic {
        apply_dwm_backdrop(hwnd, is_dark, DwmBackdropMode::Acrylic);
        return;
    }
    apply_dwm_backdrop(hwnd, is_dark, DwmBackdropMode::None);
    let build = windows_build_number();
    if build == 0 || build >= WIN11_BUILD {
        let hwnd_win = HWND(hwnd as *mut c_void);
        let corner = DWMWCP_DONOTROUND.0;
        // SAFETY: `corner` is a stack-allocated `i32` matching `size_of::<i32>()`.
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd_win,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner as *const i32).cast::<c_void>(),
                size_of::<i32>() as u32,
            )
        };
    }
}

/// Returns physical screen coordinates `(left, top, right, bottom)` for `hwnd`.
pub fn window_screen_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    if hwnd == 0 {
        return None;
    }
    let hwnd_win = HWND(hwnd as *mut c_void);
    let mut rect = RECT::default();
    // SAFETY: `rect` is a valid stack-allocated `RECT`.
    if unsafe { GetWindowRect(hwnd_win, &mut rect) }.is_ok() {
        Some((rect.left, rect.top, rect.right, rect.bottom))
    } else {
        None
    }
}

/// Returns full physical monitor bounds `(left, top, right, bottom)` hosting `hwnd`.
pub fn monitor_full_rect_for_window(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    if hwnd == 0 {
        return None;
    }
    let hwnd_win = HWND(hwnd as *mut c_void);
    // SAFETY: `MonitorFromWindow` accepts any `HWND` safely and returns a monitor handle.
    let monitor = unsafe { MonitorFromWindow(hwnd_win, MONITOR_DEFAULTTONEAREST) };
    if monitor.0.is_null() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info.cbSize` is initialized and `monitor` is non-null.
    if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        Some((
            info.rcMonitor.left,
            info.rcMonitor.top,
            info.rcMonitor.right,
            info.rcMonitor.bottom,
        ))
    } else {
        None
    }
}

/// Captures pointer events to `hwnd` during overlay click-and-drag gestures.
pub fn capture_window_mouse(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    let hwnd_win = HWND(hwnd as *mut c_void);
    // SAFETY: `hwnd_win` is non-null; Win32 ignores capture requests for invalid handles safely.
    let _ = unsafe { SetCapture(hwnd_win) };
}

/// Releases active Win32 mouse capture after an overlay drag completes.
pub fn release_window_mouse_capture() {
    // SAFETY: Releasing thread mouse capture is valid unconditionally.
    let _ = unsafe { ReleaseCapture() };
}

/// Returns whether the physical left mouse button is currently pressed.
pub fn is_left_mouse_button_down() -> bool {
    // SAFETY: `VK_LBUTTON` query has no preconditions.
    let state = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } as u16;
    (state & 0x8000) != 0
}

/// Windows High Contrast theme colors (`0xRRGGBB`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContrastColors {
    pub background: u32,
    pub text: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub disabled: u32,
}

/// Snapshot of Windows personalization settings used by Smooth glass & motion resolution.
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

/// Events emitted when Windows appearance settings or the desktop wallpaper change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemWatchEvent {
    LookChanged,
    WallpaperChanged,
}

/// Reads a single `REG_DWORD` value under `HKEY_CURRENT_USER`.
fn read_hkcu_dword(subkey_path: &str, value_name: &str) -> Option<u32> {
    struct OwnedHkey(HKEY);
    impl Drop for OwnedHkey {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was opened by `RegOpenKeyExW` and has not been closed.
                let _ = unsafe { RegCloseKey(self.0) };
            }
        }
    }

    let subkey = to_wide_null(subkey_path);
    let value = to_wide_null(value_name);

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
        return None;
    }
    let _owned_key = OwnedHkey(raw_hkey);

    let mut reg_type = REG_VALUE_TYPE::default();
    let mut data: u32 = 0;
    let mut data_len = size_of::<u32>() as u32;
    // SAFETY: `raw_hkey` is open with `KEY_QUERY_VALUE`, `value` is null-terminated UTF-16,
    // and `data` has capacity `4` bytes.
    let query_status = unsafe {
        RegQueryValueExW(
            raw_hkey,
            PCWSTR::from_raw(value.as_ptr()),
            None,
            Some(&mut reg_type),
            Some((&mut data as *mut u32).cast::<u8>()),
            Some(&mut data_len),
        )
    };

    if query_status == ERROR_SUCCESS && reg_type == REG_DWORD && data_len == size_of::<u32>() as u32
    {
        Some(data)
    } else {
        None
    }
}

/// Reads Windows' `AppsUseLightTheme` registry setting (`0` => dark mode, fallback `false`).
pub fn system_prefers_dark_mode() -> bool {
    read_hkcu_dword(PERSONALIZE_SUBKEY, APPS_USE_LIGHT_THEME_VALUE)
        .map(|val| val == 0)
        .unwrap_or(false)
}

/// Reads Windows' `EnableTransparency` registry setting (defaults to `true` on failure).
pub fn system_transparency_enabled() -> bool {
    read_hkcu_dword(PERSONALIZE_SUBKEY, ENABLE_TRANSPARENCY_VALUE)
        .map(|val| val != 0)
        .unwrap_or(true)
}

/// Reads Windows' DWM accent color (`0xRRGGBB`) from `HKCU\Software\Microsoft\Windows\DWM\AccentColor`.
pub fn system_accent_color() -> Option<u32> {
    // Registry stores `AccentColor` as ABGR (`0xAABBGGRR`).
    let abgr = read_hkcu_dword(DWM_SUBKEY, DWM_ACCENT_COLOR_VALUE)?;
    let r = abgr & 0xFF;
    let g = (abgr >> 8) & 0xFF;
    let b = (abgr >> 16) & 0xFF;
    Some((r << 16) | (g << 8) | b)
}

/// Reads Windows' "Animation effects" preference via `SPI_GETCLIENTAREAANIMATION`.
pub fn system_animations_enabled() -> bool {
    let mut enabled = BOOL::from(true);
    // SAFETY: `enabled` is a valid stack `BOOL` out-pointer for `SPI_GETCLIENTAREAANIMATION`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut BOOL).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_ok() {
        enabled.as_bool()
    } else {
        true
    }
}

const fn colorref_to_rgb(colorref: u32) -> u32 {
    let r = colorref & 0xFF;
    let g = (colorref >> 8) & 0xFF;
    let b = (colorref >> 16) & 0xFF;
    (r << 16) | (g << 8) | b
}

fn read_sys_color_rgb(index: SYS_COLOR_INDEX) -> u32 {
    // SAFETY: `GetSysColor` returns a Win32 `COLORREF` (`0x00BBGGRR`).
    colorref_to_rgb(unsafe { GetSysColor(index) })
}

/// Returns active Windows High Contrast colors when system High Contrast mode is turned on.
pub fn system_high_contrast() -> Option<ContrastColors> {
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: `hc.cbSize` is initialized and `hc` has static/valid layout for `SPI_GETHIGHCONTRAST`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some((&mut hc as *mut HIGHCONTRASTW).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_err() || (hc.dwFlags & HCF_HIGHCONTRASTON) == HIGHCONTRASTW_FLAGS(0) {
        return None;
    }

    Some(ContrastColors {
        background: read_sys_color_rgb(COLOR_WINDOW),
        text: read_sys_color_rgb(COLOR_WINDOWTEXT),
        accent: read_sys_color_rgb(COLOR_HIGHLIGHT),
        on_accent: read_sys_color_rgb(COLOR_HIGHLIGHTTEXT),
        disabled: read_sys_color_rgb(COLOR_GRAYTEXT),
    })
}

/// Reads a full snapshot of Windows theme, accent, transparency, animations, and High Contrast.
pub fn read_system_look() -> SystemLook {
    SystemLook {
        dark: system_prefers_dark_mode(),
        transparency: system_transparency_enabled(),
        animations: system_animations_enabled(),
        accent_rgb: system_accent_color(),
        contrast: system_high_contrast(),
    }
}

/// Spawns a zero-CPU kernel-wait watcher thread for Windows theme, accent, and wallpaper updates.
pub fn spawn_system_look_watcher(sender: async_channel::Sender<SystemWatchEvent>) {
    let _ = std::thread::Builder::new()
        .name("arun-system-look-watch".into())
        .spawn(move || {
            let open_notify_key = |subkey: &str| -> Option<HKEY> {
                let wide = to_wide_null(subkey);
                let mut hkey = HKEY::default();
                let res = unsafe {
                    RegOpenKeyExW(
                        HKEY_CURRENT_USER,
                        PCWSTR::from_raw(wide.as_ptr()),
                        0,
                        KEY_NOTIFY,
                        &mut hkey,
                    )
                };
                if res == ERROR_SUCCESS && !hkey.is_invalid() {
                    Some(hkey)
                } else {
                    None
                }
            };

            let personalize_key = open_notify_key(PERSONALIZE_SUBKEY);
            let dwm_key = open_notify_key(DWM_SUBKEY);
            let desktop_key = open_notify_key(DESKTOP_SUBKEY);

            let make_event = || -> Option<HANDLE> {
                unsafe { CreateEventW(None, false, false, PCWSTR::null()) }
                    .ok()
                    .filter(|h| !h.is_invalid())
            };

            let look_evt = make_event();
            let wall_evt = make_event();

            let arm_notify = |key: Option<HKEY>, evt: Option<HANDLE>| {
                if let (Some(k), Some(e)) = (key, evt) {
                    let _ = unsafe {
                        RegNotifyChangeKeyValue(
                            k,
                            false,
                            REG_NOTIFY_CHANGE_LAST_SET,
                            e,
                            true,
                        )
                    };
                }
            };

            let mut handles = Vec::new();
            let mut look_slot = None;
            let mut wall_slot = None;
            if let Some(e) = look_evt {
                arm_notify(personalize_key, Some(e));
                arm_notify(dwm_key, Some(e));
                look_slot = Some(handles.len() as u32);
                handles.push(e);
            }
            if let Some(e) = wall_evt {
                arm_notify(desktop_key, Some(e));
                wall_slot = Some(handles.len() as u32);
                handles.push(e);
            }

            if handles.is_empty() {
                return;
            }

            loop {
                let wait = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                let idx = wait.0;
                if Some(idx) == look_slot {
                    let _ = sender.send_blocking(SystemWatchEvent::LookChanged);
                    arm_notify(personalize_key, look_evt);
                    arm_notify(dwm_key, look_evt);
                } else if Some(idx) == wall_slot {
                    let _ = sender.send_blocking(SystemWatchEvent::WallpaperChanged);
                    arm_notify(desktop_key, wall_evt);
                } else {
                    break;
                }
            }

            for h in handles {
                let _ = unsafe { CloseHandle(h) };
            }
            for k in [personalize_key, dwm_key, desktop_key].into_iter().flatten() {
                let _ = unsafe { RegCloseKey(k) };
            }
        });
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
        apply_dwm_backdrop(0, false, DwmBackdropMode::Tabbed);
        apply_overlay_dwm_backdrop(0, true, true);
        apply_overlay_dwm_backdrop(0, false, false);
        assert_eq!(window_screen_rect(0), None);
        assert_eq!(monitor_full_rect_for_window(0), None);
    }

    #[test]
    fn nonzero_invalid_hwnd_does_not_panic() {
        // Invalid non-zero HWND should be safely ignored by Win32 calls without panicking.
        let bogus_hwnd = -1isize;
        apply_dwm_backdrop(bogus_hwnd, true, DwmBackdropMode::Mica);
        apply_dwm_backdrop(bogus_hwnd, false, DwmBackdropMode::Acrylic);
        hide_window(bogus_hwnd);
        show_and_focus_window(bogus_hwnd);
    }

    #[test]
    fn dwm_backdrop_mode_values_match_win32_constants() {
        assert_eq!(DwmBackdropMode::default(), DwmBackdropMode::None);
        assert_eq!(DwmBackdropMode::None.as_dwm_value(), 1);
        assert_eq!(DwmBackdropMode::Mica.as_dwm_value(), 2);
        assert_eq!(DwmBackdropMode::Acrylic.as_dwm_value(), 3);
        assert_eq!(DwmBackdropMode::Tabbed.as_dwm_value(), 4);
        assert!(!supports_dwm_system_backdrop(19045));
        assert!(supports_dwm_system_backdrop(22621));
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
        let _ = system_transparency_enabled();
        let _ = system_animations_enabled();
        let _ = system_accent_color();
        let _ = system_high_contrast();
        let _ = read_system_look();
    }
}
