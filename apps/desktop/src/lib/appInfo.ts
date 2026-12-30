import { fetchAppInfo, isTauriRuntime } from './api';
import type { AppInfo } from './types';

export { fetchAppInfo, isTauriRuntime };
export type { AppInfo };

export type AppInfoState =
  | { status: 'loading' }
  | { status: 'ready'; info: AppInfo }
  | { status: 'unavailable'; reason: string };
