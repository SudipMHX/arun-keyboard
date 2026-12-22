//! External browser discovery and selection for the Web Speech API bridge.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::error::VoiceError;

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

/// Launches the selected browser pointed at `bridge_url` (validated loopback `http://127.0.0.1:<port>/...`).
pub fn launch_browser_for_web_speech(
    selection: &str,
    bridge_url: &str,
) -> Result<String, VoiceError> {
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

        let mut cmd = Command::new(path);
        cmd.arg(format!("--app={bridge_url}"))
            .arg("--window-size=440,360")
            .arg("--no-first-run")
            .arg("--use-fake-ui-for-media-stream=0");
        // Ignore stderr/stdout so spawning browser never blocks parent process.
        cmd.spawn().map_err(|e| {
            VoiceError::Transcription(format!("failed to launch {}: {e}", chosen.name))
        })?;
        return Ok(chosen.name.clone());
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
        Ok(chosen.name.clone())
    }
    #[cfg(not(windows))]
    {
        let _ = bridge_url;
        Err(VoiceError::ProviderUnavailable(
            "System Default Browser Web Speech launch is only configured on Windows".into(),
        ))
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
