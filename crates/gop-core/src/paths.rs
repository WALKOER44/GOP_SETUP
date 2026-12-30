//! Runtime data locations.
//!
//! By default GOP follows the platform conventions (`~/.local/share/gop` and
//! `~/GOP Reports` on Linux). Setting `GOP_DATA_DIR` switches the whole
//! application into portable mode: reports, plugins, and cache all live under
//! that directory, which lets the portable launcher keep everything on a USB
//! drive without writing to the host home directory.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimePaths {
    pub portable: bool,
    pub data_dir: String,
    pub reports_dir: String,
    pub plugins_dir: String,
    pub cache_dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Paths {
    portable: bool,
    data_dir: PathBuf,
    reports_dir: PathBuf,
    plugins_dir: PathBuf,
    cache_dir: PathBuf,
}

fn non_empty_env(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let value = value?;
    if value.to_string_lossy().trim().is_empty() {
        None
    } else {
        Some(PathBuf::from(value))
    }
}

fn resolve(home: Option<PathBuf>, data_env: Option<PathBuf>) -> Option<Paths> {
    if let Some(data_dir) = data_env {
        return Some(Paths {
            portable: true,
            reports_dir: data_dir.join("reports"),
            plugins_dir: data_dir.join("plugins"),
            cache_dir: data_dir.join("cache"),
            data_dir,
        });
    }
    let home = home?;
    let data_dir = home.join(".local/share/gop");
    Some(Paths {
        portable: false,
        reports_dir: home.join("GOP Reports"),
        plugins_dir: data_dir.join("plugins"),
        cache_dir: home.join(".cache/gop"),
        data_dir,
    })
}

fn read_env() -> Option<Paths> {
    resolve(
        non_empty_env(std::env::var_os("HOME")),
        non_empty_env(std::env::var_os("GOP_DATA_DIR")),
    )
}

/// Resolves the runtime paths for the current process.
pub fn runtime_paths() -> RuntimePaths {
    match read_env() {
        Some(paths) => RuntimePaths {
            portable: paths.portable,
            data_dir: paths.data_dir.to_string_lossy().to_string(),
            reports_dir: paths.reports_dir.to_string_lossy().to_string(),
            plugins_dir: paths.plugins_dir.to_string_lossy().to_string(),
            cache_dir: paths.cache_dir.to_string_lossy().to_string(),
        },
        None => RuntimePaths {
            portable: false,
            data_dir: String::new(),
            reports_dir: String::new(),
            plugins_dir: String::new(),
            cache_dir: String::new(),
        },
    }
}

/// Directory where exported reports are written. Returns `None` when neither
/// `GOP_DATA_DIR` nor `HOME` is set.
pub fn reports_dir() -> Option<PathBuf> {
    read_env().map(|paths| paths.reports_dir)
}

/// Directory scanned for plugin manifests. Returns `None` when neither
/// `GOP_DATA_DIR` nor `HOME` is set.
pub fn plugins_dir() -> Option<PathBuf> {
    read_env().map(|paths| paths.plugins_dir)
}

/// Directory for optional metadata/package cache. Returns `None` when neither
/// `GOP_DATA_DIR` nor `HOME` is set.
pub fn cache_dir() -> Option<PathBuf> {
    read_env().map(|paths| paths.cache_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_paths_follow_home_layout() {
        let paths = resolve(Some(PathBuf::from("/home/tester")), None).unwrap();
        assert!(!paths.portable);
        assert_eq!(paths.reports_dir, PathBuf::from("/home/tester/GOP Reports"));
        assert_eq!(
            paths.plugins_dir,
            PathBuf::from("/home/tester/.local/share/gop/plugins")
        );
        assert_eq!(paths.cache_dir, PathBuf::from("/home/tester/.cache/gop"));
    }

    #[test]
    fn data_dir_switches_to_portable_layout() {
        let paths = resolve(
            Some(PathBuf::from("/home/tester")),
            Some(PathBuf::from("/media/usb/gop")),
        )
        .unwrap();
        assert!(paths.portable);
        assert_eq!(paths.data_dir, PathBuf::from("/media/usb/gop"));
        assert_eq!(paths.reports_dir, PathBuf::from("/media/usb/gop/reports"));
        assert_eq!(paths.plugins_dir, PathBuf::from("/media/usb/gop/plugins"));
        assert_eq!(paths.cache_dir, PathBuf::from("/media/usb/gop/cache"));
    }

    #[test]
    fn missing_home_and_data_dir_is_none() {
        assert!(resolve(None, None).is_none());
    }

    #[test]
    fn empty_env_values_are_ignored() {
        assert_eq!(non_empty_env(None), None);
        assert_eq!(non_empty_env(Some("   ".into())), None);
        assert_eq!(
            non_empty_env(Some("/tmp/gop".into())),
            Some(PathBuf::from("/tmp/gop"))
        );
    }
}
