//! Command-line flag parsing, version reporting, and portable-mode path resolution.

use std::path::{Path, PathBuf};

/// Marker file placed next to the executable to activate portable mode automatically.
pub const PORTABLE_MARKER_FILE: &str = "arun.portable";

/// Parsed command-line launch flags for অরুণ : ARUN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LaunchFlags {
    /// Print version information to stdout and exit before GUI initialization (`--version` / `-V`).
    pub show_version: bool,
    /// Launch silently into the system tray (`--autostart`).
    pub autostart: bool,
    /// Store config and user data alongside the executable (`--portable`).
    pub portable: bool,
}

/// Parses raw command-line arguments into [`LaunchFlags`].
///
/// Unknown flags (including OS/WebView2-injected arguments or an executable argv[0] entry) are
/// ignored safely so startup never fails on unrecognized arguments.
pub fn parse_launch_flags(args: &[String]) -> LaunchFlags {
    let mut flags = LaunchFlags::default();
    for arg in args {
        match arg.as_str() {
            "--version" | "-V" => flags.show_version = true,
            "--autostart" => flags.autostart = true,
            "--portable" => flags.portable = true,
            _ => {}
        }
    }
    flags
}

/// Formats the CLI `--version` banner using the crate's semantic version.
pub fn version_banner() -> String {
    format!("অরুণ : ARUN {}", env!("CARGO_PKG_VERSION"))
}

/// Returns `true` when portable mode is enabled via `--portable` or `<exe_dir>/arun.portable`.
pub fn is_portable_mode(exe_dir: Option<&Path>, portable_flag: bool) -> bool {
    if portable_flag {
        return true;
    }
    exe_dir.is_some_and(|dir| dir.join(PORTABLE_MARKER_FILE).is_file())
}

/// Resolves `(config_dir, data_dir)` inside `<exe_dir>/data` for portable deployments.
pub fn resolve_portable_paths(exe_dir: &Path) -> (PathBuf, PathBuf) {
    let data_dir = exe_dir.join("data");
    let config_dir = data_dir.join("config");
    (config_dir, data_dir)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static CLI_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_cli_dir(name: &str) -> PathBuf {
        let seq = CLI_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("arun_cli_test_{name}_{}_{seq}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parse_launch_flags_handles_all_supported_and_unknown_args() {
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
            parse_launch_flags(&["-V".into()]),
            LaunchFlags {
                show_version: true,
                autostart: false,
                portable: false,
            }
        );

        assert_eq!(
            parse_launch_flags(&[
                "arun-desktop.exe".into(),
                "--autostart".into(),
                "--portable".into(),
                "--unknown-flag".into(),
            ]),
            LaunchFlags {
                show_version: false,
                autostart: true,
                portable: true,
            }
        );
    }

    #[test]
    fn version_banner_includes_brand_and_cargo_pkg_version() {
        let banner = version_banner();
        assert_eq!(banner, format!("অরুণ : ARUN {}", env!("CARGO_PKG_VERSION")));
        assert!(banner.contains("ARUN"));
        assert!(banner.contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn is_portable_mode_detects_flag_or_marker_file() {
        let dir = temp_cli_dir("portable_marker");

        assert!(!is_portable_mode(None, false));
        assert!(is_portable_mode(None, true));
        assert!(!is_portable_mode(Some(&dir), false));
        assert!(is_portable_mode(Some(&dir), true));

        let marker = dir.join(PORTABLE_MARKER_FILE);
        std::fs::write(&marker, b"").unwrap();
        assert!(is_portable_mode(Some(&dir), false));

        // Directory with the marker name does not count as a marker file.
        std::fs::remove_file(&marker).unwrap();
        std::fs::create_dir_all(&marker).unwrap();
        assert!(!is_portable_mode(Some(&dir), false));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_portable_paths_returns_data_config_and_data_dirs() {
        let base = Path::new("D:\\Portable\\ARUN");
        let (config_dir, data_dir) = resolve_portable_paths(base);
        assert_eq!(config_dir, base.join("data").join("config"));
        assert_eq!(data_dir, base.join("data"));
    }
}
