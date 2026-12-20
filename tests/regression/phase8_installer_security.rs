//! Phase 8 — Installer, Autostart, Portable Isolation, CLI, and Release Packaging
//! Security Regression Suite.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use arun_desktop_lib::autostart::{format_autostart_command, is_autostart_enabled};
use arun_desktop_lib::cli::{
    is_portable_mode, parse_launch_flags, resolve_portable_paths, LaunchFlags, PORTABLE_MARKER_FILE,
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arun_phase8_sec_{label}_{}_{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn installer_config_enforces_current_user_no_downgrade_and_safe_hook_scope() {
    let root = workspace_root();
    let tauri_dir = root.join("apps/arun-desktop/src-tauri");
    let conf_raw =
        std::fs::read_to_string(tauri_dir.join("tauri.conf.json")).expect("read tauri.conf.json");
    let conf: serde_json::Value = serde_json::from_str(&conf_raw).expect("parse tauri.conf.json");

    // Must not request machine-wide elevation or allow silent downgrades
    assert_eq!(
        conf["bundle"]["windows"]["nsis"]["installMode"].as_str(),
        Some("currentUser")
    );
    assert_eq!(
        conf["bundle"]["windows"]["allowDowngrades"].as_bool(),
        Some(false)
    );

    // Installer hooks must stay strictly inside src-tauri/nsis/ and never delete whole Run key or HKLM
    let hooks_rel = conf["bundle"]["windows"]["nsis"]["installerHooks"]
        .as_str()
        .expect("installerHooks");
    let hooks_path = tauri_dir
        .join(hooks_rel)
        .canonicalize()
        .expect("hooks path");
    let nsis_dir = tauri_dir.join("nsis").canonicalize().expect("nsis dir");
    assert!(
        hooks_path.starts_with(&nsis_dir),
        "installerHooks must stay inside src-tauri/nsis/"
    );

    let hooks = std::fs::read_to_string(&hooks_path).expect("read hooks.nsh");
    assert!(!hooks.contains("DeleteRegKey"));
    assert!(!hooks.contains("HKLM"));
    assert!(!hooks.contains("ExecWait"));
    assert!(!hooks.contains("nsExec"));

    // Bundled resources must never include user data/DB/secrets
    let resources = conf["bundle"]["resources"]
        .as_object()
        .expect("bundle.resources");
    for (src, dst) in resources {
        let dst_str = dst.as_str().unwrap_or_default();
        assert!(!src.contains("learning.db") && !dst_str.contains("learning.db"));
        assert!(!src.contains("config.json") && !dst_str.contains("config.json"));
        assert!(!src.contains("personal_dict") && !dst_str.contains("personal_dict"));
    }
}

#[test]
fn cli_flag_parser_and_portable_paths_resist_adversarial_inputs() {
    // Unknown/malicious flags must be ignored safely without panic or enabling privileged flags
    let adversarial = vec![
        "--help; rm -rf /".to_string(),
        "--portable=false".to_string(),
        "--autostart=true".to_string(),
        "-v".to_string(),
        "\0--version".to_string(),
        "C:\\Path With Spaces\\arun-desktop.exe".to_string(),
    ];
    assert_eq!(parse_launch_flags(&adversarial), LaunchFlags::default());

    // Directory named arun.portable must NOT activate portable mode (must be a regular file)
    let dir = temp_dir("portable_dir_spoof");
    std::fs::create_dir_all(dir.join(PORTABLE_MARKER_FILE)).expect("mkdir arun.portable");
    assert!(!is_portable_mode(Some(&dir), false));

    // resolve_portable_paths must keep both config_dir and data_dir strictly inside exe_dir/data
    let base = Path::new(r"C:\Users\User Name\Portable\ARUN");
    let (config_dir, data_dir) = resolve_portable_paths(base);
    assert!(data_dir.starts_with(base));
    assert!(config_dir.starts_with(&data_dir));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn autostart_command_always_quotes_paths_with_spaces_and_probe_is_readonly() {
    let paths = [
        Path::new(r"C:\Program Files\ARUN\arun-desktop.exe"),
        Path::new(r"C:\Users\First Last\AppData\Local\ARUN\arun-desktop.exe"),
        Path::new(r"D:\Tools\Bangla & Typing\arun-desktop.exe"),
    ];
    for exe in paths {
        let std_cmd = format_autostart_command(exe, false);
        assert!(
            std_cmd.starts_with('"') && std_cmd.ends_with("\" --autostart"),
            "autostart command must quote exe path to prevent unquoted path hijack: {std_cmd}"
        );
        assert!(!std_cmd.contains("--portable"));

        let portable_cmd = format_autostart_command(exe, true);
        assert!(
            portable_cmd.starts_with('"') && portable_cmd.ends_with("\" --autostart --portable"),
            "portable autostart command must quote exe path: {portable_cmd}"
        );
    }

    // Read-only registry check must succeed without creating or mutating HKCU\...\Run\ARUN
    let probe = is_autostart_enabled();
    assert!(probe.is_ok(), "read-only autostart query failed: {probe:?}");
}

#[test]
fn release_script_and_docs_enforce_strict_packaging_and_privacy_hygiene() {
    let root = workspace_root();
    let script = std::fs::read_to_string(root.join("scripts/build-release.ps1"))
        .expect("read build-release.ps1");

    assert!(script.contains("Set-StrictMode -Version Latest"));
    assert!(script.contains("$ErrorActionPreference = \"Stop\""));
    assert!(script.contains("Get-FileHash"));
    assert!(script.contains("-Algorithm SHA256"));
    assert!(!script.contains("learning.db"));
    assert!(!script.contains("config.json"));
    assert!(!script.contains("personal_dict.txt"));
    assert!(!script.contains("sk-"));
    assert!(!script.contains("BEGIN PRIVATE KEY"));

    let troubleshooting = std::fs::read_to_string(root.join("docs/TROUBLESHOOTING.md"))
        .expect("read docs/TROUBLESHOOTING.md");
    assert!(troubleshooting.contains("strictly in RAM"));
    assert!(troubleshooting.contains("password field"));
    assert!(troubleshooting.contains("%APPDATA%\\app.arun.keyboard"));
}
