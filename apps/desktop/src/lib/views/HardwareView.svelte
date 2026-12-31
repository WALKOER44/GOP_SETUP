<script lang="ts">
  import { onMount } from 'svelte';
  import { Info, RefreshCw } from '@lucide/svelte';

  import { asMessage, fetchHardwareSnapshot, isTauriRuntime } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import {
    formatBytes,
    formatMhz,
    formatNumber,
    formatPercent,
    formatTimestamp,
    statusLabel,
  } from '../format';
  import type { NavItem } from '../nav';
  import type { HardwareSnapshot } from '../types';

  interface Props {
    item: NavItem;
  }

  let { item }: Props = $props();

  let snapshot = $state<HardwareSnapshot | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);

  async function load(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      loading = false;
      error = 'Launch the GOP desktop shell to read hardware data.';
      return;
    }
    if (!silent) {
      loading = true;
      error = null;
    }
    try {
      snapshot = await fetchHardwareSnapshot();
      error = null;
    } catch (err) {
      if (!silent || !snapshot) error = asMessage(err);
    } finally {
      if (!silent) loading = false;
    }
  }

  onMount(() => startPolling(() => load(snapshot !== null), LIVE_INTERVALS.slow));

  let section = $derived(item.id);
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-semibold tracking-tight">{item.label}</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">{item.summary}</p>
    </div>
    <button type="button" class="gop-btn text-xs" onclick={() => void load()} disabled={loading}>
      <RefreshCw size={13} class={loading ? 'animate-spin' : ''} />
      Refresh
    </button>
  </div>

  {#if loading && !snapshot}
    <LoadingState
      title="Reading hardware inventory"
      steps={[
        'Querying CPU, memory, and storage interfaces…',
        'Reading battery, sensors, and motherboard data…',
        'Assembling hardware snapshot…',
      ]}
      hint="Read-only collection from OS interfaces — nothing is modified."
      skeleton
    />
  {:else if error && !snapshot}
    <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
      <p class="text-fg flex items-start gap-2">
        <Info size={16} class="text-fg-muted mt-0.5 shrink-0" />
        {error}
      </p>
    </div>
  {:else if snapshot}
    {#if loading}
      <LoadingState
        compact
        title="Refreshing hardware inventory"
        steps={['Re-reading OS interfaces…', 'Updating battery and sensor data…']}
      />
    {/if}
    {#if section === 'cpu'}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Processor</h3>
          <StatusBadge status={snapshot.cpu.status} />
        </div>
        <dl class="gop-kv mt-4 sm:grid-cols-2">
          <div>
            <dt>Model</dt>
            <dd>{snapshot.cpu.model ?? 'Unavailable'}</dd>
          </div>
          <div>
            <dt>Vendor</dt>
            <dd>{snapshot.cpu.vendor ?? 'Unavailable'}</dd>
          </div>
          <div>
            <dt>Architecture</dt>
            <dd>{snapshot.cpu.architecture}</dd>
          </div>
          <div>
            <dt>Topology</dt>
            <dd>
              {snapshot.cpu.physical_cores ?? 'Unavailable'} physical · {snapshot.cpu
                .logical_threads}
              logical
            </dd>
          </div>
          <div>
            <dt>Base clock</dt>
            <dd>{formatMhz(snapshot.cpu.base_clock_mhz)}</dd>
          </div>
          <div>
            <dt>Current clock</dt>
            <dd>{formatMhz(snapshot.cpu.current_clock_mhz)}</dd>
          </div>
          <div>
            <dt>Maximum clock</dt>
            <dd>{formatMhz(snapshot.cpu.max_clock_mhz)}</dd>
          </div>
        </dl>
        {#if snapshot.cpu.notes.length}
          <ul class="text-fg-muted mt-3 space-y-1 text-xs">
            {#each snapshot.cpu.notes as note, index (index)}
              <li>• {note}</li>
            {/each}
          </ul>
        {/if}
      </section>

      <section class="gop-card">
        <h3 class="gop-section-title">Cache hierarchy</h3>
        {#if snapshot.cpu.caches.length}
          <table class="gop-table mt-3">
            <thead>
              <tr><th>Level</th><th>Type</th><th>Size</th><th>Shared with CPUs</th></tr>
            </thead>
            <tbody>
              {#each snapshot.cpu.caches as cache, index (index)}
                <tr>
                  <td>L{cache.level}</td>
                  <td>{cache.kind}</td>
                  <td>{formatBytes(cache.size_bytes)}</td>
                  <td class="font-mono text-xs">{cache.shared_with || '—'}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <p class="text-fg-muted mt-2 text-sm">Cache data is not exposed by this system.</p>
        {/if}
      </section>

      <section class="gop-card">
        <h3 class="gop-section-title">Instruction set flags</h3>
        {#if snapshot.cpu.flags.length}
          <div class="mt-3 flex flex-wrap gap-1.5">
            {#each snapshot.cpu.flags as flag, index (index)}
              <span
                class="border-border bg-surface-muted rounded-md border px-1.5 py-0.5 font-mono text-[11px]"
              >
                {flag}
              </span>
            {/each}
          </div>
        {:else}
          <p class="text-fg-muted mt-2 text-sm">CPU flags are not exposed by this system.</p>
        {/if}
      </section>
    {:else if section === 'gpu'}
      {#if snapshot.gpus.length}
        <div class="grid gap-4 lg:grid-cols-2">
          {#each snapshot.gpus as gpu (gpu.id)}
            <section class="gop-card">
              <div class="flex flex-wrap items-start justify-between gap-2">
                <div>
                  <h3 class="gop-section-title">{gpu.name}</h3>
                  <p class="text-fg-muted text-xs capitalize">{gpu.gpu_type} GPU</p>
                </div>
                <StatusBadge status={gpu.status} />
              </div>
              <dl class="gop-kv mt-4">
                <div>
                  <dt>Vendor ID / Device ID</dt>
                  <dd>{gpu.vendor_id ?? '—'}:{gpu.device_id ?? '—'}</dd>
                </div>
                <div>
                  <dt>Driver</dt>
                  <dd>{gpu.driver ?? 'Unavailable'}</dd>
                </div>
                <div>
                  <dt>Driver version</dt>
                  <dd>{gpu.driver_version ?? 'Unavailable'}</dd>
                </div>
                <div>
                  <dt>VRAM</dt>
                  <dd>{gpu.vram_bytes !== null ? formatBytes(gpu.vram_bytes) : 'Unavailable'}</dd>
                </div>
                <div>
                  <dt>Temperature</dt>
                  <dd>
                    {gpu.temperature_c !== null
                      ? `${gpu.temperature_c.toFixed(1)} °C`
                      : 'Unavailable'}
                  </dd>
                </div>
              </dl>
              {#if gpu.notes.length}
                <ul class="text-fg-muted mt-3 space-y-1 text-xs">
                  {#each gpu.notes as note, index (index)}<li>• {note}</li>{/each}
                </ul>
              {/if}
            </section>
          {/each}
        </div>
      {:else}
        <p class="text-fg-muted text-sm">No GPU was detected through DRM/sysfs.</p>
      {/if}
    {:else if section === 'ram'}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Memory</h3>
          <StatusBadge status={snapshot.memory.status} />
        </div>
        <dl class="gop-kv mt-4 sm:grid-cols-2">
          <div>
            <dt>Total</dt>
            <dd>{formatBytes(snapshot.memory.total_bytes)}</dd>
          </div>
          <div>
            <dt>Used</dt>
            <dd>{formatBytes(snapshot.memory.used_bytes)}</dd>
          </div>
          <div>
            <dt>Available</dt>
            <dd>{formatBytes(snapshot.memory.available_bytes)}</dd>
          </div>
          <div>
            <dt>Usage</dt>
            <dd>
              {formatPercent(
                snapshot.memory.total_bytes
                  ? (snapshot.memory.used_bytes / snapshot.memory.total_bytes) * 100
                  : null,
              )}
            </dd>
          </div>
          <div>
            <dt>Swap total</dt>
            <dd>{formatBytes(snapshot.memory.swap_total_bytes)}</dd>
          </div>
          <div>
            <dt>Swap free</dt>
            <dd>{formatBytes(snapshot.memory.swap_free_bytes)}</dd>
          </div>
        </dl>
      </section>
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Modules and slots</h3>
          <StatusBadge status={snapshot.memory.modules_status} />
        </div>
        {#if snapshot.memory.modules.length}
          <table class="gop-table mt-3">
            <thead>
              <tr><th>Slot</th><th>Size</th><th>Type</th><th>Speed</th><th>Maker</th></tr>
            </thead>
            <tbody>
              {#each snapshot.memory.modules as module, index (index)}
                <tr>
                  <td>{module.locator}</td>
                  <td>
                    {module.size_bytes !== null ? formatBytes(module.size_bytes) : 'Unavailable'}
                  </td>
                  <td>{module.kind ?? 'Unavailable'}</td>
                  <td>{module.speed_mt_s ? `${module.speed_mt_s} MT/s` : 'Unavailable'}</td>
                  <td>{module.manufacturer ?? 'Unavailable'}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <p class="text-fg-muted mt-2 text-sm">
            {snapshot.memory.modules_note ?? 'No module-level memory data available.'}
          </p>
        {/if}
      </section>
    {:else if section === 'storage'}
      {#if snapshot.storage.length}
        <div class="space-y-4">
          {#each snapshot.storage as drive (drive.id)}
            <section class="gop-card">
              <div class="flex flex-wrap items-start justify-between gap-2">
                <div>
                  <h3 class="gop-section-title">
                    {drive.vendor ?? ''}
                    {drive.model ?? drive.id}
                  </h3>
                  <p class="text-fg-muted text-xs">
                    {drive.id} · {drive.interface} · {formatBytes(drive.size_bytes)}
                    {#if drive.rotational !== null}
                      · {drive.rotational ? 'HDD' : 'SSD'}
                    {/if}
                    {#if drive.removable}· removable{/if}
                  </p>
                </div>
                <StatusBadge status={drive.status} />
              </div>
              {#if drive.partitions.length}
                <table class="gop-table mt-3">
                  <thead>
                    <tr>
                      <th>Partition</th><th>Filesystem</th><th>Mount</th><th>Size</th><th>
                        Used
                      </th><th>Status</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each drive.partitions as part (part.name)}
                      <tr>
                        <td class="font-mono text-xs">{part.name}</td>
                        <td>{part.filesystem ?? '—'}</td>
                        <td class="font-mono text-xs">{part.mount_point ?? 'Not mounted'}</td>
                        <td>
                          {part.size_bytes !== null ? formatBytes(part.size_bytes) : 'Unavailable'}
                        </td>
                        <td>
                          {part.used_bytes !== null ? formatBytes(part.used_bytes) : 'Unavailable'}
                        </td>
                        <td><StatusBadge status={part.status} /></td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              {:else}
                <p class="text-fg-muted mt-3 text-sm">No partitions were exposed for this drive.</p>
              {/if}
              <div
                class="border-border mt-3 flex flex-wrap items-center gap-2 border-t pt-3 text-xs"
              >
                <StatusBadge status={drive.smart_status} label="SMART" />
                <span class="text-fg-muted">{drive.smart_note}</span>
              </div>
            </section>
          {/each}
        </div>
      {:else}
        <p class="text-fg-muted text-sm">No physical block devices were detected.</p>
      {/if}
    {:else if section === 'network'}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Connections</h3>
          <StatusBadge status={snapshot.network.status} />
        </div>
        <dl class="gop-kv mt-4 sm:grid-cols-2">
          <div>
            <dt>Default gateway</dt>
            <dd>{snapshot.network.gateway ?? 'Unavailable'}</dd>
          </div>
          <div>
            <dt>DNS servers</dt>
            <dd>{snapshot.network.dns_servers.join(', ') || 'Unavailable'}</dd>
          </div>
        </dl>
        <ul class="text-fg-muted mt-3 space-y-1 text-xs">
          {#each snapshot.network.notes as note, index (index)}<li>• {note}</li>{/each}
        </ul>
      </section>
      <div class="grid gap-4 lg:grid-cols-2">
        {#each snapshot.network.adapters as adapter (adapter.name)}
          <section class="gop-card">
            <div class="flex flex-wrap items-start justify-between gap-2">
              <div>
                <h3 class="gop-section-title">{adapter.name}</h3>
                <p class="text-fg-muted text-xs">{adapter.kind} · {adapter.operstate}</p>
              </div>
              <StatusBadge status={adapter.status} />
            </div>
            <dl class="gop-kv mt-4">
              <div>
                <dt>IPv4</dt>
                <dd>{adapter.ipv4.join(', ') || 'Unavailable'}</dd>
              </div>
              <div>
                <dt>IPv6</dt>
                <dd>{adapter.ipv6.join(', ') || 'Unavailable'}</dd>
              </div>
              <div>
                <dt>MAC address</dt>
                <dd>{adapter.mac ?? 'Unavailable'}</dd>
              </div>
              <div>
                <dt>Link speed</dt>
                <dd>{adapter.speed_mbps ? `${adapter.speed_mbps} Mbps` : 'Unavailable'}</dd>
              </div>
              <div>
                <dt>MTU</dt>
                <dd>{adapter.mtu ?? 'Unavailable'}</dd>
              </div>
              <div>
                <dt>Driver</dt>
                <dd>{adapter.driver ?? 'Unavailable'}</dd>
              </div>
              {#if adapter.signal_dbm !== null}
                <div>
                  <dt>Signal</dt>
                  <dd>{adapter.signal_dbm} dBm</dd>
                </div>
              {/if}
            </dl>
          </section>
        {/each}
      </div>
    {:else if section === 'motherboard'}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">System &amp; board</h3>
          <StatusBadge status={snapshot.motherboard.status} />
        </div>
        <dl class="gop-kv mt-4 sm:grid-cols-2">
          <div>
            <dt>System vendor</dt>
            <dd>{snapshot.motherboard.system_vendor ?? 'Unavailable'}</dd>
          </div>
          <div>
            <dt>Product</dt>
            <dd>
              {snapshot.motherboard.product_name ?? 'Unavailable'}
              {snapshot.motherboard.product_version ?? ''}
            </dd>
          </div>
          <div>
            <dt>Board vendor</dt>
            <dd>{snapshot.motherboard.board_vendor ?? 'Unavailable'}</dd>
          </div>
          <div>
            <dt>Board</dt>
            <dd>
              {snapshot.motherboard.board_name ?? 'Unavailable'}
              {snapshot.motherboard.board_version ?? ''}
            </dd>
          </div>
          <div>
            <dt>BIOS vendor</dt>
            <dd>{snapshot.motherboard.bios_vendor ?? 'Unavailable'}</dd>
          </div>
          <div>
            <dt>BIOS version</dt>
            <dd>{snapshot.motherboard.bios_version ?? 'Unavailable'}</dd>
          </div>
          <div>
            <dt>BIOS date</dt>
            <dd>{snapshot.motherboard.bios_date ?? 'Unavailable'}</dd>
          </div>
          <div>
            <dt>Chassis</dt>
            <dd>{snapshot.motherboard.chassis_type ?? 'Unavailable'}</dd>
          </div>
        </dl>
        <ul class="text-fg-muted mt-3 space-y-1 text-xs">
          {#each snapshot.motherboard.notes as note, index (index)}<li>• {note}</li>{/each}
        </ul>
      </section>
    {:else}
      <div class="grid gap-4 lg:grid-cols-2">
        <section class="gop-card">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h3 class="gop-section-title">Battery</h3>
            <StatusBadge status={snapshot.battery.status} />
          </div>
          {#if snapshot.battery.present}
            <dl class="gop-kv mt-4">
              <div>
                <dt>Charge</dt>
                <dd>{formatPercent(snapshot.battery.capacity_percent)}</dd>
              </div>
              <div>
                <dt>State</dt>
                <dd>{snapshot.battery.state ?? 'Unavailable'}</dd>
              </div>
              <div>
                <dt>Health</dt>
                <dd>{formatPercent(snapshot.battery.health_percent, 1)}</dd>
              </div>
              <div>
                <dt>Cycle count</dt>
                <dd>{snapshot.battery.cycle_count ?? 'Unavailable'}</dd>
              </div>
              <div>
                <dt>Energy</dt>
                <dd>
                  {snapshot.battery.energy_full_wh !== null
                    ? `${snapshot.battery.energy_full_wh.toFixed(1)} Wh`
                    : 'Unavailable'}
                  {#if snapshot.battery.energy_full_design_wh !== null}
                    / {snapshot.battery.energy_full_design_wh.toFixed(1)} Wh design
                  {/if}
                </dd>
              </div>
              <div>
                <dt>Manufacturer</dt>
                <dd>{snapshot.battery.manufacturer ?? 'Unavailable'}</dd>
              </div>
              <div>
                <dt>Model</dt>
                <dd>{snapshot.battery.model_name ?? 'Unavailable'}</dd>
              </div>
              <div>
                <dt>Technology</dt>
                <dd>{snapshot.battery.technology ?? 'Unavailable'}</dd>
              </div>
            </dl>
          {:else}
            <p class="text-fg-muted mt-2 text-sm">{snapshot.battery.note}</p>
          {/if}
        </section>

        <section class="gop-card">
          <h3 class="gop-section-title">Displays</h3>
          {#if snapshot.displays.length}
            <table class="gop-table mt-3">
              <thead><tr><th>Connector</th><th>State</th><th>Enabled</th><th>Modes</th></tr></thead>
              <tbody>
                {#each snapshot.displays as display (display.connector)}
                  <tr>
                    <td class="font-mono text-xs">{display.connector}</td>
                    <td>{display.connected ? 'Connected' : 'Disconnected'}</td>
                    <td>
                      {display.enabled === null ? 'Unavailable' : display.enabled ? 'Yes' : 'No'}
                    </td>
                    <td class="font-mono text-xs">{display.modes.slice(0, 3).join(', ') || '—'}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else}
            <p class="text-fg-muted mt-2 text-sm">No DRM connectors were found.</p>
          {/if}
        </section>

        <section class="gop-card">
          <h3 class="gop-section-title">Audio &amp; cameras</h3>
          <p class="gop-label mt-3">Audio devices</p>
          {#if snapshot.audio.length}
            <ul class="text-fg mt-1 space-y-1 text-sm">
              {#each snapshot.audio as card, index (index)}<li>{card}</li>{/each}
            </ul>
          {:else}
            <p class="text-fg-muted mt-1 text-sm">No ALSA cards detected.</p>
          {/if}
          <p class="gop-label mt-4">Cameras</p>
          {#if snapshot.cameras.length}
            <ul class="text-fg mt-1 space-y-1 text-sm">
              {#each snapshot.cameras as camera, index (index)}<li>{camera}</li>{/each}
            </ul>
          {:else}
            <p class="text-fg-muted mt-1 text-sm">No video4linux devices detected.</p>
          {/if}
          <p class="gop-label mt-4">Bluetooth adapters</p>
          {#if snapshot.bluetooth.length}
            <ul class="text-fg mt-1 space-y-1 text-sm">
              {#each snapshot.bluetooth as bt, index (index)}<li>{bt}</li>{/each}
            </ul>
          {:else}
            <p class="text-fg-muted mt-1 text-sm">No Bluetooth devices detected.</p>
          {/if}
        </section>

        <section class="gop-card">
          <h3 class="gop-section-title">USB devices ({snapshot.usb.length})</h3>
          {#if snapshot.usb.length}
            <table class="gop-table mt-3">
              <thead><tr><th>Device</th><th>ID</th><th>Speed</th><th>Status</th></tr></thead>
              <tbody>
                {#each snapshot.usb as device (device.id)}
                  <tr>
                    <td>
                      {device.name ?? 'Unnamed device'}
                      <div class="text-fg-muted text-xs">{device.manufacturer ?? ''}</div>
                    </td>
                    <td class="font-mono text-xs">{device.vendor_id}:{device.product_id}</td>
                    <td>
                      {device.speed_mbps
                        ? `${formatNumber(device.speed_mbps, 1)} Mbps`
                        : 'Unavailable'}
                    </td>
                    <td><StatusBadge status="ok" /></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else}
            <p class="text-fg-muted mt-2 text-sm">No USB devices were exposed in sysfs.</p>
          {/if}
        </section>
      </div>
    {/if}

    <section class="border-border bg-surface-muted/50 rounded-xl border p-4 text-xs">
      <p class="text-fg-muted flex items-center gap-2">
        <Info size={14} />
        Snapshot generated {formatTimestamp(snapshot.generated_at_ms)} · status labels: {statusLabel(
          'ok',
        )}, {statusLabel('permission_required')}, {statusLabel('unavailable')}
      </p>
      <ul class="text-fg-muted mt-2 space-y-1">
        {#each snapshot.notes as note, index (index)}<li>• {note}</li>{/each}
      </ul>
    </section>
  {/if}
</div>
