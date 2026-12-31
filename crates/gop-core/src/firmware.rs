//! Vendor firmware update management via fwupd / LVFS.
//!
//! `fwupdmgr` is only ever invoked with a fixed argument allowlist and without
//! a shell. Reading updates is read-only; refreshing metadata and installing a
//! firmware update both require explicit confirmation from the caller. Firmware
//! packages and metadata are fetched and signature-verified by fwupd itself.

use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gop_common::{ComponentStatus, GopError, GopResult};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::sysutil::{command_exists, run_limited, truncate_chars};

const GET_UPDATES_TIMEOUT_SECONDS: u64 = 25;
const REFRESH_TIMEOUT_SECONDS: u64 = 120;
const UPDATE_TIMEOUT_SECONDS: u64 = 1800;
const MAX_DEVICE_ID_LEN: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareUpdate {
    pub id: String,
    pub name: String,
    pub vendor: Option<String>,
    pub current_version: Option<String>,
    pub latest_version: Option<String>,
    pub size_bytes: Option<u64>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub requires_reboot: bool,
    pub install_duration_seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareStatus {
    pub available: bool,
    pub status: ComponentStatus,
    pub summary: String,
    pub backend: String,
    pub backend_version: Option<String>,
    pub updates: Vec<FirmwareUpdate>,
    pub checked_at_ms: u64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareRefreshResult {
    pub refreshed: bool,
    pub summary: String,
    pub output: String,
    pub duration_ms: u64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareInstallResult {
    pub device_id: String,
    pub name: String,
    pub success: bool,
    pub output: String,
    pub duration_ms: u64,
    pub summary: String,
    pub notes: Vec<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// Device IDs come from fwupd (hex digests or GUIDs). Reject anything that
/// could look like an option or shell input.
pub(crate) fn is_safe_device_id(id: &str) -> bool {
    let trimmed = id.trim();
    !trimmed.is_empty()
        && trimmed.len() <= MAX_DEVICE_ID_LEN
        && trimmed
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn str_field(obj: &Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn u64_field(obj: &Map<String, Value>, key: &str) -> Option<u64> {
    obj.get(key).and_then(Value::as_u64)
}

fn has_flag(obj: &Map<String, Value>, flag: &str) -> bool {
    obj.get("Flags")
        .and_then(Value::as_array)
        .map(|flags| flags.iter().any(|value| value.as_str() == Some(flag)))
        .unwrap_or(false)
}

/// Parses `fwupdmgr get-updates --json` output. Accepts the standard
/// `{"Devices": [...]}` document as well as a bare array of devices.
pub(crate) fn parse_updates_json(raw: &str) -> Result<Vec<FirmwareUpdate>, String> {
    let trimmed = raw.trim().trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("fwupdmgr returned no output.".into());
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|error| format!("fwupd returned invalid JSON: {error}"))?;
    let devices: Vec<&Value> = match &value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(map) => match map.get("Devices").or_else(|| map.get("devices")) {
            Some(Value::Array(items)) => items.iter().collect(),
            Some(_) => return Err("fwupd JSON field Devices is not an array.".into()),
            None => return Err("fwupd JSON did not include a Devices list.".into()),
        },
        _ => return Err("fwupd JSON root was not an object or array.".into()),
    };

    let mut updates = Vec::new();
    for device in devices {
        let Some(obj) = device.as_object() else {
            continue;
        };
        let Some(id) = str_field(obj, "DeviceId").or_else(|| str_field(obj, "DeviceID")) else {
            continue;
        };
        if !is_safe_device_id(&id) {
            continue;
        }
        let releases: Vec<&Map<String, Value>> = obj
            .get("Releases")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(Value::as_object).collect())
            .unwrap_or_default();
        let release = releases.first().copied();
        let latest_version = release
            .and_then(|item| str_field(item, "Version"))
            .or_else(|| str_field(obj, "LatestVersion"))
            .or_else(|| str_field(obj, "VersionLowest"));
        let size_bytes = release
            .and_then(|item| u64_field(item, "Size"))
            .or_else(|| u64_field(obj, "Size"));
        let summary = release
            .and_then(|item| str_field(item, "Summary"))
            .or_else(|| str_field(obj, "Summary"));
        let description = release
            .and_then(|item| str_field(item, "Description"))
            .or_else(|| str_field(obj, "Description"));
        let install_duration = release
            .and_then(|item| u64_field(item, "InstallDuration"))
            .or_else(|| u64_field(obj, "InstallDuration"));
        let requires_reboot = has_flag(obj, "needs-reboot")
            || release
                .map(|item| has_flag(item, "needs-reboot"))
                .unwrap_or(false);
        updates.push(FirmwareUpdate {
            id,
            name: str_field(obj, "Name").unwrap_or_else(|| "Firmware device".into()),
            vendor: str_field(obj, "Vendor"),
            current_version: str_field(obj, "Version"),
            latest_version,
            size_bytes,
            summary,
            description,
            requires_reboot,
            install_duration_seconds: install_duration,
        });
    }
    updates.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(updates)
}

fn fwupd_version() -> Option<String> {
    let (_, output) = run_limited("fwupdmgr", &["--version"], 4)?;
    output
        .lines()
        .find(|line| line.contains("org.freedesktop.fwupd"))
        .and_then(|line| line.split_whitespace().last())
        .filter(|value| value.chars().any(|c| c.is_ascii_digit()))
        .map(str::to_string)
}

fn metadata_cache_present() -> bool {
    let root = Path::new("/var/lib/fwupd/metadata");
    let Ok(entries) = std::fs::read_dir(root) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            return true;
        }
        if path.is_dir()
            && std::fs::read_dir(&path)
                .map(|mut nested| nested.next().is_some())
                .unwrap_or(false)
        {
            return true;
        }
    }
    false
}

fn unavailable_status(
    backend_version: Option<String>,
    summary: String,
    notes: Vec<String>,
) -> FirmwareStatus {
    FirmwareStatus {
        available: true,
        status: ComponentStatus::Unavailable,
        summary,
        backend: "fwupd".into(),
        backend_version,
        updates: Vec::new(),
        checked_at_ms: now_ms(),
        notes,
    }
}

/// Reads available signed firmware updates using the local fwupd daemon.
pub fn firmware_status() -> FirmwareStatus {
    let checked_at_ms = now_ms();
    if !command_exists("fwupdmgr") {
        return FirmwareStatus {
            available: false,
            status: ComponentStatus::Unavailable,
            summary: "fwupd is not installed on this system, so signed firmware updates are unavailable.".into(),
            backend: "fwupd".into(),
            backend_version: None,
            updates: Vec::new(),
            checked_at_ms,
            notes: vec![
                "Install fwupd with your distribution's package manager to check vendor firmware updates.".into(),
                "GOP does not host, modify, or bypass firmware packages; fwupd fetches signed updates from vendor remotes such as LVFS.".into(),
            ],
        };
    }
    let backend_version = fwupd_version();
    let Some((success, output)) = run_limited(
        "fwupdmgr",
        &[
            "get-updates",
            "--json",
            "--no-metadata-check",
            "--no-remote-check",
        ],
        GET_UPDATES_TIMEOUT_SECONDS,
    ) else {
        return unavailable_status(
            backend_version,
            "fwupdmgr could not be executed.".into(),
            vec!["Install fwupd and make sure fwupdmgr is available in PATH.".into()],
        );
    };
    if !success {
        let detail = truncate_chars(output.trim(), 500);
        let mut notes =
            vec!["The fwupd daemon may not be running or may have no enabled remotes.".into()];
        if !detail.is_empty() {
            notes.push(format!("fwupdmgr output: {detail}"));
        }
        return unavailable_status(
            backend_version,
            "Firmware update status could not be read from fwupd.".into(),
            notes,
        );
    }
    let updates = match parse_updates_json(&output) {
        Ok(updates) => updates,
        Err(message) => {
            return unavailable_status(
                backend_version,
                "Firmware update status returned an unexpected response.".into(),
                vec![message],
            );
        }
    };

    let cache_present = metadata_cache_present();
    let count = updates.len();
    let status = if count == 0 {
        ComponentStatus::Ok
    } else {
        ComponentStatus::Attention
    };
    let summary = if count == 0 {
        if cache_present {
            "No firmware updates are available for this device.".to_string()
        } else {
            "No firmware updates found in cached metadata (refresh metadata to check online)."
                .to_string()
        }
    } else {
        format!("{count} firmware update(s) available from signed metadata.")
    };
    let mut notes = vec![
        "Checks use fwupd and vendor-signed metadata (for example from the Linux Vendor Firmware Service).".into(),
        "GOP only reads the update list here. Downloading and installing requires explicit confirmation and usually administrator authentication (polkit).".into(),
    ];
    if !cache_present {
        notes.push("No cached firmware metadata was found yet. Use Refresh metadata to download and verify it online.".into());
    }
    FirmwareStatus {
        available: true,
        status,
        summary,
        backend: "fwupd".into(),
        backend_version,
        updates,
        checked_at_ms,
        notes,
    }
}

fn looks_like_permission_error(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "not authorized",
        "permission",
        "polkit",
        "authentication",
        "access denied",
        "unlock",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Refreshes signed firmware metadata from enabled remotes. Requires explicit
/// confirmation because it contacts the network.
pub fn refresh_firmware_metadata(confirm: bool) -> GopResult<FirmwareRefreshResult> {
    if !confirm {
        return Err(GopError::InvalidInput(
            "Refreshing firmware metadata requires explicit confirmation.".into(),
        ));
    }
    if !command_exists("fwupdmgr") {
        return Err(GopError::Unavailable(
            "fwupd (fwupdmgr) is not installed on this system.".into(),
        ));
    }
    let started = Instant::now();
    let Some((success, output)) =
        run_limited("fwupdmgr", &["refresh", "--force"], REFRESH_TIMEOUT_SECONDS)
    else {
        return Err(GopError::Unavailable(
            "fwupdmgr refresh could not be executed.".into(),
        ));
    };
    let duration_ms = started.elapsed().as_millis() as u64;
    let output = truncate_chars(output.trim(), 800);
    if !success {
        let detail = if output.is_empty() {
            "fwupdmgr refresh returned no output.".to_string()
        } else {
            output.clone()
        };
        if looks_like_permission_error(&detail) {
            return Err(GopError::PermissionRequired(format!(
                "Firmware metadata refresh requires authorization: {detail}"
            )));
        }
        return Err(GopError::Unavailable(format!(
            "Firmware metadata refresh failed: {detail}"
        )));
    }
    Ok(FirmwareRefreshResult {
        refreshed: true,
        summary: "Signed firmware metadata was refreshed.".into(),
        output,
        duration_ms,
        notes: vec![
            "Metadata is fetched from enabled remotes (such as LVFS) and verified by fwupd before use.".into(),
            "Run Check again to see whether the refreshed metadata offers firmware updates.".into(),
        ],
    })
}

/// Downloads, verifies, and installs one firmware update selected from the
/// current fwupd update allowlist. Requires explicit confirmation.
pub fn install_firmware_update(device_id: &str, confirm: bool) -> GopResult<FirmwareInstallResult> {
    if !confirm {
        return Err(GopError::InvalidInput(
            "Installing a firmware update requires explicit confirmation.".into(),
        ));
    }
    let id = device_id.trim();
    if !is_safe_device_id(id) {
        return Err(GopError::InvalidInput(
            "Invalid firmware device identifier.".into(),
        ));
    }
    if !command_exists("fwupdmgr") {
        return Err(GopError::Unavailable(
            "fwupd (fwupdmgr) is not installed on this system.".into(),
        ));
    }
    let status = firmware_status();
    if !status.available {
        return Err(GopError::Unavailable(status.summary));
    }
    let Some(update) = status.updates.iter().find(|item| item.id == id) else {
        return Err(GopError::InvalidInput(
            "The selected firmware update is no longer offered by fwupd. Refresh the list and try again."
                .into(),
        ));
    };
    let name = update.name.clone();
    let started = Instant::now();
    let Some((success, output)) = run_limited(
        "fwupdmgr",
        &["update", "--assume-yes", "--no-reboot-check", id],
        UPDATE_TIMEOUT_SECONDS,
    ) else {
        return Err(GopError::Unavailable(
            "fwupdmgr update could not be executed.".into(),
        ));
    };
    let duration_ms = started.elapsed().as_millis() as u64;
    let output = truncate_chars(output.trim(), 1200);
    if !success {
        let detail = if output.is_empty() {
            "fwupdmgr update returned no output.".to_string()
        } else {
            output.clone()
        };
        if looks_like_permission_error(&detail) {
            return Err(GopError::PermissionRequired(format!(
                "Firmware update requires administrator approval: {detail}"
            )));
        }
        return Err(GopError::Unavailable(format!(
            "Firmware update failed: {detail}"
        )));
    }
    Ok(FirmwareInstallResult {
        device_id: id.to_string(),
        name: name.clone(),
        success: true,
        output,
        duration_ms,
        summary: format!(
            "Firmware update for {name} finished. A restart may be required to complete installation."
        ),
        notes: vec![
            "If fwupd requested a reboot, restart the computer to finish applying the firmware.".into(),
            "After rebooting, run Check again to confirm the installed version.".into(),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_empty_update_list() {
        let updates = parse_updates_json(r#"{"Devices": []}"#).expect("empty list parses");
        assert!(updates.is_empty());
    }

    #[test]
    fn parses_update_with_release_details() {
        let raw = r#"{
            "Devices": [{
                "Name": "System Firmware",
                "DeviceId": "abc123def456",
                "Vendor": "LENOVO",
                "Version": "1.32",
                "Flags": ["internal"],
                "Releases": [{
                    "Version": "1.35",
                    "Size": 12345678,
                    "Summary": "BIOS update",
                    "Description": "Fixes and improvements",
                    "Flags": ["needs-reboot"],
                    "InstallDuration": 180
                }]
            }]
        }"#;
        let updates = parse_updates_json(raw).expect("update parses");
        assert_eq!(updates.len(), 1);
        let update = &updates[0];
        assert_eq!(update.id, "abc123def456");
        assert_eq!(update.name, "System Firmware");
        assert_eq!(update.vendor.as_deref(), Some("LENOVO"));
        assert_eq!(update.current_version.as_deref(), Some("1.32"));
        assert_eq!(update.latest_version.as_deref(), Some("1.35"));
        assert_eq!(update.size_bytes, Some(12345678));
        assert_eq!(update.summary.as_deref(), Some("BIOS update"));
        assert!(update.requires_reboot);
        assert_eq!(update.install_duration_seconds, Some(180));
    }

    #[test]
    fn accepts_bare_array_root_and_skips_invalid_entries() {
        let raw = r#"[
            {"Name": "SSD", "DeviceId": "deadbeef", "Version": "1", "LatestVersion": "2"},
            {"Name": "Bad", "DeviceId": "not a valid id!"},
            {"Name": "Missing id"}
        ]"#;
        let updates = parse_updates_json(raw).expect("array parses");
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].latest_version.as_deref(), Some("2"));
    }

    #[test]
    fn rejects_malformed_json() {
        assert!(parse_updates_json("not json").is_err());
        assert!(parse_updates_json("").is_err());
        assert!(parse_updates_json(r#"{"Other": []}"#).is_err());
        assert!(parse_updates_json(r#"{"Devices": {}}"#).is_err());
    }

    #[test]
    fn validates_device_ids() {
        assert!(is_safe_device_id("abc123-DEF_456"));
        assert!(!is_safe_device_id(""));
        assert!(!is_safe_device_id("abc def"));
        assert!(!is_safe_device_id("--option"));
        assert!(!is_safe_device_id("abc;rm -rf /"));
        assert!(!is_safe_device_id(&"a".repeat(MAX_DEVICE_ID_LEN + 1)));
    }

    #[test]
    fn actions_require_confirmation_and_valid_ids() {
        assert!(matches!(
            refresh_firmware_metadata(false),
            Err(GopError::InvalidInput(_))
        ));
        assert!(matches!(
            install_firmware_update("abc123", false),
            Err(GopError::InvalidInput(_))
        ));
        assert!(matches!(
            install_firmware_update("not a valid id!", true),
            Err(GopError::InvalidInput(_))
        ));
    }

    #[test]
    fn status_is_honest_when_fwupd_missing_or_empty() {
        let status = firmware_status();
        assert_eq!(status.backend, "fwupd");
        assert!(!status.summary.is_empty());
        if !status.available {
            assert_eq!(status.status, ComponentStatus::Unavailable);
            assert!(status.updates.is_empty());
        } else if status.updates.is_empty() {
            assert_ne!(status.status, ComponentStatus::Attention);
        } else {
            assert_eq!(status.status, ComponentStatus::Attention);
        }
    }
}
