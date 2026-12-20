//! Privacy controls preventing learning or prediction in sensitive contexts.

/// Evaluates whether local learning and suggestion tracking must be suppressed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrivacyGuard {
    learning_paused: bool,
    excluded_apps: Vec<String>,
}

impl PrivacyGuard {
    /// Creates a new [`PrivacyGuard`] normalizing `excluded_apps` for case-insensitive matching.
    pub fn new(learning_paused: bool, excluded_apps: Vec<String>) -> Self {
        let normalized = excluded_apps
            .into_iter()
            .map(|app| app.trim().to_ascii_lowercase())
            .filter(|app| !app.is_empty())
            .collect();
        Self {
            learning_paused,
            excluded_apps: normalized,
        }
    }

    /// Returns `true` when learning is globally paused by the user.
    pub fn is_learning_paused(&self) -> bool {
        self.learning_paused
    }

    /// Updates the global `learning_paused` toggle.
    pub fn set_learning_paused(&mut self, paused: bool) {
        self.learning_paused = paused;
    }

    /// Replaces the excluded application list (matched case-insensitively).
    pub fn set_excluded_apps(&mut self, apps: Vec<String>) {
        self.excluded_apps = apps
            .into_iter()
            .map(|app| app.trim().to_ascii_lowercase())
            .filter(|app| !app.is_empty())
            .collect();
    }

    /// Returns the normalized excluded application identifiers.
    pub fn excluded_apps(&self) -> &[String] {
        &self.excluded_apps
    }

    /// Returns `true` if `active_app` matches any entry in `excluded_apps` (case-insensitively).
    pub fn is_app_excluded(&self, active_app: Option<&str>) -> bool {
        if let Some(app) = active_app {
            let needle = app.trim().to_ascii_lowercase();
            if !needle.is_empty() && self.excluded_apps.iter().any(|ex| ex == &needle) {
                return true;
            }
        }
        false
    }

    /// Returns `true` if learning/prediction must be suppressed for the current context:
    /// - `learning_paused` is `true`, OR
    /// - `is_password_field` is `true`, OR
    /// - `active_app` matches any entry in `excluded_apps` (case-insensitively).
    pub fn should_suppress(&self, is_password_field: bool, active_app: Option<&str>) -> bool {
        self.learning_paused || is_password_field || self.is_app_excluded(active_app)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suppresses_on_paused_password_and_excluded_apps_case_insensitively() {
        let mut guard =
            PrivacyGuard::new(false, vec!["KeePass.exe".into(), "  1Password.exe ".into()]);

        assert!(!guard.should_suppress(false, Some("notepad.exe")));
        assert!(!guard.should_suppress(false, None));

        // Password field always suppresses.
        assert!(guard.should_suppress(true, Some("notepad.exe")));

        // Case-insensitive excluded app match.
        assert!(guard.should_suppress(false, Some("keepass.exe")));
        assert!(guard.should_suppress(false, Some("KEEPASS.EXE")));
        assert!(guard.should_suppress(false, Some("1password.exe")));

        // Global pause suppresses everything.
        guard.set_learning_paused(true);
        assert!(guard.should_suppress(false, Some("notepad.exe")));
    }
}
