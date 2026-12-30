use std::fs;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gop_common::ComponentStatus;

use crate::adapter::PlatformAdapter;
use crate::os::{parse_os_release, PermissionInfo, SystemInfo};
use crate::performance::{
    memory_from_meminfo, parse_cpu_times, parse_diskstats, parse_meminfo, parse_net_dev,
    usage_percent, CpuPerformance, CpuTimes, DiskIoPerformance, FanReading, MemoryPerformance,
    NetworkPerformance, PerformanceCollector, PerformanceSnapshot, SensorReadings,
    TemperatureReading,
};

pub struct LinuxAdapter;

pub static LINUX_ADAPTER: LinuxAdapter = LinuxAdapter;

impl PlatformAdapter for LinuxAdapter {
    fn id(&self) -> &'static str {
        "linux"
    }

    fn display_name(&self) -> &'static str {
        "Linux"
    }

    fn detect_system(&self) -> SystemInfo {
        detect_system()
    }

    fn performance_collector(&self) -> Box<dyn PerformanceCollector> {
        Box::new(LinuxPerfCollector::new())
    }
}

fn read_trim(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn detect_permission() -> PermissionInfo {
    let euid = fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|content| {
            content
                .lines()
                .find(|line| line.starts_with("Uid:"))
                .and_then(|line| line.split_whitespace().nth(2))
                .and_then(|value| value.parse::<u32>().ok())
        });

    match euid {
        Some(0) => PermissionInfo {
            is_root: true,
            status: ComponentStatus::Attention,
            summary: "Running with administrator privileges. Only features you explicitly approve should use elevation.".into(),
        },
        Some(_) => PermissionInfo {
            is_root: false,
            status: ComponentStatus::Ok,
            summary: "Running as a standard user; no administrator/root privilege is requested by default.".into(),
        },
        None => PermissionInfo {
            is_root: false,
            status: ComponentStatus::Unknown,
            summary: "Could not determine the effective user id from /proc/self/status.".into(),
        },
    }
}

fn detect_system() -> SystemInfo {
    let os_release = fs::read_to_string("/etc/os-release")
        .or_else(|_| fs::read_to_string("/usr/lib/os-release"));
    let fields = os_release
        .map(|content| parse_os_release(&content))
        .unwrap_or_default();
    let get = |key: &str| fields.get(key).cloned();

    let os_name = get("NAME").unwrap_or_else(|| "Linux".to_string());
    let os_pretty_name = get("PRETTY_NAME").unwrap_or_else(|| os_name.clone());
    let os_version = get("VERSION_ID")
        .or_else(|| get("VERSION"))
        .unwrap_or_else(|| "Unknown".to_string());
    let kernel_version =
        read_trim("/proc/sys/kernel/osrelease").unwrap_or_else(|| "Unknown".to_string());
    let hostname = read_trim("/proc/sys/kernel/hostname").unwrap_or_else(|| "Unknown".to_string());
    let uptime_seconds = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|content| {
            content
                .split_whitespace()
                .next()
                .and_then(|value| value.parse::<f64>().ok())
        })
        .map(|seconds| seconds.max(0.0) as u64);

    let os_like = get("ID_LIKE")
        .map(|value| value.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default();

    let mut notes =
        vec!["Hostname is read locally and redacted in exported reports by default.".to_string()];
    let status = if fields.is_empty() {
        notes.push("os-release was not readable; OS fields are marked Unknown.".to_string());
        ComponentStatus::Unavailable
    } else {
        ComponentStatus::Ok
    };

    SystemInfo {
        os_name,
        os_version,
        os_pretty_name,
        os_id: get("ID"),
        os_like,
        kernel_version,
        architecture: std::env::consts::ARCH.to_string(),
        hostname,
        uptime_seconds,
        permission: detect_permission(),
        status,
        notes,
    }
}

// ---------------------------------------------------------------------------
// Performance collector
// ---------------------------------------------------------------------------

struct LinuxPerfCollector {
    previous_cpu: Option<Vec<CpuTimes>>,
    previous_net: Option<(u64, u64)>,
    previous_disk: Option<(u64, u64)>,
    previous_instant: Option<Instant>,
    physical_block_devices: Vec<String>,
}

impl LinuxPerfCollector {
    fn new() -> Self {
        Self {
            previous_cpu: None,
            previous_net: None,
            previous_disk: None,
            previous_instant: None,
            physical_block_devices: physical_block_devices(),
        }
    }
}

fn physical_block_devices() -> Vec<String> {
    let mut devices = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return devices;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let excluded = ["loop", "ram", "zram", "sr", "fd", "dm-", "md", "nbd"];
        if excluded.iter().any(|prefix| name.starts_with(prefix)) {
            continue;
        }
        devices.push(name);
    }
    devices.sort();
    devices
}

fn read_cpu_mhz() -> Option<f64> {
    let content = fs::read_to_string("/proc/cpuinfo").ok()?;
    let mut values = Vec::new();
    for line in content.lines() {
        if let Some((key, value)) = line.split_once(':') {
            if key.trim() == "cpu MHz" {
                if let Ok(mhz) = value.trim().parse::<f64>() {
                    values.push(mhz);
                }
            }
        }
    }
    if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<f64>() / values.len() as f64)
    }
}

fn read_cpu_max_mhz() -> Option<f64> {
    let raw = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq").ok()?;
    raw.trim().parse::<f64>().ok().map(|khz| khz / 1000.0)
}

fn read_sensors() -> SensorReadings {
    let mut temperatures = Vec::new();
    let mut fans = Vec::new();

    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let chip = fs::read_to_string(dir.join("name"))
                .map(|value| value.trim().to_string())
                .unwrap_or_else(|_| entry.file_name().to_string_lossy().to_string());
            let Ok(files) = fs::read_dir(&dir) else {
                continue;
            };
            let mut file_names: Vec<String> = files
                .flatten()
                .map(|file| file.file_name().to_string_lossy().to_string())
                .collect();
            file_names.sort();

            for file_name in file_names {
                if let Some(stem) = file_name.strip_suffix("_input") {
                    if let Some(index) = stem.strip_prefix("temp") {
                        let Ok(raw) = fs::read_to_string(dir.join(&file_name)) else {
                            continue;
                        };
                        let Ok(milli) = raw.trim().parse::<f64>() else {
                            continue;
                        };
                        let celsius = milli / 1000.0;
                        if !(-40.0..=150.0).contains(&celsius) {
                            continue;
                        }
                        let label = fs::read_to_string(dir.join(format!("temp{index}_label")))
                            .map(|value| value.trim().to_string())
                            .ok()
                            .filter(|value| !value.is_empty())
                            .unwrap_or_else(|| format!("{chip} temp{index}"));
                        temperatures.push(TemperatureReading { label, celsius });
                    } else if let Some(index) = stem.strip_prefix("fan") {
                        let Ok(raw) = fs::read_to_string(dir.join(&file_name)) else {
                            continue;
                        };
                        let Ok(rpm) = raw.trim().parse::<u32>() else {
                            continue;
                        };
                        if rpm == 0 {
                            continue;
                        }
                        let label = fs::read_to_string(dir.join(format!("fan{index}_label")))
                            .map(|value| value.trim().to_string())
                            .ok()
                            .filter(|value| !value.is_empty())
                            .unwrap_or_else(|| format!("{chip} fan{index}"));
                        fans.push(FanReading { label, rpm });
                    }
                }
            }
        }
    }

    temperatures.truncate(24);
    fans.truncate(12);
    let available = !temperatures.is_empty() || !fans.is_empty();
    SensorReadings {
        temperatures,
        fans,
        status: if available {
            ComponentStatus::Ok
        } else {
            ComponentStatus::Unavailable
        },
        note: if available {
            None
        } else {
            Some("No readable hwmon temperature or fan sensors were found.".to_string())
        },
    }
}

fn cpu_temperature(sensors: &SensorReadings) -> Option<f32> {
    if let Some(package) = sensors
        .temperatures
        .iter()
        .find(|reading| reading.label.to_lowercase().contains("package id 0"))
    {
        return Some(package.celsius as f32);
    }
    sensors
        .temperatures
        .iter()
        .filter(|reading| !reading.label.to_lowercase().contains("nvme"))
        .map(|reading| reading.celsius as f32)
        .fold(None, |max, value| {
            Some(max.map_or(value, |m: f32| m.max(value)))
        })
}

fn read_rate(previous: &mut Option<(u64, u64)>, current: (u64, u64), elapsed: f64) -> (f64, f64) {
    let (read_rate, write_rate) = match previous {
        Some((prev_a, prev_b)) if elapsed > 0.0 => (
            current.0.saturating_sub(*prev_a) as f64 / elapsed,
            current.1.saturating_sub(*prev_b) as f64 / elapsed,
        ),
        _ => (0.0, 0.0),
    };
    *previous = Some(current);
    (read_rate, write_rate)
}

impl PerformanceCollector for LinuxPerfCollector {
    fn sample(&mut self) -> PerformanceSnapshot {
        let now = Instant::now();
        let elapsed = self
            .previous_instant
            .map(|previous| now.duration_since(previous).as_secs_f64())
            .unwrap_or(0.0);
        self.previous_instant = Some(now);

        // CPU
        let cpu_times = fs::read_to_string("/proc/stat")
            .map(|content| parse_cpu_times(&content))
            .unwrap_or_default();
        let mut cpu_usage = 0.0f32;
        let mut per_core = Vec::new();
        let cpu_status = if cpu_times.is_empty() {
            ComponentStatus::Unavailable
        } else {
            ComponentStatus::Ok
        };
        if let Some(previous) = &self.previous_cpu {
            if previous.len() == cpu_times.len() && !cpu_times.is_empty() {
                cpu_usage = usage_percent(previous[0], cpu_times[0]);
                per_core = cpu_times
                    .iter()
                    .skip(1)
                    .zip(previous.iter().skip(1))
                    .map(|(current, old)| usage_percent(*old, *current))
                    .collect();
            }
        }
        self.previous_cpu = Some(cpu_times);

        let sensors = read_sensors();
        let cpu = CpuPerformance {
            usage_percent: cpu_usage,
            per_core_percent: per_core,
            current_mhz: read_cpu_mhz(),
            max_mhz: read_cpu_max_mhz(),
            temperature_c: cpu_temperature(&sensors),
            status: cpu_status,
        };

        // Memory
        let memory = match fs::read_to_string("/proc/meminfo") {
            Ok(content) => memory_from_meminfo(&parse_meminfo(&content)),
            Err(_) => MemoryPerformance {
                total_bytes: 0,
                used_bytes: 0,
                available_bytes: 0,
                usage_percent: 0.0,
                swap_total_bytes: 0,
                swap_used_bytes: 0,
                status: ComponentStatus::Unavailable,
            },
        };

        // Disk I/O
        let disk_current = fs::read_to_string("/proc/diskstats")
            .map(|content| parse_diskstats(&content, &self.physical_block_devices))
            .ok();
        let disk_io = match disk_current {
            Some(current) => {
                let (read_rate, write_rate) = read_rate(&mut self.previous_disk, current, elapsed);
                DiskIoPerformance {
                    read_bytes_per_sec: read_rate,
                    write_bytes_per_sec: write_rate,
                    status: ComponentStatus::Ok,
                }
            }
            None => DiskIoPerformance {
                read_bytes_per_sec: 0.0,
                write_bytes_per_sec: 0.0,
                status: ComponentStatus::Unavailable,
            },
        };

        // Network
        let network = match fs::read_to_string("/proc/net/dev") {
            Ok(content) => {
                let totals = parse_net_dev(&content);
                let (rx_rate, tx_rate) = read_rate(&mut self.previous_net, totals, elapsed);
                NetworkPerformance {
                    rx_bytes_per_sec: rx_rate,
                    tx_bytes_per_sec: tx_rate,
                    total_rx_bytes: totals.0,
                    total_tx_bytes: totals.1,
                    status: ComponentStatus::Ok,
                }
            }
            Err(_) => NetworkPerformance {
                rx_bytes_per_sec: 0.0,
                tx_bytes_per_sec: 0.0,
                total_rx_bytes: 0,
                total_tx_bytes: 0,
                status: ComponentStatus::Unavailable,
            },
        };

        PerformanceSnapshot {
            timestamp_ms: now_ms(),
            cpu,
            memory,
            disk_io,
            network,
            sensors,
        }
    }

    fn reset(&mut self) {
        self.previous_cpu = None;
        self.previous_net = None;
        self.previous_disk = None;
        self.previous_instant = None;
    }
}

/// Returns true when the given path exists and is readable; used by tests and
/// future platform checks.
#[allow(dead_code)]
fn readable(path: &Path) -> bool {
    fs::File::open(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_linux_system_information() {
        let info = detect_system();
        assert!(!info.os_name.is_empty());
        assert!(!info.kernel_version.is_empty());
        assert!(!info.architecture.is_empty());
        assert!(!info.hostname.is_empty());
        assert!(["linux"].contains(&std::env::consts::OS));
    }

    #[test]
    fn collector_reports_plausible_memory() {
        let mut collector = LinuxPerfCollector::new();
        let first = collector.sample();
        assert!(first.memory.total_bytes > 0);
        assert_eq!(first.memory.status, ComponentStatus::Ok);
        assert!(first.memory.usage_percent <= 100.0);
        let _second = collector.sample();
    }
}
