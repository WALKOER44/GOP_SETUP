<script lang="ts">
  import { Info, RefreshCw } from '@lucide/svelte';

  import { asMessage, isTauriRuntime, scanDrivers } from '../api';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import LoadingState from '../components/LoadingState.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import type { NavItem } from '../nav';
  import type { DriverScan } from '../types';

  interface Props {
    item: NavItem;
  }

  let { item }: Props = $props();
  let section = $derived(item.id);

  let scan = $state<DriverScan | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let filter = $state('');

  async function load(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to inventory devices and drivers.';
      return;
    }
    if (!silent) {
      loading = true;
      error = null;
    }
    try {
      scan = await scanDrivers();
      error = null;
    } catch (err) {
      if (!silent || !scan) error = asMessage(err);
    } finally {
      if (!silent) loading = false;
    }
  }

  $effect(() => {
    if (section === 'driver-history') return;
    return startPolling(() => load(scan !== null), LIVE_INTERVALS.slow);
  });

  let filtered = $derived.by(() => {
    if (!scan) return [];
    const needle = filter.trim().toLowerCase();
    if (!needle) return scan.devices;
    return scan.devices.filter((device) =>
      [device.name, device.driver ?? '', device.vendor_id ?? '', device.device_id ?? '', device.bus]
        .join(' ')
        .toLowerCase()
        .includes(needle),
    );
  });

  let missingDevices = $derived(scan?.devices.filter((device) => !device.driver) ?? []);
  let boundDevices = $derived(scan?.devices.filter((device) => Boolean(device.driver)) ?? []);
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-semibold tracking-tight">{item.label}</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">{item.summary}</p>
    </div>
    {#if section !== 'driver-history'}
      <button type="button" class="gop-btn text-xs" onclick={() => void load()} disabled={loading}>
        <RefreshCw size={13} class={loading ? 'animate-spin' : ''} /> Refresh
      </button>
    {/if}
  </div>

  {#if section === 'driver-history'}
    <section class="gop-card">
      <h3 class="gop-section-title">Driver history</h3>
      <p class="text-fg-muted mt-2 text-sm leading-relaxed">
        No driver packages have been downloaded, verified, or installed by this build. GOP only
        installs drivers from a signed catalog after explicit approval; because no catalog is
        configured yet, the installation history is empty. Installed kernel drivers bound to
        hardware are read live from sysfs on the Driver Scan screen.
      </p>
      <p class="text-fg-muted mt-3 text-xs">
        When installation ships, this log will record the package source, checksum verification,
        selected hardware ID, compatibility match, result, and recovery guidance.
      </p>
    </section>
  {:else}
    {#if error}
      <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
        <p class="text-fg flex items-start gap-2">
          <Info size={16} class="text-fg-muted mt-0.5 shrink-0" />{error}
        </p>
      </div>
    {/if}

    {#if !isTauriRuntime()}
      <p class="text-fg-muted text-sm">Launch the desktop shell to scan devices.</p>
    {:else if loading && !scan}
      <LoadingState
        title="Scanning drivers"
        steps={[
          'Reading PCI and USB devices from sysfs…',
          'Matching bound kernel modules…',
          'Checking driver catalog availability…',
        ]}
        hint="Read-only inventory. GOP installs drivers only from a signed catalog after explicit approval."
        skeleton
      />
    {/if}

    {#if scan}
      {#if loading}
        <LoadingState
          compact
          title="Refreshing driver inventory"
          steps={[
            'Re-reading PCI and USB devices…',
            'Updating bound kernel modules…',
            'Refreshing catalog status…',
          ]}
        />
      {/if}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Catalog status</h3>
          <StatusBadge status={scan.catalog_status} label="Online catalog unavailable" />
        </div>
        <p class="text-fg-muted mt-2 text-xs leading-relaxed">{scan.catalog_note}</p>
      </section>

      {#if section === 'driver-scan'}
        <section class="grid grid-cols-2 gap-3 sm:grid-cols-3">
          <div class="gop-card-tight">
            <p class="gop-label">Devices inventoried</p>
            <p class="text-fg mt-1 text-xl font-semibold">{scan.total}</p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">With bound driver</p>
            <p class="text-fg mt-1 text-xl font-semibold">
              {scan.total - scan.missing_driver_count}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Without driver</p>
            <p class="text-fg mt-1 text-xl font-semibold">{scan.missing_driver_count}</p>
          </div>
        </section>

        <section class="gop-card">
          <div class="flex flex-wrap items-center justify-between gap-3">
            <h3 class="gop-section-title">Hardware IDs</h3>
            <input
              class="gop-input w-full sm:w-64"
              placeholder="Filter by name, driver, device ID…"
              bind:value={filter}
            />
          </div>
          <div class="mt-3 overflow-x-auto">
            <table class="gop-table">
              <thead>
                <tr>
                  <th>Device</th><th>Bus / ID</th><th>Hardware ID</th><th>Class</th><th>
                    Driver
                  </th><th>Version</th><th>Status</th>
                </tr>
              </thead>
              <tbody>
                {#each filtered as device (device.bus + ':' + device.id)}
                  <tr>
                    <td>
                      <div class="font-medium">{device.name}</div>
                      {#if device.vendor}<div class="text-fg-muted text-xs">
                          {device.vendor}
                        </div>{/if}
                      {#each device.notes as note, index (index)}
                        <div class="text-fg-muted mt-0.5 text-[11px]">{note}</div>
                      {/each}
                    </td>
                    <td class="font-mono text-xs">{device.bus} {device.id}</td>
                    <td class="font-mono text-xs">
                      {device.vendor_id ?? '????'}:{device.device_id ?? '????'}
                    </td>
                    <td class="text-xs">{device.class ?? 'Unavailable'}</td>
                    <td class="font-mono text-xs">{device.driver ?? 'None bound'}</td>
                    <td class="font-mono text-xs">{device.module_version ?? 'Unavailable'}</td>
                    <td><StatusBadge status={device.status} /></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
          {#if filtered.length === 0}
            <p class="text-fg-muted mt-3 text-sm">
              {scan.total === 0
                ? 'No PCI or USB devices were exposed by sysfs.'
                : 'No devices match the filter.'}
            </p>
          {/if}
        </section>
      {:else}
        <div class="grid gap-4 lg:grid-cols-2">
          <section class="gop-card">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <h3 class="gop-section-title">Devices needing attention ({missingDevices.length})</h3>
              <StatusBadge status={missingDevices.length ? 'attention' : 'ok'} />
            </div>
            {#if missingDevices.length}
              <ul class="mt-3 space-y-2">
                {#each missingDevices as device (device.bus + ':' + device.id)}
                  <li class="border-border bg-surface-muted rounded-lg border p-3">
                    <p class="text-fg text-sm font-medium">{device.name}</p>
                    <p class="text-fg-muted font-mono text-xs">
                      {device.bus}
                      {device.id} · {device.vendor_id ?? '????'}:{device.device_id ?? '????'}
                    </p>
                    <p class="text-fg-muted mt-1 text-xs">{device.class ?? 'Class unavailable'}</p>
                  </li>
                {/each}
              </ul>
            {:else}
              <p class="text-fg-muted mt-2 text-sm">
                Every inventoried device has a kernel driver bound.
              </p>
            {/if}
          </section>
          <section class="gop-card">
            <h3 class="gop-section-title">Bound kernel drivers ({boundDevices.length})</h3>
            <ul class="mt-3 space-y-2">
              {#each boundDevices as device (device.bus + ':' + device.id)}
                <li
                  class="border-border bg-surface-muted flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2"
                >
                  <span class="min-w-0">
                    <span class="text-fg block truncate text-sm">{device.name}</span>
                    <span class="text-fg-muted font-mono text-xs">{device.driver}</span>
                  </span>
                  <span class="text-fg-muted font-mono text-xs">
                    {device.module_version ?? 'version not exposed'}
                  </span>
                </li>
              {/each}
            </ul>
          </section>
        </div>
        <section class="gop-card">
          <h3 class="gop-section-title">Recommendations</h3>
          <p class="text-fg-muted mt-2 text-sm leading-relaxed">
            No driver installation or update is offered here. This build has no signed catalog or
            compatibility data source, so GOP will not recommend packages based on model names or
            guesswork. Use your distribution's official driver tooling for missing devices.
          </p>
        </section>
      {/if}
    {/if}
  {/if}
</div>
