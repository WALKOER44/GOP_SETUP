//! Hardware inventory for GOP.
//!
//! Every collector reports what the OS actually exposes. Missing values stay
//! `None` and missing capabilities carry an explicit `ComponentStatus` and note
//! instead of guessed numbers.

pub mod parse;
pub mod types;

#[cfg(target_os = "linux")]
mod linux;

pub use types::*;

/// Returns the current hardware inventory.
///
/// Phase 3 ships the Linux adapter. Other platforms return an empty inventory
/// later when their adapters land; they must never fabricate data.
pub fn inventory() -> HardwareSnapshot {
    #[cfg(target_os = "linux")]
    {
        linux::inventory()
    }
    #[cfg(not(target_os = "linux"))]
    {
        gop_common::ComponentStatus::Unsupported;
        unavailable_snapshot()
    }
}

#[cfg(not(target_os = "linux"))]
fn unavailable_snapshot() -> HardwareSnapshot {
    use gop_common::ComponentStatus;
    use types::*;

    HardwareSnapshot {
        generated_at_ms: 0,
        cpu: CpuInfo {
            model: None,
            vendor: None,
            architecture: std::env::consts::ARCH.to_string(),
            physical_cores: None,
            logical_threads: 0,
            base_clock_mhz: None,
            current_clock_mhz: None,
            max_clock_mhz: None,
            caches: Vec::new(),
            flags: Vec::new(),
            status: ComponentStatus::Unsupported,
            notes: vec!["Hardware inventory for this OS is not implemented in this build.".into()],
        },
        gpus: Vec::new(),
        memory: MemoryInfo {
            total_bytes: 0,
            used_bytes: 0,
            available_bytes: 0,
            swap_total_bytes: 0,
            swap_free_bytes: 0,
            modules: Vec::new(),
            modules_status: ComponentStatus::Unsupported,
            modules_note: None,
            status: ComponentStatus::Unsupported,
        },
        storage: Vec::new(),
        network: NetworkInfo {
            adapters: Vec::new(),
            gateway: None,
            dns_servers: Vec::new(),
            status: ComponentStatus::Unsupported,
            notes: Vec::new(),
        },
        motherboard: MotherboardInfo {
            system_vendor: None,
            product_name: None,
            product_version: None,
            board_vendor: None,
            board_name: None,
            board_version: None,
            bios_vendor: None,
            bios_version: None,
            bios_date: None,
            chassis_type: None,
            status: ComponentStatus::Unsupported,
            notes: Vec::new(),
        },
        battery: BatteryInfo {
            present: false,
            status: ComponentStatus::Unsupported,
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
            note: None,
        },
        displays: Vec::new(),
        cameras: Vec::new(),
        audio: Vec::new(),
        usb: Vec::new(),
        bluetooth: Vec::new(),
        notes: Vec::new(),
    }
}
