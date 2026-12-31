//! External browser discovery and selection for the Web Speech API bridge.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::error::VoiceError;

/// Exact window title used by ARUN's isolated Web Speech API loopback bridge page.
pub const WEB_SPEECH_BRIDGE_WINDOW_TITLE: &str = "Arun Web Speech Bridge";

/// Browser descriptor returned to Voice Settings UI layers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedBrowser {
    pub id: String,
    pub name: String,
    pub exe_path: Option<String>,
    pub installed: bool,
    pub supports_web_speech: bool,
}

/// Lists supported Web Speech API browsers installed on this Windows PC plus `"default"`.
pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    let mut list = Vec::new();

    for (id, name, exe_name) in [
        ("edge", "Microsoft Edge", "msedge.exe"),
        ("chrome", "Google Chrome", "chrome.exe"),
        ("brave", "Brave Browser", "brave.exe"),
    ] {
        let path = find_browser_executable(exe_name);
        list.push(DetectedBrowser {
            id: id.to_owned(),
            name: name.to_owned(),
            installed: path.is_some(),
            exe_path: path.map(|p| p.display().to_string()),
            supports_web_speech: true,
        });
    }

    list.push(DetectedBrowser {
        id: "default".into(),
        name: "System Default Browser".into(),
        exe_path: None,
        installed: true,
        supports_web_speech: true,
    });

    list
}

/// Resolves the browser to launch for `selection` (`"auto"`, `"edge"`, `"chrome"`, `"brave"`, `"default"`).
pub fn resolve_browser_choice<'a>(
    selection: &str,
    browsers: &'a [DetectedBrowser],
) -> Option<&'a DetectedBrowser> {
    let normalized = selection.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized == "auto" {
        for preferred in ["edge", "chrome", "brave", "default"] {
            if let Some(found) = browsers.iter().find(|b| b.id == preferred && b.installed) {
                return Some(found);
            }
        }
        return browsers.first();
    }

    if let Some(exact) = browsers
        .iter()
        .find(|b| b.id.eq_ignore_ascii_case(&normalized) && b.installed)
    {
        return Some(exact);
    }

    if normalized != "default" {
        return None;
    }

    browsers.iter().find(|b| b.id == "default")
}

/// Handle for an isolated Chromium (`--app`) Web Speech bridge window, allowing ARUN to
/// hide it silently once listening starts and close it automatically when voice stops.
#[derive(Debug, Default)]
pub struct LaunchedWebSpeechBrowser {
    child: Option<Child>,
    job_handle: isize,
    managed_browser: bool,
}

impl LaunchedWebSpeechBrowser {
    /// Returns the OS process ID of the isolated bridge browser window, if tracked.
    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    /// Hides the browser bridge window once `SpeechRecognition` is actively listening.
    pub fn hide_window(&self) {
        if !self.managed_browser {
            return;
        }
        #[cfg(windows)]
        set_bridge_windows_visibility(self.pid(), false);
    }

    /// Shows the compact browser bridge window (for example when mic permission is needed).
    pub fn show_window(&self) {
        if !self.managed_browser {
            return;
        }
        #[cfg(windows)]
        set_bridge_windows_visibility(self.pid(), true);
    }

    /// Requests clean window closure and ensures the spawned bridge browser and its subprocesses exit.
    pub fn close_gracefully(&mut self) {
        let mut child_opt = self.child.take();
        let job_raw = std::mem::replace(&mut self.job_handle, 0);
        if !self.managed_browser && child_opt.is_none() && job_raw == 0 {
            return;
        }
        self.managed_browser = false;

        let tracked_pid = child_opt.as_ref().map(Child::id);

        #[cfg(windows)]
        {
            let hwnds = find_bridge_windows(tracked_pid);
            for hwnd in &hwnds {
                hide_and_close_hwnd(*hwnd);
            }

            if let Some(child) = child_opt.as_mut() {
                let deadline = Instant::now() + Duration::from_millis(220);
                while Instant::now() < deadline {
                    let exited = matches!(child.try_wait(), Ok(Some(_)));
                    let remaining = find_bridge_windows(tracked_pid);
                    if exited && remaining.is_empty() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
            } else if !hwnds.is_empty() {
                let deadline = Instant::now() + Duration::from_millis(220);
                while Instant::now() < deadline {
                    if find_bridge_windows(None).is_empty() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
            }

            if job_raw != 0 {
                terminate_and_close_job(job_raw);
            }
        }

        #[cfg(not(windows))]
        if let Some(child) = child_opt.as_mut() {
            let deadline = Instant::now() + Duration::from_millis(220);
            while Instant::now() < deadline {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        }

        if let Some(mut child) = child_opt {
            if !matches!(child.try_wait(), Ok(Some(_))) {
                let _ = child.kill();
                let _ = child.wait();
            }
        }

        #[cfg(windows)]
        {
            let mut killed_pids = Vec::new();
            for hwnd in find_bridge_windows(None) {
                let pid = window_owner_pid(hwnd);
                if pid != 0 && !killed_pids.contains(&pid) {
                    killed_pids.push(pid);
                    kill_process_tree_hidden(pid);
                }
            }
        }
    }
}

impl Drop for LaunchedWebSpeechBrowser {
    fn drop(&mut self) {
        self.close_gracefully();
    }
}

/// Launches the selected browser pointed at `bridge_url` (validated loopback `http://127.0.0.1:<port>/...`).
pub fn launch_browser_for_web_speech(
    selection: &str,
    bridge_url: &str,
) -> Result<String, VoiceError> {
    let (name, _handle) = launch_browser_for_web_speech_managed(selection, bridge_url)?;
    Ok(name)
}

/// Launches the selected browser in a compact/manageable window and returns `(browser_name, handle)`.
pub fn launch_browser_for_web_speech_managed(
    selection: &str,
    bridge_url: &str,
) -> Result<(String, LaunchedWebSpeechBrowser), VoiceError> {
    if !bridge_url.starts_with("http://127.0.0.1:") {
        return Err(VoiceError::InvalidConfig(
            "Web Speech bridge URL must target 127.0.0.1 loopback".into(),
        ));
    }

    let browsers = detect_installed_browsers();
    let chosen = resolve_browser_choice(selection, &browsers).ok_or_else(|| {
        VoiceError::ProviderUnavailable(format!(
            "Selected browser '{selection}' is not installed on this PC. Choose another browser or 'Auto'."
        ))
    })?;

    if let Some(exe_path) = chosen.exe_path.as_deref() {
        let path = Path::new(exe_path);
        if !path.is_file() {
            return Err(VoiceError::ProviderUnavailable(format!(
                "{} executable not found at '{}'",
                chosen.name, exe_path
            )));
        }

        #[cfg(windows)]
        cleanup_stale_bridge_windows();

        let profile_dir = web_speech_profile_dir(&chosen.id);
        let _ = std::fs::create_dir_all(&profile_dir);

        let mut cmd = Command::new(path);
        cmd.arg(format!("--user-data-dir={}", profile_dir.display()))
            .arg(format!("--app={bridge_url}"))
            .arg("--new-window")
            .arg("--window-size=320,200")
            .arg("--window-position=24,24")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-background-mode")
            .arg("--disable-extensions")
            .arg("--disable-sync")
            .arg("--disable-background-timer-throttling")
            .arg("--disable-renderer-backgrounding")
            .arg("--disable-backgrounding-occluded-windows")
            .arg("--disable-features=CalculateNativeWinOcclusion,IntensiveWakeUpThrottling,msEdgeStartupBoost");
        // Ignore stderr/stdout so spawning browser never blocks parent process.
        let child = cmd.spawn().map_err(|e| {
            VoiceError::Transcription(format!("failed to launch {}: {e}", chosen.name))
        })?;
        #[cfg(windows)]
        let job_handle = assign_child_to_kill_on_close_job(&child);
        #[cfg(not(windows))]
        let job_handle = 0;

        return Ok((
            chosen.name.clone(),
            LaunchedWebSpeechBrowser {
                child: Some(child),
                job_handle,
                managed_browser: true,
            },
        ));
    }

    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(bridge_url)
            .spawn()
            .map_err(|e| {
                VoiceError::Transcription(format!(
                    "failed to open System Default Browser for Web Speech API: {e}"
                ))
            })?;
        Ok((
            chosen.name.clone(),
            LaunchedWebSpeechBrowser {
                child: None,
                job_handle: 0,
                managed_browser: false,
            },
        ))
    }
    #[cfg(not(windows))]
    {
        let _ = bridge_url;
        Err(VoiceError::ProviderUnavailable(
            "System Default Browser Web Speech launch is only configured on Windows".into(),
        ))
    }
}

fn web_speech_profile_dir(browser_id: &str) -> PathBuf {
    #[cfg(windows)]
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let trimmed = local_app_data.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join("arun")
                .join("web-speech-profile")
                .join(browser_id);
        }
    }
    std::env::temp_dir()
        .join("arun-web-speech-profile")
        .join(browser_id)
}

#[cfg(windows)]
fn assign_child_to_kill_on_close_job(child: &Child) -> isize {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::os::windows::io::AsRawHandle;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    // SAFETY: `CreateJobObjectW` creates an unnamed job object handle owned by this process.
    let Ok(job) = (unsafe { CreateJobObjectW(None, PCWSTR::null()) }) else {
        return 0;
    };

    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let set_ok = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast::<c_void>(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    };
    if set_ok.is_err() {
        let _ = unsafe { CloseHandle(job) };
        return 0;
    }

    let proc_handle = HANDLE(child.as_raw_handle());
    if unsafe { AssignProcessToJobObject(job, proc_handle) }.is_err() {
        let _ = unsafe { CloseHandle(job) };
        return 0;
    }

    job.0 as isize
}

#[cfg(windows)]
fn terminate_and_close_job(job_raw: isize) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::TerminateJobObject;

    if job_raw == 0 {
        return;
    }
    let job = HANDLE(job_raw as *mut c_void);
    // SAFETY: `job_raw` was created via `CreateJobObjectW` and not yet closed.
    unsafe {
        let _ = TerminateJobObject(job, 0);
        let _ = CloseHandle(job);
    }
}

#[cfg(windows)]
fn read_hwnd_text_and_class(hwnd: windows::Win32::Foundation::HWND) -> (String, String) {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetWindowTextW};

    let mut title_buf = [0u16; 256];
    // SAFETY: `hwnd` is supplied by `EnumWindows` and `title_buf` is valid writable storage.
    let title_len = unsafe { GetWindowTextW(hwnd, &mut title_buf) }.max(0) as usize;
    let title = String::from_utf16_lossy(&title_buf[..title_len.min(title_buf.len())]);

    let mut class_buf = [0u16; 128];
    // SAFETY: `hwnd` is supplied by `EnumWindows` and `class_buf` is valid writable storage.
    let class_len = unsafe { GetClassNameW(hwnd, &mut class_buf) }.max(0) as usize;
    let class_name = String::from_utf16_lossy(&class_buf[..class_len.min(class_buf.len())]);

    (title, class_name)
}

#[cfg(windows)]
fn window_owner_pid(hwnd: windows::Win32::Foundation::HWND) -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let mut pid = 0u32;
    // SAFETY: `hwnd` is a valid window handle and `pid` is writable.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid
}

#[cfg(windows)]
fn is_bridge_browser_window(
    hwnd: windows::Win32::Foundation::HWND,
    tracked_pid: Option<u32>,
) -> bool {
    let (title, class_name) = read_hwnd_text_and_class(hwnd);
    if class_name.eq_ignore_ascii_case("IME")
        || class_name.eq_ignore_ascii_case("MSCTFIME UI")
        || class_name.eq_ignore_ascii_case("Chrome_MessageWindow")
    {
        return false;
    }

    let title_lower = title.to_ascii_lowercase();
    if title_lower.contains(&WEB_SPEECH_BRIDGE_WINDOW_TITLE.to_ascii_lowercase()) {
        return true;
    }

    if let Some(pid) = tracked_pid {
        let window_pid = window_owner_pid(hwnd);
        if window_pid == pid
            && class_name.starts_with("Chrome_WidgetWin_")
            && !title.trim().is_empty()
        {
            return true;
        }
    }

    false
}

#[cfg(windows)]
fn find_bridge_windows(tracked_pid: Option<u32>) -> Vec<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::EnumWindows;

    struct SearchCtx {
        tracked_pid: Option<u32>,
        matches: Vec<HWND>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` points to `SearchCtx` on the caller stack for the duration of `EnumWindows`.
        let ctx = unsafe { &mut *(lparam.0 as *mut SearchCtx) };
        if is_bridge_browser_window(hwnd, ctx.tracked_pid) {
            ctx.matches.push(hwnd);
        }
        BOOL(1)
    }

    let mut ctx = SearchCtx {
        tracked_pid,
        matches: Vec::new(),
    };
    // SAFETY: `enum_cb` executes synchronously before `EnumWindows` returns.
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM((&mut ctx as *mut SearchCtx) as isize)) };
    ctx.matches
}

#[cfg(windows)]
fn set_bridge_windows_visibility(tracked_pid: Option<u32>, visible: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};

    let cmd = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
    for hwnd in find_bridge_windows(tracked_pid) {
        // SAFETY: `hwnd` was returned by `EnumWindows` and matched as a bridge window.
        let _ = unsafe { ShowWindow(hwnd, cmd) };
    }
}

#[cfg(windows)]
fn hide_and_close_hwnd(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, ShowWindow, SW_HIDE, WM_CLOSE};

    // SAFETY: `hwnd` is a matched bridge browser window handle.
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

#[cfg(windows)]
fn kill_process_tree_hidden(pid: u32) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if pid == 0 {
        return;
    }
    let pid_arg = pid.to_string();
    let _ = Command::new("taskkill.exe")
        .args(["/F", "/T", "/PID", &pid_arg])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

#[cfg(windows)]
fn cleanup_stale_bridge_windows() {
    let stale = find_bridge_windows(None);
    if stale.is_empty() {
        return;
    }
    for hwnd in &stale {
        hide_and_close_hwnd(*hwnd);
    }

    let deadline = Instant::now() + Duration::from_millis(120);
    while Instant::now() < deadline {
        if find_bridge_windows(None).is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let mut killed_pids = Vec::new();
    for hwnd in find_bridge_windows(None) {
        let pid = window_owner_pid(hwnd);
        if pid != 0 && !killed_pids.contains(&pid) {
            killed_pids.push(pid);
            kill_process_tree_hidden(pid);
        }
    }
}

fn find_browser_executable(exe_name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(reg_path) = query_windows_app_path(exe_name) {
            if reg_path.is_file() {
                return Some(reg_path);
            }
        }

        let mut candidate_roots: Vec<PathBuf> = Vec::new();
        for env_key in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
            if let Ok(val) = std::env::var(env_key) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    candidate_roots.push(PathBuf::from(trimmed));
                }
            }
        }

        let subdirs: &[&str] = match exe_name {
            "msedge.exe" => &[r"Microsoft\Edge\Application\msedge.exe"],
            "chrome.exe" => &[r"Google\Chrome\Application\chrome.exe"],
            "brave.exe" => &[r"BraveSoftware\Brave-Browser\Application\brave.exe"],
            _ => &[],
        };

        for root in candidate_roots {
            for rel in subdirs {
                let p = root.join(rel);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        let _ = exe_name;
        None
    }
}

#[cfg(windows)]
fn query_windows_app_path(exe_name: &str) -> Option<PathBuf> {
    use std::mem::size_of;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_QUERY_VALUE, REG_VALUE_TYPE,
    };

    struct OwnedHkey(HKEY);
    impl Drop for OwnedHkey {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was opened via `RegOpenKeyExW` and has not been closed yet.
                let _ = unsafe { RegCloseKey(self.0) };
            }
        }
    }

    let subkey: Vec<u16> =
        format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe_name}")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut raw_hkey = HKEY::default();
        // SAFETY: `subkey` is null-terminated UTF-16 and `raw_hkey` is a valid out pointer.
        let open_res = unsafe {
            RegOpenKeyExW(
                hive,
                PCWSTR::from_raw(subkey.as_ptr()),
                0,
                KEY_QUERY_VALUE,
                &mut raw_hkey,
            )
        };
        if open_res != ERROR_SUCCESS {
            continue;
        }
        let _owned = OwnedHkey(raw_hkey);

        let mut reg_type = REG_VALUE_TYPE::default();
        let mut buf = [0u16; 512];
        let mut byte_len = (buf.len() * size_of::<u16>()) as u32;
        // SAFETY: `buf` is valid UTF-16 storage matching `byte_len`.
        let q = unsafe {
            RegQueryValueExW(
                raw_hkey,
                PCWSTR::null(),
                None,
                Some(&mut reg_type),
                Some(buf.as_mut_ptr().cast::<u8>()),
                Some(&mut byte_len),
            )
        };
        if q == ERROR_SUCCESS && byte_len >= 2 {
            let u16_len = (byte_len as usize / 2).min(buf.len());
            let end = buf[..u16_len]
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(u16_len);
            let raw_path = String::from_utf16_lossy(&buf[..end]);
            let clean = raw_path.trim().trim_matches('"');
            if !clean.is_empty() {
                return Some(PathBuf::from(clean));
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_browser_choice_prefers_installed_chromium_for_auto_and_respects_explicit() {
        let mock = vec![
            DetectedBrowser {
                id: "edge".into(),
                name: "Microsoft Edge".into(),
                exe_path: None,
                installed: false,
                supports_web_speech: true,
            },
            DetectedBrowser {
                id: "chrome".into(),
                name: "Google Chrome".into(),
                exe_path: Some(r"C:\Chrome\chrome.exe".into()),
                installed: true,
                supports_web_speech: true,
            },
            DetectedBrowser {
                id: "brave".into(),
                name: "Brave Browser".into(),
                exe_path: None,
                installed: false,
                supports_web_speech: true,
            },
            DetectedBrowser {
                id: "default".into(),
                name: "System Default Browser".into(),
                exe_path: None,
                installed: true,
                supports_web_speech: true,
            },
        ];

        assert_eq!(resolve_browser_choice("auto", &mock).unwrap().id, "chrome");
        assert_eq!(
            resolve_browser_choice("chrome", &mock).unwrap().id,
            "chrome"
        );
        assert_eq!(
            resolve_browser_choice("default", &mock).unwrap().id,
            "default"
        );
        assert!(resolve_browser_choice("brave", &mock).is_none());
    }
}
