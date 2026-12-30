import { fetchPerformanceSnapshot, isTauriRuntime } from './api';
import { LIVE_INTERVALS } from './poll';
import type { PerformanceSnapshot } from './types';

export type PerformanceListener = (
  snapshot: PerformanceSnapshot | null,
  error: string | null,
) => void;

let snapshot: PerformanceSnapshot | null = null;
let lastError: string | null = null;
const listeners = new Set<PerformanceListener>();
let timer: number | undefined;
let inFlight = false;
let running = false;

function emit(): void {
  for (const listener of listeners) listener(snapshot, lastError);
}

function isHidden(): boolean {
  return typeof document !== 'undefined' && document.hidden;
}

function schedule(): void {
  if (!running) return;
  if (timer !== undefined) window.clearTimeout(timer);
  timer = window.setTimeout(() => void tick(), LIVE_INTERVALS.fast);
}

async function tick(): Promise<void> {
  if (!running || inFlight) return;
  if (isHidden()) {
    schedule();
    return;
  }
  inFlight = true;
  try {
    snapshot = await fetchPerformanceSnapshot();
    lastError = null;
  } catch (error) {
    lastError = error instanceof Error ? error.message : String(error);
  } finally {
    inFlight = false;
  }
  emit();
  schedule();
}

function onVisibility(): void {
  if (!running || isHidden() || inFlight) return;
  if (timer !== undefined) {
    window.clearTimeout(timer);
    timer = undefined;
  }
  void tick();
}

function start(): void {
  if (running || !isTauriRuntime()) return;
  running = true;
  if (typeof document !== 'undefined') {
    document.addEventListener('visibilitychange', onVisibility);
  }
  void tick();
}

function stop(): void {
  running = false;
  if (timer !== undefined) {
    window.clearTimeout(timer);
    timer = undefined;
  }
  if (typeof document !== 'undefined') {
    document.removeEventListener('visibilitychange', onVisibility);
  }
}

/**
 * Subscribes to the single shared performance sampler (1.5s cadence, paused
 * while hidden). Dashboard, Performance Monitor, and the Dynamic Island share
 * one IPC loop instead of each starting their own stateful collector call.
 */
export function subscribePerformance(listener: PerformanceListener): () => void {
  listeners.add(listener);
  listener(snapshot, lastError);
  start();
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) stop();
  };
}
