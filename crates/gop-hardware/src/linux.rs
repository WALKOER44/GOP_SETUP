use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::CStr;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gop_common::ComponentStatus;

use crate::parse::{
    clean_lspci_name, memory_totals, parse_asound_cards, parse_base_clock_mhz, parse_colon_fields,
    parse_default_gateway, parse_dns_servers, parse_mounts, parse_size_bytes, parse_uevent,
    parse_wireless_levels,
};
use crate::types::*;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn read_u64(path: impl AsRef<Path>) -> Option<u64> {
    read_trim(path)?.parse::<u64>().ok()
}

fn euid() -> Option<u32> {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|content| {
            content
                .lines()
                .find(|line| line.starts_with("Uid:"))
                .and_then(|line| line.split_whitespace().nth(2))
                .and_then(|value| value.parse::<u32>().ok())
        })
}

fn vendor_name(vendor_id: &str) -> Option<&'static str> {
    match vendor_id.to_ascii_lowercase().as_str() {
        "8086" => Some("Intel"),
        "10de" => Some("NVIDIA"),
        "1002" | "1022" => Some("AMD"),
        "1a03" => Some("ASPEED"),
        "102b" => Some("Matrox"),
        "1234" => Some("QEMU"),
        "15ad" => Some("VMware"),
        "80ee" => Some("VirtualBox"),
        "1414" => Some("Microsoft"),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// CPU
// ---------------------------------------------------------------------------

fn collect_cpu() -> CpuInfo {
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let first_block = cpuinfo.split("\n\n").next().unwrap_or(&cpuinfo).to_string();
    let fields = parse_colon_fields(&first_block);

    let model = fields.get("model name").cloned();
    let vendor = fields.get("vendor_id").cloned();
    let logical_threads = cpuinfo
        .lines()
        .filter(|line| line.starts_with("processor"))
        .count() as u32;

    let mut mhz_values = Vec::new();
    for line in cpuinfo.lines() {
        if let Some((key, value)) = line.split_once(':') {
            if key.trim() == "cpu MHz" {
                if let Ok(value) = value.trim().parse::<f64>() {
                    mhz_values.push(value);
                }
            }
        }
    }
    let current_clock_mhz = if mhz_values.is_empty() {
        None
    } else {
        Some(mhz_values.iter().sum::<f64>() / mhz_values.len() as f64)
    };

    let mut flags: Vec<String> = fields
        .get("flags")
        .map(|raw| raw.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default();
    flags.sort();
    flags.dedup();

    let physical_cores = {
        let mut packages = BTreeSet::new();
        if let Ok(entries) = fs::read_dir("/sys/devices/system/cpu") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.starts_with("cpu") || !name[3..].chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                let base = entry.path().join("topology");
                let package = read_trim(base.join("physical_package_id")).unwrap_or_default();
                let core = read_trim(base.join("core_id")).unwrap_or_default();
                if !core.is_empty() {
                    packages.insert((package, core));
                }
            }
        }
        if packages.is_empty() {
            None
        } else {
            Some(packages.len() as u32)
        }
    };

    let max_clock_mhz = read_u64("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
        .map(|khz| khz as f64 / 1000.0);
    let base_clock_mhz = model.as_deref().and_then(parse_base_clock_mhz);

    let mut caches = Vec::new();
    let cache_root = Path::new("/sys/devices/system/cpu/cpu0/cache");
    if let Ok(entries) = fs::read_dir(cache_root) {
        let mut indices: Vec<_> = entries.flatten().collect();
        indices.sort_by_key(|entry| entry.file_name());
        for entry in indices {
            let dir = entry.path();
            if !entry.file_name().to_string_lossy().starts_with("index") {
                continue;
            }
            let level = read_u64(dir.join("level")).unwrap_or(0) as u8;
            let kind = read_trim(dir.join("type")).unwrap_or_else(|| "Unknown".into());
            let size_bytes = read_trim(dir.join("size"))
                .and_then(|raw| parse_size_bytes(&raw))
                .unwrap_or(0);
            let shared_with = read_trim(dir.join("shared_cpu_list")).unwrap_or_default();
            if level > 0 && size_bytes > 0 {
                caches.push(CacheInfo {
                    level,
                    kind,
                    size_bytes,
                    shared_with,
                });
            }
        }
    }

    let mut notes = Vec::new();
    if model.is_none() {
        notes.push("CPU model string was not exposed by /proc/cpuinfo.".into());
    }
    if base_clock_mhz.is_none() {
        notes.push("Base clock was not present in the CPU model string.".into());
    }
    if max_clock_mhz.is_none() {
        notes.push("Maximum clock is not exposed via cpufreq on this system.".into());
    }

    let status = if model.is_some() || vendor.is_some() || logical_threads > 0 {
        ComponentStatus::Ok
    } else {
        ComponentStatus::Unavailable
    };

    CpuInfo {
        model,
        vendor,
        architecture: std::env::consts::ARCH.to_string(),
        physical_cores,
        logical_threads,
        base_clock_mhz,
        current_clock_mhz,
        max_clock_mhz,
        caches,
        flags,
        status,
        notes,
    }
}

// ---------------------------------------------------------------------------
// Memory
// ---------------------------------------------------------------------------

fn parse_meminfo_kb(content: &str) -> BTreeMap<String, u64> {
    let mut map = BTreeMap::new();
    for line in content.lines() {
        if let Some((key, rest)) = line.split_once(':') {
            if let Some(value) = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
            {
                map.insert(key.trim().to_string(), value);
            }
        }
    }
    map
}

fn collect_memory() -> MemoryInfo {
    let meminfo = fs::read_to_string("/proc/meminfo")
        .map(|content| parse_meminfo_kb(&content))
        .unwrap_or_default();
    let (total, used, available, swap_total, swap_free) = memory_totals(&meminfo);
    let is_root = euid() == Some(0);

    let (modules_status, modules_note) = if is_root {
        (
            ComponentStatus::Unavailable,
            Some(
                "SMBIOS memory-module inventory is not implemented in this build; slots are not guessed."
                    .to_string(),
            ),
        )
    } else {
        (
            ComponentStatus::PermissionRequired,
            Some(
                "Memory module type, speed, and slots require SMBIOS access via root (dmidecode). GOP does not elevate automatically."
                    .to_string(),
            ),
        )
    };

    MemoryInfo {
        total_bytes: total,
        used_bytes: used,
        available_bytes: available,
        swap_total_bytes: swap_total,
        swap_free_bytes: swap_free,
        modules: Vec::new(),
        modules_status,
        modules_note,
        status: if total > 0 {
            ComponentStatus::Ok
        } else {
            ComponentStatus::Unavailable
        },
    }
}

// ---------------------------------------------------------------------------
// GPU
// ---------------------------------------------------------------------------

fn lspci_name(bdf: &str) -> Option<String> {
    let output = std::process::Command::new("lspci")
        .args(["-s", bdf, "-nn"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().next()?;
    clean_lspci_name(line)
}

fn collect_gpus() -> Vec<GpuInfo> {
    let mut gpus = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/drm") else {
        return gpus;
    };
    let mut card_names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| {
            name.strip_prefix("card")
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
        })
        .collect();
    card_names.sort();

    for card in card_names {
        let device_dir = Path::new("/sys/class/drm").join(&card).join("device");
        let uevent = fs::read_to_string(device_dir.join("uevent")).unwrap_or_default();
        let events = parse_uevent(&uevent);
        let pci_class = events.get("PCI_CLASS").cloned().unwrap_or_default();
        let pci_id = events.get("PCI_ID").cloned().unwrap_or_default();
        let (vendor_id, device_id) = match pci_id.split_once(':') {
            Some((vendor, device)) => (
                Some(vendor.to_ascii_lowercase()),
                Some(device.to_ascii_lowercase()),
            ),
            None => (None, None),
        };
        let driver = events.get("DRIVER").cloned();
        let subsystem_id = events.get("PCI_SUBSYS_ID").cloned();

        let mut notes = Vec::new();
        let bdf = fs::canonicalize(&device_dir)
            .ok()
            .and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().to_string())
            })
            .unwrap_or_default();
        let name = if bdf.contains(':') {
            lspci_name(&bdf)
        } else {
            None
        };

        if !pci_class.starts_with("03") {
            // PCI_CLASS is authoritative when present; when missing, accept only
            // devices lspci identifies as a display controller.
            let looks_like_gpu = pci_class.is_empty()
                && name.as_deref().is_some_and(|n| {
                    n.contains("VGA")
                        || n.contains("3D controller")
                        || n.contains("Display controller")
                });
            if !looks_like_gpu {
                continue;
            }
        }

        let resolved_name = name.unwrap_or_else(|| {
            let vendor = vendor_id
                .as_deref()
                .and_then(vendor_name)
                .unwrap_or("Unknown vendor");
            notes.push("Device name could not be resolved from lspci; showing IDs instead.".into());
            format!(
                "{vendor} GPU ({}:{})",
                vendor_id.as_deref().unwrap_or("????"),
                device_id.as_deref().unwrap_or("????")
            )
        });

        let vram_bytes = read_u64(device_dir.join("mem_info_vram_total"));
        let gpu_type = match vendor_id.as_deref() {
            Some("8086") => GpuType::Integrated,
            Some("10de") => GpuType::Dedicated,
            Some("1002") => {
                if vram_bytes.is_some() {
                    GpuType::Dedicated
                } else {
                    GpuType::Integrated
                }
            }
            _ => GpuType::Unknown,
        };

        let mut temperature_c = None;
        if let Ok(hwmons) = fs::read_dir(device_dir.join("hwmon")) {
            for hwmon in hwmons.flatten() {
                if let Some(milli) = read_u64(hwmon.path().join("temp1_input")) {
                    temperature_c = Some(milli as f32 / 1000.0);
                    break;
                }
            }
        }

        let driver_version = driver
            .as_deref()
            .and_then(|module| read_trim(format!("/sys/module/{module}/version")));
        if driver.is_some() && driver_version.is_none() {
            notes.push("Driver version is not exposed by the in-kernel module.".into());
        }

        gpus.push(GpuInfo {
            id: card,
            name: resolved_name,
            vendor: vendor_id
                .as_deref()
                .and_then(vendor_name)
                .map(str::to_string),
            vendor_id,
            device_id,
            subsystem_id,
            driver,
            driver_version,
            gpu_type,
            vram_bytes,
            temperature_c,
            status: ComponentStatus::Ok,
            notes,
        });
    }

    gpus
}

// ---------------------------------------------------------------------------
// Storage
// ---------------------------------------------------------------------------

fn mount_used_bytes(mount_point: &str) -> Option<(u64, u64)> {
    let c_path = std::ffi::CString::new(mount_point).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return None;
    }
    let block = stat.f_frsize as u64;
    let total = (stat.f_blocks as u64).saturating_mul(block);
    let free = (stat.f_bfree as u64).saturating_mul(block);
    Some((total, total.saturating_sub(free)))
}

fn collect_storage() -> Vec<DriveInfo> {
    let mounts = fs::read_to_string("/proc/mounts")
        .map(|content| parse_mounts(&content))
        .unwrap_or_default();

    let mut drives = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return drives;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| {
            !["loop", "ram", "zram", "sr", "fd", "dm-", "md", "nbd"]
                .iter()
                .any(|prefix| name.starts_with(prefix))
        })
        .collect();
    names.sort();

    for disk in names {
        let sys = Path::new("/sys/block").join(&disk);
        let sectors = read_u64(sys.join("size")).unwrap_or(0);
        let size_bytes = sectors.saturating_mul(512);
        let model = read_trim(sys.join("device/model"));
        let vendor = read_trim(sys.join("device/vendor"));
        let rotational = read_u64(sys.join("queue/rotational")).map(|value| value == 1);
        let removable = read_trim(sys.join("removable")).is_some_and(|value| value == "1");
        let canonical = fs::canonicalize(sys.join("device"))
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default();

        let interface = if canonical.contains("/nvme/") {
            "NVMe"
        } else if canonical.contains("/usb") {
            "USB"
        } else if canonical.contains("/ata") {
            "SATA"
        } else if canonical.contains("/virtio") {
            "VirtIO"
        } else if canonical.contains("/mmc") {
            "SD/MMC"
        } else {
            "Block device"
        };

        let mut partitions = Vec::new();
        if let Ok(children) = fs::read_dir(&sys) {
            let mut child_paths: Vec<_> = children
                .flatten()
                .filter(|entry| entry.path().join("partition").exists())
                .collect();
            child_paths.sort_by_key(|entry| entry.file_name());
            for child in child_paths {
                let part_name = child.file_name().to_string_lossy().to_string();
                let part_size =
                    read_u64(child.path().join("size")).map(|value| value.saturating_mul(512));
                let device_path = format!("/dev/{part_name}");
                let mount = mounts.iter().find(|(device, _, _)| {
                    device == &device_path || device.ends_with(&format!("/{part_name}"))
                });
                let (mount_point, filesystem, used_bytes) = match mount {
                    Some((_, mount_point, filesystem)) => (
                        Some(mount_point.clone()),
                        Some(filesystem.clone()),
                        mount_used_bytes(mount_point).map(|(_, used)| used),
                    ),
                    None => (None, None, None),
                };
                partitions.push(PartitionInfo {
                    name: part_name,
                    mount_point,
                    filesystem,
                    size_bytes: part_size,
                    used_bytes,
                    status: if mount.is_some() {
                        ComponentStatus::Ok
                    } else {
                        ComponentStatus::Unavailable
                    },
                });
            }
        }

        // Whole-disk filesystems (e.g. /dev/sda formatted without partitions).
        let whole_mount = mounts.iter().find(|(device, _, _)| {
            device == &format!("/dev/{disk}") || device.ends_with(&format!("/{disk}"))
        });
        if let Some((_, mount_point, filesystem)) = whole_mount {
            let exists = partitions
                .iter()
                .any(|partition| partition.mount_point.as_deref() == Some(mount_point.as_str()));
            if !exists {
                partitions.push(PartitionInfo {
                    name: disk.clone(),
                    mount_point: Some(mount_point.clone()),
                    filesystem: Some(filesystem.clone()),
                    size_bytes: Some(size_bytes),
                    used_bytes: mount_used_bytes(mount_point).map(|(_, used)| used),
                    status: ComponentStatus::Ok,
                });
            }
        }

        drives.push(DriveInfo {
            id: disk,
            model,
            vendor,
            size_bytes,
            interface: interface.to_string(),
            rotational,
            removable,
            partitions,
            temperature_c: None,
            smart_status: ComponentStatus::PermissionRequired,
            smart_note: Some(
                "SMART health, power-on hours, and drive temperature need privileged smartctl; GOP does not request it automatically."
                    .to_string(),
            ),
            status: if size_bytes > 0 {
                ComponentStatus::Ok
            } else {
                ComponentStatus::Unavailable
            },
        });
    }

    drives
}

// ---------------------------------------------------------------------------
// Network
// ---------------------------------------------------------------------------

#[allow(clippy::type_complexity)]
fn interface_addresses() -> HashMap<String, (Vec<String>, Vec<String>)> {
    let mut map: HashMap<String, (Vec<String>, Vec<String>)> = HashMap::new();
    unsafe {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return map;
        }
        let mut current = head;
        while !current.is_null() {
            let ifa = &*current;
            if !ifa.ifa_name.is_null() && !ifa.ifa_addr.is_null() {
                let family = i32::from((*ifa.ifa_addr).sa_family);
                let addr_len = if family == libc::AF_INET {
                    std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t
                } else if family == libc::AF_INET6 {
                    std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t
                } else {
                    0
                };
                if addr_len > 0 {
                    let mut host = [0i8; libc::NI_MAXHOST as usize];
                    let rc = libc::getnameinfo(
                        ifa.ifa_addr,
                        addr_len,
                        host.as_mut_ptr(),
                        host.len() as libc::socklen_t,
                        std::ptr::null_mut(),
                        0,
                        libc::NI_NUMERICHOST,
                    );
                    if rc == 0 {
                        let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().to_string();
                        let address = CStr::from_ptr(host.as_ptr()).to_string_lossy().to_string();
                        if !address.is_empty() {
                            let entry = map.entry(name).or_default();
                            if family == libc::AF_INET {
                                entry.0.push(address);
                            } else {
                                entry.1.push(address);
                            }
                        }
                    }
                }
            }
            current = ifa.ifa_next;
        }
        libc::freeifaddrs(head);
    }
    map
}

fn collect_network() -> NetworkInfo {
    let wireless = fs::read_to_string("/proc/net/wireless")
        .map(|content| parse_wireless_levels(&content))
        .unwrap_or_default();
    let addresses = interface_addresses();

    let mut adapters = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/net") {
        let mut names: Vec<String> = entries
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        for name in names {
            let base = Path::new("/sys/class/net").join(&name);
            let is_wireless = base.join("wireless").exists() || base.join("phy80211").exists();
            let has_device = base.join("device").exists();
            let driver = fs::read_link(base.join("device/driver"))
                .ok()
                .and_then(|path| path.file_name().map(|n| n.to_string_lossy().to_string()));
            let uevent = fs::read_to_string(base.join("device/uevent")).unwrap_or_default();
            let events = parse_uevent(&uevent);
            let pci_id = events.get("PCI_ID").cloned().unwrap_or_default();
            let (vendor_id, device_id) = match pci_id.split_once(':') {
                Some((vendor, device)) => (
                    Some(vendor.to_ascii_lowercase()),
                    Some(device.to_ascii_lowercase()),
                ),
                None => (None, None),
            };

            let kind = if name == "lo" {
                "Loopback"
            } else if is_wireless || name.starts_with("wl") {
                "Wi-Fi"
            } else if name.starts_with("bnep") || name.starts_with("bt") {
                "Bluetooth"
            } else if !has_device
                || name.starts_with("docker")
                || name.starts_with("veth")
                || name.starts_with("br-")
                || name.starts_with("virbr")
                || name.starts_with("tun")
                || name.starts_with("wg")
            {
                "Virtual"
            } else {
                "Ethernet"
            };

            let mac = read_trim(base.join("address"));
            let operstate = read_trim(base.join("operstate")).unwrap_or_else(|| "unknown".into());
            let speed_mbps = read_u64(base.join("speed"))
                .filter(|speed| *speed > 0 && *speed < u32::MAX as u64)
                .map(|speed| speed as u32);
            let mtu = read_u64(base.join("mtu")).map(|value| value as u32);
            let (ipv4, ipv6) = addresses.get(&name).cloned().unwrap_or_default();
            let signal_dbm = wireless.get(&name).copied();

            adapters.push(NetworkAdapter {
                kind: kind.to_string(),
                name,
                mac,
                ipv4,
                ipv6,
                operstate: operstate.clone(),
                speed_mbps,
                mtu,
                driver,
                vendor_id,
                device_id,
                signal_dbm,
                status: if operstate == "up" || operstate == "unknown" {
                    ComponentStatus::Ok
                } else {
                    ComponentStatus::Attention
                },
            });
        }
    }

    let gateway = fs::read_to_string("/proc/net/route")
        .ok()
        .and_then(|content| parse_default_gateway(&content));
    let dns_servers = fs::read_to_string("/etc/resolv.conf")
        .map(|content| parse_dns_servers(&content))
        .unwrap_or_default();

    let status = if adapters.is_empty() {
        ComponentStatus::Unavailable
    } else {
        ComponentStatus::Ok
    };

    NetworkInfo {
        adapters,
        gateway,
        dns_servers,
        status,
        notes: vec![
            "MAC addresses, local IPs, and hostname are redacted in exported reports by default."
                .to_string(),
        ],
    }
}

// ---------------------------------------------------------------------------
// Motherboard
// ---------------------------------------------------------------------------

fn chassis_label(code: &str) -> String {
    let label = match code.trim() {
        "1" => "Other",
        "3" => "Desktop",
        "4" => "Low profile desktop",
        "5" => "Pizza box",
        "6" => "Mini tower",
        "7" => "Tower",
        "8" => "Portable",
        "9" => "Laptop",
        "10" => "Notebook",
        "11" => "Handheld",
        "12" => "Docking station",
        "13" => "All-in-one",
        "14" => "Subnotebook",
        "15" => "Space-saving",
        "16" => "Lunch box",
        "17" => "Main server chassis",
        "23" => "Rack mount chassis",
        "30" => "Tablet",
        "31" => "Convertible",
        "32" => "Detachable",
        _ => "Unknown",
    };
    format!("{label} ({code})")
}

fn collect_motherboard() -> MotherboardInfo {
    let dmi = |field: &str| read_trim(format!("/sys/class/dmi/id/{field}"));
    let info = MotherboardInfo {
        system_vendor: dmi("sys_vendor"),
        product_name: dmi("product_name"),
        product_version: dmi("product_version"),
        board_vendor: dmi("board_vendor"),
        board_name: dmi("board_name"),
        board_version: dmi("board_version"),
        bios_vendor: dmi("bios_vendor"),
        bios_version: dmi("bios_version"),
        bios_date: dmi("bios_date"),
        chassis_type: dmi("chassis_type").map(|code| chassis_label(&code)),
        status: ComponentStatus::Unavailable,
        notes: vec!["Serial numbers are neither collected nor displayed.".to_string()],
    };
    let available = info.system_vendor.is_some()
        || info.product_name.is_some()
        || info.board_name.is_some()
        || info.bios_version.is_some();
    let status = if available {
        ComponentStatus::Ok
    } else {
        ComponentStatus::Unavailable
    };
    MotherboardInfo { status, ..info }
}

// ---------------------------------------------------------------------------
// Battery
// ---------------------------------------------------------------------------

fn collect_battery() -> BatteryInfo {
    let empty = BatteryInfo {
        present: false,
        status: ComponentStatus::Missing,
        capacity_percent: None,
        state: None,
        cycle_count: None,
        energy_full_wh: None,
        energy_full_design_wh: None,
        health_percent: None,
        power_now_w: None,
        voltage_v: None,
        manufacturer: None,
        model_name: None,
        technology: None,
        note: Some("No battery detected (desktop or battery data unavailable).".into()),
    };

    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return empty;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();

    for name in names {
        let base = Path::new("/sys/class/power_supply").join(&name);
        if read_trim(base.join("type")).as_deref() != Some("Battery") {
            continue;
        }
        let voltage_v = read_u64(base.join("voltage_now")).map(|v| v as f64 / 1_000_000.0);
        let energy_full_wh = read_u64(base.join("energy_full"))
            .map(|v| v as f64 / 1_000_000.0)
            .or_else(|| {
                let charge = read_u64(base.join("charge_full"))? as f64 / 1_000_000.0;
                let voltage = read_u64(base.join("voltage_now"))? as f64 / 1_000_000.0;
                Some(charge * voltage)
            });
        let design_wh = read_u64(base.join("energy_full_design"))
            .map(|v| v as f64 / 1_000_000.0)
            .or_else(|| {
                let charge = read_u64(base.join("charge_full_design"))? as f64 / 1_000_000.0;
                let voltage = read_u64(base.join("voltage_now"))? as f64 / 1_000_000.0;
                Some(charge * voltage)
            });
        let health_percent = match (energy_full_wh, design_wh) {
            (Some(full), Some(design)) if design > 0.0 => Some((full / design * 100.0) as f32),
            _ => None,
        };
        return BatteryInfo {
            present: true,
            status: ComponentStatus::Ok,
            capacity_percent: read_u64(base.join("capacity")).map(|v| v as f32),
            state: read_trim(base.join("status")),
            cycle_count: read_u64(base.join("cycle_count")).map(|v| v as u32),
            energy_full_wh,
            energy_full_design_wh: design_wh,
            health_percent,
            power_now_w: read_u64(base.join("power_now")).map(|v| v as f64 / 1_000_000.0),
            voltage_v,
            manufacturer: read_trim(base.join("manufacturer")),
            model_name: read_trim(base.join("model_name")),
            technology: read_trim(base.join("technology")),
            note: None,
        };
    }

    empty
}

// ---------------------------------------------------------------------------
// Displays, USB, audio, cameras, bluetooth
// ---------------------------------------------------------------------------

fn collect_displays() -> Vec<DisplayInfo> {
    let mut displays = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/drm") else {
        return displays;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(rest) = name.strip_prefix("card") else {
            continue;
        };
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            continue;
        }
        let connector = rest[digits.len()..].trim_start_matches('-').to_string();
        if connector.is_empty() {
            continue;
        }
        let dir = entry.path();
        let Some(status_raw) = read_trim(dir.join("status")) else {
            continue;
        };
        let connected = status_raw == "connected";
        let enabled = read_trim(dir.join("enabled")).map(|value| value == "enabled");
        let mut modes: Vec<String> = fs::read_to_string(dir.join("modes"))
            .map(|content| {
                content
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        modes.truncate(8);
        displays.push(DisplayInfo {
            connector,
            connected,
            enabled,
            modes,
        });
    }
    displays.sort_by(|a, b| a.connector.cmp(&b.connector));
    displays
}

fn collect_usb() -> Vec<UsbDevice> {
    let mut devices = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/bus/usb/devices") else {
        return devices;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let Some(vendor_id) = read_trim(dir.join("idVendor")) else {
            continue;
        };
        let Some(product_id) = read_trim(dir.join("idProduct")) else {
            continue;
        };
        devices.push(UsbDevice {
            id: entry.file_name().to_string_lossy().to_string(),
            name: read_trim(dir.join("product")),
            manufacturer: read_trim(dir.join("manufacturer")),
            vendor_id,
            product_id,
            speed_mbps: read_trim(dir.join("speed")).and_then(|value| value.parse::<f64>().ok()),
        });
    }
    devices.sort_by(|a, b| a.id.cmp(&b.id));
    devices.truncate(32);
    devices
}

fn collect_names(dir: &str, file: &str) -> Vec<String> {
    let mut names = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return names;
    };
    for entry in entries.flatten() {
        if let Some(value) = read_trim(entry.path().join(file)) {
            names.push(value);
        } else {
            names.push(entry.file_name().to_string_lossy().to_string());
        }
    }
    names.sort();
    names
}

// ---------------------------------------------------------------------------
// Public inventory
// ---------------------------------------------------------------------------

/// Collects the full hardware inventory from Linux sysfs/procfs.
pub fn inventory() -> HardwareSnapshot {
    let audio = fs::read_to_string("/proc/asound/cards")
        .map(|content| parse_asound_cards(&content))
        .unwrap_or_default();
    let bluetooth = collect_names("/sys/class/bluetooth", "name");

    HardwareSnapshot {
        generated_at_ms: now_ms(),
        cpu: collect_cpu(),
        gpus: collect_gpus(),
        memory: collect_memory(),
        storage: collect_storage(),
        network: collect_network(),
        motherboard: collect_motherboard(),
        battery: collect_battery(),
        displays: collect_displays(),
        cameras: collect_names("/sys/class/video4linux", "name"),
        audio,
        usb: collect_usb(),
        bluetooth,
        notes: vec![
            "Only data actually exposed by Linux sysfs/procfs is reported; missing fields stay empty instead of being estimated."
                .to_string(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_runs_on_linux_and_serializes() {
        let snapshot = inventory();
        assert!(snapshot.cpu.logical_threads >= 1);
        assert_eq!(snapshot.cpu.architecture, std::env::consts::ARCH);
        assert!(!snapshot.storage.is_empty());
        assert!(snapshot.memory.total_bytes > 0);
        let json = serde_json::to_string(&snapshot).expect("snapshot serializes");
        let parsed: HardwareSnapshot = serde_json::from_str(&json).expect("snapshot parses");
        assert_eq!(parsed.generated_at_ms, snapshot.generated_at_ms);
    }

    #[test]
    fn battery_is_honest_when_absent() {
        let battery = collect_battery();
        if battery.present {
            assert_eq!(battery.status, ComponentStatus::Ok);
        } else {
            assert_eq!(battery.status, ComponentStatus::Missing);
            assert!(battery.note.is_some());
        }
    }

    #[test]
    fn chassis_codes_map_to_labels() {
        assert_eq!(chassis_label("10"), "Notebook (10)");
        assert_eq!(chassis_label("999"), "Unknown (999)");
    }
}
