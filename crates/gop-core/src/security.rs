//! Local security posture checks, file analysis, and report export.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gop_common::{ComponentStatus, GopError, GopResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::app_info;
use crate::paths;
use crate::sysutil::{command_exists, run_limited};
use crate::{hardware_snapshot, system_info};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityCheck {
    pub id: String,
    pub title: String,
    pub status: ComponentStatus,
    pub detail: String,
    pub recommendation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityAudit {
    pub checks: Vec<SecurityCheck>,
    pub overall: ComponentStatus,
    pub generated_at_ms: u64,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileAnalysis {
    pub path: String,
    pub exists: bool,
    pub size_bytes: Option<u64>,
    pub modified_ms: Option<u64>,
    pub sha256: Option<String>,
    pub permissions: Option<String>,
    pub owner: Option<String>,
    pub package_owner: Option<String>,
    pub status: ComponentStatus,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportResult {
    pub path: String,
    pub format: String,
    pub bytes: usize,
    pub redacted: bool,
    pub generated_at_ms: u64,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn check(
    id: &str,
    title: &str,
    status: ComponentStatus,
    detail: String,
    recommendation: Option<&str>,
) -> SecurityCheck {
    SecurityCheck {
        id: id.to_string(),
        title: title.to_string(),
        status,
        detail,
        recommendation: recommendation.map(str::to_string),
    }
}

fn firewall_check() -> SecurityCheck {
    if command_exists("ufw") {
        let active_service = run_limited("systemctl", &["is-active", "ufw"], 4)
            .is_some_and(|(_, text)| text.trim() == "active");
        let active_status = run_limited("ufw", &["status"], 4)
            .is_some_and(|(_, text)| text.contains("Status: active"));
        if active_service || active_status {
            return check(
                "firewall",
                "Firewall",
                ComponentStatus::Ok,
                "UFW is active.".into(),
                None,
            );
        }
        return check(
            "firewall",
            "Firewall",
            ComponentStatus::Attention,
            "UFW is installed but not reported as active.".into(),
            Some("Review with: sudo ufw status — enable it only if you want UFW filtering."),
        );
    }
    if command_exists("firewall-cmd") {
        let running = run_limited("firewall-cmd", &["--state"], 4)
            .is_some_and(|(_, text)| text.contains("running"));
        return if running {
            check(
                "firewall",
                "Firewall",
                ComponentStatus::Ok,
                "firewalld is running.".into(),
                None,
            )
        } else {
            check(
                "firewall",
                "Firewall",
                ComponentStatus::Attention,
                "firewalld is installed but not running.".into(),
                Some("Start or enable firewalld if this machine needs a host firewall."),
            )
        };
    }
    if command_exists("nft") {
        return match run_limited("nft", &["list", "ruleset"], 4) {
            Some((true, text)) if text.contains("table ") => check(
                "firewall",
                "Firewall",
                ComponentStatus::Ok,
                "An nftables ruleset is loaded.".into(),
                None,
            ),
            Some((_, text))
                if text.to_lowercase().contains("permission")
                    || text.to_lowercase().contains("operation not permitted") =>
            {
                check(
                    "firewall",
                    "Firewall",
                    ComponentStatus::PermissionRequired,
                    "Inspecting the nftables ruleset requires administrator privileges.".into(),
                    Some("Check manually with: sudo nft list ruleset"),
                )
            }
            _ => check(
                "firewall",
                "Firewall",
                ComponentStatus::Attention,
                "nft is installed but no loaded ruleset was detected.".into(),
                Some("Review host firewall configuration before exposing network services."),
            ),
        };
    }
    check(
        "firewall",
        "Firewall",
        ComponentStatus::Unavailable,
        "No supported firewall tool (ufw, firewalld, nft) was found.".into(),
        None,
    )
}

fn updates_check() -> SecurityCheck {
    if command_exists("pacman") {
        let output = run_limited("pacman", &["-Qu"], 8);
        let count = output
            .as_ref()
            .map(|(_, text)| text.lines().filter(|line| !line.trim().is_empty()).count())
            .unwrap_or(0);
        return if count > 0 {
            check(
                "pending_updates",
                "Pending updates",
                ComponentStatus::Attention,
                format!("{count} update(s) are available for installed packages."),
                Some("Review updates with your package manager; GOP never installs updates automatically."),
            )
        } else {
            check(
                "pending_updates",
                "Pending updates",
                ComponentStatus::Ok,
                "No pending package updates were reported by pacman.".into(),
                None,
            )
        };
    }
    check(
        "pending_updates",
        "Pending updates",
        ComponentStatus::Unavailable,
        "Pending update detection is implemented for pacman-based systems in this build.".into(),
        None,
    )
}

pub(crate) fn failed_services() -> Option<Vec<String>> {
    let (_, text) = run_limited("systemctl", &["--failed", "--no-legend", "--plain"], 5)?;
    let services: Vec<String> = text
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| !name.is_empty() && !name.contains("loaded"))
        .map(str::to_string)
        .collect();
    Some(services)
}

fn failed_services_check() -> SecurityCheck {
    match failed_services() {
        Some(services) if services.is_empty() => check(
            "failed_services",
            "Systemd units",
            ComponentStatus::Ok,
            "No failed systemd units were reported.".into(),
            None,
        ),
        Some(services) => check(
            "failed_services",
            "Systemd units",
            ComponentStatus::Attention,
            format!("Failed units: {}", services.join(", ")),
            Some("Inspect with: systemctl status <unit> and journalctl -u <unit>."),
        ),
        None => check(
            "failed_services",
            "Systemd units",
            ComponentStatus::Unavailable,
            "systemctl is not available, so unit status could not be queried.".into(),
            None,
        ),
    }
}

fn encryption_check() -> SecurityCheck {
    let Some((true, text)) = run_limited("lsblk", &["-nr", "-o", "NAME,TYPE,FSTYPE"], 5) else {
        return check(
            "disk_encryption",
            "Disk encryption",
            ComponentStatus::Unavailable,
            "lsblk is not available, so dm-crypt devices could not be inspected.".into(),
            None,
        );
    };
    let encrypted: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let name = fields.next()?;
            let kind = fields.next().unwrap_or_default();
            let fstype = fields.next().unwrap_or_default();
            (kind == "crypt" || fstype == "crypto_LUKS").then(|| name.to_string())
        })
        .collect();
    if encrypted.is_empty() {
        check(
            "disk_encryption",
            "Disk encryption",
            ComponentStatus::Attention,
            "No dm-crypt/LUKS devices were detected.".into(),
            Some("Consider full-disk encryption for portable machines; GOP does not modify disks."),
        )
    } else {
        check(
            "disk_encryption",
            "Disk encryption",
            ComponentStatus::Ok,
            format!("Encrypted volumes detected: {}", encrypted.join(", ")),
            None,
        )
    }
}

fn ssh_check() -> SecurityCheck {
    let path = Path::new("/etc/ssh/sshd_config");
    let Ok(content) = fs::read_to_string(path) else {
        return check(
            "ssh_config",
            "SSH server configuration",
            ComponentStatus::Ok,
            "No readable /etc/ssh/sshd_config was found; the OpenSSH server may not be installed."
                .into(),
            None,
        );
    };
    let mut root_login = None;
    let mut password_auth = None;
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split_whitespace();
        let Some(key) = fields.next() else {
            continue;
        };
        let Some(value) = fields.next() else {
            continue;
        };
        match key.to_ascii_lowercase().as_str() {
            "permitrootlogin" => root_login = Some(value.to_ascii_lowercase()),
            "passwordauthentication" => password_auth = Some(value.to_ascii_lowercase()),
            _ => {}
        }
    }
    let root_enabled = root_login.as_deref() == Some("yes");
    let password_enabled = password_auth.as_deref() == Some("yes");
    if root_enabled || password_enabled {
        let mut findings = Vec::new();
        if root_enabled {
            findings.push("PermitRootLogin yes");
        }
        if password_enabled {
            findings.push("PasswordAuthentication yes");
        }
        check(
            "ssh_config",
            "SSH server configuration",
            ComponentStatus::Attention,
            format!(
                "sshd_config explicitly enables: {}.",
                findings.join(" and ")
            ),
            Some("Prefer PermitRootLogin no and key-based authentication if SSH is required."),
        )
    } else {
        check(
            "ssh_config",
            "SSH server configuration",
            ComponentStatus::Ok,
            "No insecure explicit PermitRootLogin/PasswordAuthentication values were found.".into(),
            None,
        )
    }
}

fn mac_check() -> SecurityCheck {
    let apparmor =
        fs::read_to_string("/sys/module/apparmor/parameters/enabled").unwrap_or_default();
    if apparmor.trim().eq_ignore_ascii_case("Y") {
        return check(
            "mandatory_access_control",
            "Mandatory access control",
            ComponentStatus::Ok,
            "AppArmor is enabled.".into(),
            None,
        );
    }
    if command_exists("getenforce") {
        return match run_limited("getenforce", &[], 4) {
            Some((_, text)) if text.trim().eq_ignore_ascii_case("Enforcing") => check(
                "mandatory_access_control",
                "Mandatory access control",
                ComponentStatus::Ok,
                "SELinux is enforcing.".into(),
                None,
            ),
            Some((_, text)) if !text.trim().is_empty() => check(
                "mandatory_access_control",
                "Mandatory access control",
                ComponentStatus::Attention,
                format!("SELinux state: {}.", text.trim()),
                Some("Review SELinux policy if this system relies on it."),
            ),
            _ => check(
                "mandatory_access_control",
                "Mandatory access control",
                ComponentStatus::Unavailable,
                "SELinux state could not be determined.".into(),
                None,
            ),
        };
    }
    check(
        "mandatory_access_control",
        "Mandatory access control",
        ComponentStatus::Unavailable,
        "Neither AppArmor nor SELinux status was exposed by this system.".into(),
        None,
    )
}

fn secure_boot_check() -> SecurityCheck {
    if command_exists("mokutil") {
        if let Some((_, text)) = run_limited("mokutil", &["--sb-state"], 4) {
            let lower = text.to_lowercase();
            if lower.contains("secureboot enabled") {
                return check(
                    "secure_boot",
                    "Secure Boot",
                    ComponentStatus::Ok,
                    "UEFI Secure Boot is enabled.".into(),
                    None,
                );
            }
            if lower.contains("secureboot disabled") {
                return check(
                    "secure_boot",
                    "Secure Boot",
                    ComponentStatus::Attention,
                    "UEFI Secure Boot is disabled.".into(),
                    Some("Enable Secure Boot in firmware if your OS configuration supports it."),
                );
            }
        }
    }
    check(
        "secure_boot",
        "Secure Boot",
        ComponentStatus::Unavailable,
        "Secure Boot state could not be read without mokutil/firmware access.".into(),
        None,
    )
}

fn scanner_check() -> SecurityCheck {
    if command_exists("clamscan") {
        check(
            "ondemand_scanner",
            "On-demand scanner",
            ComponentStatus::Ok,
            "ClamAV (clamscan) is available for manual scans.".into(),
            None,
        )
    } else {
        check(
            "ondemand_scanner",
            "On-demand scanner",
            ComponentStatus::Unavailable,
            "No supported on-demand scanner (clamscan) was detected.".into(),
            None,
        )
    }
}

/// Runs local, read-only checks and returns one structured audit.
pub fn run_security_audit() -> SecurityAudit {
    // Independent read-only checks run concurrently so slow utilities
    // (package manager, systemctl, lsblk) never serialize the whole audit.
    let checks = std::thread::scope(|scope| {
        let tasks = [
            scope.spawn(firewall_check),
            scope.spawn(updates_check),
            scope.spawn(failed_services_check),
            scope.spawn(encryption_check),
            scope.spawn(ssh_check),
            scope.spawn(mac_check),
            scope.spawn(secure_boot_check),
            scope.spawn(scanner_check),
        ];
        tasks
            .into_iter()
            .map(|task| {
                task.join().unwrap_or_else(|_| {
                    check(
                        "internal",
                        "Security check",
                        ComponentStatus::Error,
                        "A local security check thread panicked before returning a result.".into(),
                        None,
                    )
                })
            })
            .collect::<Vec<_>>()
    });
    let overall = if checks.iter().any(|check| {
        matches!(
            check.status,
            ComponentStatus::Error | ComponentStatus::Attention
        )
    }) {
        ComponentStatus::Attention
    } else if checks
        .iter()
        .any(|check| check.status == ComponentStatus::Ok)
    {
        ComponentStatus::Ok
    } else {
        ComponentStatus::Unavailable
    };
    SecurityAudit {
        checks,
        overall,
        generated_at_ms: now_ms(),
        note: "Checks are read-only and run local utilities with short timeouts. \
            No changes are made and no data leaves this device."
            .to_string(),
    }
}

fn resolve_id(file: &str, id: u32) -> Option<String> {
    let content = fs::read_to_string(file).ok()?;
    for line in content.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() >= 3 && fields[2].parse::<u32>().ok() == Some(id) {
            return Some(fields[0].to_string());
        }
    }
    None
}

fn hash_path(path: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn package_owner(path: &str) -> Option<String> {
    if !command_exists("pacman") {
        return None;
    }
    let (success, text) = run_limited("pacman", &["-Qo", path], 5)?;
    if success {
        text.lines().next().map(str::to_string)
    } else {
        None
    }
}

/// Reads metadata and, for regular files, a SHA-256 digest. The target is
/// never executed.
pub fn analyze_file(path: &str) -> GopResult<FileAnalysis> {
    let raw = path.trim();
    if raw.is_empty() {
        return Err(GopError::InvalidInput("A file path is required.".into()));
    }
    let metadata = match fs::metadata(raw) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(FileAnalysis {
                path: raw.to_string(),
                exists: false,
                size_bytes: None,
                modified_ms: None,
                sha256: None,
                permissions: None,
                owner: None,
                package_owner: None,
                status: ComponentStatus::Missing,
                notes: vec!["Path does not exist.".to_string()],
            });
        }
        Err(error) => return Err(GopError::Io(error.to_string())),
    };

    let mut notes = vec!["Files are read for hashing and never executed.".to_string()];
    let sha256 = if metadata.is_file() {
        match hash_path(Path::new(raw)) {
            Ok(hash) => Some(hash),
            Err(error) => {
                notes.push(format!("SHA-256 could not be computed: {error}"));
                None
            }
        }
    } else {
        notes.push("Path is not a regular file; hashing is skipped.".to_string());
        None
    };

    let permissions = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            Some(format!("{:04o}", metadata.permissions().mode() & 0o7777))
        }
        #[cfg(not(unix))]
        {
            None
        }
    };
    let owner = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let user = resolve_id("/etc/passwd", metadata.uid())
                .unwrap_or_else(|| metadata.uid().to_string());
            let group = resolve_id("/etc/group", metadata.gid())
                .unwrap_or_else(|| metadata.gid().to_string());
            Some(format!("{user}:{group}"))
        }
        #[cfg(not(unix))]
        {
            None
        }
    };
    let owner_pkg = package_owner(raw);
    if owner_pkg.is_none() {
        notes.push("No owning pacman package was reported for this path.".to_string());
    }
    let modified_ms = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64);

    Ok(FileAnalysis {
        path: raw.to_string(),
        exists: true,
        size_bytes: Some(metadata.len()),
        modified_ms,
        sha256,
        permissions,
        owner,
        package_owner: owner_pkg,
        status: ComponentStatus::Ok,
        notes,
    })
}

fn utc_stamp() -> String {
    let seconds = now_ms() / 1000;
    let days = (seconds / 86_400) as i64;
    let rem = seconds % 86_400;
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn redact_system(system: &mut gop_platform::SystemInfo) {
    system.hostname = "[redacted]".to_string();
}

fn redact_hardware(hardware: &mut gop_hardware::HardwareSnapshot) {
    for adapter in &mut hardware.network.adapters {
        adapter.mac = Some("[redacted]".to_string());
        adapter.ipv4 = vec!["[redacted]".to_string()];
        adapter.ipv6 = vec!["[redacted]".to_string()];
    }
    hardware.network.gateway = Some("[redacted]".to_string());
    hardware.network.dns_servers = vec!["[redacted]".to_string()];
}

fn render_html(
    redacted: bool,
    system: &gop_platform::SystemInfo,
    hardware: &gop_hardware::HardwareSnapshot,
    audit: &SecurityAudit,
) -> String {
    let esc = escape_html;
    let mut html = String::new();
    html.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    html.push_str("<title>GOP System Report</title><style>");
    html.push_str(
        "body{font-family:system-ui,sans-serif;margin:2rem;color:#0f1a26;line-height:1.5}\
         h1{font-size:1.5rem}h2{font-size:1.1rem;margin-top:2rem;border-bottom:1px solid #dce3eb;padding-bottom:.3rem}\
         table{border-collapse:collapse;width:100%;margin-top:.6rem}\
         th,td{border:1px solid #dce3eb;padding:.45rem .6rem;text-align:left;vertical-align:top;font-size:.9rem}\
         th{background:#eef2f6;width:30%}code{font-family:ui-monospace,monospace;font-size:.85rem}\
         .ok{color:#047857}.attention{color:#b45309}.muted{color:#5d6b7e}",
    );
    html.push_str("</style></head><body>");
    html.push_str("<h1>GOP System Report</h1>");
    html.push_str(&format!(
        "<p class=\"muted\">Generated {} · sensitive identifiers {}</p>",
        esc(&SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_default()),
        if redacted {
            "redacted by default"
        } else {
            "included"
        }
    ));

    html.push_str("<h2>Operating system</h2><table>");
    for (label, value) in [
        ("OS", system.os_pretty_name.clone()),
        ("Kernel", system.kernel_version.clone()),
        ("Architecture", system.architecture.clone()),
        ("Hostname", system.hostname.clone()),
        ("Privilege", system.permission.summary.clone()),
    ] {
        html.push_str(&format!(
            "<tr><th>{}</th><td>{}</td></tr>",
            esc(label),
            esc(&value)
        ));
    }
    html.push_str("</table>");

    html.push_str("<h2>Hardware</h2><table>");
    let cpu_model = hardware
        .cpu
        .model
        .clone()
        .unwrap_or_else(|| "Unavailable".into());
    let memory = format!(
        "{} used / {} total",
        hardware.memory.used_bytes, hardware.memory.total_bytes
    );
    let gpus = if hardware.gpus.is_empty() {
        "None detected".to_string()
    } else {
        hardware
            .gpus
            .iter()
            .map(|gpu| {
                format!(
                    "{} (driver: {})",
                    gpu.name,
                    gpu.driver.clone().unwrap_or_else(|| "Unavailable".into())
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let storage = if hardware.storage.is_empty() {
        "None detected".to_string()
    } else {
        hardware
            .storage
            .iter()
            .map(|drive| {
                format!(
                    "{} {} ({} bytes)",
                    drive.vendor.clone().unwrap_or_default(),
                    drive.model.clone().unwrap_or_else(|| drive.id.clone()),
                    drive.size_bytes
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let network = if hardware.network.adapters.is_empty() {
        "None detected".to_string()
    } else {
        hardware
            .network
            .adapters
            .iter()
            .map(|adapter| {
                format!(
                    "{} ({}, {}, {})",
                    adapter.name,
                    adapter.kind,
                    adapter.operstate,
                    adapter.mac.clone().unwrap_or_else(|| "no MAC".into())
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let battery = if hardware.battery.present {
        format!(
            "{}% · {} · health {}%",
            hardware
                .battery
                .capacity_percent
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into()),
            hardware
                .battery
                .state
                .clone()
                .unwrap_or_else(|| "unknown".into()),
            hardware
                .battery
                .health_percent
                .map(|v| format!("{v:.1}"))
                .unwrap_or_else(|| "?".into())
        )
    } else {
        "Not present".to_string()
    };
    for (label, value) in [
        ("CPU", cpu_model),
        ("Memory", memory),
        ("GPU", gpus),
        ("Storage", storage),
        ("Network", network),
        ("Battery", battery),
        (
            "System / board",
            format!(
                "{} {} · {} {}",
                hardware
                    .motherboard
                    .system_vendor
                    .clone()
                    .unwrap_or_default(),
                hardware
                    .motherboard
                    .product_name
                    .clone()
                    .unwrap_or_default(),
                hardware
                    .motherboard
                    .board_vendor
                    .clone()
                    .unwrap_or_default(),
                hardware.motherboard.board_name.clone().unwrap_or_default()
            ),
        ),
    ] {
        html.push_str(&format!(
            "<tr><th>{}</th><td>{}</td></tr>",
            esc(label),
            esc(&value)
        ));
    }
    html.push_str("</table>");

    html.push_str("<h2>Security checks</h2><table><tr><th>Check</th><th>Status</th><th>Detail</th><th>Recommendation</th></tr>");
    for item in &audit.checks {
        html.push_str(&format!(
            "<tr><td>{}</td><td class=\"{}\">{}</td><td>{}</td><td>{}</td></tr>",
            esc(&item.title),
            esc(item.status.as_str()),
            esc(item.status.as_str()),
            esc(&item.detail),
            esc(item.recommendation.as_deref().unwrap_or("—"))
        ));
    }
    html.push_str("</table>");
    html.push_str(&format!("<p class=\"muted\">{}</p>", esc(&audit.note)));
    html.push_str("</body></html>");
    html
}

/// Generates a local JSON or HTML report under `~/GOP Reports/`.
/// Redaction is applied before serialization when `redact` is true.
pub fn generate_report(format: &str, redact: bool) -> GopResult<ReportResult> {
    let format = format.trim().to_ascii_lowercase();
    if format != "json" && format != "html" {
        return Err(GopError::InvalidInput(
            "Report format must be 'json' or 'html'.".into(),
        ));
    }
    let Some(reports_dir) = paths::reports_dir() else {
        return Err(GopError::Unavailable(
            "Neither GOP_DATA_DIR nor HOME is set.".into(),
        ));
    };
    let mut system = system_info();
    let mut hardware = hardware_snapshot();
    if redact {
        redact_system(&mut system);
        redact_hardware(&mut hardware);
    }
    let audit = run_security_audit();
    let app = app_info();
    let generated_at_ms = now_ms();

    let content = if format == "json" {
        let payload = serde_json::json!({
            "report": "GOP diagnostics",
            "generated_at_ms": generated_at_ms,
            "redacted": redact,
            "app": app,
            "system": system,
            "hardware": hardware,
            "security": audit,
        });
        serde_json::to_string_pretty(&payload)
            .map_err(|error| GopError::Internal(error.to_string()))?
    } else {
        render_html(redact, &system, &hardware, &audit)
    };

    fs::create_dir_all(&reports_dir).map_err(|error| GopError::Io(error.to_string()))?;
    let path = reports_dir.join(format!("gop-report-{}.{}", utc_stamp(), format));
    fs::write(&path, content.as_bytes()).map_err(|error| GopError::Io(error.to_string()))?;
    Ok(ReportResult {
        path: path.to_string_lossy().to_string(),
        format,
        bytes: content.len(),
        redacted: redact,
        generated_at_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_helpers_escape_and_stamp() {
        assert_eq!(escape_html("<b>a&b</b>"), "&lt;b&gt;a&amp;b&lt;/b&gt;");
        let stamp = utc_stamp();
        assert_eq!(stamp.len(), 15);
        assert_eq!(&stamp[8..9], "-");
    }

    #[test]
    fn audit_returns_checks_with_supported_ids() {
        let audit = run_security_audit();
        assert!(audit.checks.len() >= 6);
        assert!(audit.checks.iter().any(|check| check.id == "firewall"));
        assert!(audit
            .checks
            .iter()
            .any(|check| check.id == "pending_updates"));
    }

    #[test]
    fn analyzes_missing_and_existing_files() {
        let missing = analyze_file("/definitely/not/here/gop").expect("analysis");
        assert!(!missing.exists);
        assert_eq!(missing.status, ComponentStatus::Missing);

        let path = std::env::temp_dir().join(format!("gop-analyze-{}.txt", std::process::id()));
        fs::write(&path, b"abc").unwrap();
        let analysis = analyze_file(path.to_str().unwrap()).expect("analysis");
        assert!(analysis.exists);
        assert_eq!(analysis.size_bytes, Some(3));
        assert_eq!(
            analysis.sha256.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(analysis.status, ComponentStatus::Ok);
        fs::remove_file(&path).ok();
    }

    #[test]
    fn rejects_invalid_report_format() {
        let error = generate_report("pdf", true).unwrap_err();
        assert!(matches!(error, GopError::InvalidInput(_)));
    }
}
