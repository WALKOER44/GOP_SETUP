//! Core orchestration layer for GOP.
//!
//! Hardware inventory, platform detection, and live performance collection
//! live behind OS adapters. Storage, driver, security, and maintenance modules
//! orchestrate those primitives without ever fabricating missing data.

pub mod activation;
pub mod app_info;
pub mod checkup;
pub mod drivers;
pub mod firmware;
pub mod maintenance;
pub mod paths;
pub mod qc;
pub mod realtime;
pub mod security;
pub mod storage;
mod sysutil;

pub use app_info::{app_info, AppInfo, APP_NAME, APP_PHASE};
pub use paths::runtime_paths;

pub use gop_common::{ComponentStatus, GopError};
pub use gop_hardware::{inventory as hardware_snapshot, HardwareSnapshot};
pub use gop_platform::{
    adapter, PerformanceCollector, PerformanceSnapshot, PermissionInfo, PlatformAdapter, SystemInfo,
};

/// Detects the current operating system and privilege context.
pub fn system_info() -> SystemInfo {
    adapter().detect_system()
}

/// Creates a stateful performance collector for the current platform.
pub fn new_performance_collector() -> Box<dyn PerformanceCollector> {
    adapter().performance_collector()
}
