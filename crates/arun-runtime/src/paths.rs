//! Application config, data, portable, and asset path resolution for অরুণ : ARUN.

use std::path::{Path, PathBuf};

use crate::cli::{is_portable_mode, resolve_portable_paths};

/// Application directory identifier matching existing `%APPDATA%\app.arun.keyboard\` paths.
pub const APP_IDENTIFIER: &str = "app.arun.keyboard";

/// Resolved runtime paths for configuration, SQLite learning DB, and bundled resource directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config_path: PathBuf,
    pub learning_db_path: Option<PathBuf>,
    pub resource_dir: Option<PathBuf>,
    pub portable: bool,
}

/// Resolves standard (`%APPDATA%\app.arun.keyboard\`) and portable (`<exe_dir>\data\`) paths.
pub fn resolve_app_paths(portable_flag: bool) -> AppPaths {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let portable = is_portable_mode(exe_dir.as_deref(), portable_flag);

    if portable {
        if let Some(dir) = exe_dir.as_deref() {
            let (config_dir, data_dir) = resolve_portable_paths(dir);
            return AppPaths {
                config_path: config_dir.join("config.json"),
                learning_db_path: Some(data_dir.join("learning.db")),
                resource_dir: exe_dir,
                portable: true,
            };
        }
        tracing::warn!(
            "portable mode requested, but executable directory could not be resolved; falling back to standard app paths"
        );
    }

    let base_dir = dirs::config_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_IDENTIFIER);

    AppPaths {
        config_path: base_dir.join("config.json"),
        learning_db_path: Some(base_dir.join("learning.db")),
        resource_dir: exe_dir,
        portable: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_app_paths_non_portable_preserves_app_identifier() {
        let paths = resolve_app_paths(false);
        assert!(paths.config_path.ends_with("config.json"));
        if !paths.portable {
            assert!(paths.config_path.to_string_lossy().contains(APP_IDENTIFIER));
            assert!(paths
                .learning_db_path
                .as_ref()
                .is_some_and(|p| p.to_string_lossy().contains(APP_IDENTIFIER)));
        }
    }

    #[test]
    fn resolve_app_paths_portable_uses_data_subdirectory() {
        let paths = resolve_app_paths(true);
        assert!(paths.portable);
        assert!(paths
            .config_path
            .ends_with(Path::new("data").join("config").join("config.json")));
        assert!(paths
            .learning_db_path
            .as_ref()
            .is_some_and(|p| p.ends_with(Path::new("data").join("learning.db"))));
    }
}
