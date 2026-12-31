//! Fast real-time telemetry for live tests (thermal sampling, battery drain).
//!
//! Reads only the tiny files needed for battery + CPU/fan telemetry instead of
//! running the full storage/USB/PCI inventory on every tick.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gop_platform::PerformanceCollector;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuickBattery {
    pub present: bool,
    pub capacity_percent: Option<f32>,
    pub state: Option<String>,
    pub power_w: Option<f64>,
    pub voltage_v: Option<f64>,
    pub health_percent: Option<f32>,
    pub cycle_count: Option<u32>,
    pub energy_full_wh: Option<f64>,
}

impl QuickBattery {
    fn missing() -> Self {
        Self {
            present: false,
            capacity_percent: None,
            state: None,
            power_w: None,
            voltage_v: None,
            health_percent: None,
            cycle_count: None,
            energy_full_wh: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickFan {
    pub label: String,
    pub rpm: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuickTelemetry {
    pub timestamp_ms: u64,
    pub battery: QuickBattery,
    pub cpu_temperature_c: Option<f32>,
    pub cpu_usage_percent: f32,
    pub cpu_current_mhz: Option<f64>,
    pub cpu_max_mhz: Option<f64>,
    pub fans: Vec<QuickFan>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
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

/// Reads the first battery exposed in `/sys/class/power_supply` without
/// touching the rest of the hardware tree.
pub fn quick_battery() -> QuickBattery {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return QuickBattery::missing();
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
        let voltage_v = read_u64(base.join("voltage_now")).map(|value| value as f64 / 1_000_000.0);
        let energy_full_wh = read_u64(base.join("energy_full"))
            .map(|value| value as f64 / 1_000_000.0)
            .or_else(|| {
                let charge = read_u64(base.join("charge_full"))? as f64 / 1_000_000.0;
                let voltage = read_u64(base.join("voltage_now"))? as f64 / 1_000_000.0;
                Some(charge * voltage)
            });
        let design_wh = read_u64(base.join("energy_full_design"))
            .map(|value| value as f64 / 1_000_000.0)
            .or_else(|| {
                let charge = read_u64(base.join("charge_full_design"))? as f64 / 1_000_000.0;
                let voltage = read_u64(base.join("voltage_now"))? as f64 / 1_000_000.0;
                Some(charge * voltage)
            });
        let health_percent = match (energy_full_wh, design_wh) {
            (Some(full), Some(design)) if design > 0.0 => Some((full / design * 100.0) as f32),
            _ => None,
        };
        return QuickBattery {
            present: true,
            capacity_percent: read_u64(base.join("capacity")).map(|value| value as f32),
            state: read_trim(base.join("status")),
            power_w: read_u64(base.join("power_now")).map(|value| value as f64 / 1_000_000.0),
            voltage_v,
            health_percent,
            cycle_count: read_u64(base.join("cycle_count")).map(|value| value as u32),
            energy_full_wh,
        };
    }
    QuickBattery::missing()
}

/// Samples CPU usage/temperature/fans from the stateful collector plus the
/// lightweight battery read. Cheap enough for one-second live polling.
pub fn quick_telemetry(collector: &mut dyn PerformanceCollector) -> QuickTelemetry {
    let snapshot = collector.sample();
    QuickTelemetry {
        timestamp_ms: now_ms(),
        battery: quick_battery(),
        cpu_temperature_c: snapshot.cpu.temperature_c,
        cpu_usage_percent: snapshot.cpu.usage_percent,
        cpu_current_mhz: snapshot.cpu.current_mhz,
        cpu_max_mhz: snapshot.cpu.max_mhz,
        fans: snapshot
            .sensors
            .fans
            .iter()
            .map(|fan| QuickFan {
                label: fan.label.clone(),
                rpm: fan.rpm,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_telemetry_reports_valid_ranges() {
        let mut collector = crate::new_performance_collector();
        let sample = quick_telemetry(&mut *collector);
        assert!(sample.timestamp_ms > 0);
        assert!((0.0..=100.0).contains(&sample.cpu_usage_percent));
        if let Some(capacity) = sample.battery.capacity_percent {
            assert!((0.0..=100.0).contains(&capacity));
        }
        if let Some(health) = sample.battery.health_percent {
            assert!((0.0..=150.0).contains(&health));
        }
        if let (Some(current), Some(max)) = (sample.cpu_current_mhz, sample.cpu_max_mhz) {
            if max > 0.0 {
                assert!(current > 0.0);
            }
        }
    }

    #[test]
    fn quick_battery_never_fabricates_presence() {
        let battery = quick_battery();
        if !battery.present {
            assert!(battery.capacity_percent.is_none());
            assert!(battery.power_w.is_none());
        }
    }
}
