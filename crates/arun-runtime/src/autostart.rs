//! Windows startup (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) registration helpers.

use std::path::Path;

/// Registry subkey under `HKEY_CURRENT_USER` controlling user-session startup programs.
pub const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Registry value name under [`RUN_SUBKEY`] used by অরুণ : ARUN.
pub const AUTOSTART_VALUE_NAME: &str = "ARUN";

/// Formats the quoted startup command line written to the Windows `Run` registry value.
pub fn format_autostart_command(exe_path: &Path, portable: bool) -> String {
    if portable {
        format!("\"{}\" --autostart --portable", exe_path.display())
    } else {
        format!("\"{}\" --autostart", exe_path.display())
    }
}

/// Synchronizes the current user's Windows `Run` registry entry for ARUN.
#[cfg(windows)]
pub fn sync_autostart(enabled: bool, portable: bool) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    struct OwnedHkey(HKEY);
    impl Drop for OwnedHkey {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was opened by `RegCreateKeyExW` or `RegOpenKeyExW` and has not been closed.
                let _ = unsafe { RegCloseKey(self.0) };
            }
        }
    }

    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(AUTOSTART_VALUE_NAME);

    if enabled {
        let exe_path = std::env::current_exe()
            .map_err(|e| format!("failed to resolve current executable path: {e}"))?;
        let command = format_autostart_command(&exe_path, portable);
        let wide_cmd = to_wide_null(&command);
        let data_bytes: Vec<u8> = wide_cmd
            .iter()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();

        let mut raw_hkey = HKEY::default();
        // SAFETY: `subkey` is null-terminated UTF-16 and `raw_hkey` is a valid out-pointer.
        let create_status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR::from_raw(subkey.as_ptr()),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut raw_hkey,
                None,
            )
        };
        if create_status != ERROR_SUCCESS {
            return Err(format!(
                "failed to open/create autostart registry key (Win32 error {})",
                create_status.0
            ));
        }
        let _owned_key = OwnedHkey(raw_hkey);

        // SAFETY: `raw_hkey` is open with `KEY_SET_VALUE`, `value_name` is null-terminated UTF-16,
        // and `data_bytes` holds the null-terminated UTF-16LE `REG_SZ` string.
        let set_status = unsafe {
            RegSetValueExW(
                raw_hkey,
                PCWSTR::from_raw(value_name.as_ptr()),
                0,
                REG_SZ,
                Some(&data_bytes),
            )
        };
        if set_status != ERROR_SUCCESS {
            return Err(format!(
                "failed to write autostart registry value (Win32 error {})",
                set_status.0
            ));
        }
        Ok(())
    } else {
        let mut raw_hkey = HKEY::default();
        // SAFETY: `subkey` is null-terminated UTF-16 and `raw_hkey` is a valid out-pointer.
        let open_status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR::from_raw(subkey.as_ptr()),
                0,
                KEY_SET_VALUE,
                &mut raw_hkey,
            )
        };
        if open_status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if open_status != ERROR_SUCCESS {
            return Err(format!(
                "failed to open autostart registry key (Win32 error {})",
                open_status.0
            ));
        }
        let _owned_key = OwnedHkey(raw_hkey);

        // SAFETY: `raw_hkey` is open with `KEY_SET_VALUE` and `value_name` is null-terminated UTF-16.
        let delete_status =
            unsafe { RegDeleteValueW(raw_hkey, PCWSTR::from_raw(value_name.as_ptr())) };
        if delete_status == ERROR_SUCCESS || delete_status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!(
                "failed to delete autostart registry value (Win32 error {})",
                delete_status.0
            ))
        }
    }
}

/// Non-Windows stub for [`sync_autostart`].
#[cfg(not(windows))]
pub fn sync_autostart(_enabled: bool, _portable: bool) -> Result<(), String> {
    Ok(())
}

/// Returns `true` if the `ARUN` value currently exists under `HKCU\...\Run`.
#[cfg(windows)]
pub fn is_autostart_enabled() -> Result<bool, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    };

    struct OwnedHkey(HKEY);
    impl Drop for OwnedHkey {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was opened by `RegOpenKeyExW` and has not been closed.
                let _ = unsafe { RegCloseKey(self.0) };
            }
        }
    }

    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(AUTOSTART_VALUE_NAME);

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
    if open_status == ERROR_FILE_NOT_FOUND {
        return Ok(false);
    }
    if open_status != ERROR_SUCCESS {
        return Err(format!(
            "failed to open autostart registry key (Win32 error {})",
            open_status.0
        ));
    }
    let _owned_key = OwnedHkey(raw_hkey);

    // SAFETY: `raw_hkey` is open with `KEY_QUERY_VALUE` and `value_name` is null-terminated UTF-16.
    let query_status = unsafe {
        RegQueryValueExW(
            raw_hkey,
            PCWSTR::from_raw(value_name.as_ptr()),
            None,
            None,
            None,
            None,
        )
    };
    if query_status == ERROR_SUCCESS {
        Ok(true)
    } else if query_status == ERROR_FILE_NOT_FOUND {
        Ok(false)
    } else {
        Err(format!(
            "failed to query autostart registry value (Win32 error {})",
            query_status.0
        ))
    }
}

/// Non-Windows stub for [`is_autostart_enabled`].
#[cfg(not(windows))]
pub fn is_autostart_enabled() -> Result<bool, String> {
    Ok(false)
}

#[cfg(windows)]
fn to_wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn format_autostart_command_quotes_exe_and_handles_portable_flag() {
        let exe = Path::new(r"C:\Program Files\ARUN\arun-desktop.exe");
        assert_eq!(
            format_autostart_command(exe, false),
            r#""C:\Program Files\ARUN\arun-desktop.exe" --autostart"#
        );
        assert_eq!(
            format_autostart_command(exe, true),
            r#""C:\Program Files\ARUN\arun-desktop.exe" --autostart --portable"#
        );
    }
}
