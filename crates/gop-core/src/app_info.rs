use serde::{Deserialize, Serialize};

/// Product name shown across the shell.
pub const APP_NAME: &str = "GOP";

/// Implementation stage of this build.
pub const APP_PHASE: &str = "GOP PRD v1.6 — Implementation Build";

/// Static, non-sensitive application metadata returned to the desktop shell.
///
/// This deliberately contains no hardware, user, or host identifiers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub phase: String,
}

/// Build metadata for the running core.
///
/// The version comes from the Cargo workspace package version so the Rust core
/// and the UI package (`apps/desktop/package.json`) stay aligned at release
/// time.
pub fn app_info() -> AppInfo {
    AppInfo {
        name: APP_NAME.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        phase: APP_PHASE.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_non_empty_metadata() {
        let info = app_info();
        assert_eq!(info.name, "GOP");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.phase, "GOP PRD v1.6 — Implementation Build");
        assert!(!info.name.is_empty());
        assert!(!info.version.is_empty());
        assert!(!info.phase.is_empty());
    }

    #[test]
    fn serializes_for_the_desktop_bridge() {
        let info = app_info();
        let json = serde_json::to_string(&info).expect("app info serializes");
        let parsed: AppInfo = serde_json::from_str(&json).expect("app info deserializes");
        assert_eq!(parsed, info);
    }
}
