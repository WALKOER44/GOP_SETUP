<script lang="ts">
  import { onMount } from 'svelte';
  import {
    Activity,
    ArrowRight,
    Info,
    Lock,
    RotateCcw,
    ShieldCheck,
    Terminal,
  } from '@lucide/svelte';

  import type { AppInfoState } from '../appInfo';
  import { asMessage, fetchHardwareSnapshot, fetchSystemInfo, isTauriRuntime } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import RingGauge from '../components/RingGauge.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { subscribePerformance } from '../livePerf';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import { formatBytes, formatMhz, formatRate, formatUptime } from '../format';
  import type { HardwareSnapshot, PerformanceSnapshot, SystemInfo } from '../types';

  interface Props {
    appInfo: AppInfoState;
    onRetry: () => void;
    onNavigate: (id: string) => void;
  }

  let { appInfo, onRetry, onNavigate }: Props = $props();

  let system = $state<SystemInfo | null>(null);
  let hardware = $state<HardwareSnapshot | null>(null);
  let perf = $state<PerformanceSnapshot | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);

  async function loadStatic(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      loading = false;
      error = 'Browser preview: launch the GOP desktop shell to read OS and hardware data.';
      return;
    }
    if (!silent) {
      loading = true;
      error = null;
    }
    try {
      const [sys, hw] = await Promise.all([fetchSystemInfo(), fetchHardwareSnapshot()]);
      system = sys;
      hardware = hw;
      error = null;
    } catch (err) {
      if (!silent || !system || !hardware) error = asMessage(err);
    } finally {
      if (!silent) loading = false;
    }
  }

  onMount(() => {
    void loadStatic();
    if (!isTauriRuntime()) return;
    // Shared 2s sampler also feeds the Dynamic Island, so IPC is not doubled.
    const stopPerf = subscribePerformance((snapshot) => {
      if (snapshot) perf = snapshot;
    });
    // Hardware inventory changes rarely and is the heaviest collector, so it
    // refreshes on the slow cadence while live counters stay at 2s.
    const stopStatic = startPolling(() => loadStatic(true), LIVE_INTERVALS.slow, {
      immediate: false,
    });
    return () => {
      stopPerf();
      stopStatic();
    };
  });

  let cpuShort = $derived(
    hardware?.cpu.model
      ?.replace(/\((R|TM)\)/g, '')
      .replace(/\s+CPU.*$/, '')
      .trim() ?? null,
  );
  let fastestDrive = $derived(
    hardware?.storage.reduce((sum, drive) => sum + drive.size_bytes, 0) ?? 0,
  );

  /** Aggregate used/total bytes across mounted partitions that report usage. */
  let storageUsage = $derived.by(() => {
    if (!hardware) return null;
    let used = 0;
    let total = 0;
    for (const drive of hardware.storage) {
      for (const partition of drive.partitions) {
        if (partition.size_bytes && partition.used_bytes !== null) {
          used += partition.used_bytes;
          total += partition.size_bytes;
        }
      }
    }
    if (total <= 0) return null;
    return { used, total, percent: (used / total) * 100 };
  });

  let batteryPercent = $derived(
    hardware?.battery.present && hardware.battery.capacity_percent !== null
      ? hardware.battery.capacity_percent
      : null,
  );

  let swapPercent = $derived.by(() => {
    const total = perf?.memory.swap_total_bytes ?? 0;
    if (total <= 0) return null;
    return ((perf?.memory.swap_used_bytes ?? 0) / total) * 100;
  });

  type GaugeTone = 'accent' | 'info' | 'warn' | 'danger';

  function pressureTone(percent: number | null): GaugeTone {
    if (percent === null) return 'accent';
    if (percent >= 90) return 'danger';
    if (percent >= 75) return 'warn';
    return 'accent';
  }
</script>

<div class="space-y-5">
  <section class="gop-card gop-grid-bg relative overflow-hidden">
    <div class="relative p-1 sm:p-2">
      <div class="flex flex-wrap items-center gap-2">
        <span
          class="border-border bg-accent-soft text-fg inline-flex items-center gap-2 border-2 px-3 py-1 font-mono text-[10px] font-semibold tracking-wide uppercase"
        >
          <span class="bg-accent border-border size-2 border" aria-hidden="true"></span>
          Live OS detection
        </span>
        {#if system}
          <StatusBadge status={system.status} />
        {/if}
      </div>
      <h2 class="text-fg mt-4 max-w-2xl text-2xl font-bold tracking-tight sm:text-3xl">
        {system ? system.os_pretty_name : 'One app. Complete PC intelligence.'}
      </h2>
      <p class="text-fg-muted mt-3 max-w-2xl text-sm leading-relaxed">
        {#if system}
          Kernel {system.kernel_version} · {system.architecture} · host {system.hostname}
          {#if system.uptime_seconds !== null}· up {formatUptime(system.uptime_seconds)}{/if}
        {:else if loading}
          Reading operating system and hardware data from the Rust core…
        {:else}
          {error ?? 'Launch the desktop shell to read real data from the operating system.'}
        {/if}
      </p>
      {#if system}
        <p class="text-fg-muted mt-2 text-xs">{system.permission.summary}</p>
      {/if}
    </div>
  </section>

  {#if loading && !system}
    <LoadingState
      title="Preparing dashboard"
      steps={[
        'Reading operating system and hardware data…',
        'Starting the 2-second performance sampler…',
        'Building live rings and summaries…',
      ]}
      hint="Read-only collection from local OS interfaces. No telemetry leaves this device."
      skeleton
    />
  {/if}

  {#if error && !system}
    <section class="border-border bg-surface-muted/60 rounded-2xl border border-dashed p-5">
      <p class="text-fg flex items-start gap-2 text-sm">
        <Info size={16} class="text-fg-muted mt-0.5 shrink-0" />
        {error}
      </p>
      <button type="button" class="gop-btn mt-3 text-xs" onclick={() => void loadStatic()}>
        <RotateCcw size={13} />
        Retry
      </button>
    </section>
  {/if}

  <section class="grid grid-cols-2 gap-3 xl:grid-cols-4" aria-label="Hardware summary">
    <button
      type="button"
      class="border-border bg-surface hover:bg-surface-muted shadow-brutal-sm border-2 p-4 text-left transition-colors"
      onclick={() => onNavigate('cpu')}
    >
      <p class="gop-label">Processor</p>
      <p class="text-fg mt-2 truncate text-base font-semibold">
        {cpuShort ?? 'Unavailable'}
      </p>
      <p class="text-fg-muted mt-0.5 text-xs">
        {#if hardware?.cpu.logical_threads}
          {hardware.cpu.physical_cores ?? '—'} cores · {hardware.cpu.logical_threads} threads
        {:else}
          No CPU data
        {/if}
      </p>
    </button>
    <button
      type="button"
      class="border-border bg-surface hover:bg-surface-muted shadow-brutal-sm border-2 p-4 text-left transition-colors"
      onclick={() => onNavigate('ram')}
    >
      <p class="gop-label">Memory</p>
      <p class="text-fg mt-2 text-base font-semibold">
        {hardware ? formatBytes(hardware.memory.used_bytes) : 'Unavailable'}
      </p>
      <p class="text-fg-muted mt-0.5 text-xs">
        {hardware ? `of ${formatBytes(hardware.memory.total_bytes)} total` : 'No memory data'}
      </p>
    </button>
    <button
      type="button"
      class="border-border bg-surface hover:bg-surface-muted shadow-brutal-sm border-2 p-4 text-left transition-colors"
      onclick={() => onNavigate('storage')}
    >
      <p class="gop-label">Storage</p>
      <p class="text-fg mt-2 text-base font-semibold">
        {hardware ? formatBytes(fastestDrive) : 'Unavailable'}
      </p>
      <p class="text-fg-muted mt-0.5 text-xs">
        {hardware ? `${hardware.storage.length} physical drive(s)` : 'No storage data'}
      </p>
    </button>
    <button
      type="button"
      class="border-border bg-surface hover:bg-surface-muted shadow-brutal-sm border-2 p-4 text-left transition-colors"
      onclick={() => onNavigate('network')}
    >
      <p class="gop-label">Network</p>
      <p class="text-fg mt-2 text-base font-semibold">
        {hardware?.network.adapters.length ?? 'Unavailable'}
      </p>
      <p class="text-fg-muted mt-0.5 truncate text-xs">
        {hardware?.network.adapters.map((a) => a.name).join(', ') || 'No adapters detected'}
      </p>
    </button>
  </section>

  <div class="grid gap-5 lg:grid-cols-5">
    <section class="gop-card lg:col-span-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <span
            class="bg-surface-muted text-fg-muted flex size-8 items-center justify-center rounded-lg"
          >
            <Activity size={16} />
          </span>
          <div>
            <h2 class="gop-section-title">Live performance</h2>
            <p class="text-fg-muted text-xs">Polls the same stateful collector every 2 seconds</p>
          </div>
        </div>
        <button type="button" class="gop-btn text-xs" onclick={() => onNavigate('performance')}>
          Open monitor
          <ArrowRight size={13} />
        </button>
      </div>

      {#if perf}
        <div class="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-4">
          <button
            type="button"
            class="gop-card-tight hover:bg-surface-muted flex flex-col items-center justify-center py-3 transition-colors"
            onclick={() => onNavigate('cpu')}
            aria-label="Open CPU explorer"
          >
            <RingGauge
              value={perf.cpu.usage_percent}
              label="CPU"
              sublabel={perf.cpu.current_mhz !== null
                ? `${formatMhz(perf.cpu.current_mhz)}${
                    perf.cpu.temperature_c !== null
                      ? ` · ${perf.cpu.temperature_c.toFixed(0)}°C`
                      : ''
                  }`
                : 'Clock unavailable'}
              tone={pressureTone(perf.cpu.usage_percent)}
            />
          </button>
          <button
            type="button"
            class="gop-card-tight hover:bg-surface-muted flex flex-col items-center justify-center py-3 transition-colors"
            onclick={() => onNavigate('ram')}
            aria-label="Open memory explorer"
          >
            <RingGauge
              value={perf.memory.usage_percent}
              label="Memory"
              sublabel={`${formatBytes(perf.memory.used_bytes)} / ${formatBytes(
                perf.memory.total_bytes,
              )}`}
              tone={pressureTone(perf.memory.usage_percent)}
            />
          </button>
          <button
            type="button"
            class="gop-card-tight hover:bg-surface-muted flex flex-col items-center justify-center py-3 transition-colors"
            onclick={() => onNavigate('storage')}
            aria-label="Open storage explorer"
          >
            <RingGauge
              value={storageUsage?.percent ?? null}
              label="Storage"
              sublabel={storageUsage
                ? `${formatBytes(storageUsage.used)} / ${formatBytes(storageUsage.total)}`
                : 'No partition usage'}
              tone={pressureTone(storageUsage?.percent ?? null)}
            />
          </button>
          {#if batteryPercent !== null}
            <button
              type="button"
              class="gop-card-tight hover:bg-surface-muted flex flex-col items-center justify-center py-3 transition-colors"
              onclick={() => onNavigate('peripherals')}
              aria-label="Open peripherals and battery"
            >
              <RingGauge
                value={batteryPercent}
                label="Battery"
                sublabel={hardware?.battery.state ?? 'charge'}
                tone={batteryPercent <= 15 ? 'danger' : batteryPercent <= 30 ? 'warn' : 'accent'}
              />
            </button>
          {:else}
            <button
              type="button"
              class="gop-card-tight hover:bg-surface-muted flex flex-col items-center justify-center py-3 transition-colors"
              onclick={() => onNavigate('ram')}
              aria-label="Open memory and swap details"
            >
              <RingGauge
                value={swapPercent}
                label="Swap"
                sublabel={perf.memory.swap_total_bytes > 0
                  ? `${formatBytes(perf.memory.swap_used_bytes)} / ${formatBytes(
                      perf.memory.swap_total_bytes,
                    )}`
                  : 'Not configured'}
                tone={pressureTone(swapPercent)}
              />
            </button>
          {/if}
        </div>

        <div class="mt-3 grid gap-2 sm:grid-cols-3">
          <div class="gop-card-tight">
            <p class="gop-label">Disk I/O</p>
            <p class="text-fg mt-1 text-sm font-semibold">
              R {formatRate(perf.disk_io.read_bytes_per_sec)}
            </p>
            <p class="text-fg-muted text-xs">
              W {formatRate(perf.disk_io.write_bytes_per_sec)}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Network</p>
            <p class="text-fg mt-1 text-sm font-semibold">
              ↓ {formatRate(perf.network.rx_bytes_per_sec)}
            </p>
            <p class="text-fg-muted text-xs">
              ↑ {formatRate(perf.network.tx_bytes_per_sec)}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Thermals &amp; sensors</p>
            <p class="text-fg mt-1 text-sm font-semibold">
              {perf.cpu.temperature_c !== null
                ? `${perf.cpu.temperature_c.toFixed(1)} °C CPU`
                : 'CPU temp unavailable'}
            </p>
            <p class="text-fg-muted text-xs">
              {perf.sensors.temperatures.length + perf.sensors.fans.length} sensor reading(s)
            </p>
          </div>
        </div>
      {:else if loading}
        <div class="mt-4">
          <LoadingState
            compact
            bare
            title="Waiting for the first performance sample"
            steps={['Sampling CPU, memory, disk, and network counters…']}
          />
        </div>
      {:else}
        <p class="text-fg-muted mt-4 text-sm">
          Performance samples are not available in this context.
        </p>
      {/if}
    </section>

    <div class="space-y-5 lg:col-span-2">
      <section class="gop-card">
        <h2 class="gop-section-title">Rust core bridge</h2>
        <p class="text-fg-muted mt-0.5 text-xs">IPC · read-only telemetry for this page</p>
        <div class="mt-3">
          {#if appInfo.status === 'ready'}
            <dl class="gop-kv">
              <div>
                <dt>Product</dt>
                <dd>{appInfo.info.name} {appInfo.info.version}</dd>
              </div>
              <div>
                <dt>Build</dt>
                <dd>{appInfo.info.phase}</dd>
              </div>
            </dl>
          {:else if appInfo.status === 'unavailable'}
            <p class="text-fg-muted text-xs leading-relaxed">{appInfo.reason}</p>
            <button type="button" class="gop-btn mt-3 text-xs" onclick={onRetry}>
              <RotateCcw size={13} />
              Retry bridge check
            </button>
          {:else}
            <p class="text-fg-muted text-sm">Checking the Rust core…</p>
          {/if}
        </div>
      </section>

      <section class="gop-card">
        <h2 class="gop-section-title">Quick actions</h2>
        <div class="mt-3 flex flex-wrap gap-2">
          <button type="button" class="gop-btn text-xs" onclick={() => onNavigate('checkup')}>
            Laptop checkup
          </button>
          <button
            type="button"
            class="gop-btn text-xs"
            onclick={() => onNavigate('driver-manager')}
          >
            Firmware updates
          </button>
          <button type="button" class="gop-btn text-xs" onclick={() => onNavigate('test-lab')}>
            Test keyboard, display &amp; audio
          </button>
          <button
            type="button"
            class="gop-btn text-xs"
            onclick={() => onNavigate('space-analyzer')}
          >
            Analyze disk space
          </button>
          <button
            type="button"
            class="gop-btn text-xs"
            onclick={() => onNavigate('security-center')}
          >
            Security audit
          </button>
          <button type="button" class="gop-btn text-xs" onclick={() => onNavigate('driver-scan')}>
            Scan drivers
          </button>
          <button type="button" class="gop-btn text-xs" onclick={() => onNavigate('reports')}>
            Export report
          </button>
        </div>
      </section>
    </div>
  </div>

  <section class="grid gap-3 sm:grid-cols-3" aria-label="Safety baseline">
    <div class="gop-card-tight">
      <div class="flex items-center gap-2">
        <ShieldCheck size={16} class="text-accent" />
        <h3 class="text-fg text-sm font-semibold">Least privilege</h3>
      </div>
      <p class="text-fg-muted mt-1.5 text-xs leading-relaxed">
        {system?.permission.summary ?? 'Privilege context is reported by the platform adapter.'}
      </p>
    </div>
    <div class="gop-card-tight">
      <div class="flex items-center gap-2">
        <Lock size={16} class="text-accent" />
        <h3 class="text-fg text-sm font-semibold">No arbitrary shell</h3>
      </div>
      <p class="text-fg-muted mt-1.5 text-xs leading-relaxed">
        The UI reaches an explicit command allowlist. Destructive actions require approval.
      </p>
    </div>
    <div class="gop-card-tight">
      <div class="flex items-center gap-2">
        <Terminal size={16} class="text-accent" />
        <h3 class="text-fg text-sm font-semibold">No telemetry</h3>
      </div>
      <p class="text-fg-muted mt-1.5 text-xs leading-relaxed">
        Nothing leaves the device and no account is required. Host identifiers are redacted in
        reports by default.
      </p>
    </div>
  </section>
</div>
