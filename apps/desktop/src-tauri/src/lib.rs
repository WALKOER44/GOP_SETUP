//! GOP desktop shell (Tauri 2).
//!
//! Every command is explicitly listed in `tauri::generate_handler!`. Commands
//! are read-only unless the UI has collected explicit user approval, and no
//! command accepts an arbitrary shell string.

use std::sync::Mutex;

use gop_core::drivers::{scan_drivers as scan_drivers_core, DriverScan};
use gop_core::maintenance::{
    AppList, DiagnosisReport, NetToolResult, PluginList, RescueStatus, UpdateStatus,
};
use gop_core::paths::RuntimePaths;
use gop_core::security::{FileAnalysis, ReportResult, SecurityAudit};
use gop_core::storage::{CleanupResult, CleanupScan, DuplicateReport, StorageScan};
use gop_core::{
    AppInfo, GopError, HardwareSnapshot, PerformanceCollector, PerformanceSnapshot, SystemInfo,
};

/// Stateful, per-platform performance collector shared across IPC calls.
struct PerformanceState(Mutex<Box<dyn PerformanceCollector>>);

/// Returns static metadata about the running GOP core.
#[tauri::command]
fn get_app_info() -> AppInfo {
    gop_core::app_info()
}

/// Returns resolved data locations, including portable overrides.
#[tauri::command]
fn get_runtime_paths() -> RuntimePaths {
    gop_core::runtime_paths()
}

/// Detects OS, kernel, architecture, hostname, and privilege context.
#[tauri::command]
fn get_system_info() -> SystemInfo {
    gop_core::system_info()
}

/// Collects the current hardware inventory from OS interfaces.
#[tauri::command]
fn get_hardware_snapshot() -> HardwareSnapshot {
    gop_core::hardware_snapshot()
}

/// Takes a live performance sample. Rate fields use the delta since the
/// previous sample of this shell session.
#[tauri::command]
fn get_performance_snapshot(state: tauri::State<'_, PerformanceState>) -> PerformanceSnapshot {
    match state.0.lock() {
        Ok(mut collector) => collector.sample(),
        Err(poisoned) => poisoned.into_inner().sample(),
    }
}

/// Walks a directory tree and returns folder sizes, counts, and large files.
#[tauri::command(rename_all = "snake_case")]
async fn scan_storage(root: String, min_large_file_bytes: u64) -> Result<StorageScan, GopError> {
    gop_core::storage::scan_storage(&root, min_large_file_bytes)
}

/// Requests cancellation of the active storage scan or duplicate search.
#[tauri::command]
fn cancel_storage_scan() {
    gop_core::storage::cancel_scan();
}

/// Finds duplicate files using size prefiltering and SHA-256 confirmation.
#[tauri::command(rename_all = "snake_case")]
async fn find_duplicates(root: String, min_size_bytes: u64) -> Result<DuplicateReport, GopError> {
    gop_core::storage::find_duplicates(&root, min_size_bytes)
}

/// Lists safe cleanup candidates in cache and Trash locations.
#[tauri::command]
fn scan_cleanup() -> CleanupScan {
    gop_core::storage::scan_cleanup()
}

/// Deletes selected cleanup candidates after explicit confirmation.
#[tauri::command(rename_all = "snake_case")]
fn delete_cleanup_candidates(paths: Vec<String>, confirm: bool) -> Result<CleanupResult, GopError> {
    gop_core::storage::delete_cleanup_candidates(&paths, confirm)
}

/// Inventories PCI/USB devices and their bound kernel drivers.
#[tauri::command]
fn scan_drivers() -> DriverScan {
    scan_drivers_core()
}

/// Runs read-only local security checks.
#[tauri::command]
fn run_security_audit() -> SecurityAudit {
    gop_core::security::run_security_audit()
}

/// Reads metadata and a SHA-256 digest for a chosen path without executing it.
#[tauri::command]
async fn analyze_file(path: String) -> Result<FileAnalysis, GopError> {
    gop_core::security::analyze_file(&path)
}

/// Writes a JSON or HTML report under ~/GOP Reports with optional redaction.
#[tauri::command]
async fn generate_report(format: String, redact: bool) -> Result<ReportResult, GopError> {
    gop_core::security::generate_report(&format, redact)
}

/// Lists installed applications from available package managers (read-only).
#[tauri::command]
fn list_apps() -> AppList {
    gop_core::maintenance::list_apps()
}

/// Pings a validated host for a bounded number of requests.
#[tauri::command]
async fn ping_host(host: String, count: u32) -> Result<NetToolResult, GopError> {
    gop_core::maintenance::ping_host(&host, count)
}

/// Traces a route to a validated host with a hop limit.
#[tauri::command(rename_all = "snake_case")]
async fn trace_host(host: String, max_hops: u32) -> Result<NetToolResult, GopError> {
    gop_core::maintenance::trace_host(&host, max_hops)
}

/// Resolves a validated host name or address.
#[tauri::command]
async fn resolve_host(host: String) -> Result<NetToolResult, GopError> {
    gop_core::maintenance::resolve_host(&host)
}

/// Builds evidence-based diagnoses from live snapshots.
#[tauri::command]
async fn diagnose() -> DiagnosisReport {
    gop_core::maintenance::diagnose()
}

/// Reports boot mode, failed services, boot errors, and available repair tools.
#[tauri::command]
fn rescue_status() -> RescueStatus {
    gop_core::maintenance::rescue_status()
}

/// Lists local plugin manifests; all plugins stay disabled without signature verification.
#[tauri::command]
fn list_plugins() -> PluginList {
    gop_core::maintenance::list_plugins()
}

/// Reports update capability without contacting the network.
#[tauri::command]
fn get_update_status() -> UpdateStatus {
    gop_core::maintenance::update_status()
}

/// Builds and runs the desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(PerformanceState(Mutex::new(
            gop_core::new_performance_collector(),
        )))
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            get_runtime_paths,
            get_system_info,
            get_hardware_snapshot,
            get_performance_snapshot,
            scan_storage,
            cancel_storage_scan,
            find_duplicates,
            scan_cleanup,
            delete_cleanup_candidates,
            scan_drivers,
            run_security_audit,
            analyze_file,
            generate_report,
            list_apps,
            ping_host,
            trace_host,
            resolve_host,
            diagnose,
            rescue_status,
            list_plugins,
            get_update_status
        ])
        .run(tauri::generate_context!())
        .expect("failed to run the GOP desktop shell");
}
