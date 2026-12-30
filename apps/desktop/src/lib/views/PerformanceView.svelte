<script lang="ts">
  import { onMount } from 'svelte';
  import { Pause, Play } from '@lucide/svelte';

  import { asMessage, fetchPerformanceSnapshot, isTauriRuntime } from '../api';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { formatBytes, formatMhz, formatPercent, formatRate, formatTimestamp } from '../format';
  import type { PerformanceSnapshot } from '../types';

  let perf = $state<PerformanceSnapshot | null>(null);
  let error = $state<string | null>(null);
  let running = $state(true);
  let cpuHistory = $state<number[]>([]);
  let memHistory = $state<number[]>([]);
  let timer: number | undefined;

  async function poll(): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to sample live performance counters.';
      running = false;
      return;
    }
    try {
      const snapshot = await fetchPerformanceSnapshot();
      perf = snapshot;
      error = null;
      cpuHistory = [...cpuHistory.slice(-59), snapshot.cpu.usage_percent];
      memHistory = [...memHistory.slice(-59), snapshot.memory.usage_percent];
    } catch (err) {
      error = asMessage(err);
    }
  }

  function start(): void {
    if (timer !== undefined) return;
    timer = window.setInterval(() => void poll(), 1500);
  }

  function stop(): void {
    if (timer !== undefined) {
      window.clearInterval(timer);
      timer = undefined;
    }
  }

  function toggle(): void {
    running = !running;
    if (running) {
      void poll();
      start();
    } else {
      stop();
    }
  }

  function sparkline(points: number[]): string {
    if (points.length < 2) return '';
    return points
      .map((value, index) => {
        const x = (index / Math.max(points.length - 1, 1)) * 100;
        const y = 100 - Math.max(0, Math.min(100, value));
        return `${x.toFixed(2)},${y.toFixed(2)}`;
      })
      .join(' ');
  }

  onMount(() => {
    void poll().then(() => start());
    return () => stop();
  });
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-semibold tracking-tight">Performance Monitor</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
        Live samples from <code class="font-mono text-xs">/proc/stat</code>,
        <code class="font-mono text-xs">/proc/meminfo</code>, diskstats, netdev, and hwmon sensors.
        Rate fields are measured from the delta between samples.
      </p>
    </div>
    <button type="button" class="gop-btn text-xs" onclick={toggle}>
      {#if running}<Pause size={13} /> Pause{:else}<Play size={13} /> Resume{/if}
    </button>
  </div>

  {#if error && !perf}
    <div
      class="border-border bg-surface-muted/60 text-fg rounded-xl border border-dashed p-4 text-sm"
    >
      {error}
    </div>
  {/if}

  {#if perf}
    <div class="grid gap-4 lg:grid-cols-2">
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">CPU</h3>
          <StatusBadge status={perf.cpu.status} />
        </div>
        <p class="text-fg mt-3 text-3xl font-semibold tracking-tight">
          {formatPercent(perf.cpu.usage_percent, 1)}
        </p>
        <svg
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          class="border-border bg-surface-muted mt-3 h-24 w-full rounded-lg border"
          aria-label="CPU usage history"
        >
          <polyline
            fill="none"
            stroke="var(--gop-accent)"
            stroke-width="1.5"
            points={sparkline(cpuHistory)}
          />
        </svg>
        <dl class="gop-kv mt-3 sm:grid-cols-3">
          <div>
            <dt>Clock</dt>
            <dd>{formatMhz(perf.cpu.current_mhz)}</dd>
          </div>
          <div>
            <dt>Max clock</dt>
            <dd>{formatMhz(perf.cpu.max_mhz)}</dd>
          </div>
          <div>
            <dt>Temperature</dt>
            <dd>
              {perf.cpu.temperature_c !== null
                ? `${perf.cpu.temperature_c.toFixed(1)} °C`
                : 'Unavailable'}
            </dd>
          </div>
        </dl>
        {#if perf.cpu.per_core_percent.length}
          <p class="gop-label mt-4">Per logical core</p>
          <div class="mt-2 grid grid-cols-2 gap-2 sm:grid-cols-4">
            {#each perf.cpu.per_core_percent as usage, index (index)}
              <div class="border-border bg-surface-muted rounded-lg border p-2">
                <div class="flex items-center justify-between text-[11px]">
                  <span class="text-fg-muted">Core {index}</span>
                  <span class="text-fg font-mono">{usage.toFixed(0)}%</span>
                </div>
                <div class="bg-border mt-1.5 h-1.5 overflow-hidden rounded-full">
                  <div
                    class="bg-accent h-full rounded-full"
                    style={`width: ${Math.min(100, usage)}%`}
                  ></div>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </section>

      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Memory</h3>
          <StatusBadge status={perf.memory.status} />
        </div>
        <p class="text-fg mt-3 text-3xl font-semibold tracking-tight">
          {formatPercent(perf.memory.usage_percent, 1)}
        </p>
        <svg
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          class="border-border bg-surface-muted mt-3 h-24 w-full rounded-lg border"
          aria-label="Memory usage history"
        >
          <polyline
            fill="none"
            stroke="var(--gop-info)"
            stroke-width="1.5"
            points={sparkline(memHistory)}
          />
        </svg>
        <dl class="gop-kv mt-3 sm:grid-cols-2">
          <div>
            <dt>Used</dt>
            <dd>{formatBytes(perf.memory.used_bytes)}</dd>
          </div>
          <div>
            <dt>Total</dt>
            <dd>{formatBytes(perf.memory.total_bytes)}</dd>
          </div>
          <div>
            <dt>Available</dt>
            <dd>{formatBytes(perf.memory.available_bytes)}</dd>
          </div>
          <div>
            <dt>Swap used</dt>
            <dd>
              {formatBytes(perf.memory.swap_used_bytes)} / {formatBytes(
                perf.memory.swap_total_bytes,
              )}
            </dd>
          </div>
        </dl>
      </section>

      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Disk I/O</h3>
          <StatusBadge status={perf.disk_io.status} />
        </div>
        <dl class="gop-kv mt-3 sm:grid-cols-2">
          <div>
            <dt>Read</dt>
            <dd>{formatRate(perf.disk_io.read_bytes_per_sec)}</dd>
          </div>
          <div>
            <dt>Write</dt>
            <dd>{formatRate(perf.disk_io.write_bytes_per_sec)}</dd>
          </div>
        </dl>
      </section>

      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Network</h3>
          <StatusBadge status={perf.network.status} />
        </div>
        <dl class="gop-kv mt-3 sm:grid-cols-2">
          <div>
            <dt>Receive rate</dt>
            <dd>{formatRate(perf.network.rx_bytes_per_sec)}</dd>
          </div>
          <div>
            <dt>Transmit rate</dt>
            <dd>{formatRate(perf.network.tx_bytes_per_sec)}</dd>
          </div>
          <div>
            <dt>Total received</dt>
            <dd>{formatBytes(perf.network.total_rx_bytes)}</dd>
          </div>
          <div>
            <dt>Total transmitted</dt>
            <dd>{formatBytes(perf.network.total_tx_bytes)}</dd>
          </div>
        </dl>
      </section>

      <section class="gop-card lg:col-span-2">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Temperatures and fans</h3>
          <StatusBadge status={perf.sensors.status} />
        </div>
        {#if perf.sensors.temperatures.length || perf.sensors.fans.length}
          <div class="mt-3 grid gap-4 sm:grid-cols-2">
            <div>
              <p class="gop-label">Temperatures</p>
              <table class="gop-table mt-2">
                <thead><tr><th>Sensor</th><th>°C</th></tr></thead>
                <tbody>
                  {#each perf.sensors.temperatures as reading (reading.label)}
                    <tr>
                      <td>{reading.label}</td><td class="font-mono">
                        {reading.celsius.toFixed(1)}
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
            <div>
              <p class="gop-label">Fans</p>
              {#if perf.sensors.fans.length}
                <table class="gop-table mt-2">
                  <thead><tr><th>Sensor</th><th>RPM</th></tr></thead>
                  <tbody>
                    {#each perf.sensors.fans as fan (fan.label)}
                      <tr><td>{fan.label}</td><td class="font-mono">{fan.rpm}</td></tr>
                    {/each}
                  </tbody>
                </table>
              {:else}
                <p class="text-fg-muted mt-2 text-sm">No readable fan sensors.</p>
              {/if}
            </div>
          </div>
        {:else}
          <p class="text-fg-muted mt-2 text-sm">
            {perf.sensors.note ?? 'No readable sensors.'}
          </p>
        {/if}
        <p class="text-fg-muted mt-3 text-xs">Last sample: {formatTimestamp(perf.timestamp_ms)}</p>
      </section>
    </div>
  {/if}
</div>
