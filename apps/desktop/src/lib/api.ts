import { invoke } from '@tauri-apps/api/core';

import type {
  ActivationRunResult,
  ActivationStatus,
  AppInfo,
  AppList,
  CleanupResult,
  CheckupReport,
  CleanupScan,
  DiagnosisReport,
  DriverScan,
  DuplicateReport,
  FileAnalysis,
  FirmwareInstallResult,
  FirmwareRefreshResult,
  FirmwareStatus,
  HardwareSnapshot,
  NetToolResult,
  PerformanceSnapshot,
  PluginList,
  QcReportInput,
  QuickTelemetry,
  QcReportResult,
  ReportResult,
  RescueStatus,
  RuntimePaths,
  SecurityAudit,
  StorageScan,
  SystemInfo,
  UpdateStatus,
} from './types';

/** True only inside the Tauri webview, where custom commands can be invoked. */
export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** Error raised when an IPC call is unavailable or the Rust core rejects it. */
export class IpcError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'IpcError';
  }
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw new IpcError(
      'Tauri IPC is not available in this browser preview. Launch the GOP desktop shell to reach the Rust core.',
    );
  }
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw new IpcError(error instanceof Error ? error.message : String(error));
  }
}

interface CacheEntry<T> {
  value: T;
  at: number;
}

const cache = new Map<string, CacheEntry<unknown>>();
const inflight = new Map<string, Promise<unknown>>();

/**
 * Caches read-only IPC results so switching tabs renders immediately from the
 * last snapshot while a background refresh updates it (stale-while-revalidate).
 * In-flight calls are deduplicated so remounting views never stack IPC work.
 */
function cached<T>(
  key: string,
  freshMs: number,
  loader: () => Promise<T>,
  staleMs = freshMs * 10,
): Promise<T> {
  const hit = cache.get(key) as CacheEntry<T> | undefined;
  const age = hit ? Date.now() - hit.at : Number.POSITIVE_INFINITY;
  if (hit && age <= freshMs) return Promise.resolve(hit.value);

  const pending = inflight.get(key) as Promise<T> | undefined;
  if (pending) return hit && age <= staleMs ? Promise.resolve(hit.value) : pending;

  const promise = loader().then((value) => {
    cache.set(key, { value, at: Date.now() });
    return value;
  });
  inflight.set(key, promise);
  void promise.then(
    () => {
      if (inflight.get(key) === promise) inflight.delete(key);
    },
    () => {
      if (inflight.get(key) === promise) inflight.delete(key);
    },
  );

  if (hit && age <= staleMs) {
    void promise.catch(() => undefined);
    return Promise.resolve(hit.value);
  }
  return promise;
}

function asMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export { asMessage };

export const fetchAppInfo = () =>
  cached('app_info', 5000, () => call<AppInfo>('get_app_info'), 30000);
export const fetchRuntimePaths = () =>
  cached('runtime_paths', 5000, () => call<RuntimePaths>('get_runtime_paths'), 30000);
export const fetchSystemInfo = () =>
  cached('system_info', 5000, () => call<SystemInfo>('get_system_info'), 60000);
export const fetchHardwareSnapshot = () =>
  cached('hardware_snapshot', 5000, () => call<HardwareSnapshot>('get_hardware_snapshot'), 60000);
export const fetchPerformanceSnapshot = () => call<PerformanceSnapshot>('get_performance_snapshot');
export const fetchQuickTelemetry = () => call<QuickTelemetry>('get_quick_telemetry');

export const scanStorage = (root: string, min_large_file_bytes: number) =>
  call<StorageScan>('scan_storage', { root, min_large_file_bytes });
export const cancelStorageScan = () => call<void>('cancel_storage_scan');
export const findDuplicates = (root: string, min_size_bytes: number) =>
  call<DuplicateReport>('find_duplicates', { root, min_size_bytes });
export const scanCleanup = () => call<CleanupScan>('scan_cleanup');
export const deleteCleanupCandidates = (paths: string[], confirm: boolean) =>
  call<CleanupResult>('delete_cleanup_candidates', { paths, confirm });

export const scanDrivers = () =>
  cached('driver_scan', 8000, () => call<DriverScan>('scan_drivers'), 120000);

export const runSecurityAudit = () =>
  cached('security_audit', 15000, () => call<SecurityAudit>('run_security_audit'), 120000);
export const analyzeFile = (path: string) => call<FileAnalysis>('analyze_file', { path });
export const generateReport = (format: 'json' | 'html', redact: boolean) =>
  call<ReportResult>('generate_report', { format, redact });

export const exportQcReport = (input: QcReportInput) =>
  call<QcReportResult>('export_qc_report', { input });

export const listApps = () => cached('list_apps', 15000, () => call<AppList>('list_apps'), 120000);
export const pingHost = (host: string, count: number) =>
  call<NetToolResult>('ping_host', { host, count });
export const traceHost = (host: string, max_hops: number) =>
  call<NetToolResult>('trace_host', { host, max_hops });
export const resolveHost = (host: string) => call<NetToolResult>('resolve_host', { host });
export const diagnose = () =>
  cached('diagnose', 10000, () => call<DiagnosisReport>('diagnose'), 60000);
export const fetchRescueStatus = () =>
  cached('rescue_status', 10000, () => call<RescueStatus>('rescue_status'), 60000);
export const listPlugins = () =>
  cached('list_plugins', 15000, () => call<PluginList>('list_plugins'), 120000);
export const fetchUpdateStatus = () =>
  cached('update_status', 30000, () => call<UpdateStatus>('get_update_status'), 120000);

export const fetchActivationStatus = () =>
  cached('activation_status', 15000, () => call<ActivationStatus>('get_activation_status'), 60000);
export const refreshActivationStatus = async (): Promise<ActivationStatus> => {
  const value = await call<ActivationStatus>('get_activation_status');
  cache.set('activation_status', { value, at: Date.now() });
  return value;
};
export const runActivationMethod = (method: string, confirm: boolean) =>
  call<ActivationRunResult>('run_activation_method', { method, confirm });

export const fetchCheckup = () => call<CheckupReport>('get_checkup');

export const fetchFirmwareStatus = () =>
  cached('firmware_status', 10000, () => call<FirmwareStatus>('get_firmware_status'), 60000);
export const refreshFirmwareStatus = async (): Promise<FirmwareStatus> => {
  const value = await call<FirmwareStatus>('get_firmware_status');
  cache.set('firmware_status', { value, at: Date.now() });
  return value;
};
export const refreshFirmwareMetadata = async (confirm: boolean): Promise<FirmwareRefreshResult> => {
  const result = await call<FirmwareRefreshResult>('refresh_firmware_metadata', { confirm });
  cache.delete('firmware_status');
  return result;
};
export const installFirmwareUpdate = async (
  deviceId: string,
  confirm: boolean,
): Promise<FirmwareInstallResult> => {
  const result = await call<FirmwareInstallResult>('install_firmware_update', {
    device_id: deviceId,
    confirm,
  });
  cache.delete('firmware_status');
  return result;
};
