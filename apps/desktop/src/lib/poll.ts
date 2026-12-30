export interface PollingOptions {
  /** Run one tick immediately on start. Defaults to true. */
  immediate?: boolean;
  /** Pause polling while the window/tab is hidden. Defaults to true. */
  pauseWhenHidden?: boolean;
}

/** Refresh cadences used across GOP views (milliseconds). */
export const LIVE_INTERVALS = {
  fast: 1500,
  normal: 3000,
  slow: 6000,
  relaxed: 10000,
} as const;

/**
 * Starts a self-scheduling poll loop. The next tick is only scheduled after the
 * previous one settles, so slow collectors never pile up. Returns a stop function.
 */
export function startPolling(
  task: () => Promise<void> | void,
  intervalMs: number,
  options: PollingOptions = {},
): () => void {
  const { immediate = true, pauseWhenHidden = true } = options;
  const delay = Math.max(250, intervalMs);
  let stopped = false;
  let inFlight = false;
  let timer: number | undefined;

  const isHidden = () => pauseWhenHidden && typeof document !== 'undefined' && document.hidden;

  const schedule = () => {
    if (stopped) return;
    if (timer !== undefined) window.clearTimeout(timer);
    timer = window.setTimeout(() => void run(), delay);
  };

  const run = async (): Promise<void> => {
    if (stopped || inFlight) return;
    if (isHidden()) {
      schedule();
      return;
    }
    inFlight = true;
    try {
      await task();
    } catch {
      // The task owns its error state; keep polling after transient failures.
    } finally {
      inFlight = false;
    }
    schedule();
  };

  const onVisibility = () => {
    if (stopped || isHidden() || inFlight) return;
    if (timer !== undefined) {
      window.clearTimeout(timer);
      timer = undefined;
    }
    void run();
  };

  if (typeof document !== 'undefined') {
    document.addEventListener('visibilitychange', onVisibility);
  }

  if (immediate) {
    // Defer the first tick so reactive reads inside the task never happen
    // synchronously while a `$effect` is setting up its subscriptions.
    timer = window.setTimeout(() => void run(), 0);
  } else {
    schedule();
  }

  return () => {
    stopped = true;
    if (timer !== undefined) {
      window.clearTimeout(timer);
      timer = undefined;
    }
    if (typeof document !== 'undefined') {
      document.removeEventListener('visibilitychange', onVisibility);
    }
  };
}
