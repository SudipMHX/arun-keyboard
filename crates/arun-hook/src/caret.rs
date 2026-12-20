//! 3-tier Windows caret resolver (UIA -> MSAA -> `GetGUIThreadInfo`), DPI/work-area
//! resolution, and non-invasive foreground window inspection.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;

use windows::core::{Interface, HRESULT, PWSTR, VARIANT};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, HANDLE, HWND, POINT, RECT, RPC_E_CHANGED_MODE,
};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, SAFEARRAY,
};
use windows::Win32::System::Ole::{
    SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
    SafeArrayUnaccessData,
};
use windows::Win32::System::Threading::{
    OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    AccessibleObjectFromWindow, CUIAutomation, IAccessible, IUIAutomation, IUIAutomationElement,
    IUIAutomationTextPattern, IUIAutomationTextPattern2, UIA_TextPattern2Id, UIA_TextPatternId,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetGUIThreadInfo, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, CHILDID_SELF, ES_PASSWORD, GUITHREADINFO, GWL_STYLE, OBJID_CARET,
};

use crate::platform::monitor_work_area_for_point;
use crate::types::{CaretPosition, CaretResolution, ForegroundAppInfo};

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct ComApartmentGuard {
    should_uninit: bool,
}

impl ComApartmentGuard {
    fn enter() -> Result<Self, HRESULT> {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_ok() {
            // S_OK or S_FALSE: CoInitializeEx incremented the COM init count on this thread.
            Ok(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            // Thread already has a different COM apartment (e.g. MTA); CoCreateInstance still works.
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(hr)
        }
    }
}

impl Drop for ComApartmentGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

struct SafeArrayGuard(*mut SAFEARRAY);

impl Drop for SafeArrayGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = SafeArrayDestroy(self.0);
            }
        }
    }
}

/// Returns the HWND of the current foreground window (`0` if none).
pub fn foreground_window_hwnd() -> isize {
    let hwnd = unsafe { GetForegroundWindow() };
    hwnd.0 as isize
}

/// Returns the DPI for `hwnd`, falling back to `96` if `hwnd` is null or unavailable.
pub fn window_dpi(hwnd: isize) -> u32 {
    if hwnd == 0 {
        return 96;
    }
    let dpi = unsafe { GetDpiForWindow(HWND(hwnd as *mut c_void)) };
    if dpi == 0 {
        96
    } else {
        dpi
    }
}

/// Queries non-invasive metadata (process basename, elevation, password style) for `hwnd`.
///
/// Never reads or logs typed keystrokes or text contents.
pub fn foreground_app_info(hwnd: isize) -> ForegroundAppInfo {
    if hwnd == 0 {
        return ForegroundAppInfo::default();
    }

    let hwnd_win = HWND(hwnd as *mut c_void);
    let mut pid = 0u32;
    let tid = unsafe { GetWindowThreadProcessId(hwnd_win, Some(&mut pid)) };

    let mut info = ForegroundAppInfo {
        hwnd,
        process_name: None,
        is_elevated: false,
        is_password_field: false,
    };

    if pid != 0 {
        match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            Ok(proc_handle) => {
                let _proc_guard = HandleGuard(proc_handle);
                info.process_name = query_process_basename(proc_handle);
                info.is_elevated = query_process_elevation(proc_handle);
            }
            Err(err) if err.code() == ERROR_ACCESS_DENIED.to_hresult() => {
                info.is_elevated = true;
            }
            Err(_) => {}
        }
    }

    info.is_password_field = detect_password_field(hwnd_win, tid);
    info
}

/// Resolves the physical caret coordinates using ARUN's 3-tier fallback strategy:
/// 1. UI Automation (`IUIAutomationTextPattern2::GetCaretRange` / `IUIAutomationTextPattern::GetSelection`)
/// 2. MSAA (`AccessibleObjectFromWindow(OBJID_CARET)` -> `IAccessible::accLocation`)
/// 3. Win32 `GetGUIThreadInfo` (`rcCaret` + `ClientToScreen`)
///
/// Must be called from the IME/COM worker thread—NEVER inside `WH_KEYBOARD_LL`.
pub fn resolve_caret_position(hwnd: isize) -> Option<CaretPosition> {
    if hwnd == 0 {
        return None;
    }

    let hwnd_win = HWND(hwnd as *mut c_void);
    let mut gti = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    let tid = unsafe { GetWindowThreadProcessId(hwnd_win, None) };
    let has_gti = tid != 0 && unsafe { GetGUIThreadInfo(tid, &mut gti).is_ok() };

    if let Some(pos) = resolve_via_uia() {
        return Some(pos);
    }

    let msaa_hwnd = if has_gti && !gti.hwndCaret.0.is_null() {
        gti.hwndCaret
    } else if has_gti && !gti.hwndFocus.0.is_null() {
        gti.hwndFocus
    } else {
        hwnd_win
    };
    if let Some(pos) = resolve_via_msaa(msaa_hwnd) {
        return Some(pos);
    }

    if has_gti {
        if let Some(pos) = resolve_via_gui_thread_info(&gti) {
            return Some(pos);
        }
    }

    None
}

/// Resolves caret coordinates, fallback window bounds, and monitor DPI for `hwnd`.
pub fn resolve_caret_and_work_area(hwnd: isize) -> CaretResolution {
    let dpi = window_dpi(hwnd);
    let fallback_rect = if hwnd != 0 {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(HWND(hwnd as *mut c_void), &mut rect).is_ok() } {
            Some((rect.left, rect.top, rect.right, rect.bottom))
        } else {
            None
        }
    } else {
        None
    };

    let caret = resolve_caret_position(hwnd);
    CaretResolution {
        unavailable: caret.is_none(),
        caret,
        fallback_rect,
        dpi,
    }
}

fn query_process_basename(proc_handle: HANDLE) -> Option<String> {
    let mut buf = vec![0u16; 512];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            proc_handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok()
    };
    if !ok || len == 0 {
        return None;
    }

    let full = String::from_utf16_lossy(&buf[..len as usize]);
    Path::new(&full)
        .file_name()
        .and_then(|name| name.to_str())
        .map(|s| s.to_ascii_lowercase())
}

fn query_process_elevation(proc_handle: HANDLE) -> bool {
    let mut token = HANDLE::default();
    match unsafe { OpenProcessToken(proc_handle, TOKEN_QUERY, &mut token) } {
        Ok(()) => {
            let _token_guard = HandleGuard(token);
            let mut elevation = TOKEN_ELEVATION::default();
            let mut return_len = 0u32;
            let ok = unsafe {
                GetTokenInformation(
                    token,
                    TokenElevation,
                    Some((&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>()),
                    size_of::<TOKEN_ELEVATION>() as u32,
                    &mut return_len,
                )
                .is_ok()
            };
            ok && elevation.TokenIsElevated != 0
        }
        Err(err) => err.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

fn detect_password_field(hwnd: HWND, tid: u32) -> bool {
    let mut target = hwnd;
    if tid != 0 {
        let mut gti = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetGUIThreadInfo(tid, &mut gti).is_ok() } && !gti.hwndFocus.0.is_null() {
            target = gti.hwndFocus;
        }
    }

    let style = unsafe { GetWindowLongPtrW(target, GWL_STYLE) };
    if (style & (ES_PASSWORD as isize)) != 0 {
        return true;
    }

    let Ok(_com) = ComApartmentGuard::enter() else {
        return false;
    };
    let Ok(uia): Result<IUIAutomation, _> =
        (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
    else {
        return false;
    };
    let Ok(focused) = (unsafe { uia.GetFocusedElement() }) else {
        return false;
    };
    unsafe { focused.CurrentIsPassword() }.is_ok_and(|b| b.as_bool())
}

fn resolve_via_uia() -> Option<CaretPosition> {
    let _com = ComApartmentGuard::enter().ok()?;
    let uia: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let focused: IUIAutomationElement = unsafe { uia.GetFocusedElement() }.ok()?;

    if let Ok(text_pat2) =
        unsafe { focused.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id) }
    {
        let mut is_active = windows::Win32::Foundation::BOOL(0);
        if let Ok(range) = unsafe { text_pat2.GetCaretRange(&mut is_active) } {
            if let Ok(psa) = unsafe { range.GetBoundingRectangles() } {
                if let Some(pos) = extract_caret_from_safearray(psa) {
                    return Some(pos);
                }
            }
        }
    }

    if let Ok(text_pat) =
        unsafe { focused.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) }
    {
        if let Ok(selection) = unsafe { text_pat.GetSelection() } {
            if let Ok(len) = unsafe { selection.Length() } {
                if len > 0 {
                    if let Ok(range) = unsafe { selection.GetElement(0) } {
                        if let Ok(psa) = unsafe { range.GetBoundingRectangles() } {
                            if let Some(pos) = extract_caret_from_safearray(psa) {
                                return Some(pos);
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

fn extract_caret_from_safearray(psa: *mut SAFEARRAY) -> Option<CaretPosition> {
    if psa.is_null() {
        return None;
    }
    let _guard = SafeArrayGuard(psa);

    let lbound = unsafe { SafeArrayGetLBound(psa, 1) }.ok()?;
    let ubound = unsafe { SafeArrayGetUBound(psa, 1) }.ok()?;
    if ubound < lbound {
        return None;
    }
    let count = (ubound - lbound + 1) as usize;
    if count < 4 {
        return None;
    }

    let mut data_ptr = std::ptr::null_mut();
    unsafe { SafeArrayAccessData(psa, &mut data_ptr) }.ok()?;
    let rect = if !data_ptr.is_null() {
        let slice = unsafe { std::slice::from_raw_parts(data_ptr as *const f64, count) };
        Some((slice[0], slice[1], slice[2], slice[3]))
    } else {
        None
    };
    unsafe {
        let _ = SafeArrayUnaccessData(psa);
    }

    let (left, top, width, height) = rect?;
    if !left.is_finite() || !top.is_finite() || !height.is_finite() || height <= 0.0 {
        return None;
    }
    if left == 0.0 && top == 0.0 && width == 0.0 && height == 0.0 {
        return None;
    }

    let x = left.round() as i32;
    let h = (height.round() as i32).max(1);
    let y = (top + height).round() as i32;
    Some(CaretPosition {
        x,
        y,
        height: h,
        monitor_work_area: monitor_work_area_for_point(x, y),
    })
}

fn resolve_via_msaa(hwnd: HWND) -> Option<CaretPosition> {
    if hwnd.0.is_null() {
        return None;
    }

    let mut ptr: *mut c_void = std::ptr::null_mut();
    unsafe {
        AccessibleObjectFromWindow(hwnd, OBJID_CARET.0 as u32, &IAccessible::IID, &mut ptr).ok()?;
    }
    if ptr.is_null() {
        return None;
    }
    let accessible: IAccessible = unsafe { IAccessible::from_raw(ptr) };

    let mut left = 0i32;
    let mut top = 0i32;
    let mut width = 0i32;
    let mut height = 0i32;
    let child_self = VARIANT::from(CHILDID_SELF as i32);

    unsafe {
        accessible
            .accLocation(&mut left, &mut top, &mut width, &mut height, &child_self)
            .ok()?;
    }

    if height <= 0 || (left == 0 && top == 0 && width == 0) {
        return None;
    }

    let y = top + height;
    Some(CaretPosition {
        x: left,
        y,
        height: height.max(1),
        monitor_work_area: monitor_work_area_for_point(left, y),
    })
}

fn resolve_via_gui_thread_info(gti: &GUITHREADINFO) -> Option<CaretPosition> {
    if gti.hwndCaret.0.is_null() {
        return None;
    }
    let height = gti.rcCaret.bottom - gti.rcCaret.top;
    if height <= 0 {
        return None;
    }

    let mut pt = POINT {
        x: gti.rcCaret.left,
        y: gti.rcCaret.bottom,
    };
    if !unsafe { ClientToScreen(gti.hwndCaret, &mut pt).as_bool() } {
        return None;
    }

    Some(CaretPosition {
        x: pt.x,
        y: pt.y,
        height: height.max(1),
        monitor_work_area: monitor_work_area_for_point(pt.x, pt.y),
    })
}
