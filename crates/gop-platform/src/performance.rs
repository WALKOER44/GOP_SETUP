use std::collections::BTreeMap;

use gop_common::ComponentStatus;
use serde::{Deserialize, Serialize};

/// Cumulative CPU time counters from `/proc/stat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTimes {
    pub total: u64,
    pub idle: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CpuPerformance {
    pub usage_percent: f32,
    pub per_core_percent: Vec<f32>,
    pub current_mhz: Option<f64>,
    pub max_mhz: Option<f64>,
    pub temperature_c: Option<f32>,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryPerformance {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub usage_percent: f32,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiskIoPerformance {
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetworkPerformance {
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemperatureReading {
    pub label: String,
    pub celsius: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FanReading {
    pub label: String,
    pub rpm: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensorReadings {
    pub temperatures: Vec<TemperatureReading>,
    pub fans: Vec<FanReading>,
    pub status: ComponentStatus,
    pub note: Option<String>,
}

/// A single live sample. Rate fields are computed from the delta since the
/// previous sample of the same collector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerformanceSnapshot {
    pub timestamp_ms: u64,
    pub cpu: CpuPerformance,
    pub memory: MemoryPerformance,
    pub disk_io: DiskIoPerformance,
    pub network: NetworkPerformance,
    pub sensors: SensorReadings,
}

/// Per-OS live performance source.
pub trait PerformanceCollector: Send {
    fn sample(&mut self) -> PerformanceSnapshot;
    fn reset(&mut self);
}

/// Parses CPU counters from `/proc/stat`, in order (`cpu`, `cpu0`, `cpu1`, …).
pub fn parse_cpu_times(stat: &str) -> Vec<CpuTimes> {
    let mut result = Vec::new();
    for line in stat.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.first().is_none_or(|f| !f.starts_with("cpu")) {
            continue;
        }
        // user nice system idle iowait irq softirq steal [guest guest_nice]
        let values: Vec<u64> = fields[1..].iter().filter_map(|v| v.parse().ok()).collect();
        if values.len() < 4 {
            continue;
        }
        let total: u64 = values.iter().take(8).sum();
        let idle = values[3] + values.get(4).copied().unwrap_or(0);
        result.push(CpuTimes { total, idle });
    }
    result
}

/// CPU usage percent between two cumulative reads. Returns 0 when no delta.
pub fn usage_percent(previous: CpuTimes, current: CpuTimes) -> f32 {
    let total_delta = current.total.saturating_sub(previous.total);
    if total_delta == 0 {
        return 0.0;
    }
    let idle_delta = current.idle.saturating_sub(previous.idle);
    let busy = total_delta.saturating_sub(idle_delta) as f64;
    ((busy / total_delta as f64) * 100.0).clamp(0.0, 100.0) as f32
}

/// Parses `/proc/meminfo` values (reported in kB).
pub fn parse_meminfo(content: &str) -> BTreeMap<String, u64> {
    let mut map = BTreeMap::new();
    for line in content.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let value = rest
            .split_whitespace()
            .next()
            .and_then(|raw| raw.parse::<u64>().ok());
        if let Some(value) = value {
            map.insert(key.trim().to_string(), value);
        }
    }
    map
}

/// Builds memory usage from `/proc/meminfo` (values in kB).
pub fn memory_from_meminfo(meminfo: &BTreeMap<String, u64>) -> MemoryPerformance {
    let kb = |key: &str| meminfo.get(key).copied().unwrap_or(0).saturating_mul(1024);
    let total = kb("MemTotal");
    let available = kb("MemAvailable");
    let used = total.saturating_sub(available);
    let swap_total = kb("SwapTotal");
    let swap_free = kb("SwapFree");
    let swap_used = swap_total.saturating_sub(swap_free);
    MemoryPerformance {
        total_bytes: total,
        used_bytes: used,
        available_bytes: available,
        usage_percent: if total > 0 {
            ((used as f64 / total as f64) * 100.0) as f32
        } else {
            0.0
        },
        swap_total_bytes: swap_total,
        swap_used_bytes: swap_used,
        status: if total > 0 {
            ComponentStatus::Ok
        } else {
            ComponentStatus::Unavailable
        },
    }
}

/// Totals (rx, tx) bytes from `/proc/net/dev`, excluding loopback.
pub fn parse_net_dev(content: &str) -> (u64, u64) {
    let mut rx_total = 0u64;
    let mut tx_total = 0u64;
    for line in content.lines().skip(2) {
        let Some((iface, rest)) = line.split_once(':') else {
            continue;
        };
        let iface = iface.trim();
        if iface == "lo" || iface.is_empty() {
            continue;
        }
        let fields: Vec<&str> = rest.split_whitespace().collect();
        if fields.len() < 9 {
            continue;
        }
        if let (Ok(rx), Ok(tx)) = (fields[0].parse::<u64>(), fields[8].parse::<u64>()) {
            rx_total = rx_total.saturating_add(rx);
            tx_total = tx_total.saturating_add(tx);
        }
    }
    (rx_total, tx_total)
}

/// Sector totals (read, write) in bytes for the allowed block device names.
pub fn parse_diskstats(content: &str, allowed: &[String]) -> (u64, u64) {
    let mut read_total = 0u64;
    let mut write_total = 0u64;
    for line in content.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }
        let name = fields[2];
        if !allowed.iter().any(|d| d == name) {
            continue;
        }
        let read_sectors = fields[5].parse::<u64>().unwrap_or(0);
        let write_sectors = fields[9].parse::<u64>().unwrap_or(0);
        read_total = read_total.saturating_add(read_sectors.saturating_mul(512));
        write_total = write_total.saturating_add(write_sectors.saturating_mul(512));
    }
    (read_total, write_total)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAT: &str = "cpu  100 0 50 850 0 0 0 0 0 0\ncpu0 60 0 30 410 0 0 0 0 0 0\ncpu1 40 0 20 440 0 0 0 0 0 0\nintr 123\nctxt 456\n";

    #[test]
    fn parses_cpu_times_in_order() {
        let times = parse_cpu_times(STAT);
        assert_eq!(times.len(), 3);
        assert_eq!(
            times[0],
            CpuTimes {
                total: 1000,
                idle: 850
            }
        );
        assert_eq!(
            times[1],
            CpuTimes {
                total: 500,
                idle: 410
            }
        );
        assert_eq!(
            times[2],
            CpuTimes {
                total: 500,
                idle: 440
            }
        );
    }

    #[test]
    fn computes_cpu_usage_from_delta() {
        let previous = CpuTimes {
            total: 1000,
            idle: 850,
        };
        let current = CpuTimes {
            total: 1200,
            idle: 900,
        };
        // 150 busy / 200 total = 75%
        assert!((usage_percent(previous, current) - 75.0).abs() < 0.01);
        assert_eq!(usage_percent(current, current), 0.0);
    }

    #[test]
    fn computes_memory_from_meminfo() {
        let meminfo = parse_meminfo(
            "MemTotal:       16000000 kB\nMemFree: 1000 kB\nMemAvailable:    8000000 kB\nSwapTotal: 2000000 kB\nSwapFree: 1500000 kB\n",
        );
        let memory = memory_from_meminfo(&meminfo);
        assert_eq!(memory.total_bytes, 16_000_000 * 1024);
        assert_eq!(memory.used_bytes, 8_000_000 * 1024);
        assert_eq!(memory.available_bytes, 8_000_000 * 1024);
        assert_eq!(memory.swap_used_bytes, 500_000 * 1024);
        assert!((memory.usage_percent - 50.0).abs() < 0.01);
        assert_eq!(memory.status, ComponentStatus::Ok);
    }

    #[test]
    fn sums_network_bytes_except_loopback() {
        let content = "Inter-|   Receive                                                |  Transmit\n face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed\n    lo: 999999 1 0 0 0 0 0 0 999999 1 0 0 0 0 0 0\n wlan0: 1000 1 0 0 0 0 0 0 2000 1 0 0 0 0 0 0\n  eth0: 300 1 0 0 0 0 0 0 400 1 0 0 0 0 0 0\n";
        assert_eq!(parse_net_dev(content), (1300, 2400));
    }

    #[test]
    fn sums_disk_sectors_for_allowed_devices() {
        let content = "   8       0 sda 10 0 20 0 5 0 40 0 0 0 0\n   8       1 sda1 1 0 2 0 0 0 0 0 0 0 0\n 259       0 nvme0n1 1 0 100 0 2 0 200 0 0 0 0\n   7       0 loop0 1 0 999 0 0 0 0 0 0 0 0\n";
        let allowed = vec!["sda".to_string(), "nvme0n1".to_string()];
        // (20 + 100) sectors * 512, (40 + 200) sectors * 512
        assert_eq!(parse_diskstats(content, &allowed), (120 * 512, 240 * 512));
    }

    #[test]
    fn serializes_performance_snapshot() {
        let snapshot = PerformanceSnapshot {
            timestamp_ms: 1,
            cpu: CpuPerformance {
                usage_percent: 12.5,
                per_core_percent: vec![10.0, 15.0],
                current_mhz: Some(1800.0),
                max_mhz: Some(4900.0),
                temperature_c: Some(55.0),
                status: ComponentStatus::Ok,
            },
            memory: MemoryPerformance {
                total_bytes: 1,
                used_bytes: 1,
                available_bytes: 0,
                usage_percent: 100.0,
                swap_total_bytes: 0,
                swap_used_bytes: 0,
                status: ComponentStatus::Ok,
            },
            disk_io: DiskIoPerformance {
                read_bytes_per_sec: 0.0,
                write_bytes_per_sec: 0.0,
                status: ComponentStatus::Ok,
            },
            network: NetworkPerformance {
                rx_bytes_per_sec: 0.0,
                tx_bytes_per_sec: 0.0,
                total_rx_bytes: 0,
                total_tx_bytes: 0,
                status: ComponentStatus::Ok,
            },
            sensors: SensorReadings {
                temperatures: vec![],
                fans: vec![],
                status: ComponentStatus::Unavailable,
                note: None,
            },
        };
        let json = serde_json::to_string(&snapshot).expect("snapshot serializes");
        let parsed: PerformanceSnapshot = serde_json::from_str(&json).expect("snapshot parses");
        assert_eq!(parsed, snapshot);
    }
}
