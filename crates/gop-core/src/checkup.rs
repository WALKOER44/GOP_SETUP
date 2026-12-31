//! One-click, read-only laptop checkup.
//!
//! Aggregates the existing hardware, security, driver, and performance
//! collectors into plain-language checklist items, structured battery/thermal/
//! memory summaries, ownership reminders, spec-consistency checks, and a short
//! specification fingerprint. Nothing is modified, deleted, or installed.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gop_common::ComponentStatus;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::drivers::scan_drivers;
use crate::security::run_security_audit;
use crate::{hardware_snapshot, new_performance_collector};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckupItem {
    pub id: String,
    pub label: String,
    pub status: ComponentStatus,
    pub value: String,
    pub detail: String,
    pub advice: Option<String>,
    pub action_view: Option<String>,
    pub action_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatterySummary {
    pub present: bool,
    pub health_percent: Option<f32>,
    pub wear_percent: Option<f32>,
    pub cycle_count: Option<u32>,
    pub state: Option<String>,
    pub capacity_percent: Option<f32>,
    pub power_w: Option<f64>,
    pub voltage_v: Option<f64>,
    pub runtime_estimate_minutes: Option<u32>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub technology: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RamSummary {
    pub total_bytes: u64,
    pub modules_detected: usize,
    pub modules_status: ComponentStatus,
    pub modules_note: Option<String>,
    pub ecc_exposed: Option<bool>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FanInfo {
    pub label: String,
    pub rpm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsistencyCheck {
    pub id: String,
    pub label: String,
    pub status: ComponentStatus,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnershipCheck {
    pub id: String,
    pub label: String,
    pub status: ComponentStatus,
    pub detail: String,
    pub advice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputReadiness {
    pub touchpad_detected: bool,
    pub touchpad_names: Vec<String>,
    pub multitouch: bool,
    pub fingerprint_detected: bool,
    pub ir_camera_hint: bool,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckupReport {
    pub generated_at_ms: u64,
    pub score: u8,
    pub status: ComponentStatus,
    pub verdict: String,
    pub headline: String,
    pub device_name: String,
    pub items: Vec<CheckupItem>,
    pub battery: BatterySummary,
    pub ram: RamSummary,
    pub fans: Vec<FanInfo>,
    pub fingerprint: String,
    pub fingerprint_created_at_ms: u64,
    pub consistency: Vec<ConsistencyCheck>,
    pub ownership: Vec<OwnershipCheck>,
    pub input_readiness: InputReadiness,
    pub notes: Vec<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn read_trim(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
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

fn device_name(hardware: &crate::HardwareSnapshot) -> String {
    let vendor = hardware
        .motherboard
        .system_vendor
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let product = hardware
        .motherboard
        .product_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match (vendor, product) {
        (Some(vendor), Some(product)) => format!("{vendor} {product}"),
        (None, Some(product)) => product.to_string(),
        (Some(vendor), None) => vendor.to_string(),
        (None, None) => "This computer".to_string(),
    }
}

fn ok_item(id: &str, label: &str, value: String, detail: String) -> CheckupItem {
    CheckupItem {
        id: id.to_string(),
        label: label.to_string(),
        status: ComponentStatus::Ok,
        value,
        detail,
        advice: None,
        action_view: None,
        action_label: None,
    }
}

fn attention_item(
    id: &str,
    label: &str,
    value: String,
    detail: String,
    advice: String,
    action_view: &str,
    action_label: &str,
) -> CheckupItem {
    CheckupItem {
        id: id.to_string(),
        label: label.to_string(),
        status: ComponentStatus::Attention,
        value,
        detail,
        advice: Some(advice),
        action_view: Some(action_view.to_string()),
        action_label: Some(action_label.to_string()),
    }
}

fn unavailable_item(id: &str, label: &str, value: &str, detail: String) -> CheckupItem {
    CheckupItem {
        id: id.to_string(),
        label: label.to_string(),
        status: ComponentStatus::Unavailable,
        value: value.to_string(),
        detail,
        advice: None,
        action_view: None,
        action_label: None,
    }
}

fn battery_summary(hardware: &crate::HardwareSnapshot) -> BatterySummary {
    let battery = &hardware.battery;
    if !battery.present {
        return BatterySummary {
            present: false,
            health_percent: None,
            wear_percent: None,
            cycle_count: None,
            state: battery.state.clone(),
            capacity_percent: battery.capacity_percent,
            power_w: battery.power_now_w,
            voltage_v: battery.voltage_v,
            runtime_estimate_minutes: None,
            manufacturer: battery.manufacturer.clone(),
            model: battery.model_name.clone(),
            technology: battery.technology.clone(),
            note: battery
                .note
                .clone()
                .or_else(|| Some("No battery detected on this device.".into())),
        };
    }

    let wear_percent = battery
        .health_percent
        .map(|health| (100.0 - health).max(0.0));
    let discharging = battery
        .state
        .as_deref()
        .is_some_and(|state| state.eq_ignore_ascii_case("discharging"));
    let runtime_estimate_minutes = match (
        discharging,
        battery.energy_full_wh,
        battery.capacity_percent,
        battery.power_now_w,
    ) {
        (true, Some(full_wh), Some(capacity), Some(power)) if power > 0.05 => {
            let remaining_wh = full_wh * (capacity as f64 / 100.0);
            Some(((remaining_wh / power) * 60.0).round().max(0.0) as u32)
        }
        _ => None,
    };
    let note = if discharging && battery.power_now_w.is_none() {
        Some("Battery power draw (power_now) is not exposed by this firmware.".to_string())
    } else if !discharging && battery.power_now_w.unwrap_or(0.0) > 0.05 {
        Some("Battery is connected; power_now reflects the current battery flow.".to_string())
    } else {
        None
    };

    BatterySummary {
        present: true,
        health_percent: battery.health_percent,
        wear_percent,
        cycle_count: battery.cycle_count,
        state: battery.state.clone(),
        capacity_percent: battery.capacity_percent,
        power_w: battery.power_now_w,
        voltage_v: battery.voltage_v,
        runtime_estimate_minutes,
        manufacturer: battery.manufacturer.clone(),
        model: battery.model_name.clone(),
        technology: battery.technology.clone(),
        note,
    }
}

fn ram_summary(hardware: &crate::HardwareSnapshot) -> RamSummary {
    let memory = &hardware.memory;
    let ecc_exposed = if Path::new("/sys/devices/system/edac").exists() {
        Some(true)
    } else if memory.total_bytes > 0 {
        None
    } else {
        Some(false)
    };
    let modules_detected = memory.modules.len();
    let note = if modules_detected > 0 {
        format!(
            "{modules_detected} memory module(s) reported with type/speed where firmware exposes it."
        )
    } else {
        match memory.modules_status {
            ComponentStatus::PermissionRequired => {
                "Memory slots and module types require SMBIOS access (root/dmidecode); GOP does not elevate automatically.".into()
            }
            _ => memory
                .modules_note
                .clone()
                .unwrap_or_else(|| "Memory module slots were not exposed by firmware.".into()),
        }
    };
    RamSummary {
        total_bytes: memory.total_bytes,
        modules_detected,
        modules_status: memory.modules_status,
        modules_note: memory.modules_note.clone(),
        ecc_exposed,
        note,
    }
}

fn parse_abs_bitmap(block: &str) -> Option<u64> {
    let line = block
        .lines()
        .find_map(|line| line.strip_prefix("B: ABS="))?;
    let hex: String = line.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex.is_empty() {
        return None;
    }
    u64::from_str_radix(&hex, 16).ok()
}

fn detect_input_readiness() -> InputReadiness {
    let mut touchpad_names = Vec::new();
    let mut multitouch = false;
    let mut fingerprint = false;
    if let Ok(content) = fs::read_to_string("/proc/bus/input/devices") {
        for block in content.split("\n\n") {
            let name = block
                .lines()
                .find_map(|line| line.strip_prefix("N: Name="))
                .map(|value| value.trim().trim_matches('"').to_string());
            let lower = name.as_deref().unwrap_or("").to_lowercase();
            if [
                "touchpad",
                "trackpad",
                "synaptics",
                "elan",
                "alps",
                "glidepoint",
            ]
            .iter()
            .any(|needle| lower.contains(needle))
            {
                if let Some(name) = &name {
                    touchpad_names.push(name.clone());
                }
                if let Some(bits) = parse_abs_bitmap(block) {
                    // ABS_MT_SLOT (0x2f), ABS_MT_POSITION_X/Y (0x35/0x36).
                    let mt_bits = (1u64 << 0x2f) | (1u64 << 0x35) | (1u64 << 0x36);
                    if bits & mt_bits != 0 {
                        multitouch = true;
                    }
                }
            }
            if lower.contains("fingerprint") {
                fingerprint = true;
            }
        }
    }
    if Path::new("/sys/class/fingerprint").exists() || Path::new("/dev/fingerprint").exists() {
        fingerprint = true;
    }
    let ir_camera_hint = fs::read_dir("/sys/class/video4linux")
        .map(|entries| {
            entries.flatten().any(|entry| {
                read_trim(&entry.path().join("name")).is_some_and(|name| {
                    let lower = name.to_lowercase();
                    lower.contains("infrared")
                        || lower.contains("ir camera")
                        || lower.contains("windows hello")
                })
            })
        })
        .unwrap_or(false);
    let touchpad_detected = !touchpad_names.is_empty();
    let note = format!(
        "Touchpad {} · multitouch {} · fingerprint {} · face-unlock IR hint {}. Gesture and face-unlock behavior still needs a manual test in Test Lab/OS settings.",
        if touchpad_detected { "detected" } else { "not detected" },
        if multitouch { "supported" } else { "not exposed" },
        if fingerprint { "detected" } else { "not detected" },
        if ir_camera_hint { "found" } else { "not found" },
    );
    InputReadiness {
        touchpad_detected,
        touchpad_names,
        multitouch,
        fingerprint_detected: fingerprint,
        ir_camera_hint,
        note,
    }
}

fn detect_edac_error() -> Option<String> {
    let root = Path::new("/sys/devices/system/edac");
    if !root.exists() {
        return None;
    }
    let mut errors = 0u64;
    let mut scanned = 0u64;
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let dir = entry.path();
        if !dir.is_dir() || !entry.file_name().to_string_lossy().starts_with("mc") {
            continue;
        }
        scanned += 1;
        for file in ["ce_count", "ue_count"] {
            if let Some(value) = read_trim(&dir.join(file)).and_then(|v| v.parse::<u64>().ok()) {
                errors += value;
            }
        }
    }
    if scanned == 0 {
        None
    } else if errors > 0 {
        Some(format!(
            "EDAC reports {errors} corrected/uncorrected memory error count(s)."
        ))
    } else {
        None
    }
}

fn secure_boot_state() -> Option<bool> {
    let entries = fs::read_dir("/sys/firmware/efi/efivars").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("SecureBoot-") {
            continue;
        }
        let bytes = fs::read(entry.path()).ok()?;
        let value = *bytes.get(4)?;
        return Some(value == 1);
    }
    None
}

fn tpm_present() -> bool {
    Path::new("/sys/class/tpm/tpm0").exists() || Path::new("/dev/tpm0").exists()
}

fn build_consistency(hardware: &crate::HardwareSnapshot) -> Vec<ConsistencyCheck> {
    let mut checks = Vec::new();

    // CPU logical thread count from /proc/cpuinfo vs collected snapshot.
    let logical_from_proc = fs::read_to_string("/proc/cpuinfo")
        .ok()
        .map(|content| {
            content
                .lines()
                .filter(|line| line.trim_start().starts_with("processor"))
                .count() as u32
        })
        .filter(|count| *count > 0);
    match (logical_from_proc, hardware.cpu.logical_threads) {
        (Some(proc_count), snapshot_count) if snapshot_count > 0 => {
            let mismatch = proc_count != snapshot_count;
            checks.push(ConsistencyCheck {
                id: "cpu_threads".into(),
                label: "CPU thread count (procfs vs snapshot)".into(),
                status: if mismatch {
                    ComponentStatus::Attention
                } else {
                    ComponentStatus::Ok
                },
                detail: format!(
                    "/proc/cpuinfo reports {proc_count} logical CPU(s); hardware snapshot reports {snapshot_count}."
                ),
            });
        }
        _ => checks.push(ConsistencyCheck {
            id: "cpu_threads".into(),
            label: "CPU thread count (procfs vs snapshot)".into(),
            status: ComponentStatus::Unavailable,
            detail: "Logical processor count could not be compared.".into(),
        }),
    }

    // Memory total from /proc/meminfo vs snapshot.
    let mem_total = fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|content| {
            content.lines().find_map(|line| {
                let rest = line.strip_prefix("MemTotal:")?;
                rest.split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
                    .map(|kb| kb.saturating_mul(1024))
            })
        });
    match (mem_total, hardware.memory.total_bytes) {
        (Some(proc_bytes), snapshot_bytes) if snapshot_bytes > 0 && proc_bytes > 0 => {
            let diff =
                (proc_bytes as f64 - snapshot_bytes as f64).abs() / snapshot_bytes.max(1) as f64;
            checks.push(ConsistencyCheck {
                id: "memory_total".into(),
                label: "Memory total (procfs vs snapshot)".into(),
                status: if diff > 0.05 {
                    ComponentStatus::Attention
                } else {
                    ComponentStatus::Ok
                },
                detail: format!(
                    "/proc/meminfo reports {} usable; hardware snapshot reports {}.",
                    human_bytes(proc_bytes),
                    human_bytes(snapshot_bytes)
                ),
            });
        }
        _ => checks.push(ConsistencyCheck {
            id: "memory_total".into(),
            label: "Memory total (procfs vs snapshot)".into(),
            status: ComponentStatus::Unavailable,
            detail: "Memory totals could not be compared.".into(),
        }),
    }

    // Firmware identity coverage: vendor, product, board, BIOS.
    let present = [
        hardware.motherboard.system_vendor.is_some(),
        hardware.motherboard.product_name.is_some(),
        hardware.motherboard.board_name.is_some(),
        hardware.motherboard.bios_version.is_some(),
    ]
    .iter()
    .filter(|value| **value)
    .count();
    checks.push(ConsistencyCheck {
        id: "firmware_identity".into(),
        label: "SMBIOS identity coverage".into(),
        status: if present >= 3 {
            ComponentStatus::Ok
        } else {
            ComponentStatus::Attention
        },
        detail: format!(
            "{present} of 4 SMBIOS identity fields were exposed (vendor, product, board, BIOS). Missing fields can indicate firmware restrictions or spoofed/blank tables."
        ),
    });

    if let Some(edac) = detect_edac_error() {
        checks.push(ConsistencyCheck {
            id: "ecc_errors".into(),
            label: "ECC memory errors".into(),
            status: ComponentStatus::Attention,
            detail: edac,
        });
    }

    checks
}

fn build_ownership() -> Vec<OwnershipCheck> {
    let mut checks = Vec::new();

    let secure_boot = secure_boot_state();
    checks.push(match secure_boot {
        Some(true) => OwnershipCheck {
            id: "secure_boot".into(),
            label: "Secure Boot".into(),
            status: ComponentStatus::Ok,
            detail: "UEFI Secure Boot is enabled.".into(),
            advice: None,
        },
        Some(false) => OwnershipCheck {
            id: "secure_boot".into(),
            label: "Secure Boot".into(),
            status: ComponentStatus::Attention,
            detail: "UEFI Secure Boot is disabled.".into(),
            advice: Some(
                "Enable Secure Boot in firmware setup if you boot Windows or signed Linux kernels."
                    .into(),
            ),
        },
        None => OwnershipCheck {
            id: "secure_boot".into(),
            label: "Secure Boot".into(),
            status: ComponentStatus::Unavailable,
            detail: "Secure Boot state is not exposed (legacy boot or efivars not readable)."
                .into(),
            advice: None,
        },
    });

    let tpm = tpm_present();
    checks.push(OwnershipCheck {
        id: "tpm".into(),
        label: "TPM / device encryption readiness".into(),
        status: if tpm {
            ComponentStatus::Ok
        } else {
            ComponentStatus::Unavailable
        },
        detail: if tpm {
            "A TPM device is present; BitLocker/device encryption can use it after Windows is configured.".into()
        } else {
            "No TPM device node was found; BitLocker may fall back to a startup key or be unavailable.".into()
        },
        advice: None,
    });

    for (id, label, detail) in [
        (
            "bitlocker",
            "BitLocker / device encryption",
            "GOP cannot read Windows BitLocker state from Linux. On Windows run: manage-bde -status (look for Protection On).",
        ),
        (
            "bios_password",
            "BIOS / firmware password",
            "Set a firmware supervisor password and disable boot from removable media where supported; check in vendor firmware setup (F1/F2/Del).",
        ),
        (
            "mdm_lock",
            "Activation Lock / MDM / account enrollment",
            "Check before buying or selling: Windows Settings > Accounts > Access work or school (remove work/school enrollment) and laptop vendor/Apple Find My lock status.",
        ),
    ] {
        checks.push(OwnershipCheck {
            id: id.into(),
            label: label.into(),
            status: ComponentStatus::Unknown,
            detail: detail.into(),
            advice: Some("Manual check required on the target OS/vendor account portal.".into()),
        });
    }
    checks
}

fn build_fingerprint(hardware: &crate::HardwareSnapshot, created_at_ms: u64) -> String {
    let mut parts = Vec::new();
    parts.push(format!(
        "vendor={}",
        hardware.motherboard.system_vendor.as_deref().unwrap_or("-")
    ));
    parts.push(format!(
        "product={}",
        hardware.motherboard.product_name.as_deref().unwrap_or("-")
    ));
    parts.push(format!(
        "product_version={}",
        hardware
            .motherboard
            .product_version
            .as_deref()
            .unwrap_or("-")
    ));
    parts.push(format!(
        "board={}",
        hardware.motherboard.board_name.as_deref().unwrap_or("-")
    ));
    parts.push(format!(
        "bios={}",
        hardware.motherboard.bios_version.as_deref().unwrap_or("-")
    ));
    parts.push(format!(
        "bios_date={}",
        hardware.motherboard.bios_date.as_deref().unwrap_or("-")
    ));
    parts.push(format!(
        "cpu={}",
        hardware.cpu.model.as_deref().unwrap_or("-")
    ));
    parts.push(format!(
        "cores={:?}/threads={}",
        hardware.cpu.physical_cores, hardware.cpu.logical_threads
    ));
    parts.push(format!("mem_total={}", hardware.memory.total_bytes));
    let mut gpus: Vec<String> = hardware
        .gpus
        .iter()
        .map(|gpu| {
            format!(
                "{}:{}:{}",
                gpu.name,
                gpu.vendor_id.as_deref().unwrap_or("-"),
                gpu.device_id.as_deref().unwrap_or("-")
            )
        })
        .collect();
    gpus.sort();
    parts.push(format!("gpus={}", gpus.join("|")));
    let mut drives: Vec<String> = hardware
        .storage
        .iter()
        .map(|drive| {
            format!(
                "{}:{}:{}",
                drive.model.as_deref().unwrap_or("-"),
                drive.vendor.as_deref().unwrap_or("-"),
                drive.size_bytes
            )
        })
        .collect();
    drives.sort();
    parts.push(format!("drives={}", drives.join("|")));
    parts.push(format!("timestamp_ms={created_at_ms}"));
    let mut hasher = Sha256::new();
    hasher.update(parts.join("\n").as_bytes());
    let digest = format!("{:x}", hasher.finalize());
    digest.chars().take(16).collect()
}

/// Runs a read-only laptop checkup across storage, memory, thermals, battery,
/// security checks, driver coverage, firmware identity, and ownership hints.
pub fn laptop_checkup() -> CheckupReport {
    let generated_at_ms = now_ms();
    // Hardware, security, driver, and performance collectors are independent.
    // Running them concurrently keeps the one-click checkup fast even when
    // several OS utilities take tens of milliseconds each.
    let (hardware, audit, drivers, perf) = std::thread::scope(|scope| {
        let hardware = scope.spawn(hardware_snapshot);
        let audit = scope.spawn(run_security_audit);
        let drivers = scope.spawn(scan_drivers);
        let perf = scope.spawn(|| new_performance_collector().sample());
        (
            hardware.join().expect("hardware snapshot task panicked"),
            audit.join().expect("security audit task panicked"),
            drivers.join().expect("driver scan task panicked"),
            perf.join().expect("performance sample task panicked"),
        )
    });
    let mut items = Vec::new();

    // Storage usage.
    let mut worst: Option<(String, u64, u64, f64)> = None;
    for drive in &hardware.storage {
        for part in &drive.partitions {
            let (Some(mount), Some(used), Some(size)) =
                (part.mount_point.clone(), part.used_bytes, part.size_bytes)
            else {
                continue;
            };
            if size == 0 {
                continue;
            }
            let ratio = used as f64 / size as f64;
            if worst.as_ref().map(|entry| ratio > entry.3).unwrap_or(true) {
                worst = Some((mount, used, size, ratio));
            }
        }
    }
    match worst {
        Some((mount, used, size, ratio)) => {
            let pct = (ratio * 100.0).round() as u32;
            let detail = format!(
                "{mount} uses {} of {} ({pct}%).",
                human_bytes(used),
                human_bytes(size)
            );
            if ratio >= 0.85 {
                items.push(attention_item(
                    "storage",
                    "Storage",
                    format!("{pct}% used"),
                    detail,
                    "Free up space with Space Analyzer or Cleanup Wizard before the disk fills up."
                        .into(),
                    "space-analyzer",
                    "Open Space Analyzer",
                ));
            } else {
                items.push(ok_item(
                    "storage",
                    "Storage",
                    format!("{pct}% used"),
                    detail,
                ));
            }
        }
        None => items.push(unavailable_item(
            "storage",
            "Storage",
            "No usage data",
            "No mounted filesystem usage was reported by the OS.".into(),
        )),
    }

    // Drive SMART summary.
    if !hardware.storage.is_empty() {
        let smart_attention: Vec<&str> = hardware
            .storage
            .iter()
            .filter(|drive| {
                matches!(
                    drive.smart_status,
                    ComponentStatus::Attention | ComponentStatus::Error
                )
            })
            .map(|drive| drive.model.as_deref().unwrap_or(&drive.id))
            .collect();
        let smart_ok = hardware
            .storage
            .iter()
            .filter(|drive| drive.smart_status == ComponentStatus::Ok)
            .count();
        if !smart_attention.is_empty() {
            items.push(attention_item(
                "smart",
                "Drive health (SMART)",
                format!("{} drive(s) report issues", smart_attention.len()),
                format!("SMART flags on: {}.", smart_attention.join(", ")),
                "Back up important files and check drive health with smartctl/vendor tools.".into(),
                "storage",
                "Open Storage Explorer",
            ));
        } else if smart_ok == hardware.storage.len() {
            items.push(ok_item(
                "smart",
                "Drive health (SMART)",
                format!("{} drive(s) healthy", smart_ok),
                "All detected drives reported healthy SMART status.".into(),
            ));
        } else {
            let note = hardware
                .storage
                .iter()
                .find_map(|drive| drive.smart_note.clone())
                .unwrap_or_else(|| {
                    "SMART health requires privileged smartctl access; GOP does not elevate automatically.".into()
                });
            items.push(unavailable_item(
                "smart",
                "Drive health (SMART)",
                "Needs privileged smartctl",
                note,
            ));
        }
    }

    // Memory pressure and modules.
    if hardware.memory.total_bytes > 0 {
        let ratio = hardware.memory.used_bytes as f64 / hardware.memory.total_bytes as f64;
        let pct = (ratio * 100.0).round() as u32;
        let detail = format!(
            "{} of {} memory is in use ({pct}%).",
            human_bytes(hardware.memory.used_bytes),
            human_bytes(hardware.memory.total_bytes)
        );
        if ratio >= 0.85 {
            items.push(attention_item(
                "memory",
                "Memory",
                format!("{pct}% in use"),
                detail,
                "Close unused applications or browser tabs, then watch memory in Performance Monitor."
                    .into(),
                "ram",
                "Open RAM Explorer",
            ));
        } else {
            items.push(ok_item(
                "memory",
                "Memory",
                format!("{pct}% in use"),
                detail,
            ));
        }
    } else {
        items.push(unavailable_item(
            "memory",
            "Memory",
            "No memory data",
            "Total and used memory were not exposed by the OS.".into(),
        ));
    }

    // CPU temperature and fans.
    match perf.cpu.temperature_c {
        Some(temp) if temp >= 80.0 => items.push(attention_item(
            "temperature",
            "Temperature",
            format!("{temp:.1} °C"),
            format!("The CPU sensor reports {temp:.1} °C."),
            "Check that cooling vents and fans are unobstructed and keep the laptop on a hard surface."
                .into(),
            "performance",
            "Open Performance Monitor",
        )),
        Some(temp) => items.push(ok_item(
            "temperature",
            "Temperature",
            format!("{temp:.1} °C"),
            format!("The CPU sensor reports a normal {temp:.1} °C."),
        )),
        None => items.push(unavailable_item(
            "temperature",
            "Temperature",
            "Sensor unavailable",
            "No CPU temperature sensor was exposed by this system.".into(),
        )),
    }

    let fans: Vec<FanInfo> = perf
        .sensors
        .fans
        .iter()
        .map(|fan| FanInfo {
            label: fan.label.clone(),
            rpm: fan.rpm,
        })
        .collect();
    let other_temps: Vec<String> = perf
        .sensors
        .temperatures
        .iter()
        .filter(|reading| reading.label != "CPU package" && reading.label != "CPU")
        .take(6)
        .map(|reading| format!("{} {:.1} °C", reading.label, reading.celsius))
        .collect();
    if fans.is_empty() {
        items.push(unavailable_item(
            "fans",
            "Fans",
            "Fan RPM not exposed",
            "No readable hwmon fan sensors were found. This is common on laptops with EC-managed fans."
                .into(),
        ));
    } else {
        let spin = fans
            .iter()
            .map(|fan| format!("{} {} RPM", fan.label, fan.rpm))
            .collect::<Vec<_>>()
            .join(", ");
        let detail = if other_temps.is_empty() {
            format!("{} fan sensor(s) readable.", fans.len())
        } else {
            format!(
                "{} fan sensor(s) readable. Sensors: {}.",
                fans.len(),
                other_temps.join(", ")
            )
        };
        items.push(ok_item("fans", "Fans", spin, detail));
    }

    // Battery health and telemetry.
    let battery = battery_summary(&hardware);
    if !battery.present {
        items.push(CheckupItem {
            id: "battery".into(),
            label: "Battery".into(),
            status: ComponentStatus::Missing,
            value: "Not detected".into(),
            detail: battery.note.clone().unwrap_or_else(|| {
                "No battery was detected; this is expected on a desktop.".into()
            }),
            advice: None,
            action_view: None,
            action_label: None,
        });
    } else if let (Some(health), Some(cycles)) = (battery.health_percent, battery.cycle_count) {
        let detail = format!(
            "Health {health:.1}% (wear {:.1}%) · {cycles} charge cycles{}.",
            battery.wear_percent.unwrap_or(0.0),
            battery
                .state
                .as_deref()
                .map(|state| format!(" · state {state}"))
                .unwrap_or_default()
        );
        if health < 80.0 || cycles >= 800 {
            items.push(attention_item(
                "battery",
                "Battery",
                format!("{health:.1}% health"),
                detail,
                "Battery capacity has degraded. Expect shorter runtime and consider a replacement."
                    .into(),
                "peripherals",
                "Open battery details",
            ));
        } else {
            items.push(ok_item(
                "battery",
                "Battery",
                format!("{health:.1}% health"),
                detail,
            ));
        }
    } else if let Some(health) = battery.health_percent {
        let detail = format!(
            "Full charge capacity is {health:.1}% of design capacity{}.",
            battery
                .cycle_count
                .map(|count| format!(" · {count} charge cycles"))
                .unwrap_or_default()
        );
        if health < 80.0 {
            items.push(attention_item(
                "battery",
                "Battery",
                format!("{health:.1}% health"),
                detail,
                "Battery capacity has degraded. Expect shorter runtime and consider a replacement."
                    .into(),
                "peripherals",
                "Open battery details",
            ));
        } else {
            items.push(ok_item(
                "battery",
                "Battery",
                format!("{health:.1}% health"),
                detail,
            ));
        }
    } else {
        items.push(unavailable_item(
            "battery",
            "Battery",
            "Health unavailable",
            "A battery is present but health data was not exposed by the OS.".into(),
        ));
    }

    // Wireless / connectivity.
    let wifi_adapters: Vec<_> = hardware
        .network
        .adapters
        .iter()
        .filter(|adapter| {
            adapter.kind.to_lowercase().contains("wireless") || adapter.name.starts_with("wl")
        })
        .collect();
    if wifi_adapters.is_empty() {
        items.push(CheckupItem {
            id: "wireless".into(),
            label: "Wi-Fi & connectivity".into(),
            status: ComponentStatus::Missing,
            value: "No Wi-Fi adapter".into(),
            detail: format!(
                "{} USB device(s), {} Bluetooth controller(s), {} audio device(s) detected.",
                hardware.usb.len(),
                hardware.bluetooth.len(),
                hardware.audio.len()
            ),
            advice: None,
            action_view: Some("test-lab".into()),
            action_label: Some("Open Test Lab".into()),
        });
    } else {
        let up = wifi_adapters
            .iter()
            .any(|adapter| adapter.operstate == "up");
        let signal = wifi_adapters
            .iter()
            .filter_map(|adapter| adapter.signal_dbm)
            .max();
        let value = match (up, signal) {
            (_, Some(dbm)) => format!("{dbm} dBm"),
            (true, None) => "Connected".into(),
            (false, None) => "Disconnected".into(),
        };
        let detail = format!(
            "{} wireless adapter(s); signal {} dBm. {} USB device(s), {} Bluetooth controller(s), {} audio device(s).",
            wifi_adapters.len(),
            signal.map(|v| v.to_string()).unwrap_or_else(|| "unavailable".into()),
            hardware.usb.len(),
            hardware.bluetooth.len(),
            hardware.audio.len()
        );
        if up {
            items.push(ok_item("wireless", "Wi-Fi & connectivity", value, detail));
        } else {
            items.push(attention_item(
                "wireless",
                "Wi-Fi & connectivity",
                value,
                detail,
                "Wi-Fi adapter is present but not connected. Verify antenna/cable and test network stability in Network Lab.".into(),
                "network-lab",
                "Open Network Lab",
            ));
        }
    }

    // Touchpad, biometrics, and USB/audio ports.
    let input_readiness = detect_input_readiness();
    let touchpad = input_readiness.touchpad_detected;
    let touchpad_names = input_readiness.touchpad_names.clone();
    let fingerprint = input_readiness.fingerprint_detected;
    let mut parts = Vec::new();
    if touchpad {
        parts.push(format!(
            "touchpad ({})",
            touchpad_names
                .first()
                .cloned()
                .unwrap_or_else(|| "detected".into())
        ));
    }
    if fingerprint {
        parts.push("fingerprint sensor".into());
    }
    if !hardware.cameras.is_empty() {
        parts.push(format!("{} camera(s)", hardware.cameras.len()));
    }
    if !hardware.usb.is_empty() {
        parts.push(format!("{} USB device(s)", hardware.usb.len()));
    }
    if !hardware.audio.is_empty() {
        parts.push(format!("{} audio device(s)", hardware.audio.len()));
    }
    if parts.is_empty() {
        items.push(unavailable_item(
            "input",
            "Touchpad, biometrics & ports",
            "Not exposed by OS",
            "No touchpad, fingerprint, camera, USB, or audio devices were exposed by this system."
                .into(),
        ));
    } else {
        let status = if touchpad {
            ComponentStatus::Ok
        } else {
            ComponentStatus::Attention
        };
        let item = CheckupItem {
            id: "input".into(),
            label: "Touchpad, biometrics & ports".into(),
            status,
            value: parts.join(" · "),
            detail: format!(
                "Touchpad: {}; fingerprint sensor: {}; cameras: {}; USB devices: {}; audio: {}.",
                if touchpad { "detected" } else { "not detected" },
                if fingerprint {
                    "detected"
                } else {
                    "not detected"
                },
                hardware.cameras.len(),
                hardware.usb.len(),
                hardware.audio.len()
            ),
            advice: if touchpad {
                None
            } else {
                Some("No internal touchpad was detected; test pointing devices in Test Lab.".into())
            },
            action_view: Some("test-lab".into()),
            action_label: Some("Open Test Lab".into()),
        };
        items.push(item);
    }

    // Security checks.
    let attention_checks: Vec<&str> = audit
        .checks
        .iter()
        .filter(|check| check.status == ComponentStatus::Attention)
        .map(|check| check.title.as_str())
        .collect();
    if !attention_checks.is_empty() {
        items.push(attention_item(
            "security",
            "Security",
            format!("{} check(s) need attention", attention_checks.len()),
            format!("Review in Security Center: {}.", attention_checks.join(", ")),
            "Open Security Center and review the recommendations. GOP never changes settings on its own."
                .into(),
            "security-center",
            "Open Security Center",
        ));
    } else if audit.checks.is_empty() {
        items.push(unavailable_item(
            "security",
            "Security",
            "No checks available",
            "No local security checks were reported on this system.".into(),
        ));
    } else if audit.overall == ComponentStatus::Ok {
        items.push(ok_item(
            "security",
            "Security",
            format!("{} checks passed", audit.checks.len()),
            "All local read-only security checks reported OK.".into(),
        ));
    } else {
        items.push(unavailable_item(
            "security",
            "Security",
            "Partial results",
            format!(
                "Security checks returned {}; review Security Center for details.",
                audit.overall.as_str()
            ),
        ));
    }

    // Driver coverage.
    if drivers.total == 0 {
        items.push(unavailable_item(
            "drivers",
            "Drivers",
            "No devices listed",
            "No PCI or USB devices were exposed by sysfs.".into(),
        ));
    } else if drivers.missing_driver_count > 0 {
        items.push(attention_item(
            "drivers",
            "Drivers",
            format!("{} without driver", drivers.missing_driver_count),
            format!(
                "{} of {} detected PCI/USB devices have no kernel driver bound.",
                drivers.missing_driver_count, drivers.total
            ),
            "Open Driver Scan for device details and Driver Manager to check signed firmware updates."
                .into(),
            "driver-manager",
            "Open Driver Manager",
        ));
    } else {
        items.push(ok_item(
            "drivers",
            "Drivers",
            format!("{} devices covered", drivers.total),
            "Every detected PCI/USB device has a kernel driver bound.".into(),
        ));
    }

    // Firmware / BIOS.
    if let Some(version) = hardware.motherboard.bios_version.clone() {
        let date = hardware
            .motherboard
            .bios_date
            .clone()
            .unwrap_or_else(|| "unknown date".into());
        items.push(CheckupItem {
            id: "firmware".into(),
            label: "System firmware".into(),
            status: ComponentStatus::Ok,
            value: format!("BIOS {version}"),
            detail: format!("BIOS date {date}."),
            advice: None,
            action_view: Some("driver-manager".into()),
            action_label: Some("Check firmware updates".into()),
        });
    } else {
        items.push(unavailable_item(
            "firmware",
            "System firmware",
            "BIOS version unavailable",
            "The OS did not expose the system firmware version.".into(),
        ));
    }

    let consistency = build_consistency(&hardware);
    let ownership = build_ownership();
    let fingerprint = build_fingerprint(&hardware, generated_at_ms);
    let ram = ram_summary(&hardware);

    let issues = items
        .iter()
        .filter(|item| item.status == ComponentStatus::Attention)
        .count();
    let checkup_attention = consistency
        .iter()
        .filter(|check| check.status == ComponentStatus::Attention)
        .count();
    let total_issues = issues + checkup_attention;
    let score = (100_i32 - (total_issues as i32 * 12)).clamp(0, 100) as u8;
    let (status, verdict, headline) = if total_issues == 0 {
        (
            ComponentStatus::Ok,
            "Healthy",
            "No notable issues detected. This laptop looks good.".to_string(),
        )
    } else if score >= 76 {
        (
            ComponentStatus::Attention,
            "Needs attention",
            format!("{total_issues} item(s) need attention. Follow the recommendations below."),
        )
    } else {
        (
            ComponentStatus::Attention,
            "Action recommended",
            format!("{total_issues} item(s) need attention. Fixing them now is recommended."),
        )
    };

    CheckupReport {
        generated_at_ms,
        score,
        status,
        verdict: verdict.to_string(),
        headline,
        device_name: device_name(&hardware),
        items,
        battery,
        ram,
        fans,
        fingerprint,
        fingerprint_created_at_ms: generated_at_ms,
        consistency,
        ownership,
        input_readiness,
        notes: vec![
            "Read-only checkup: GOP did not change settings, delete files, or install anything."
                .into(),
            "Firmware updates from signed LVFS metadata are checked in Driver Manager.".into(),
            "Items marked Unavailable could not be read from this system's OS interfaces.".into(),
            "Ownership items marked Unknown are manual checks GOP cannot read from this OS.".into(),
            "The device fingerprint is a short hash of specs + check time, not a hardware attestation."
                .into(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1024), "1.0 KB");
        assert_eq!(human_bytes(5 * 1024 * 1024 * 1024), "5.0 GB");
    }

    #[test]
    fn parses_multitouch_abs_bits() {
        let bits = (1u64 << 0x2f) | (1u64 << 0x35) | (1u64 << 0x36);
        let block = format!("N: Name=\"Test Touchpad\"\nB: ABS={bits:x}\n");
        let parsed = parse_abs_bitmap(&block).unwrap();
        assert_eq!(parsed & bits, bits);
        assert_eq!(parse_abs_bitmap("B: ABS=zz"), None);
        let readiness = detect_input_readiness();
        if readiness.touchpad_detected {
            assert!(!readiness.touchpad_names.is_empty());
        }
        assert!(!readiness.note.is_empty());
    }

    #[test]
    fn checkup_returns_core_items_and_valid_score() {
        let report = laptop_checkup();
        assert!(report.items.len() >= 6);
        assert!(report.score <= 100);
        assert!(!report.verdict.is_empty());
        assert!(!report.headline.is_empty());
        assert!(!report.device_name.is_empty());
        assert_eq!(report.fingerprint.len(), 16);
        assert_eq!(report.fingerprint_created_at_ms, report.generated_at_ms);
        assert!(!report.ownership.is_empty());
        assert!(!report.consistency.is_empty());
        for id in [
            "storage",
            "memory",
            "temperature",
            "battery",
            "security",
            "drivers",
            "firmware",
        ] {
            assert!(
                report.items.iter().any(|item| item.id == id),
                "missing checkup item {id}"
            );
        }
        for item in &report.items {
            assert!(!item.label.is_empty());
            assert!(!item.value.is_empty());
            assert!(!item.detail.is_empty());
        }
    }
}
