//! Non-activating Win32 overlay window styling, subclassing, and positioning.

use std::ffi::c_void;

use windows::Win32::Foundation::{
    GetLastError, SetLastError, ERROR_SUCCESS, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, GetWindowRect, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, GWL_STYLE,
    HWND_TOPMOST, MA_NOACTIVATE, SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, WM_MOUSEACTIVATE, WM_NCCALCSIZE, WM_NCDESTROY, WS_BORDER,
    WS_CAPTION, WS_DLGFRAME, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

use crate::error::HookError;
use crate::platform::monitor_work_area_for_point;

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
        WM_NCCALCSIZE if wparam.0 != 0 => LRESULT(0),
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(overlay_subclass_proc), uid_subclass);
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}

/// Configures `hwnd` as a floating non-activating topmost tool overlay:
/// - Converts window style to borderless `WS_POPUP` with zero non-client frame/inset
/// - Applies `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`
/// - Disables DWM rectangular non-client rendering (`DWMNCRP_DISABLED`) so transparent shapes draw cleanly
/// - Subclasses `WM_MOUSEACTIVATE` (`MA_NOACTIVATE`) and `WM_NCCALCSIZE` (`0`)
/// - Applies `SetWindowPos(HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED)`
pub fn configure_non_activating_overlay(hwnd: isize) -> Result<(), HookError> {
    if hwnd == 0 {
        return Err(HookError::InstallFailed("null overlay HWND".into()));
    }

    let hwnd_win = HWND(hwnd as *mut c_void);
    let current_win_style = unsafe { GetWindowLongPtrW(hwnd_win, GWL_STYLE) };
    let chrome_mask = (WS_CAPTION.0
        | WS_THICKFRAME.0
        | WS_MINIMIZEBOX.0
        | WS_MAXIMIZEBOX.0
        | WS_SYSMENU.0
        | WS_BORDER.0
        | WS_DLGFRAME.0) as isize;
    let desired_win_style = (current_win_style & !chrome_mask) | (WS_POPUP.0 as isize);
    unsafe {
        SetLastError(ERROR_SUCCESS);
        let _ = SetWindowLongPtrW(hwnd_win, GWL_STYLE, desired_win_style);
    }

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

    let nc_policy: i32 = DWMNCRP_DISABLED.0;
    let corner_pref: i32 = DWMWCP_DONOTROUND.0;
    // Ignore unsupported attribute errors on older Windows 10 builds cleanly.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd_win,
            DWMWA_NCRENDERING_POLICY,
            (&nc_policy as *const i32).cast::<c_void>(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd_win,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner_pref as *const i32).cast::<c_void>(),
            std::mem::size_of::<i32>() as u32,
        );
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

/// Moves and resizes a topmost overlay window in physical pixels without activating it.
pub fn set_overlay_bounds_no_activate(
    hwnd: isize,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    show: bool,
) {
    if hwnd == 0 {
        return;
    }

    let flags = if show {
        SWP_NOACTIVATE | SWP_SHOWWINDOW
    } else {
        SWP_NOACTIVATE
    };

    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd as *mut c_void),
            HWND_TOPMOST,
            x,
            y,
            width.max(1),
            height.max(1),
            flags,
        );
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

/// Returns the bounding rectangle `(left, top, right, bottom)` in physical screen coordinates.
pub fn get_window_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    if hwnd == 0 {
        return None;
    }

    let mut rect = RECT::default();
    if unsafe { GetWindowRect(HWND(hwnd as *mut c_void), &mut rect).is_ok() } {
        Some((rect.left, rect.top, rect.right, rect.bottom))
    } else {
        None
    }
}

/// Returns the physical `(width, height)` of `hwnd`, or `None` if unavailable.
pub fn window_size(hwnd: isize) -> Option<(i32, i32)> {
    let (left, top, right, bottom) = get_window_rect(hwnd)?;
    Some(((right - left).max(0), (bottom - top).max(0)))
}

/// Clamps an overlay origin `(x, y)` of `(width, height)` inside `work_area` `(left, top, right, bottom)`.
pub fn clamp_overlay_to_work_area(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    work_area: (i32, i32, i32, i32),
) -> (i32, i32) {
    let (wa_left, wa_top, wa_right, wa_bottom) = work_area;
    let w = width.max(0);
    let h = height.max(0);
    let max_x = (wa_right - w).max(wa_left);
    let max_y = (wa_bottom - h).max(wa_top);
    (x.clamp(wa_left, max_x), y.clamp(wa_top, max_y))
}

/// Moves an overlay window by `(dx, dy)` physical pixels without activating it, clamping to
/// the nearest monitor's work area so dragging never pushes the overlay off-screen.
pub fn move_overlay_by(hwnd: isize, dx: i32, dy: i32) {
    let Some((left, top, right, bottom)) = get_window_rect(hwnd) else {
        return;
    };

    let width = (right - left).max(1);
    let height = (bottom - top).max(1);
    let target_x = left.saturating_add(dx);
    let target_y = top.saturating_add(dy);

    let center_x = target_x.saturating_add(width / 2);
    let center_y = target_y.saturating_add(height / 2);
    let (clamped_x, clamped_y) = if let Some(work_area) =
        monitor_work_area_for_point(center_x, center_y)
            .or_else(|| monitor_work_area_for_point(left, top))
    {
        clamp_overlay_to_work_area(target_x, target_y, width, height, work_area)
    } else {
        (target_x, target_y)
    };

    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd as *mut c_void),
            HWND_TOPMOST,
            clamped_x,
            clamped_y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}
