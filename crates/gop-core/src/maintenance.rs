//! Maintenance helpers: installed applications, network tools, symptom
//! diagnosis, rescue information, plugins, and update status.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gop_common::{ComponentStatus, GopError, GopResult};
use serde::{Deserialize, Serialize};

use crate::paths;
use crate::security::{failed_services, run_security_audit};
use crate::sysutil::{command_exists, run_limited, split_first_field, truncate_chars};
use crate::{hardware_snapshot, new_performance_collector};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Applications
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppEntry {
    pub name: String,
    pub version: Option<String>,
    pub source: String,
    pub summary: Option<String>,
    pub uninstall_command: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceStatus {
    pub name: String,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppList {
    pub apps: Vec<AppEntry>,
    pub sources: Vec<SourceStatus>,
    pub status: ComponentStatus,
    pub note: String,
}

fn safe_token(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '@' | '-'))
}

/// Lists explicitly installed packages from available package managers.
/// Read-only: uninstall commands are shown for manual use, never executed.
pub fn list_apps() -> AppList {
    let mut apps = Vec::new();
    let mut sources = Vec::new();
    let max_apps = 800;

    let pacman = command_exists("pacman");
    sources.push(SourceStatus {
        name: "pacman".into(),
        available: pacman,
    });
    if pacman {
        if let Some((_, text)) = run_limited("pacman", &["-Qe"], 8) {
            for line in text.lines() {
                if apps.len() >= max_apps {
                    break;
                }
                let Some((name, version)) = split_first_field(line) else {
                    continue;
                };
                if !safe_token(name) {
                    continue;
                }
                apps.push(AppEntry {
                    name: name.to_string(),
                    version: (!version.is_empty()).then(|| version.to_string()),
                    source: "pacman".into(),
                    summary: None,
                    uninstall_command: format!("sudo pacman -Rns {name}"),
                });
            }
        }
    }

    let flatpak = command_exists("flatpak");
    sources.push(SourceStatus {
        name: "flatpak".into(),
        available: flatpak,
    });
    if flatpak {
        if let Some((true, text)) = run_limited(
            "flatpak",
            &["list", "--app", "--columns=application,name,version"],
            8,
        ) {
            for line in text.lines() {
                if apps.len() >= max_apps {
                    break;
                }
                let fields: Vec<&str> = line.split('\t').collect();
                let Some(app_id) = fields.first().map(|value| value.trim()) else {
                    continue;
                };
                if !safe_token(app_id) {
                    continue;
                }
                let display = fields
                    .get(1)
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty())
                    .unwrap_or(app_id);
                let version = fields
                    .get(2)
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty());
                apps.push(AppEntry {
                    name: display.to_string(),
                    version: version.map(str::to_string),
                    source: "flatpak".into(),
                    summary: Some(app_id.to_string()),
                    uninstall_command: format!("flatpak uninstall {app_id}"),
                });
            }
        }
    }

    let snap = command_exists("snap");
    sources.push(SourceStatus {
        name: "snap".into(),
        available: snap,
    });
    if snap {
        if let Some((true, text)) = run_limited("snap", &["list"], 8) {
            for line in text.lines().skip(1) {
                if apps.len() >= max_apps {
                    break;
                }
                let fields: Vec<&str> = line.split_whitespace().collect();
                let Some(name) = fields.first() else {
                    continue;
                };
                if !safe_token(name) {
                    continue;
                }
                apps.push(AppEntry {
                    name: name.to_string(),
                    version: fields.get(1).map(|value| value.to_string()),
                    source: "snap".into(),
                    summary: None,
                    uninstall_command: format!("sudo snap remove {name}"),
                });
            }
        }
    }

    apps.sort_by_key(|app| app.name.to_lowercase());
    let status = if sources.iter().any(|source| source.available) {
        ComponentStatus::Ok
    } else {
        ComponentStatus::Unavailable
    };
    AppList {
        apps,
        sources,
        status,
        note: "This list is read-only. Uninstall commands are shown for you to review and run \
            manually through the official package manager; GOP does not remove packages."
            .to_string(),
    }
}

// ---------------------------------------------------------------------------
// Network lab
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetToolResult {
    pub tool: String,
    pub target: String,
    pub success: bool,
    pub output: String,
    pub status: ComponentStatus,
    pub note: Option<String>,
}

/// Validates a hostname or IP literal before passing it to a network tool.
/// Arguments are never passed through a shell, and leading dashes are rejected
/// so the value cannot be interpreted as another option.
pub fn validate_host(host: &str) -> GopResult<String> {
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return Err(GopError::InvalidInput(
            "A host name or IP address is required.".into(),
        ));
    }
    if trimmed.len() > 253 {
        return Err(GopError::InvalidInput("Host name is too long.".into()));
    }
    if trimmed.starts_with('-') {
        return Err(GopError::InvalidInput(
            "Host must not start with '-'.".into(),
        ));
    }
    let valid = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'));
    if !valid {
        return Err(GopError::InvalidInput(
            "Host may only contain letters, digits, '.', '-', '_' and ':'.".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn net_result(
    tool: &str,
    target: &str,
    outcome: Option<(bool, String)>,
    missing_note: &str,
) -> NetToolResult {
    match outcome {
        Some((success, text)) => NetToolResult {
            tool: tool.to_string(),
            target: target.to_string(),
            success,
            output: truncate_chars(&text, 6000),
            status: if success {
                ComponentStatus::Ok
            } else {
                ComponentStatus::Attention
            },
            note: None,
        },
        None => NetToolResult {
            tool: tool.to_string(),
            target: target.to_string(),
            success: false,
            output: String::new(),
            status: ComponentStatus::Unavailable,
            note: Some(missing_note.to_string()),
        },
    }
}

/// Pings a validated host with a fixed count and timeout.
pub fn ping_host(host: &str, count: u32) -> GopResult<NetToolResult> {
    let target = validate_host(host)?;
    if count == 0 || count > 10 {
        return Err(GopError::InvalidInput(
            "Ping count must be between 1 and 10.".into(),
        ));
    }
    let count_arg = count.to_string();
    let outcome = run_limited("ping", &["-c", &count_arg, "-W", "2", &target], 15);
    Ok(net_result(
        "ping",
        &target,
        outcome,
        "ping is not installed on this system.",
    ))
}

/// Runs tracepath or traceroute against a validated host.
pub fn trace_host(host: &str, max_hops: u32) -> GopResult<NetToolResult> {
    let target = validate_host(host)?;
    if max_hops == 0 || max_hops > 30 {
        return Err(GopError::InvalidInput(
            "Max hops must be between 1 and 30.".into(),
        ));
    }
    let hops = max_hops.to_string();
    if command_exists("tracepath") {
        let outcome = run_limited("tracepath", &["-m", &hops, &target], 20);
        return Ok(net_result(
            "tracepath",
            &target,
            outcome,
            "tracepath is not installed on this system.",
        ));
    }
    if command_exists("traceroute") {
        let outcome = run_limited("traceroute", &["-m", &hops, &target], 20);
        return Ok(net_result(
            "traceroute",
            &target,
            outcome,
            "traceroute is not installed on this system.",
        ));
    }
    Ok(net_result(
        "tracepath",
        &target,
        None,
        "Neither tracepath nor traceroute is installed.",
    ))
}

/// Resolves a validated host using getent.
pub fn resolve_host(host: &str) -> GopResult<NetToolResult> {
    let target = validate_host(host)?;
    let outcome = run_limited("getent", &["ahosts", &target], 5);
    Ok(net_result(
        "getent",
        &target,
        outcome,
        "getent is not installed on this system.",
    ))
}

// ---------------------------------------------------------------------------
// Diagnosis / Smart Assistant
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnosis {
    pub id: String,
    pub title: String,
    pub severity: String,
    pub confidence: String,
    pub evidence: Vec<String>,
    pub suggestions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosisReport {
    pub diagnoses: Vec<Diagnosis>,
    pub generated_at_ms: u64,
    pub note: String,
}

fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut index = 0;
    while value >= 1024.0 && index < UNITS.len() - 1 {
        value /= 1024.0;
        index += 1;
    }
    if index == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[index])
    }
}

/// Builds evidence-based diagnoses from live snapshots and security checks.
pub fn diagnose() -> DiagnosisReport {
    let hardware = hardware_snapshot();
    let audit = run_security_audit();
    let perf = new_performance_collector().sample();
    let memory_percent = if hardware.memory.total_bytes > 0 {
        (hardware.memory.used_bytes as f64 / hardware.memory.total_bytes as f64) * 100.0
    } else {
        f64::from(perf.memory.usage_percent)
    };
    let mut diagnoses = Vec::new();

    for drive in &hardware.storage {
        for part in &drive.partitions {
            let (Some(mount), Some(used), Some(size)) =
                (&part.mount_point, part.used_bytes, part.size_bytes)
            else {
                continue;
            };
            if size == 0 {
                continue;
            }
            let ratio = used as f64 / size as f64;
            if ratio >= 0.85 {
                let severity = if ratio >= 0.92 {
                    "warning"
                } else {
                    "attention"
                };
                diagnoses.push(Diagnosis {
                    id: format!("disk-{}", part.name),
                    title: format!("Storage on {mount} is filling up"),
                    severity: severity.into(),
                    confidence: "high".into(),
                    evidence: vec![format!(
                        "{mount} is using {} of {} ({}%).",
                        human_bytes(used),
                        human_bytes(size),
                        (ratio * 100.0).round()
                    )],
                    suggestions: vec![
                        "Open Storage Overview and run Space Analyzer on this mount.".into(),
                        "Review Cleanup Wizard candidates before deleting anything.".into(),
                    ],
                });
            }
        }
    }

    if memory_percent >= 85.0 {
        diagnoses.push(Diagnosis {
            id: "memory-pressure".into(),
            title: "Memory usage is high".into(),
            severity: if memory_percent >= 93.0 {
                "warning".into()
            } else {
                "attention".into()
            },
            confidence: "high".into(),
            evidence: vec![format!(
                "{} of {} memory is in use ({}%).",
                human_bytes(hardware.memory.used_bytes),
                human_bytes(hardware.memory.total_bytes),
                memory_percent.round()
            )],
            suggestions: vec![
                "Close unused applications or browser tabs.".into(),
                "Open the Performance Monitor to watch memory over time.".into(),
            ],
        });
    }

    if let Some(temp) = perf.cpu.temperature_c {
        if temp >= 80.0 {
            diagnoses.push(Diagnosis {
                id: "cpu-thermal".into(),
                title: "CPU temperature is elevated".into(),
                severity: if temp >= 90.0 {
                    "warning".into()
                } else {
                    "attention".into()
                },
                confidence: "medium".into(),
                evidence: vec![format!("hwmon reports {temp:.1} °C for the CPU sensor.")],
                suggestions: vec![
                    "Check that cooling vents and fans are unobstructed.".into(),
                    "Watch temperatures under load in the Performance Monitor.".into(),
                ],
            });
        }
    }

    if hardware.battery.present {
        if let Some(health) = hardware.battery.health_percent {
            if health < 80.0 {
                diagnoses.push(Diagnosis {
                    id: "battery-health".into(),
                    title: "Battery capacity has degraded".into(),
                    severity: "attention".into(),
                    confidence: "high".into(),
                    evidence: vec![format!(
                        "Full charge capacity is {:.1}% of the design capacity.",
                        health
                    )],
                    suggestions: vec![
                        "Expect shorter battery runtime and consider a replacement battery.".into(),
                    ],
                });
            }
        }
    }

    let mut handled = vec![
        "failed_services".to_string(),
        "pending_updates".to_string(),
        "firewall".to_string(),
        "disk_encryption".to_string(),
    ];
    for check in &audit.checks {
        if check.status != ComponentStatus::Attention {
            continue;
        }
        if !handled.iter().any(|id| id == &check.id) {
            handled.push(check.id.clone());
        }
        let severity = match check.id.as_str() {
            "failed_services" | "firewall" => "attention",
            "pending_updates" | "disk_encryption" => "info",
            _ => "attention",
        };
        let id = format!("check-{}", check.id);
        diagnoses.push(Diagnosis {
            id,
            title: check.title.clone(),
            severity: severity.into(),
            confidence: "high".into(),
            evidence: vec![check.detail.clone()],
            suggestions: check
                .recommendation
                .clone()
                .map(|value| vec![value])
                .unwrap_or_default(),
        });
    }

    if diagnoses.is_empty() {
        diagnoses.push(Diagnosis {
            id: "all-clear".into(),
            title: "No obvious issues detected".into(),
            severity: "info".into(),
            confidence: "medium".into(),
            evidence: vec!["Inspected storage usage, memory, thermals, battery health, failed units, and security checks reported no warning-level findings.".into()],
            suggestions: vec![
                "Re-run diagnostics after hardware changes or persistent symptoms.".into(),
            ],
        });
    }

    DiagnosisReport {
        diagnoses,
        generated_at_ms: now_ms(),
        note: "Findings are derived only from live data available on this machine. \
            Confidence reflects how directly the evidence maps to the finding."
            .to_string(),
    }
}

// ---------------------------------------------------------------------------
// Rescue Center
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolAvailability {
    pub name: String,
    pub available: bool,
    pub purpose: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RescueStatus {
    pub boot_mode: String,
    pub failed_services: Vec<String>,
    pub recent_errors: Vec<String>,
    pub tools: Vec<ToolAvailability>,
    pub notes: Vec<String>,
}

/// Reports boot mode, failed units, recent boot errors, and which official
/// repair tools are available. No repair action is executed.
pub fn rescue_status() -> RescueStatus {
    let boot_mode = if Path::new("/sys/firmware/efi").exists() {
        "UEFI"
    } else {
        "Legacy BIOS"
    }
    .to_string();

    let mut notes = Vec::new();
    let failed = failed_services().unwrap_or_else(|| {
        notes.push("systemctl is not available; failed units could not be listed.".into());
        Vec::new()
    });

    let mut recent_errors = Vec::new();
    match run_limited(
        "journalctl",
        &["-p", "err", "-b", "--no-pager", "-n", "15"],
        5,
    ) {
        Some((true, text)) => {
            for line in text.lines() {
                let line = line.trim();
                if !line.is_empty() {
                    recent_errors.push(truncate_chars(line, 300));
                }
            }
        }
        _ => notes.push(
            "Recent boot errors could not be read from journalctl (permissions or no journal)."
                .into(),
        ),
    }

    let tool_specs = [
        ("timeshift", "System snapshot and rollback"),
        ("snapper", "Btrfs snapshot management"),
        ("btrfs", "Btrfs filesystem inspection and recovery"),
        ("systemctl", "Service and boot diagnostics"),
        ("journalctl", "Boot and service log inspection"),
        ("pacman", "Package verification and reinstall"),
    ];
    let tools: Vec<ToolAvailability> = tool_specs
        .iter()
        .map(|(name, purpose)| ToolAvailability {
            name: (*name).to_string(),
            available: command_exists(name),
            purpose: (*purpose).to_string(),
        })
        .collect();

    if !tools
        .iter()
        .any(|tool| (tool.name == "timeshift" || tool.name == "snapper") && tool.available)
    {
        notes.push(
            "No snapshot tool (timeshift/snapper) was detected; create backups before repairs."
                .into(),
        );
    }
    notes.push(
        "GOP reports available official tools and logs but never runs repairs automatically."
            .into(),
    );

    RescueStatus {
        boot_mode,
        failed_services: failed,
        recent_errors,
        tools,
        notes,
    }
}

// ---------------------------------------------------------------------------
// Plugins & updates
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginEntry {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub permissions: Vec<String>,
    pub status: String,
    pub enabled: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginList {
    pub plugins: Vec<PluginEntry>,
    pub plugins_dir: String,
    pub note: String,
}

/// Reads plugin manifests from `~/.local/share/gop/plugins`. Every plugin is
/// disabled because signature verification is not configured in this build.
pub fn list_plugins() -> PluginList {
    let default_note = "Plugins require a signed manifest verified by a trusted publisher key. \
        Signature verification is not configured in this build, so every plugin stays disabled."
        .to_string();
    let Some(plugins_dir) = paths::plugins_dir() else {
        return PluginList {
            plugins: Vec::new(),
            plugins_dir: String::new(),
            note: "Neither GOP_DATA_DIR nor HOME is set; plugin directory is unavailable.".into(),
        };
    };
    let dir_label = plugins_dir.to_string_lossy().to_string();
    let Ok(entries) = fs::read_dir(&plugins_dir) else {
        return PluginList {
            plugins: Vec::new(),
            plugins_dir: dir_label,
            note: default_note,
        };
    };
    let mut dirs: Vec<_> = entries.flatten().collect();
    dirs.sort_by_key(|entry| entry.file_name());
    let mut plugins = Vec::new();
    for entry in dirs {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let folder = entry.file_name().to_string_lossy().to_string();
        let manifest_path = path.join("manifest.json");
        let Ok(content) = fs::read_to_string(&manifest_path) else {
            plugins.push(PluginEntry {
                id: folder.clone(),
                name: folder.clone(),
                version: None,
                permissions: Vec::new(),
                status: "invalid".into(),
                enabled: false,
                note: Some("manifest.json is missing or unreadable.".into()),
            });
            continue;
        };
        match serde_json::from_str::<serde_json::Value>(&content) {
            Ok(value) => {
                let id = value
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let name = value
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let version = value
                    .get("version")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                let permissions_value = value.get("permissions");
                let permissions: Option<Vec<String>> = permissions_value.and_then(|v| {
                    v.as_array().map(|items| {
                        items
                            .iter()
                            .filter_map(|item| item.as_str().map(str::to_string))
                            .collect()
                    })
                });
                if id.is_empty() || name.is_empty() {
                    plugins.push(PluginEntry {
                        id: folder.clone(),
                        name: folder,
                        version: None,
                        permissions: Vec::new(),
                        status: "invalid".into(),
                        enabled: false,
                        note: Some("Manifest requires string fields 'id' and 'name'.".into()),
                    });
                } else {
                    plugins.push(PluginEntry {
                        id,
                        name,
                        version,
                        permissions: permissions.unwrap_or_default(),
                        status: "unverified".into(),
                        enabled: false,
                        note: Some(
                            "Signature verification is not configured; plugin is disabled.".into(),
                        ),
                    });
                }
            }
            Err(error) => plugins.push(PluginEntry {
                id: folder.clone(),
                name: folder,
                version: None,
                permissions: Vec::new(),
                status: "invalid".into(),
                enabled: false,
                note: Some(format!("Invalid manifest JSON: {error}")),
            }),
        }
    }
    PluginList {
        plugins,
        plugins_dir: dir_label,
        note: default_note,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateStatus {
    pub status: ComponentStatus,
    pub current_version: String,
    pub channel: Option<String>,
    pub detail: String,
    pub checked_online: bool,
}

/// Reports update capability without contacting the network.
pub fn update_status() -> UpdateStatus {
    UpdateStatus {
        status: ComponentStatus::Unavailable,
        current_version: env!("CARGO_PKG_VERSION").to_string(),
        channel: None,
        detail: "No update manifest or signing key is configured in this build. \
            GOP will not check or download updates without a verified, signed manifest."
            .to_string(),
        checked_online: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_hosts_for_network_tools() {
        assert_eq!(validate_host(" example.com ").unwrap(), "example.com");
        assert_eq!(validate_host("192.168.1.1").unwrap(), "192.168.1.1");
        assert_eq!(validate_host("2001:db8::1").unwrap(), "2001:db8::1");
        assert!(validate_host("").is_err());
        assert!(validate_host("-oX").is_err());
        assert!(validate_host("a b").is_err());
        assert!(validate_host("example.com;rm").is_err());
        assert!(validate_host("http://x").is_err());
    }

    #[test]
    fn rejects_invalid_ping_arguments() {
        assert!(ping_host("example.com", 0).is_err());
        assert!(ping_host("example.com", 99).is_err());
        assert!(trace_host("example.com", 0).is_err());
    }

    #[test]
    fn update_status_is_honest() {
        let status = update_status();
        assert_eq!(status.status, ComponentStatus::Unavailable);
        assert!(!status.checked_online);
    }

    #[test]
    fn diagnose_always_returns_a_finding() {
        let report = diagnose();
        assert!(!report.diagnoses.is_empty());
        assert!(!report.note.is_empty());
    }

    #[test]
    fn formats_human_bytes() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1024), "1.0 KB");
    }
}
