use gop_common::ComponentStatus;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CacheInfo {
    pub level: u8,
    pub kind: String,
    pub size_bytes: u64,
    pub shared_with: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CpuInfo {
    pub model: Option<String>,
    pub vendor: Option<String>,
    pub architecture: String,
    pub physical_cores: Option<u32>,
    pub logical_threads: u32,
    pub base_clock_mhz: Option<f64>,
    pub current_clock_mhz: Option<f64>,
    pub max_clock_mhz: Option<f64>,
    pub caches: Vec<CacheInfo>,
    pub flags: Vec<String>,
    pub status: ComponentStatus,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuType {
    Integrated,
    Dedicated,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub id: String,
    pub name: String,
    pub vendor: Option<String>,
    pub vendor_id: Option<String>,
    pub device_id: Option<String>,
    pub subsystem_id: Option<String>,
    pub driver: Option<String>,
    pub driver_version: Option<String>,
    pub gpu_type: GpuType,
    pub vram_bytes: Option<u64>,
    pub temperature_c: Option<f32>,
    pub status: ComponentStatus,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryModule {
    pub locator: String,
    pub size_bytes: Option<u64>,
    pub kind: Option<String>,
    pub speed_mt_s: Option<u32>,
    pub manufacturer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_free_bytes: u64,
    pub modules: Vec<MemoryModule>,
    pub modules_status: ComponentStatus,
    pub modules_note: Option<String>,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartitionInfo {
    pub name: String,
    pub mount_point: Option<String>,
    pub filesystem: Option<String>,
    pub size_bytes: Option<u64>,
    pub used_bytes: Option<u64>,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriveInfo {
    pub id: String,
    pub model: Option<String>,
    pub vendor: Option<String>,
    pub size_bytes: u64,
    pub interface: String,
    pub rotational: Option<bool>,
    pub removable: bool,
    pub partitions: Vec<PartitionInfo>,
    pub temperature_c: Option<f32>,
    pub smart_status: ComponentStatus,
    pub smart_note: Option<String>,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetworkAdapter {
    pub name: String,
    pub kind: String,
    pub mac: Option<String>,
    pub ipv4: Vec<String>,
    pub ipv6: Vec<String>,
    pub operstate: String,
    pub speed_mbps: Option<u32>,
    pub mtu: Option<u32>,
    pub driver: Option<String>,
    pub vendor_id: Option<String>,
    pub device_id: Option<String>,
    pub signal_dbm: Option<i32>,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub adapters: Vec<NetworkAdapter>,
    pub gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub status: ComponentStatus,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotherboardInfo {
    pub system_vendor: Option<String>,
    pub product_name: Option<String>,
    pub product_version: Option<String>,
    pub board_vendor: Option<String>,
    pub board_name: Option<String>,
    pub board_version: Option<String>,
    pub bios_vendor: Option<String>,
    pub bios_version: Option<String>,
    pub bios_date: Option<String>,
    pub chassis_type: Option<String>,
    pub status: ComponentStatus,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub present: bool,
    pub status: ComponentStatus,
    pub capacity_percent: Option<f32>,
    pub state: Option<String>,
    pub cycle_count: Option<u32>,
    pub energy_full_wh: Option<f64>,
    pub energy_full_design_wh: Option<f64>,
    pub health_percent: Option<f32>,
    pub power_now_w: Option<f64>,
    pub voltage_v: Option<f64>,
    pub manufacturer: Option<String>,
    pub model_name: Option<String>,
    pub technology: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayInfo {
    pub connector: String,
    pub connected: bool,
    pub enabled: Option<bool>,
    pub modes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsbDevice {
    pub id: String,
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub vendor_id: String,
    pub product_id: String,
    pub speed_mbps: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardwareSnapshot {
    pub generated_at_ms: u64,
    pub cpu: CpuInfo,
    pub gpus: Vec<GpuInfo>,
    pub memory: MemoryInfo,
    pub storage: Vec<DriveInfo>,
    pub network: NetworkInfo,
    pub motherboard: MotherboardInfo,
    pub battery: BatteryInfo,
    pub displays: Vec<DisplayInfo>,
    pub cameras: Vec<String>,
    pub audio: Vec<String>,
    pub usb: Vec<UsbDevice>,
    pub bluetooth: Vec<String>,
    pub notes: Vec<String>,
}
