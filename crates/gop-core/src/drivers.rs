//! Device and kernel driver inventory from sysfs.
//!
//! GOP never invents driver recommendations. This module reports the devices
//! the OS exposes, whether a kernel driver is bound, and the module version
//! when the kernel exposes one. Online catalog matching is intentionally
//! reported as `Unavailable` until a signed catalog is configured.

use std::fs;
use std::path::Path;

use gop_common::ComponentStatus;
use gop_hardware::parse::{clean_lspci_name, parse_uevent};
use serde::{Deserialize, Serialize};

use crate::sysutil::run_limited;

const MAX_DEVICES: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriverDevice {
    pub id: String,
    pub bus: String,
    pub name: String,
    pub vendor: Option<String>,
    pub vendor_id: Option<String>,
    pub device_id: Option<String>,
    pub class: Option<String>,
    pub driver: Option<String>,
    pub module_version: Option<String>,
    pub status: ComponentStatus,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriverScan {
    pub devices: Vec<DriverDevice>,
    pub total: usize,
    pub missing_driver_count: usize,
    pub status: ComponentStatus,
    pub catalog_status: ComponentStatus,
    pub catalog_note: String,
}

fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn driver_version(module: &str) -> Option<String> {
    if !module
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    read_trim(format!("/sys/module/{module}/version"))
}

fn pci_class_label(code: &str) -> String {
    let prefix = code.get(..2).unwrap_or(code);
    let label = match prefix {
        "01" => "Mass storage controller",
        "02" => "Network controller",
        "03" => "Display controller",
        "04" => "Multimedia controller",
        "05" => "Memory controller",
        "06" => "PCI bridge",
        "07" => "Communication controller",
        "08" => "System peripheral",
        "09" => "Input device controller",
        "0a" => "Docking station",
        "0b" => "Processor",
        "0c" => "Serial bus controller",
        "0d" => "Wireless controller",
        "0e" => "Intelligent controller",
        "0f" => "Satellite controller",
        "10" => "Encryption controller",
        "11" => "Signal processing controller",
        "12" => "Processing accelerator",
        "13" => "Non-essential instrumentation",
        "40" => "Coprocessor",
        "ff" => "Unassigned class",
        _ => "PCI device",
    };
    if code.is_empty() {
        label.to_string()
    } else {
        format!("{label} (0x{code})")
    }
}

fn pci_name(bdf: &str) -> Option<String> {
    let output = run_limited("lspci", &["-s", bdf, "-nn"], 4)?;
    if !output.0 {
        return None;
    }
    output.1.lines().next().and_then(clean_lspci_name)
}

fn scan_pci() -> Vec<DriverDevice> {
    let mut devices = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") else {
        return devices;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    for id in names {
        let dir = Path::new("/sys/bus/pci/devices").join(&id);
        let events = fs::read_to_string(dir.join("uevent"))
            .map(|content| parse_uevent(&content))
            .unwrap_or_default();
        let pci_id = events.get("PCI_ID").cloned().unwrap_or_default();
        let (vendor_id, device_id) = match pci_id.split_once(':') {
            Some((vendor, device)) => (
                Some(vendor.to_ascii_lowercase()),
                Some(device.to_ascii_lowercase()),
            ),
            None => (None, None),
        };
        let class_code = events
            .get("PCI_CLASS")
            .map(|code| code.to_ascii_lowercase())
            .unwrap_or_default();
        let class = if class_code.is_empty() {
            None
        } else {
            Some(pci_class_label(&class_code))
        };
        let driver = events
            .get("DRIVER")
            .cloned()
            .or_else(|| {
                fs::read_link(dir.join("driver")).ok().and_then(|path| {
                    path.file_name()
                        .map(|name| name.to_string_lossy().to_string())
                })
            })
            .filter(|name| !name.is_empty());
        let name = pci_name(&id).unwrap_or_else(|| {
            format!(
                "PCI device {}:{}",
                vendor_id.as_deref().unwrap_or("????"),
                device_id.as_deref().unwrap_or("????")
            )
        });
        let module_version = driver.as_deref().and_then(driver_version);
        let mut notes = Vec::new();
        if driver.is_none() {
            notes.push("No kernel driver is bound to this device.".to_string());
        }
        let status = if driver.is_some() {
            ComponentStatus::Ok
        } else {
            ComponentStatus::Attention
        };
        devices.push(DriverDevice {
            id: id.clone(),
            bus: "pci".to_string(),
            name,
            vendor: vendor_id.clone(),
            vendor_id,
            device_id,
            class,
            driver,
            module_version,
            status,
            notes,
        });
        if devices.len() >= MAX_DEVICES {
            break;
        }
    }
    devices
}

fn scan_usb() -> Vec<DriverDevice> {
    let mut devices = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/bus/usb/devices") else {
        return devices;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    for id in names {
        let dir = Path::new("/sys/bus/usb/devices").join(&id);
        let Some(vendor_id) = read_trim(dir.join("idVendor")) else {
            continue;
        };
        let Some(device_id) = read_trim(dir.join("idProduct")) else {
            continue;
        };
        let product = read_trim(dir.join("product"));
        let manufacturer = read_trim(dir.join("manufacturer"));
        let driver = fs::read_link(dir.join("driver")).ok().and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_string())
        });
        let class = read_trim(dir.join("bDeviceClass")).map(|code| format!("USB class {code}"));
        let module_version = driver.as_deref().and_then(driver_version);
        let mut notes = Vec::new();
        if driver.is_none() {
            notes.push("No kernel driver is bound to this USB interface.".to_string());
        }
        let name = product.unwrap_or_else(|| format!("USB device {vendor_id}:{device_id}"));
        let status = if driver.is_some() {
            ComponentStatus::Ok
        } else {
            ComponentStatus::Attention
        };
        devices.push(DriverDevice {
            id: id.clone(),
            bus: "usb".to_string(),
            name,
            vendor: manufacturer,
            vendor_id: Some(vendor_id.to_ascii_lowercase()),
            device_id: Some(device_id.to_ascii_lowercase()),
            class,
            driver,
            module_version,
            status,
            notes,
        });
        if devices.len() >= MAX_DEVICES {
            break;
        }
    }
    devices
}

/// Inventories PCI and USB devices and their bound kernel drivers.
pub fn scan_drivers() -> DriverScan {
    let mut devices = scan_pci();
    devices.extend(scan_usb());
    let total = devices.len();
    let missing_driver_count = devices
        .iter()
        .filter(|device| device.driver.is_none())
        .count();
    let status = if total == 0 {
        ComponentStatus::Unavailable
    } else if missing_driver_count > 0 {
        ComponentStatus::Attention
    } else {
        ComponentStatus::Ok
    };
    DriverScan {
        devices,
        total,
        missing_driver_count,
        status,
        catalog_status: ComponentStatus::Unavailable,
        catalog_note: "No online driver catalog or signing key is configured in this build. \
            Installed driver state is read from sysfs; GOP does not invent driver recommendations."
            .to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_pci_classes() {
        assert_eq!(pci_class_label("030000"), "Display controller (0x030000)");
        assert_eq!(pci_class_label(""), "PCI device");
    }

    #[test]
    fn scan_reports_honest_catalog_status() {
        let scan = scan_drivers();
        assert_eq!(scan.catalog_status, ComponentStatus::Unavailable);
        assert_eq!(scan.total, scan.devices.len());
        assert_eq!(
            scan.missing_driver_count,
            scan.devices.iter().filter(|d| d.driver.is_none()).count()
        );
    }
}
