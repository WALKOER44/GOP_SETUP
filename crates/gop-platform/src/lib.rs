//! Platform layer for GOP: OS detection, permissions, and live performance
//! counters behind a per-OS adapter interface.

pub mod adapter;
pub mod os;
pub mod performance;

#[cfg(target_os = "linux")]
mod linux;

pub use adapter::{adapter, PlatformAdapter};
pub use os::{PermissionInfo, SystemInfo};
pub use performance::{
    CpuPerformance, DiskIoPerformance, FanReading, MemoryPerformance, NetworkPerformance,
    PerformanceCollector, PerformanceSnapshot, SensorReadings, TemperatureReading,
};
