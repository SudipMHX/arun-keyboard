//! Windows monitor and DPI work-area utilities for safe multi-monitor popup placement.

use std::mem::size_of;

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};

/// Resolves the work-area rectangle `(left, top, right, bottom)` (excluding taskbar)
/// of the monitor nearest to physical screen coordinates `(x, y)`.
pub fn monitor_work_area_for_point(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    let point = POINT { x, y };
    let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_invalid() {
        return None;
    }

    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };

    let ok = unsafe { GetMonitorInfoW(monitor, &mut info).as_bool() };
    if !ok {
        return None;
    }

    let rect = info.rcWork;
    Some((rect.left, rect.top, rect.right, rect.bottom))
}
