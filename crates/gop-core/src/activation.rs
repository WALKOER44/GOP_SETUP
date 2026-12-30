//! Windows / Office activation helpers backed by Microsoft Activation Scripts (MAS).
//!
//! Activation is Windows-only. On every other platform this module returns
//! `Unsupported` while still exposing the fixed MAS commands for reference.
//! Launching activation is restricted to a fixed allowlist of methods and
//! requires explicit confirmation; no user-supplied shell text is accepted.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gop_common::{ComponentStatus, GopError, GopResult};
use serde::{Deserialize, Serialize};

use crate::sysutil::truncate_chars;

/// Official MAS entry point used by the documented PowerShell one-liner.
pub const MAS_URL: &str = "https://get.activated.win";
/// Interactive MAS menu command the operator asked for.
pub const MAS_INTERACTIVE_COMMAND: &str = "irm https://get.activated.win | iex";

const LICENSE_QUERY_SCRIPT: &str = "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8;$ProgressPreference='SilentlyContinue';$items=$null;try{$items=Get-CimInstance -ClassName SoftwareLicensingProduct -ErrorAction Stop}catch{try{$items=Get-WmiObject -Class SoftwareLicensingProduct}catch{$items=$null}};if($null -eq $items){exit 2};@($items | Where-Object { $_.Name -like 'Windows*' -or $_.Name -like 'Office*' } | Select-Object Name,Description,LicenseStatus,GracePeriodRemaining) | ConvertTo-Json -Compress";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivationMethod {
    pub id: String,
    pub label: String,
    /// `windows`, `office`, or `both`.
    pub target: String,
    /// Fixed MAS switch passed to the script, empty for the interactive menu.
    pub switches: String,
    pub detail: String,
    pub powershell: String,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseInfo {
    /// `windows` or `office`.
    pub product: String,
    pub name: String,
    pub description: String,
    pub license_status: Option<u32>,
    pub state: String,
    pub activated: bool,
    pub grace_minutes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivationStatus {
    pub platform: String,
    pub supported: bool,
    pub status: ComponentStatus,
    pub summary: String,
    pub windows: Vec<LicenseInfo>,
    pub office: Vec<LicenseInfo>,
    pub windows_activated: bool,
    pub office_activated: bool,
    pub methods: Vec<ActivationMethod>,
    pub mas_command: String,
    pub notes: Vec<String>,
    pub checked_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivationRunResult {
    pub method: String,
    pub label: String,
    pub switches: String,
    pub launched: bool,
    pub exit_code: Option<i32>,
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

fn powershell_command(script: &str) -> String {
    format!("& ([ScriptBlock]::Create((irm {MAS_URL}))) {script}")
}

/// Fixed list of activation methods. The UI can only select one of these ids;
/// the backend never accepts free-form switches or shell text.
pub fn activation_methods() -> Vec<ActivationMethod> {
    vec![
        ActivationMethod {
            id: "mas_menu".into(),
            label: "MAS interactive menu".into(),
            target: "both".into(),
            switches: String::new(),
            detail: "Opens the Microsoft Activation Scripts menu in an elevated PowerShell window. Choose HWID, Ohook, Online KMS, TSforge, or other options there.".into(),
            powershell: MAS_INTERACTIVE_COMMAND.into(),
            requires_admin: true,
        },
        ActivationMethod {
            id: "windows_kms".into(),
            label: "Windows — Online KMS".into(),
            target: "windows".into(),
            switches: "/K-Windows".into(),
            detail: "Online KMS activation for Windows (180 days, renewed automatically by a scheduled task). Requires internet.".into(),
            powershell: powershell_command("/K-Windows"),
            requires_admin: true,
        },
        ActivationMethod {
            id: "office_kms".into(),
            label: "Office — Online KMS".into(),
            target: "office".into(),
            switches: "/K-Office".into(),
            detail: "Online KMS activation for Office (180 days, renewed automatically by a scheduled task). Requires internet.".into(),
            powershell: powershell_command("/K-Office"),
            requires_admin: true,
        },
        ActivationMethod {
            id: "windows_office_kms".into(),
            label: "Windows + Office — Online KMS".into(),
            target: "both".into(),
            switches: "/K-WindowsOffice".into(),
            detail: "Runs Online KMS activation for both Windows and Office in one pass.".into(),
            powershell: powershell_command("/K-WindowsOffice"),
            requires_admin: true,
        },
        ActivationMethod {
            id: "windows_hwid".into(),
            label: "Windows — HWID (digital license)".into(),
            target: "windows".into(),
            switches: "/HWID".into(),
            detail: "Permanent HWID digital license for Windows 10/11, tied to the device hardware. Needs internet only during activation.".into(),
            powershell: powershell_command("/HWID"),
            requires_admin: true,
        },
        ActivationMethod {
            id: "office_ohook".into(),
            label: "Office — Ohook (offline)".into(),
            target: "office".into(),
            switches: "/Ohook".into(),
            detail: "Permanent offline Office activation using Ohook. No internet needed after the script is downloaded.".into(),
            powershell: powershell_command("/Ohook"),
            requires_admin: true,
        },
        ActivationMethod {
            id: "windows_tsforge".into(),
            label: "Windows — TSforge".into(),
            target: "windows".into(),
            switches: "/Z-Windows".into(),
            detail: "TSforge activation for Windows, an offline MAS method that does not depend on KMS servers.".into(),
            powershell: powershell_command("/Z-Windows"),
            requires_admin: true,
        },
        ActivationMethod {
            id: "office_tsforge".into(),
            label: "Office — TSforge".into(),
            target: "office".into(),
            switches: "/Z-Office".into(),
            detail: "TSforge activation for Office, an offline MAS method that does not depend on KMS servers.".into(),
            powershell: powershell_command("/Z-Office"),
            requires_admin: true,
        },
    ]
}

fn license_state_label(status: Option<u32>) -> &'static str {
    match status {
        Some(0) => "Unlicensed",
        Some(1) => "Licensed",
        Some(2) => "Out-of-box grace",
        Some(3) => "Out-of-tolerance grace",
        Some(4) => "Non-genuine grace",
        Some(5) => "Notification",
        Some(6) => "Extended grace",
        Some(_) => "Unknown",
        None => "Unavailable",
    }
}

fn classify_product(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("windows") {
        Some("windows")
    } else if lower.starts_with("office") {
        Some("office")
    } else {
        None
    }
}

fn parse_license_entry(value: &serde_json::Value) -> Option<LicenseInfo> {
    let object = value.as_object()?;
    let name = object
        .get("Name")
        .and_then(serde_json::Value::as_str)?
        .trim()
        .to_string();
    if name.is_empty() {
        return None;
    }
    let product = classify_product(&name)?;
    let description = object
        .get("Description")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&name)
        .to_string();
    let license_status = object
        .get("LicenseStatus")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok());
    let grace_minutes = object
        .get("GracePeriodRemaining")
        .and_then(serde_json::Value::as_i64);
    let state = license_state_label(license_status).to_string();
    let activated = license_status == Some(1);
    Some(LicenseInfo {
        product: product.to_string(),
        name,
        description,
        license_status,
        state,
        activated,
        grace_minutes,
    })
}

/// Parses `ConvertTo-Json` output from `SoftwareLicensingProduct`, accepting a
/// single object or an array and ignoring non-Windows/non-Office rows.
pub(crate) fn parse_license_json(raw: &str) -> Vec<LicenseInfo> {
    let trimmed = raw.trim().trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return Vec::new();
    };
    let values: Vec<&serde_json::Value> = match &value {
        serde_json::Value::Array(items) => items.iter().collect(),
        serde_json::Value::Object(_) => vec![&value],
        _ => Vec::new(),
    };
    values.into_iter().filter_map(parse_license_entry).collect()
}

#[cfg(windows)]
fn hidden_command(program: &str) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(not(windows))]
fn hidden_command(program: &str) -> Command {
    Command::new(program)
}

fn run_powershell(script: &str, timeout: Duration) -> Option<(bool, String)> {
    let mut command = hidden_command("powershell.exe");
    command.args([
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ]);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let output = child.wait_with_output().ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(stderr.trim());
    }
    Some((output.status.success(), text))
}

fn query_licenses() -> Result<Vec<LicenseInfo>, String> {
    let Some((success, output)) = run_powershell(LICENSE_QUERY_SCRIPT, Duration::from_secs(15))
    else {
        return Err("PowerShell licensing query did not finish within 15 seconds.".into());
    };
    if !output.trim().is_empty() {
        let items = parse_license_json(&output);
        if !items.is_empty() {
            return Ok(items);
        }
    }
    if success {
        return Ok(Vec::new());
    }
    let message = output.trim();
    if message.is_empty() {
        Err("PowerShell licensing query returned no data.".into())
    } else {
        Err(format!(
            "PowerShell licensing query failed: {}",
            truncate_chars(message, 400)
        ))
    }
}

/// Reports Windows/Office licensing state. Non-Windows hosts return an honest
/// `Unsupported` status while keeping the fixed MAS methods for reference.
pub fn activation_status() -> ActivationStatus {
    let platform = std::env::consts::OS.to_string();
    let methods = activation_methods();
    let checked_at_ms = now_ms();

    if !cfg!(target_os = "windows") {
        return ActivationStatus {
            platform: platform.clone(),
            supported: false,
            status: ComponentStatus::Unsupported,
            summary: "Windows and Office activation is only available when GOP runs on Windows."
                .into(),
            windows: Vec::new(),
            office: Vec::new(),
            windows_activated: false,
            office_activated: false,
            methods,
            mas_command: MAS_INTERACTIVE_COMMAND.into(),
            notes: vec![
                format!(
                    "This host reports {platform}; activation actions are disabled here."
                ),
                "The MAS commands remain copyable for use on a target Windows machine."
                    .into(),
                "Activation requires an elevated PowerShell window (UAC), PowerShell 5+, and internet access."
                    .into(),
            ],
            checked_at_ms,
        };
    }

    let mut notes = vec![
        "LicenseStatus 1 means Licensed; other values are grace, notification, or unlicensed states."
            .into(),
        "Microsoft 365 subscription licenses may not be reported by SoftwareLicensingProduct."
            .into(),
        "Activation actions run the official MAS script from https://get.activated.win in a separate elevated PowerShell window (UAC)."
            .into(),
    ];

    match query_licenses() {
        Ok(all) => {
            let windows: Vec<LicenseInfo> = all
                .iter()
                .filter(|item| item.product == "windows")
                .cloned()
                .collect();
            let office: Vec<LicenseInfo> = all
                .iter()
                .filter(|item| item.product == "office")
                .cloned()
                .collect();
            let windows_activated = windows.iter().any(|item| item.activated);
            let office_activated = office.iter().any(|item| item.activated);

            let (status, summary) = if windows.is_empty() && office.is_empty() {
                (
                    ComponentStatus::Unavailable,
                    "No Windows or Office licensing entries were reported by SoftwareLicensingProduct."
                        .to_string(),
                )
            } else if windows_activated && office_activated {
                (
                    ComponentStatus::Ok,
                    "Windows and Office are activated.".to_string(),
                )
            } else if windows_activated && office.is_empty() {
                (
                    ComponentStatus::Ok,
                    "Windows is activated. No Office licensing entries were reported.".to_string(),
                )
            } else if windows_activated {
                (
                    ComponentStatus::Attention,
                    "Windows is activated; Office is not activated.".to_string(),
                )
            } else if office_activated && windows.is_empty() {
                (
                    ComponentStatus::Attention,
                    "Office is activated. No Windows licensing entries were reported.".to_string(),
                )
            } else if office_activated {
                (
                    ComponentStatus::Attention,
                    "Office is activated; Windows is not activated.".to_string(),
                )
            } else {
                (
                    ComponentStatus::Attention,
                    "Windows and/or Office licensing entries are present but not activated."
                        .to_string(),
                )
            };

            if windows.is_empty() && !office.is_empty() {
                notes.push("No Windows licensing entry was reported.".into());
            }
            if office.is_empty() && !windows.is_empty() {
                notes.push(
                    "No Office licensing entries were reported (Office may not be installed)."
                        .into(),
                );
            }

            ActivationStatus {
                platform,
                supported: true,
                status,
                summary,
                windows,
                office,
                windows_activated,
                office_activated,
                methods,
                mas_command: MAS_INTERACTIVE_COMMAND.into(),
                notes,
                checked_at_ms,
            }
        }
        Err(message) => {
            notes.push(message.clone());
            ActivationStatus {
                platform,
                supported: true,
                status: ComponentStatus::Unavailable,
                summary: "Windows and Office activation status could not be read.".into(),
                windows: Vec::new(),
                office: Vec::new(),
                windows_activated: false,
                office_activated: false,
                methods,
                mas_command: MAS_INTERACTIVE_COMMAND.into(),
                notes,
                checked_at_ms,
            }
        }
    }
}

/// Launches one allowlisted activation method after explicit confirmation.
/// On Windows this opens a separate elevated PowerShell window (UAC) running
/// the fixed MAS command; GOP never accepts free-form shell input here.
pub fn run_activation(method_id: &str, confirm: bool) -> GopResult<ActivationRunResult> {
    if !confirm {
        return Err(GopError::InvalidInput(
            "Activation requires explicit confirmation.".into(),
        ));
    }
    let methods = activation_methods();
    let method = methods
        .iter()
        .find(|candidate| candidate.id == method_id)
        .ok_or_else(|| GopError::InvalidInput(format!("Unknown activation method: {method_id}")))?;
    if !cfg!(target_os = "windows") {
        return Err(GopError::Unsupported(
            "Windows and Office activation is only available when GOP runs on Windows.".into(),
        ));
    }

    let started = Instant::now();
    let dir = std::env::temp_dir().join(format!("gop-activation-{}", std::process::id()));
    std::fs::create_dir_all(&dir)
        .map_err(|error| GopError::Io(format!("create activation helper dir: {error}")))?;
    let script_path = dir.join("activate.ps1");
    let script = format!(
        "# GOP activation helper (generated) — fixed MAS command\r\n{}\r\n",
        method.powershell
    );
    std::fs::write(&script_path, script)
        .map_err(|error| GopError::Io(format!("write activation helper: {error}")))?;

    const LAUNCHER_SCRIPT: &str = "$ErrorActionPreference='Stop';try{$arguments='-NoLogo -NoProfile -NoExit -ExecutionPolicy Bypass -File \"' + $env:GOP_ACTIVATION_SCRIPT + '\"';$process=Start-Process -FilePath 'powershell.exe' -Verb RunAs -ArgumentList $arguments -PassThru -ErrorAction Stop;Write-Output ('launched pid ' + $process.Id)}catch{[Console]::Error.WriteLine($_.Exception.Message);exit 1}";

    let mut command = hidden_command("powershell.exe");
    command
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            LAUNCHER_SCRIPT,
        ])
        .env("GOP_ACTIVATION_SCRIPT", &script_path)
        .stdin(Stdio::null());
    let output = command.output().map_err(|error| {
        GopError::Unavailable(format!("Unable to start PowerShell elevation: {error}"))
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() {
        let detail = if stderr.is_empty() {
            stdout.clone()
        } else {
            stderr
        };
        return Err(GopError::PermissionRequired(format!(
            "Elevation was not granted or the activation window could not be opened: {}",
            truncate_chars(&detail, 400)
        )));
    }

    Ok(ActivationRunResult {
        method: method.id.clone(),
        label: method.label.clone(),
        switches: method.switches.clone(),
        launched: true,
        exit_code: None,
        output: truncate_chars(&stdout, 400),
        duration_ms: started.elapsed().as_millis() as u64,
        summary: format!(
            "Elevated PowerShell opened for {}. Finish or review the MAS window, then refresh status.",
            method.label
        ),
        notes: vec![
            "The elevated window downloads and runs the MAS script from https://get.activated.win."
                .into(),
            "GOP does not capture the interactive window output; refresh activation status to verify the result."
                .into(),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_fixed_activation_methods() {
        let methods = activation_methods();
        assert_eq!(methods.len(), 8);
        let ids: Vec<&str> = methods.iter().map(|method| method.id.as_str()).collect();
        assert!(ids.contains(&"mas_menu"));
        assert!(ids.contains(&"windows_kms"));
        assert!(ids.contains(&"office_kms"));
        assert!(ids.contains(&"windows_office_kms"));
        assert!(ids.contains(&"windows_hwid"));
        assert!(ids.contains(&"office_ohook"));
        assert!(ids.contains(&"windows_tsforge"));
        assert!(ids.contains(&"office_tsforge"));
        assert!(methods.iter().all(|method| method.requires_admin));
    }

    #[test]
    fn builds_fixed_powershell_one_liners() {
        let methods = activation_methods();
        let kms = methods
            .iter()
            .find(|method| method.id == "windows_kms")
            .expect("windows_kms present");
        assert_eq!(kms.switches, "/K-Windows");
        assert_eq!(
            kms.powershell,
            "& ([ScriptBlock]::Create((irm https://get.activated.win))) /K-Windows"
        );
        let menu = methods
            .iter()
            .find(|method| method.id == "mas_menu")
            .expect("mas_menu present");
        assert_eq!(menu.powershell, "irm https://get.activated.win | iex");
        assert_eq!(menu.switches, "");
    }

    #[test]
    fn parses_license_json_array_and_single_object() {
        let raw = r#"[{"Name":"Windows(R) Operating System, RETAIL channel","Description":"Windows(R) Operating System, RETAIL channel","LicenseStatus":1,"GracePeriodRemaining":0},{"Name":"Office 16, Office16ProPlusR_Retail edition","Description":"Office 16, Office16ProPlusR_Retail edition","LicenseStatus":5,"GracePeriodRemaining":259200},{"Name":"Some Other Product","LicenseStatus":1}]"#;
        let items = parse_license_json(raw);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].product, "windows");
        assert!(items[0].activated);
        assert_eq!(items[0].state, "Licensed");
        assert_eq!(items[1].product, "office");
        assert!(!items[1].activated);
        assert_eq!(items[1].state, "Notification");
        assert_eq!(items[1].grace_minutes, Some(259200));

        let single = parse_license_json(r#"[{"Name":"Windows 10 Enterprise","LicenseStatus":0}]"#);
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].state, "Unlicensed");
        assert!(!single[0].activated);

        let object = parse_license_json(
            r#"{"Name":"Office 16, Office16StdRetail edition","LicenseStatus":1}"#,
        );
        assert_eq!(object.len(), 1);
        assert_eq!(object[0].product, "office");
        assert!(object[0].activated);
        assert_eq!(
            object[0].description,
            "Office 16, Office16StdRetail edition"
        );
    }

    #[test]
    fn handles_missing_or_garbage_license_json() {
        assert!(parse_license_json("").is_empty());
        assert!(parse_license_json("not json").is_empty());
        assert!(parse_license_json("[]").is_empty());
        assert!(parse_license_json("{}").is_empty());
    }

    #[test]
    fn maps_license_state_labels() {
        assert_eq!(license_state_label(Some(0)), "Unlicensed");
        assert_eq!(license_state_label(Some(1)), "Licensed");
        assert_eq!(license_state_label(Some(2)), "Out-of-box grace");
        assert_eq!(license_state_label(Some(3)), "Out-of-tolerance grace");
        assert_eq!(license_state_label(Some(4)), "Non-genuine grace");
        assert_eq!(license_state_label(Some(5)), "Notification");
        assert_eq!(license_state_label(Some(6)), "Extended grace");
        assert_eq!(license_state_label(Some(99)), "Unknown");
        assert_eq!(license_state_label(None), "Unavailable");
    }

    #[test]
    fn activation_requires_confirmation_and_known_method() {
        assert!(matches!(
            run_activation("windows_kms", false),
            Err(GopError::InvalidInput(_))
        ));
        assert!(matches!(
            run_activation("not-a-method", true),
            Err(GopError::InvalidInput(_))
        ));
    }

    #[test]
    fn non_windows_reports_unsupported_with_methods() {
        let status = activation_status();
        assert_eq!(status.mas_command, "irm https://get.activated.win | iex");
        assert!(!status.methods.is_empty());
        assert!(!status.notes.is_empty());
        if !cfg!(target_os = "windows") {
            assert!(!status.supported);
            assert_eq!(status.status, ComponentStatus::Unsupported);
            assert!(status.windows.is_empty());
            assert!(status.office.is_empty());
            assert!(matches!(
                run_activation("windows_kms", true),
                Err(GopError::Unsupported(_))
            ));
        }
    }
}
