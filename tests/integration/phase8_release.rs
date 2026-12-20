//! Phase 8 — Release Packaging, NSIS Metadata, Portable Mode, CLI, Autostart,
//! Documentation, and Release Binary Integration Suite.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_desktop_lib::autostart::{format_autostart_command, AUTOSTART_VALUE_NAME, RUN_SUBKEY};
use arun_desktop_lib::cli::{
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
fn tauri_conf_phase8_bundle_metadata_and_icon_resolutions_are_valid() {
    let root = workspace_root();
    let tauri_dir = root.join("apps/arun-desktop/src-tauri");
    let conf_raw =
        std::fs::read_to_string(tauri_dir.join("tauri.conf.json")).expect("read tauri.conf.json");
    let conf: serde_json::Value =
        serde_json::from_str(&conf_raw).expect("parse tauri.conf.json JSON");

    let bundle = &conf["bundle"];
    assert_eq!(bundle["active"].as_bool(), Some(true));

    let targets = bundle["targets"]
        .as_array()
        .expect("bundle.targets must be an array");
    assert!(
        targets.iter().any(|v| v.as_str() == Some("nsis")),
        "bundle.targets must include \"nsis\""
    );

    assert!(
        !bundle["publisher"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .is_empty(),
        "bundle.publisher must be non-empty"
    );
    assert!(
        !bundle["copyright"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .is_empty(),
        "bundle.copyright must be non-empty"
    );
    assert_eq!(bundle["license"].as_str(), Some("MPL-2.0"));

    let license_rel = bundle["licenseFile"]
        .as_str()
        .expect("bundle.licenseFile must be present");
    let resolved_license = tauri_dir
        .join(license_rel)
        .canonicalize()
        .expect("resolve licenseFile");
    let expected_license = root
        .join("LICENSE.txt")
        .canonicalize()
        .expect("canonicalize LICENSE.txt");
    assert_eq!(resolved_license, expected_license);

    let windows_cfg = &bundle["windows"];
    assert_eq!(windows_cfg["allowDowngrades"].as_bool(), Some(false));

    let nsis = &windows_cfg["nsis"];
    assert_eq!(nsis["installMode"].as_str(), Some("currentUser"));

    let hooks_rel = nsis["installerHooks"]
        .as_str()
        .expect("bundle.windows.nsis.installerHooks must be present");
    let resolved_hooks = tauri_dir
        .join(hooks_rel)
        .canonicalize()
        .expect("resolve installerHooks");
    let expected_hooks = tauri_dir
        .join("nsis/hooks.nsh")
        .canonicalize()
        .expect("canonicalize nsis/hooks.nsh");
    assert_eq!(resolved_hooks, expected_hooks);

    let ico_bytes = std::fs::read(tauri_dir.join("icons/icon.ico")).expect("read icons/icon.ico");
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
    let hooks_path = workspace_root().join("apps/arun-desktop/src-tauri/nsis/hooks.nsh");
    let hooks = std::fs::read_to_string(&hooks_path).expect("read nsis/hooks.nsh");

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
