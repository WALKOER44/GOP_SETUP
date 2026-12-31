//! GOP desktop shell (Tauri 2).
//!
//! Every command is explicitly listed in `tauri::generate_handler!`. Commands
//! are read-only unless the UI has collected explicit user approval, and no
//! command accepts an arbitrary shell string. Blocking collectors run on a
//! dedicated blocking thread pool so tab switches never stall the webview.

use std::sync::{Arc, Mutex};

use tauri::webview::{PermissionKind, PermissionResponse};

use gop_core::activation::{ActivationRunResult, ActivationStatus};
use gop_core::checkup::{laptop_checkup, CheckupReport};
use gop_core::drivers::{scan_drivers as scan_drivers_core, DriverScan};
use gop_core::firmware::{
    firmware_status as firmware_status_core, install_firmware_update as install_firmware_core,
    refresh_firmware_metadata as refresh_firmware_core, FirmwareInstallResult,
    FirmwareRefreshResult, FirmwareStatus,
};
use gop_core::maintenance::{
    AppList, DiagnosisReport, NetToolResult, PluginList, RescueStatus, UpdateStatus,
};
use gop_core::paths::RuntimePaths;
use gop_core::qc::{export_qc_report as export_qc_core, QcReportInput, QcReportResult};
use gop_core::realtime::{quick_telemetry, QuickTelemetry};
use gop_core::security::{FileAnalysis, ReportResult, SecurityAudit};
use gop_core::storage::{CleanupResult, CleanupScan, DuplicateReport, StorageScan};
use gop_core::{
    AppInfo, GopError, HardwareSnapshot, PerformanceCollector, PerformanceSnapshot, SystemInfo,
};

/// Stateful, per-platform performance collector shared across IPC calls.
struct PerformanceState(Arc<Mutex<Box<dyn PerformanceCollector>>>);

/// Runs a blocking collector on Tauri's blocking pool instead of the main thread.
async fn run_blocking<T, F>(task: F) -> Result<T, GopError>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|err| GopError::Internal(format!("background task failed: {err}")))
}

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
async fn get_hardware_snapshot() -> Result<HardwareSnapshot, GopError> {
    run_blocking(gop_core::hardware_snapshot).await
}

/// Takes a live performance sample. Rate fields use the delta since the
/// previous sample of this shell session.
#[tauri::command]
async fn get_performance_snapshot(
    state: tauri::State<'_, PerformanceState>,
) -> Result<PerformanceSnapshot, GopError> {
    let collector = Arc::clone(&state.0);
    run_blocking(move || match collector.lock() {
        Ok(mut collector) => collector.sample(),
        Err(poisoned) => poisoned.into_inner().sample(),
    })
    .await
}

/// Lightweight real-time telemetry (battery + CPU temp/usage/fans) for live tests.
#[tauri::command]
async fn get_quick_telemetry(
    state: tauri::State<'_, PerformanceState>,
) -> Result<QuickTelemetry, GopError> {
    let collector = Arc::clone(&state.0);
    run_blocking(move || match collector.lock() {
        Ok(mut collector) => quick_telemetry(&mut **collector),
        Err(poisoned) => quick_telemetry(&mut **poisoned.into_inner()),
    })
    .await
}

/// Walks a directory tree and returns folder sizes, counts, and large files.
#[tauri::command(rename_all = "snake_case")]
async fn scan_storage(root: String, min_large_file_bytes: u64) -> Result<StorageScan, GopError> {
    run_blocking(move || gop_core::storage::scan_storage(&root, min_large_file_bytes)).await?
}

/// Requests cancellation of the active storage scan or duplicate search.
#[tauri::command]
fn cancel_storage_scan() {
    gop_core::storage::cancel_scan();
}

/// Finds duplicate files using size prefiltering and SHA-256 confirmation.
#[tauri::command(rename_all = "snake_case")]
async fn find_duplicates(root: String, min_size_bytes: u64) -> Result<DuplicateReport, GopError> {
    run_blocking(move || gop_core::storage::find_duplicates(&root, min_size_bytes)).await?
}

/// Lists safe cleanup candidates in cache and Trash locations.
#[tauri::command]
async fn scan_cleanup() -> Result<CleanupScan, GopError> {
    run_blocking(gop_core::storage::scan_cleanup).await
}

/// Deletes selected cleanup candidates after explicit confirmation.
#[tauri::command(rename_all = "snake_case")]
async fn delete_cleanup_candidates(
    paths: Vec<String>,
    confirm: bool,
) -> Result<CleanupResult, GopError> {
    run_blocking(move || gop_core::storage::delete_cleanup_candidates(&paths, confirm)).await?
}

/// Inventories PCI/USB devices and their bound kernel drivers.
#[tauri::command]
async fn scan_drivers() -> Result<DriverScan, GopError> {
    run_blocking(scan_drivers_core).await
}

/// Runs a read-only one-click laptop checkup with plain-language findings.
#[tauri::command]
async fn get_checkup() -> Result<CheckupReport, GopError> {
    run_blocking(laptop_checkup).await
}

/// Lists available signed firmware updates reported by fwupd (read-only).
#[tauri::command]
async fn get_firmware_status() -> Result<FirmwareStatus, GopError> {
    run_blocking(firmware_status_core).await
}

/// Refreshes signed firmware metadata from enabled remotes after approval.
#[tauri::command(rename_all = "snake_case")]
async fn refresh_firmware_metadata(confirm: bool) -> Result<FirmwareRefreshResult, GopError> {
    run_blocking(move || refresh_firmware_core(confirm)).await?
}

/// Downloads, verifies, and installs one allowlisted firmware update.
#[tauri::command(rename_all = "snake_case")]
async fn install_firmware_update(
    device_id: String,
    confirm: bool,
) -> Result<FirmwareInstallResult, GopError> {
    run_blocking(move || install_firmware_core(&device_id, confirm)).await?
}

/// Runs read-only local security checks.
#[tauri::command]
async fn run_security_audit() -> Result<SecurityAudit, GopError> {
    run_blocking(gop_core::security::run_security_audit).await
}

/// Reads metadata and a SHA-256 digest for a chosen path without executing it.
#[tauri::command]
async fn analyze_file(path: String) -> Result<FileAnalysis, GopError> {
    run_blocking(move || gop_core::security::analyze_file(&path)).await?
}

/// Writes a JSON or HTML report under ~/GOP Reports with optional redaction.
#[tauri::command]
async fn generate_report(format: String, redact: bool) -> Result<ReportResult, GopError> {
    run_blocking(move || gop_core::security::generate_report(&format, redact)).await?
}

/// Writes a self-contained instant QC report (HTML, photos, QR) under ~/GOP Reports.
#[tauri::command]
async fn export_qc_report(input: QcReportInput) -> Result<QcReportResult, GopError> {
    run_blocking(move || export_qc_core(&input)).await?
}

/// Lists installed applications from available package managers (read-only).
#[tauri::command]
async fn list_apps() -> Result<AppList, GopError> {
    run_blocking(gop_core::maintenance::list_apps).await
}

/// Pings a validated host for a bounded number of requests.
#[tauri::command]
async fn ping_host(host: String, count: u32) -> Result<NetToolResult, GopError> {
    run_blocking(move || gop_core::maintenance::ping_host(&host, count)).await?
}

/// Traces a route to a validated host with a hop limit.
#[tauri::command(rename_all = "snake_case")]
async fn trace_host(host: String, max_hops: u32) -> Result<NetToolResult, GopError> {
    run_blocking(move || gop_core::maintenance::trace_host(&host, max_hops)).await?
}

/// Resolves a validated host name or address.
#[tauri::command]
async fn resolve_host(host: String) -> Result<NetToolResult, GopError> {
    run_blocking(move || gop_core::maintenance::resolve_host(&host)).await?
}

/// Builds evidence-based diagnoses from live snapshots.
#[tauri::command]
async fn diagnose() -> Result<DiagnosisReport, GopError> {
    run_blocking(gop_core::maintenance::diagnose).await
}

/// Reports boot mode, failed services, boot errors, and available repair tools.
#[tauri::command]
async fn rescue_status() -> Result<RescueStatus, GopError> {
    run_blocking(gop_core::maintenance::rescue_status).await
}

/// Lists local plugin manifests; all plugins stay disabled without signature verification.
#[tauri::command]
async fn list_plugins() -> Result<PluginList, GopError> {
    run_blocking(gop_core::maintenance::list_plugins).await
}

/// Reports update capability without contacting the network.
#[tauri::command]
fn get_update_status() -> UpdateStatus {
    gop_core::maintenance::update_status()
}

/// Reports Windows/Office activation status (Windows only; Unsupported elsewhere).
#[tauri::command]
async fn get_activation_status() -> Result<ActivationStatus, GopError> {
    run_blocking(gop_core::activation::activation_status).await
}

/// Launches a fixed, allowlisted MAS activation method after explicit approval.
#[tauri::command(rename_all = "snake_case")]
async fn run_activation_method(
    method: String,
    confirm: bool,
) -> Result<ActivationRunResult, GopError> {
    run_blocking(move || gop_core::activation::run_activation(&method, confirm)).await?
}

/// Builds and runs the desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(PerformanceState(Arc::new(Mutex::new(
            gop_core::new_performance_collector(),
        ))))
        .on_permission_request(|_webview, kind| match kind {
            // Test Lab only starts microphone/camera capture after the user
            // presses Start, so those explicit in-app requests are granted.
            // Every other permission is denied by default.
            PermissionKind::Microphone | PermissionKind::Camera => PermissionResponse::Allow,
            _ => PermissionResponse::Deny,
        })
        .setup(|app| {
            #[cfg(target_os = "linux")]
            {
                use tauri::Manager;
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.with_webview(|webview| {
                        use webkit2gtk::{SettingsExt, WebViewExt};
                        let view = webview.inner();
                        if let Some(settings) = view.settings() {
                            settings.set_enable_media_stream(true);
                            settings.set_enable_webrtc(true);
                            settings.set_media_playback_requires_user_gesture(false);
                        }
                    });
                }
            }
            #[cfg(not(target_os = "linux"))]
            let _ = app;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            get_runtime_paths,
            get_system_info,
            get_hardware_snapshot,
            get_performance_snapshot,
            get_quick_telemetry,
            scan_storage,
            cancel_storage_scan,
            find_duplicates,
            scan_cleanup,
            delete_cleanup_candidates,
            scan_drivers,
            get_checkup,
            get_firmware_status,
            refresh_firmware_metadata,
            install_firmware_update,
            run_security_audit,
            analyze_file,
            generate_report,
            export_qc_report,
            list_apps,
            ping_host,
            trace_host,
            resolve_host,
            diagnose,
            rescue_status,
            list_plugins,
            get_update_status,
            get_activation_status,
            run_activation_method
        ])
        .run(tauri::generate_context!())
        .expect("failed to run the GOP desktop shell");
}
