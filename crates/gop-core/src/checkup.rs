//! One-click, read-only laptop checkup.
//!
//! Aggregates the existing hardware, security, driver, and performance
//! collectors into a small set of plain-language checklist items with a score
//! and advice. Nothing is modified, deleted, or installed.

use std::time::{SystemTime, UNIX_EPOCH};

use gop_common::ComponentStatus;
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckupReport {
    pub generated_at_ms: u64,
    pub score: u8,
    pub status: ComponentStatus,
    pub verdict: String,
    pub headline: String,
    pub device_name: String,
    pub items: Vec<CheckupItem>,
    pub notes: Vec<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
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

/// Runs a read-only laptop checkup across storage, memory, thermals, battery,
/// security checks, driver coverage, and firmware identity.
pub fn laptop_checkup() -> CheckupReport {
    let generated_at_ms = now_ms();
    let hardware = hardware_snapshot();
    let audit = run_security_audit();
    let drivers = scan_drivers();
    let perf = new_performance_collector().sample();
    let mut items = Vec::new();

    // Storage: worst used ratio across mounted filesystems.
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

    // Memory pressure.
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

    // CPU temperature.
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

    // Battery health.
    if !hardware.battery.present {
        items.push(CheckupItem {
            id: "battery".into(),
            label: "Battery".into(),
            status: ComponentStatus::Missing,
            value: "Not detected".into(),
            detail: hardware.battery.note.clone().unwrap_or_else(|| {
                "No battery was detected; this is expected on a desktop.".into()
            }),
            advice: None,
            action_view: None,
            action_label: None,
        });
    } else if let Some(health) = hardware.battery.health_percent {
        let cycles = hardware
            .battery
            .cycle_count
            .map(|count| format!(" · {count} charge cycles"))
            .unwrap_or_default();
        let charge = hardware
            .battery
            .capacity_percent
            .map(|capacity| format!(" · {capacity:.0}% charge"))
            .unwrap_or_default();
        let detail =
            format!("Full charge capacity is {health:.1}% of design capacity{cycles}{charge}.");
        if health < 80.0 {
            items.push(AttentionItemBuilder::battery("Battery", detail, health));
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

    let issues = items
        .iter()
        .filter(|item| item.status == ComponentStatus::Attention)
        .count();
    let score = (100_i32 - (issues as i32 * 12)).clamp(0, 100) as u8;
    let (status, verdict, headline) = if issues == 0 {
        (
            ComponentStatus::Ok,
            "Healthy",
            "No notable issues detected. This laptop looks good.".to_string(),
        )
    } else if score >= 76 {
        (
            ComponentStatus::Attention,
            "Needs attention",
            format!("{issues} item(s) need attention. Follow the recommendations below."),
        )
    } else {
        (
            ComponentStatus::Attention,
            "Action recommended",
            format!("{issues} item(s) need attention. Fixing them now is recommended."),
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
        notes: vec![
            "Read-only checkup: GOP did not change settings, delete files, or install anything."
                .into(),
            "Firmware updates from signed LVFS metadata are checked in Driver Manager.".into(),
            "Items marked Unavailable could not be read from this system's OS interfaces.".into(),
        ],
    }
}

struct AttentionItemBuilder;

impl AttentionItemBuilder {
    fn battery(label: &str, detail: String, health: f32) -> CheckupItem {
        attention_item(
            "battery",
            label,
            format!("{health:.1}% health"),
            detail,
            "Battery capacity has degraded. Expect shorter runtime and consider a replacement."
                .into(),
            "peripherals",
            "Open battery details",
        )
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
    fn checkup_returns_core_items_and_valid_score() {
        let report = laptop_checkup();
        assert!(report.items.len() >= 6);
        assert!(report.score <= 100);
        assert!(!report.verdict.is_empty());
        assert!(!report.headline.is_empty());
        assert!(!report.device_name.is_empty());
        for id in [
            "storage",
            "memory",
            "temperature",
            "battery",
            "security",
            "drivers",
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
