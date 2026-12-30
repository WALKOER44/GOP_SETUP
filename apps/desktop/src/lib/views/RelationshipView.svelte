<script lang="ts">
  import { onMount } from 'svelte';
  import { asMessage, fetchHardwareSnapshot, isTauriRuntime } from '../api';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import { formatBytes } from '../format';
  import type { HardwareSnapshot } from '../types';

  let snapshot = $state<HardwareSnapshot | null>(null);
  let error = $state<string | null>(null);

  async function load(): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to build the relationship map.';
      return;
    }
    try {
      snapshot = await fetchHardwareSnapshot();
      error = null;
    } catch (err) {
      if (!snapshot) error = asMessage(err);
    }
  }

  onMount(() => startPolling(load, LIVE_INTERVALS.normal));

  let memoryPercent = $derived(
    snapshot && snapshot.memory.total_bytes > 0
      ? (snapshot.memory.used_bytes / snapshot.memory.total_bytes) * 100
      : null,
  );
</script>

<div class="space-y-5">
  <div>
    <h2 class="text-fg text-xl font-semibold tracking-tight">Hardware Relationship View</h2>
    <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
      A diagram of only the relationships the OS exposes: the platform adapter binds every
      collector, while each device belongs to the bus or subsystem reported by sysfs/procfs. Unknown
      links are not drawn.
    </p>
  </div>

  {#if error}
    <div
      class="border-border bg-surface-muted/60 text-fg rounded-xl border border-dashed p-4 text-sm"
    >
      {error}
    </div>
  {/if}

  {#if snapshot}
    <section class="gop-card overflow-x-auto">
      <div class="flex min-w-[760px] flex-col items-center gap-4">
        <div class="border-accent/40 bg-accent-soft rounded-xl border px-5 py-3 text-center">
          <p class="text-fg text-sm font-semibold">
            {snapshot.motherboard.product_name ?? 'This computer'}
          </p>
          <p class="text-fg-muted text-xs">
            {snapshot.motherboard.system_vendor ?? 'Unknown vendor'} · BIOS {snapshot.motherboard
              .bios_version ?? 'Unavailable'}
          </p>
        </div>
        <div class="bg-border h-6 w-px"></div>
        <div class="border-border bg-surface-muted rounded-xl border px-5 py-2 text-center">
          <p class="text-fg text-sm font-semibold">Linux platform adapter</p>
          <p class="text-fg-muted text-xs">/proc · /sys · syscalls · powertools</p>
        </div>
        <div class="bg-border h-6 w-px"></div>

        <div class="grid w-full grid-cols-4 gap-3">
          <div class="gop-card-tight">
            <div class="flex items-center justify-between gap-2">
              <p class="text-fg text-xs font-semibold">CPU</p>
              <StatusBadge status={snapshot.cpu.status} />
            </div>
            <p class="text-fg-muted mt-2 text-xs">{snapshot.cpu.model ?? 'Unavailable'}</p>
            <p class="text-fg-muted mt-1 text-xs">{snapshot.cpu.logical_threads} threads</p>
          </div>
          <div class="gop-card-tight">
            <div class="flex items-center justify-between gap-2">
              <p class="text-fg text-xs font-semibold">Memory bus</p>
              <StatusBadge status={snapshot.memory.status} />
            </div>
            <p class="text-fg-muted mt-2 text-xs">
              {formatBytes(snapshot.memory.total_bytes)} total
            </p>
            <p class="text-fg-muted mt-1 text-xs">
              {memoryPercent !== null ? `${memoryPercent.toFixed(0)}% used` : 'Usage unavailable'}
            </p>
          </div>
          <div class="gop-card-tight">
            <div class="flex items-center justify-between gap-2">
              <p class="text-fg text-xs font-semibold">PCI / GPU</p>
              <StatusBadge status={snapshot.gpus.length ? 'ok' : 'missing'} />
            </div>
            <p class="text-fg-muted mt-2 text-xs">
              {#each snapshot.gpus as gpu (gpu.id)}<span class="block">{gpu.name}</span>{:else}No
                GPU detected{/each}
            </p>
          </div>
          <div class="gop-card-tight">
            <div class="flex items-center justify-between gap-2">
              <p class="text-fg text-xs font-semibold">Storage</p>
              <StatusBadge status={snapshot.storage.length ? 'ok' : 'unavailable'} />
            </div>
            {#each snapshot.storage as drive (drive.id)}
              <p class="text-fg-muted mt-2 text-xs">
                {drive.id} · {drive.interface} · {formatBytes(drive.size_bytes)}
              </p>
            {:else}
              <p class="text-fg-muted mt-2 text-xs">No drives detected</p>
            {/each}
          </div>
          <div class="gop-card-tight">
            <div class="flex items-center justify-between gap-2">
              <p class="text-fg text-xs font-semibold">Network</p>
              <StatusBadge status={snapshot.network.status} />
            </div>
            {#each snapshot.network.adapters as adapter (adapter.name)}
              <p class="text-fg-muted mt-2 text-xs">
                {adapter.name} · {adapter.kind} · {adapter.operstate}
              </p>
            {/each}
          </div>
          <div class="gop-card-tight">
            <div class="flex items-center justify-between gap-2">
              <p class="text-fg text-xs font-semibold">Display connectors</p>
              <StatusBadge status={snapshot.displays.length ? 'ok' : 'unavailable'} />
            </div>
            {#each snapshot.displays.slice(0, 4) as display (display.connector)}
              <p class="text-fg-muted mt-2 text-xs">
                {display.connector} · {display.connected ? 'connected' : 'disconnected'}
              </p>
            {:else}
              <p class="text-fg-muted mt-2 text-xs">No connectors</p>
            {/each}
          </div>
          <div class="gop-card-tight">
            <div class="flex items-center justify-between gap-2">
              <p class="text-fg text-xs font-semibold">USB</p>
              <StatusBadge status={snapshot.usb.length ? 'ok' : 'unavailable'} />
            </div>
            {#each snapshot.usb.slice(0, 4) as device (device.id)}
              <p class="text-fg-muted mt-2 text-xs">
                {device.name ?? device.id} ({device.vendor_id}:{device.product_id})
              </p>
            {:else}
              <p class="text-fg-muted mt-2 text-xs">No USB devices</p>
            {/each}
          </div>
          <div class="gop-card-tight">
            <div class="flex items-center justify-between gap-2">
              <p class="text-fg text-xs font-semibold">Power</p>
              <StatusBadge status={snapshot.battery.status} />
            </div>
            <p class="text-fg-muted mt-2 text-xs">
              {snapshot.battery.present
                ? `${snapshot.battery.capacity_percent?.toFixed(0) ?? '?'}% · ${snapshot.battery.state ?? 'state unknown'}`
                : 'No battery detected'}
            </p>
          </div>
        </div>
      </div>
    </section>
  {/if}
</div>
