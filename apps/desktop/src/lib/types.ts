/** JSON payloads returned by the GOP Rust core over Tauri IPC. */

export type ComponentStatus =
  | 'ok'
  | 'attention'
  | 'missing'
  | 'unknown'
  | 'unsupported'
  | 'permission_required'
  | 'unavailable'
  | 'error';

export interface AppInfo {
  name: string;
  version: string;
  phase: string;
}

export interface RuntimePaths {
  portable: boolean;
  data_dir: string;
  reports_dir: string;
  plugins_dir: string;
  cache_dir: string;
}

export interface PermissionInfo {
  is_root: boolean;
  status: ComponentStatus;
  summary: string;
}

export interface SystemInfo {
  os_name: string;
  os_version: string;
  os_pretty_name: string;
  os_id: string | null;
  os_like: string[];
  kernel_version: string;
  architecture: string;
  hostname: string;
  uptime_seconds: number | null;
  permission: PermissionInfo;
  status: ComponentStatus;
  notes: string[];
}

export interface CacheInfo {
  level: number;
  kind: string;
  size_bytes: number;
  shared_with: string;
}

export interface CpuInfo {
  model: string | null;
  vendor: string | null;
  architecture: string;
  physical_cores: number | null;
  logical_threads: number;
  base_clock_mhz: number | null;
  current_clock_mhz: number | null;
  max_clock_mhz: number | null;
  caches: CacheInfo[];
  flags: string[];
  status: ComponentStatus;
  notes: string[];
}

export type GpuType = 'integrated' | 'dedicated' | 'unknown';

export interface GpuInfo {
  id: string;
  name: string;
  vendor: string | null;
  vendor_id: string | null;
  device_id: string | null;
  subsystem_id: string | null;
  driver: string | null;
  driver_version: string | null;
  gpu_type: GpuType;
  vram_bytes: number | null;
  temperature_c: number | null;
  status: ComponentStatus;
  notes: string[];
}

export interface MemoryModule {
  locator: string;
  size_bytes: number | null;
  kind: string | null;
  speed_mt_s: number | null;
  manufacturer: string | null;
}

export interface MemoryInfo {
  total_bytes: number;
  used_bytes: number;
  available_bytes: number;
  swap_total_bytes: number;
  swap_free_bytes: number;
  modules: MemoryModule[];
  modules_status: ComponentStatus;
  modules_note: string | null;
  status: ComponentStatus;
}

export interface PartitionInfo {
  name: string;
  mount_point: string | null;
  filesystem: string | null;
  size_bytes: number | null;
  used_bytes: number | null;
  status: ComponentStatus;
}

export interface DriveInfo {
  id: string;
  model: string | null;
  vendor: string | null;
  size_bytes: number;
  interface: string;
  rotational: boolean | null;
  removable: boolean;
  partitions: PartitionInfo[];
  temperature_c: number | null;
  smart_status: ComponentStatus;
  smart_note: string | null;
  status: ComponentStatus;
}

export interface NetworkAdapter {
  name: string;
  kind: string;
  mac: string | null;
  ipv4: string[];
  ipv6: string[];
  operstate: string;
  speed_mbps: number | null;
  mtu: number | null;
  driver: string | null;
  vendor_id: string | null;
  device_id: string | null;
  signal_dbm: number | null;
  status: ComponentStatus;
}

export interface NetworkInfo {
  adapters: NetworkAdapter[];
  gateway: string | null;
  dns_servers: string[];
  status: ComponentStatus;
  notes: string[];
}

export interface MotherboardInfo {
  system_vendor: string | null;
  product_name: string | null;
  product_version: string | null;
  board_vendor: string | null;
  board_name: string | null;
  board_version: string | null;
  bios_vendor: string | null;
  bios_version: string | null;
  bios_date: string | null;
  chassis_type: string | null;
  status: ComponentStatus;
  notes: string[];
}

export interface BatteryInfo {
  present: boolean;
  status: ComponentStatus;
  capacity_percent: number | null;
  state: string | null;
  cycle_count: number | null;
  energy_full_wh: number | null;
  energy_full_design_wh: number | null;
  health_percent: number | null;
  power_now_w: number | null;
  voltage_v: number | null;
  manufacturer: string | null;
  model_name: string | null;
  technology: string | null;
  note: string | null;
}

export interface DisplayInfo {
  connector: string;
  connected: boolean;
  enabled: boolean | null;
  modes: string[];
}

export interface UsbDevice {
  id: string;
  name: string | null;
  manufacturer: string | null;
  vendor_id: string;
  product_id: string;
  speed_mbps: number | null;
}

export interface HardwareSnapshot {
  generated_at_ms: number;
  cpu: CpuInfo;
  gpus: GpuInfo[];
  memory: MemoryInfo;
  storage: DriveInfo[];
  network: NetworkInfo;
  motherboard: MotherboardInfo;
  battery: BatteryInfo;
  displays: DisplayInfo[];
  cameras: string[];
  audio: string[];
  usb: UsbDevice[];
  bluetooth: string[];
  notes: string[];
}

export interface CpuPerformance {
  usage_percent: number;
  per_core_percent: number[];
  current_mhz: number | null;
  max_mhz: number | null;
  temperature_c: number | null;
  status: ComponentStatus;
}

export interface MemoryPerformance {
  total_bytes: number;
  used_bytes: number;
  available_bytes: number;
  usage_percent: number;
  swap_total_bytes: number;
  swap_used_bytes: number;
  status: ComponentStatus;
}

export interface DiskIoPerformance {
  read_bytes_per_sec: number;
  write_bytes_per_sec: number;
  status: ComponentStatus;
}

export interface NetworkPerformance {
  rx_bytes_per_sec: number;
  tx_bytes_per_sec: number;
  total_rx_bytes: number;
  total_tx_bytes: number;
  status: ComponentStatus;
}

export interface TemperatureReading {
  label: string;
  celsius: number;
}

export interface FanReading {
  label: string;
  rpm: number;
}

export interface SensorReadings {
  temperatures: TemperatureReading[];
  fans: FanReading[];
  status: ComponentStatus;
  note: string | null;
}

export interface QuickBattery {
  present: boolean;
  capacity_percent: number | null;
  state: string | null;
  power_w: number | null;
  voltage_v: number | null;
  health_percent: number | null;
  cycle_count: number | null;
  energy_full_wh: number | null;
}

export interface QuickFan {
  label: string;
  rpm: number;
}

export interface QuickTelemetry {
  timestamp_ms: number;
  battery: QuickBattery;
  cpu_temperature_c: number | null;
  cpu_usage_percent: number;
  cpu_current_mhz: number | null;
  cpu_max_mhz: number | null;
  fans: QuickFan[];
}

export interface PerformanceSnapshot {
  timestamp_ms: number;
  cpu: CpuPerformance;
  memory: MemoryPerformance;
  disk_io: DiskIoPerformance;
  network: NetworkPerformance;
  sensors: SensorReadings;
}

// Storage

export interface FolderNode {
  name: string;
  path: string;
  size_bytes: number;
  file_count: number;
  children: FolderNode[];
}

export interface FileEntry {
  path: string;
  name: string;
  size_bytes: number;
  modified_ms: number | null;
  extension: string | null;
}

export interface StorageScan {
  root: string;
  total_bytes: number;
  file_count: number;
  dir_count: number;
  entries: FolderNode[];
  largest_files: FileEntry[];
  errors: string[];
  truncated: boolean;
  cancelled: boolean;
  duration_ms: number;
  status: ComponentStatus;
}

export interface DuplicateGroup {
  size_bytes: number;
  hash: string;
  files: FileEntry[];
}

export interface DuplicateReport {
  root: string;
  scanned_files: number;
  candidate_bytes: number;
  groups: DuplicateGroup[];
  reclaimable_bytes: number;
  duration_ms: number;
  status: ComponentStatus;
  note: string | null;
}

export interface CleanupCandidate {
  label: string;
  path: string;
  category: string;
  size_bytes: number;
  file_count: number;
  note: string | null;
}

export interface CleanupScan {
  candidates: CleanupCandidate[];
  total_bytes: number;
  status: ComponentStatus;
  notes: string[];
}

export interface CleanupResult {
  deleted_files: number;
  freed_bytes: number;
  errors: string[];
  dry_run: boolean;
}

// Drivers

export interface DriverDevice {
  id: string;
  bus: string;
  name: string;
  vendor: string | null;
  vendor_id: string | null;
  device_id: string | null;
  class: string | null;
  driver: string | null;
  module_version: string | null;
  status: ComponentStatus;
  notes: string[];
}

export interface DriverScan {
  devices: DriverDevice[];
  total: number;
  missing_driver_count: number;
  status: ComponentStatus;
  catalog_status: ComponentStatus;
  catalog_note: string;
}

// Security

export interface SecurityCheck {
  id: string;
  title: string;
  status: ComponentStatus;
  detail: string;
  recommendation: string | null;
}

export interface SecurityAudit {
  checks: SecurityCheck[];
  overall: ComponentStatus;
  generated_at_ms: number;
  note: string;
}

export interface FileAnalysis {
  path: string;
  exists: boolean;
  size_bytes: number | null;
  modified_ms: number | null;
  sha256: string | null;
  permissions: string | null;
  owner: string | null;
  package_owner: string | null;
  status: ComponentStatus;
  notes: string[];
}

export interface ReportResult {
  path: string;
  format: string;
  bytes: number;
  redacted: boolean;
  generated_at_ms: number;
}

// Maintenance

export interface AppEntry {
  name: string;
  version: string | null;
  source: string;
  summary: string | null;
  uninstall_command: string;
}

export interface AppList {
  apps: AppEntry[];
  sources: { name: string; available: boolean }[];
  status: ComponentStatus;
  note: string;
}

export interface NetToolResult {
  tool: string;
  target: string;
  success: boolean;
  output: string;
  status: ComponentStatus;
  note: string | null;
}

export interface Diagnosis {
  id: string;
  title: string;
  severity: 'info' | 'attention' | 'warning';
  confidence: 'high' | 'medium' | 'low';
  evidence: string[];
  suggestions: string[];
}

export interface DiagnosisReport {
  diagnoses: Diagnosis[];
  generated_at_ms: number;
  note: string;
}

export interface RescueStatus {
  boot_mode: string;
  failed_services: string[];
  recent_errors: string[];
  tools: { name: string; available: boolean; purpose: string }[];
  notes: string[];
}

export interface PluginEntry {
  id: string;
  name: string;
  version: string | null;
  permissions: string[];
  status: string;
  enabled: boolean;
  note: string | null;
}

export interface PluginList {
  plugins: PluginEntry[];
  plugins_dir: string;
  note: string;
}

export interface UpdateStatus {
  status: ComponentStatus;
  current_version: string;
  channel: string | null;
  detail: string;
  checked_online: boolean;
}

export interface ActivationMethod {
  id: string;
  label: string;
  target: string;
  switches: string;
  detail: string;
  powershell: string;
  requires_admin: boolean;
}

export interface LicenseInfo {
  product: string;
  name: string;
  description: string;
  license_status: number | null;
  state: string;
  activated: boolean;
  grace_minutes: number | null;
}

export interface ActivationStatus {
  platform: string;
  supported: boolean;
  status: ComponentStatus;
  summary: string;
  windows: LicenseInfo[];
  office: LicenseInfo[];
  windows_activated: boolean;
  office_activated: boolean;
  methods: ActivationMethod[];
  mas_command: string;
  notes: string[];
  checked_at_ms: number;
}

export interface ActivationRunResult {
  method: string;
  label: string;
  switches: string;
  launched: boolean;
  exit_code: number | null;
  output: string;
  duration_ms: number;
  summary: string;
  notes: string[];
}

// Laptop checkup

export interface CheckupItem {
  id: string;
  label: string;
  status: ComponentStatus;
  value: string;
  detail: string;
  advice: string | null;
  action_view: string | null;
  action_label: string | null;
}

export interface BatterySummary {
  present: boolean;
  health_percent: number | null;
  wear_percent: number | null;
  cycle_count: number | null;
  state: string | null;
  capacity_percent: number | null;
  power_w: number | null;
  voltage_v: number | null;
  runtime_estimate_minutes: number | null;
  manufacturer: string | null;
  model: string | null;
  technology: string | null;
  note: string | null;
}

export interface RamSummary {
  total_bytes: number;
  modules_detected: number;
  modules_status: ComponentStatus;
  modules_note: string | null;
  ecc_exposed: boolean | null;
  note: string;
}

export interface FanInfo {
  label: string;
  rpm: number;
}

export interface ConsistencyCheck {
  id: string;
  label: string;
  status: ComponentStatus;
  detail: string;
}

export interface OwnershipCheck {
  id: string;
  label: string;
  status: ComponentStatus;
  detail: string;
  advice: string | null;
}

export interface QcPhotoInput {
  label: string;
  data_url: string;
}

export interface QcReportInput {
  role: string;
  role_verdict: string;
  device_name: string;
  score: number;
  verdict: string;
  headline: string;
  fingerprint: string;
  generated_at_ms: number;
  generated_label: string;
  battery_line: string | null;
  red_flags: string[];
  checklist: string[];
  notes: string[];
  photos: QcPhotoInput[];
}

export interface QcReportResult {
  path: string;
  bytes: number;
  generated_at_ms: number;
  qr_available: boolean;
  photos_included: number;
}

export interface InputReadiness {
  touchpad_detected: boolean;
  touchpad_names: string[];
  multitouch: boolean;
  fingerprint_detected: boolean;
  ir_camera_hint: boolean;
  note: string;
}

export interface CheckupReport {
  generated_at_ms: number;
  score: number;
  status: ComponentStatus;
  verdict: string;
  headline: string;
  device_name: string;
  items: CheckupItem[];
  battery: BatterySummary;
  ram: RamSummary;
  fans: FanInfo[];
  fingerprint: string;
  fingerprint_created_at_ms: number;
  consistency: ConsistencyCheck[];
  ownership: OwnershipCheck[];
  input_readiness: InputReadiness;
  notes: string[];
}

// Firmware updates (fwupd / LVFS)

export interface FirmwareUpdate {
  id: string;
  name: string;
  vendor: string | null;
  current_version: string | null;
  latest_version: string | null;
  size_bytes: number | null;
  summary: string | null;
  description: string | null;
  requires_reboot: boolean;
  install_duration_seconds: number | null;
}

export interface FirmwareStatus {
  available: boolean;
  status: ComponentStatus;
  summary: string;
  backend: string;
  backend_version: string | null;
  updates: FirmwareUpdate[];
  checked_at_ms: number;
  notes: string[];
}

export interface FirmwareRefreshResult {
  refreshed: boolean;
  summary: string;
  output: string;
  duration_ms: number;
  notes: string[];
}

export interface FirmwareInstallResult {
  device_id: string;
  name: string;
  success: boolean;
  output: string;
  duration_ms: number;
  summary: string;
  notes: string[];
}
