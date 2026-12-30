use crate::os::SystemInfo;
use crate::performance::PerformanceCollector;

#[cfg(not(target_os = "linux"))]
use crate::os::PermissionInfo;
#[cfg(not(target_os = "linux"))]
use crate::performance::PerformanceSnapshot;
#[cfg(not(target_os = "linux"))]
use crate::performance::{
    CpuPerformance, DiskIoPerformance, MemoryPerformance, NetworkPerformance, SensorReadings,
};
#[cfg(not(target_os = "linux"))]
use gop_common::ComponentStatus;

/// Per-OS adapter boundary (PRD §3). UI and core never call OS APIs directly.
pub trait PlatformAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn detect_system(&self) -> SystemInfo;
    fn performance_collector(&self) -> Box<dyn PerformanceCollector>;
}

#[cfg(target_os = "linux")]
pub fn adapter() -> &'static dyn PlatformAdapter {
    &crate::linux::LINUX_ADAPTER
}

#[cfg(not(target_os = "linux"))]
pub fn adapter() -> &'static dyn PlatformAdapter {
    &UNSUPPORTED_ADAPTER
}

/// Placeholder adapter for platforms that are not implemented yet. It reports
/// `Unsupported` instead of fabricating data.
#[cfg(not(target_os = "linux"))]
pub struct UnsupportedAdapter;

#[cfg(not(target_os = "linux"))]
pub static UNSUPPORTED_ADAPTER: UnsupportedAdapter = UnsupportedAdapter;

#[cfg(not(target_os = "linux"))]
impl PlatformAdapter for UnsupportedAdapter {
    fn id(&self) -> &'static str {
        "unsupported"
    }

    fn display_name(&self) -> &'static str {
        std::env::consts::OS
    }

    fn detect_system(&self) -> SystemInfo {
        SystemInfo {
            os_name: std::env::consts::OS.to_string(),
            os_version: "Unknown".to_string(),
            os_pretty_name: std::env::consts::OS.to_string(),
            os_id: None,
            os_like: Vec::new(),
            kernel_version: "Unknown".to_string(),
            architecture: std::env::consts::ARCH.to_string(),
            hostname: "Unknown".to_string(),
            uptime_seconds: None,
            permission: PermissionInfo {
                is_root: false,
                status: ComponentStatus::Unsupported,
                summary: "Permission probing is not implemented for this OS in this build.".into(),
            },
            status: ComponentStatus::Unsupported,
            notes: vec![
                "This build ships a Linux adapter first. Windows and macOS adapters are planned."
                    .to_string(),
            ],
        }
    }

    fn performance_collector(&self) -> Box<dyn PerformanceCollector> {
        Box::new(UnsupportedCollector)
    }
}

#[cfg(not(target_os = "linux"))]
struct UnsupportedCollector;

#[cfg(not(target_os = "linux"))]
impl PerformanceCollector for UnsupportedCollector {
    fn sample(&mut self) -> PerformanceSnapshot {
        PerformanceSnapshot {
            timestamp_ms: 0,
            cpu: CpuPerformance {
                usage_percent: 0.0,
                per_core_percent: Vec::new(),
                current_mhz: None,
                max_mhz: None,
                temperature_c: None,
                status: ComponentStatus::Unsupported,
            },
            memory: MemoryPerformance {
                total_bytes: 0,
                used_bytes: 0,
                available_bytes: 0,
                usage_percent: 0.0,
                swap_total_bytes: 0,
                swap_used_bytes: 0,
                status: ComponentStatus::Unsupported,
            },
            disk_io: DiskIoPerformance {
                read_bytes_per_sec: 0.0,
                write_bytes_per_sec: 0.0,
                status: ComponentStatus::Unsupported,
            },
            network: NetworkPerformance {
                rx_bytes_per_sec: 0.0,
                tx_bytes_per_sec: 0.0,
                total_rx_bytes: 0,
                total_tx_bytes: 0,
                status: ComponentStatus::Unsupported,
            },
            sensors: SensorReadings {
                temperatures: Vec::new(),
                fans: Vec::new(),
                status: ComponentStatus::Unsupported,
                note: Some("Sensor polling is not implemented for this OS in this build.".into()),
            },
        }
    }

    fn reset(&mut self) {}
}
