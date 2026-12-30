import { invoke } from '@tauri-apps/api/core';

import type {
  AppInfo,
  AppList,
  CleanupResult,
  CleanupScan,
  DiagnosisReport,
  DriverScan,
  DuplicateReport,
  FileAnalysis,
  HardwareSnapshot,
  NetToolResult,
  PerformanceSnapshot,
  PluginList,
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

function asMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export { asMessage };

export const fetchAppInfo = () => call<AppInfo>('get_app_info');
export const fetchRuntimePaths = () => call<RuntimePaths>('get_runtime_paths');
export const fetchSystemInfo = () => call<SystemInfo>('get_system_info');
export const fetchHardwareSnapshot = () => call<HardwareSnapshot>('get_hardware_snapshot');
export const fetchPerformanceSnapshot = () => call<PerformanceSnapshot>('get_performance_snapshot');

export const scanStorage = (root: string, min_large_file_bytes: number) =>
  call<StorageScan>('scan_storage', { root, min_large_file_bytes });
export const cancelStorageScan = () => call<void>('cancel_storage_scan');
export const findDuplicates = (root: string, min_size_bytes: number) =>
  call<DuplicateReport>('find_duplicates', { root, min_size_bytes });
export const scanCleanup = () => call<CleanupScan>('scan_cleanup');
export const deleteCleanupCandidates = (paths: string[], confirm: boolean) =>
  call<CleanupResult>('delete_cleanup_candidates', { paths, confirm });

export const scanDrivers = () => call<DriverScan>('scan_drivers');

export const runSecurityAudit = () => call<SecurityAudit>('run_security_audit');
export const analyzeFile = (path: string) => call<FileAnalysis>('analyze_file', { path });
export const generateReport = (format: 'json' | 'html', redact: boolean) =>
  call<ReportResult>('generate_report', { format, redact });

export const listApps = () => call<AppList>('list_apps');
export const pingHost = (host: string, count: number) =>
  call<NetToolResult>('ping_host', { host, count });
export const traceHost = (host: string, max_hops: number) =>
  call<NetToolResult>('trace_host', { host, max_hops });
export const resolveHost = (host: string) => call<NetToolResult>('resolve_host', { host });
export const diagnose = () => call<DiagnosisReport>('diagnose');
export const fetchRescueStatus = () => call<RescueStatus>('rescue_status');
export const listPlugins = () => call<PluginList>('list_plugins');
export const fetchUpdateStatus = () => call<UpdateStatus>('get_update_status');
