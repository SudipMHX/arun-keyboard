//! Phase 8 — Release Packaging, NSIS Metadata, Portable Mode, CLI, Autostart,
//! Documentation, and Release Binary Integration Suite.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_runtime::autostart::{format_autostart_command, AUTOSTART_VALUE_NAME, RUN_SUBKEY};
use arun_runtime::cli::{
    is_portable_mode, parse_launch_flags, resolve_portable_paths, version_banner, LaunchFlags,
    PORTABLE_MARKER_FILE,
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arun_phase8_rel_{label}_{}_{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn parse_ico_resolutions(bytes: &[u8]) -> Vec<(u32, u32)> {
    assert!(
        bytes.len() >= 6,
        "icon.ico must have at least 6-byte header"
    );
    let reserved = u16::from_le_bytes([bytes[0], bytes[1]]);
    let icon_type = u16::from_le_bytes([bytes[2], bytes[3]]);
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    assert_eq!(reserved, 0, "ICO reserved header must be 0");
    assert_eq!(icon_type, 1, "ICO type must be 1");
    assert!(
        bytes.len() >= 6 + count * 16,
        "ICO directory entries truncated"
    );

    let mut dims = Vec::with_capacity(count);
    for idx in 0..count {
        let off = 6 + idx * 16;
        let w = if bytes[off] == 0 {
            256
        } else {
            u32::from(bytes[off])
        };
        let h = if bytes[off + 1] == 0 {
            256
        } else {
            u32::from(bytes[off + 1])
        };
        dims.push((w, h));
    }
    dims
}

#[test]
fn gpui_nsis_packaging_metadata_and_icon_resolutions_are_valid() {
    let root = workspace_root();
    let nsis_dir = root.join("packaging/nsis");
    let installer =
        std::fs::read_to_string(nsis_dir.join("installer.nsi")).expect("read installer.nsi");

    assert!(installer.contains("RequestExecutionLevel user"));
    assert!(installer.contains(r#"!include "hooks.nsh""#));
    assert!(installer.contains("!insertmacro NSIS_HOOK_POSTUNINSTALL"));
    assert!(installer.contains("MPL-2.0") || root.join("LICENSE.txt").is_file());
    assert!(installer.contains(r#"LICENSE.txt"#));
    assert!(installer.contains(r#"Database.db3"#));
    assert!(installer.contains(r#"autodict.dct"#));
    assert!(installer.contains(r#"arun-icon.ico"#));

    let ico_bytes =
        std::fs::read(root.join("assets/icons/arun-icon.ico")).expect("read arun-icon.ico");
    let dims: BTreeSet<(u32, u32)> = parse_ico_resolutions(&ico_bytes).into_iter().collect();
    for required in [(16, 16), (32, 32), (48, 48), (256, 256)] {
        assert!(
            dims.contains(&required),
            "icon.ico missing required resolution {required:?}; found {dims:?}"
        );
    }
}

#[test]
fn nsis_hooks_cleans_hkcu_run_arun_entry_on_postuninstall() {
    let hooks_path = workspace_root().join("packaging/nsis/hooks.nsh");
    let hooks = std::fs::read_to_string(&hooks_path).expect("read packaging/nsis/hooks.nsh");

    assert!(hooks.contains("!macro NSIS_HOOK_POSTUNINSTALL"));
    assert!(hooks.contains("!macroend"));
    assert!(
        hooks.contains(
            r#"DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ARUN""#
        ),
        "hooks.nsh must delete HKCU Run\\ARUN value on uninstall"
    );
    assert!(hooks.contains("ClearErrors"));
}

#[test]
fn gpui_migration_has_zero_tauri_react_or_webview2_remnants() {
    let root = workspace_root();
    assert!(
        !root.join("apps/arun-desktop").exists(),
        "apps/arun-desktop must be removed after GPUI migration"
    );

    let root_cargo = std::fs::read_to_string(root.join("Cargo.toml")).expect("read root Cargo.toml");
    assert!(!root_cargo.contains("arun-desktop"));
    assert!(!root_cargo.contains("tauri"));

    let gpui_cargo =
        std::fs::read_to_string(root.join("apps/arun-gpui/Cargo.toml")).expect("read gpui Cargo.toml");
    assert!(gpui_cargo.contains("gpui = \"0.3.0\""));
    assert!(gpui_cargo.contains("name = \"arun-desktop\""));
    for forbidden in ["tauri", "wry", "tao", "webview2"] {
        assert!(
            !gpui_cargo.to_ascii_lowercase().contains(forbidden),
            "unexpected {forbidden} dependency in apps/arun-gpui/Cargo.toml"
        );
    }

    let themes_reg = std::fs::read_to_string(root.join("apps/arun-gpui/src/ui/themes/registry.rs"))
        .expect("read themes/registry.rs");
    for theme_id in arun_core::BUILTIN_THEME_IDS {
        assert!(
            themes_reg.contains(&format!("\"{theme_id}\"")),
            "missing GPUI theme {theme_id}"
        );
    }

    let app_bridge = std::fs::read_to_string(root.join("apps/arun-gpui/src/app_bridge.rs"))
        .expect("read app_bridge.rs");
    assert!(app_bridge.contains("pub const ALL: [StudioTab; 11]"));
}

#[test]
fn cli_and_autostart_formatting_work_across_edge_cases_without_mutating_registry() {
    assert_eq!(parse_launch_flags(&[]), LaunchFlags::default());
    assert_eq!(
        parse_launch_flags(&["--version".into()]),
        LaunchFlags {
            show_version: true,
            autostart: false,
            portable: false,
        }
    );
    assert_eq!(
        parse_launch_flags(&["-V".into(), "--portable".into(), "--autostart".into()]),
        LaunchFlags {
            show_version: true,
            autostart: true,
            portable: true,
        }
    );
    assert_eq!(
        parse_launch_flags(&["arun-desktop.exe".into(), "--webview2-arg=1".into()]),
        LaunchFlags::default()
    );

    assert_eq!(version_banner(), "অরুণ : ARUN 0.1.0");

    let dir = temp_dir("portable_cli");
    assert!(!is_portable_mode(None, false));
    assert!(is_portable_mode(None, true));
    assert!(!is_portable_mode(Some(&dir), false));

    let marker = dir.join(PORTABLE_MARKER_FILE);
    std::fs::write(&marker, "ARUN Portable Mode Marker\n").expect("write marker");
    assert!(is_portable_mode(Some(&dir), false));

    let (cfg_dir, data_dir) = resolve_portable_paths(&dir);
    assert_eq!(data_dir, dir.join("data"));
    assert_eq!(cfg_dir, dir.join("data").join("config"));

    let spaced_exe = Path::new(r"C:\Program Files (x86)\My Arun Folder\arun-desktop.exe");
    assert_eq!(
        format_autostart_command(spaced_exe, false),
        r#""C:\Program Files (x86)\My Arun Folder\arun-desktop.exe" --autostart"#
    );
    assert_eq!(
        format_autostart_command(spaced_exe, true),
        r#""C:\Program Files (x86)\My Arun Folder\arun-desktop.exe" --autostart --portable"#
    );
    assert_eq!(RUN_SUBKEY, r"Software\Microsoft\Windows\CurrentVersion\Run");
    assert_eq!(AUTOSTART_VALUE_NAME, "ARUN");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn phase8_documentation_and_license_files_are_complete_and_accurate() {
    let root = workspace_root();
    let readme = std::fs::read_to_string(root.join("README.md")).expect("read README.md");
    let shortcuts =
        std::fs::read_to_string(root.join("docs/SHORTCUTS.md")).expect("read docs/SHORTCUTS.md");
    let troubleshooting = std::fs::read_to_string(root.join("docs/TROUBLESHOOTING.md"))
        .expect("read docs/TROUBLESHOOTING.md");
    let license = std::fs::read_to_string(root.join("LICENSE.txt")).expect("read LICENSE.txt");

    assert!(!readme.trim().is_empty());
    assert!(!shortcuts.trim().is_empty());
    assert!(!troubleshooting.trim().is_empty());
    assert!(license.contains("Mozilla Public License Version 2.0"));

    for hotkey in ["F12", "Shift+F12", "Ctrl+Shift+V", "Ctrl+Shift+K"] {
        assert!(
            readme.contains(hotkey),
            "README.md missing hotkey documentation: {hotkey}"
        );
        assert!(
            shortcuts.contains(hotkey),
            "docs/SHORTCUTS.md missing hotkey documentation: {hotkey}"
        );
    }

    for token in [
        "--version",
        "--portable",
        "--autostart",
        "arun.portable",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
    ] {
        assert!(
            troubleshooting.contains(token),
            "docs/TROUBLESHOOTING.md missing documentation for {token}"
        );
    }
    assert!(readme.contains("arun.portable"));
    assert!(readme.contains("--version"));
    assert!(readme.contains("--portable"));
    assert!(readme.contains("--autostart"));
}

#[test]
fn build_release_script_stages_expected_portable_and_doc_assets() {
    let root = workspace_root();
    let script_path = root.join("scripts/build-release.ps1");
    let script = std::fs::read_to_string(&script_path).expect("read scripts/build-release.ps1");

    for expected in [
        "arun.portable",
        "Database.db3",
        "autodict.dct",
        "LICENSE.txt",
        "README.md",
        r"docs\SHORTCUTS.md",
        r"docs\TROUBLESHOOTING.md",
        "SHA256SUMS.txt",
    ] {
        assert!(
            script.contains(expected),
            "scripts/build-release.ps1 missing staging reference: {expected}"
        );
    }
}

#[test]
fn release_binary_version_flag_outputs_expected_banner_when_present() {
    let exe = workspace_root().join("target/release/arun-desktop.exe");
    if !exe.is_file() {
        return;
    }

    let output = Command::new(&exe)
        .arg("--version")
        .output()
        .expect("execute arun-desktop.exe --version");
    assert!(
        output.status.success(),
        "arun-desktop.exe --version failed with status {:?}",
        output.status
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.trim(), "অরুণ : ARUN 0.1.0");
}
