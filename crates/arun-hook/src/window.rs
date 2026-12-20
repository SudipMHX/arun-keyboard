//! Non-activating Win32 overlay window styling, subclassing, and positioning.

use std::ffi::c_void;

use windows::Win32::Foundation::{
    GetLastError, SetLastError, ERROR_SUCCESS, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST, MA_NOACTIVATE,
    SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    WM_MOUSEACTIVATE, WM_NCDESTROY, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

use crate::error::HookError;

const OVERLAY_SUBCLASS_ID: usize = 0x4152_554E_0001;

unsafe extern "system" fn overlay_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid_subclass: usize,
    _ref_data: usize,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(overlay_subclass_proc), uid_subclass);
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}

/// Configures `hwnd` as a floating non-activating topmost tool overlay:
/// - Applies `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`
/// - Subclasses `WM_MOUSEACTIVATE` to return `MA_NOACTIVATE`
/// - Applies `SetWindowPos(HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED)`
pub fn configure_non_activating_overlay(hwnd: isize) -> Result<(), HookError> {
    if hwnd == 0 {
        return Err(HookError::InstallFailed("null overlay HWND".into()));
    }

    let hwnd_win = HWND(hwnd as *mut c_void);
    let current_style = unsafe { GetWindowLongPtrW(hwnd_win, GWL_EXSTYLE) };
    let desired_style = current_style
        | (WS_EX_NOACTIVATE.0 as isize)
        | (WS_EX_TOOLWINDOW.0 as isize)
        | (WS_EX_TOPMOST.0 as isize);

    unsafe { SetLastError(ERROR_SUCCESS) };
    let prev = unsafe { SetWindowLongPtrW(hwnd_win, GWL_EXSTYLE, desired_style) };
    if prev == 0 {
        let err = unsafe { GetLastError() };
        if err != ERROR_SUCCESS {
            return Err(HookError::InstallFailed(format!(
                "SetWindowLongPtrW(GWL_EXSTYLE) failed: {:?}",
                err
            )));
        }
    }

    let subclass_ok = unsafe {
        SetWindowSubclass(
            hwnd_win,
            Some(overlay_subclass_proc),
            OVERLAY_SUBCLASS_ID,
            0,
        )
    }
    .as_bool();
    if !subclass_ok {
        return Err(HookError::InstallFailed(
            "SetWindowSubclass failed for overlay window".into(),
        ));
    }

    unsafe {
        SetWindowPos(
            hwnd_win,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )
    }
    .map_err(|e| HookError::InstallFailed(format!("SetWindowPos failed: {e}")))?;

    Ok(())
}

/// Moves an overlay window to physical screen coordinates `(x, y)` without activating it.
pub fn position_overlay_no_activate(hwnd: isize, x: i32, y: i32, show: bool) {
    if hwnd == 0 {
        return;
    }

    let flags = if show {
        SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW
    } else {
        SWP_NOSIZE | SWP_NOACTIVATE
    };

    unsafe {
        let _ = SetWindowPos(HWND(hwnd as *mut c_void), HWND_TOPMOST, x, y, 0, 0, flags);
    }
}

/// Hides an overlay window without stealing or altering foreground focus.
pub fn hide_overlay(hwnd: isize) {
    if hwnd == 0 {
        return;
    }

    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd as *mut c_void),
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_HIDEWINDOW,
        );
    }
}
