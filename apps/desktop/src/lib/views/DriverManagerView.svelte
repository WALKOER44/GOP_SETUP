<script lang="ts">
  import { onMount } from 'svelte';
  import { Download, Info, RefreshCw, ShieldCheck } from '@lucide/svelte';

  import {
    asMessage,
    fetchFirmwareStatus,
    installFirmwareUpdate,
    isTauriRuntime,
    refreshFirmwareMetadata,
    refreshFirmwareStatus,
  } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { formatBytes, formatDuration, formatTimestamp } from '../format';
  import { startPolling } from '../poll';
  import type {
    FirmwareInstallResult,
    FirmwareRefreshResult,
    FirmwareStatus,
    FirmwareUpdate,
  } from '../types';

  const AUTO_CHECK_KEY = 'gop.firmware.autoCheck';

  function readAutoCheck(): boolean {
    try {
      if (typeof localStorage === 'undefined') return true;
      return localStorage.getItem(AUTO_CHECK_KEY) !== 'off';
    } catch {
      return true;
    }
  }

  let status = $state<FirmwareStatus | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);

  let autoCheck = $state(readAutoCheck());
  let pendingRefresh = $state(false);
  let refreshing = $state(false);
  let refreshResult = $state<FirmwareRefreshResult | null>(null);
  let refreshError = $state<string | null>(null);

  let pendingInstall = $state<FirmwareUpdate | null>(null);
  let installing = $state<string | null>(null);
  let installResult = $state<FirmwareInstallResult | null>(null);
  let installError = $state<string | null>(null);

  let updates = $derived(status?.updates ?? []);

  function saveAutoCheck(value: boolean): void {
    autoCheck = value;
    try {
      localStorage.setItem(AUTO_CHECK_KEY, value ? 'on' : 'off');
    } catch {
      // Storage can be unavailable; the choice still applies for this session.
    }
  }

  async function load(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to check firmware updates with fwupd.';
      return;
    }
    if (!silent) {
      loading = true;
      error = null;
    }
    try {
      status = silent ? await fetchFirmwareStatus() : await refreshFirmwareStatus();
      error = null;
    } catch (err) {
      if (!silent || !status) error = asMessage(err);
    } finally {
      if (!silent) loading = false;
    }
  }

  async function runRefresh(): Promise<void> {
    if (!isTauriRuntime() || refreshing) return;
    refreshing = true;
    refreshError = null;
    refreshResult = null;
    try {
      refreshResult = await refreshFirmwareMetadata(true);
      pendingRefresh = false;
      status = await refreshFirmwareStatus();
      error = null;
    } catch (err) {
      refreshError = asMessage(err);
    } finally {
      refreshing = false;
    }
  }

  async function runInstall(): Promise<void> {
    const update = pendingInstall;
    if (!update || updatingBlocked()) return;
    installing = update.id;
    installError = null;
    installResult = null;
    try {
      installResult = await installFirmwareUpdate(update.id, true);
      pendingInstall = null;
      status = await refreshFirmwareStatus();
      error = null;
    } catch (err) {
      installError = asMessage(err);
    } finally {
      installing = null;
    }
  }

  function updatingBlocked(): boolean {
    return installing !== null || refreshing;
  }

  $effect(() => {
    if (!autoCheck) return;
    // Lightweight read-only check on a relaxed cadence. Actual metadata
    // refresh and firmware installation always require explicit confirmation.
    return startPolling(() => load(true), 120000);
  });

  onMount(() => {
    if (isTauriRuntime()) void load();
  });

  function versionLine(update: FirmwareUpdate): string {
    const from = update.current_version ?? 'version unavailable';
    const to = update.latest_version ?? 'latest available';
    return `${from} → ${to}`;
  }
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg flex items-center gap-2 text-xl font-semibold tracking-tight">
        <ShieldCheck size={20} class="text-accent" /> Driver Manager
      </h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
        Signed firmware updates via fwupd / LVFS. Checking the list is read-only and automatic when
        enabled; refreshing metadata or installing an update always asks you first.
      </p>
    </div>
    <button
      type="button"
      class="gop-btn text-xs"
      onclick={() => void load()}
      disabled={loading || refreshing || installing !== null || !isTauriRuntime()}
    >
      <RefreshCw size={13} class={loading ? 'animate-spin' : ''} /> Check again
    </button>
  </div>

  {#if error}
    <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
      <p class="text-fg flex items-start gap-2">
        <Info size={16} class="text-fg-muted mt-0.5 shrink-0" />{error}
      </p>
    </div>
  {/if}

  {#if !isTauriRuntime()}
    <p class="text-fg-muted text-sm">Launch the desktop shell to check firmware updates.</p>
  {:else if loading && !status}
    <LoadingState
      title="Checking firmware updates"
      steps={[
        'Asking the fwupd service for device firmware versions…',
        'Reading signed metadata from the local cache…',
        'Comparing installed versions with available releases…',
      ]}
      hint="Read-only check. GOP does not download or install anything yet."
      skeleton
    />
  {:else if status}
    {#if loading && status}
      <LoadingState
        compact
        title="Re-checking firmware updates"
        steps={['Reading fwupd status…']}
      />
    {/if}

    <section class="gop-card">
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div class="min-w-0">
          <div class="flex flex-wrap items-center gap-2">
            <h3 class="gop-section-title">Firmware status</h3>
            <StatusBadge status={status.status} />
          </div>
          <p class="text-fg mt-2 text-sm leading-relaxed">{status.summary}</p>
          <p class="text-fg-muted mt-1 text-xs">
            Backend {status.backend}{status.backend_version ? ` ${status.backend_version}` : ''} · checked
            {formatTimestamp(status.checked_at_ms)}
          </p>
        </div>
        <label class="text-fg-muted flex items-center gap-2 text-xs select-none">
          <input
            type="checkbox"
            class="accent-[var(--gop-accent)]"
            checked={autoCheck}
            onchange={(event) => saveAutoCheck(event.currentTarget.checked)}
          />
          Auto-check on open
        </label>
      </div>
      <ul class="text-fg-muted mt-3 space-y-1 text-xs leading-relaxed">
        {#each status.notes as note (note)}
          <li class="flex items-start gap-2">
            <span class="bg-fg-muted/50 mt-1.5 size-1 shrink-0 rounded-full"></span>
            <span>{note}</span>
          </li>
        {/each}
      </ul>
    </section>

    {#if status.available}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 class="gop-section-title">Signed metadata</h3>
            <p class="text-fg-muted mt-1 text-xs leading-relaxed">
              Refresh contacts enabled fwupd remotes (such as LVFS) over the internet. Metadata and
              firmware are signature-verified by fwupd before use.
            </p>
          </div>
          <button
            type="button"
            class="gop-btn text-xs"
            onclick={() => {
              pendingRefresh = true;
              refreshError = null;
              refreshResult = null;
            }}
            disabled={refreshing || installing !== null}
          >
            <RefreshCw size={13} class={refreshing ? 'animate-spin' : ''} /> Refresh metadata
          </button>
        </div>

        {#if refreshing}
          <div class="mt-3">
            <LoadingState
              bare
              compact
              title="Refreshing signed metadata"
              steps={[
                'Contacting enabled firmware remotes…',
                'Downloading and verifying signed metadata…',
                'Rebuilding the local update list…',
              ]}
            />
          </div>
        {:else if pendingRefresh}
          <div class="border-border bg-surface-muted/60 mt-3 rounded-xl border p-4">
            <p class="text-fg text-sm font-medium">Refresh firmware metadata online?</p>
            <p class="text-fg-muted mt-1 text-xs leading-relaxed">
              GOP will run <span class="font-mono">fwupdmgr refresh</span>. This contacts the
              network and may ask for administrator authentication (polkit). No firmware is
              installed by this step.
            </p>
            {#if refreshError}
              <p class="text-fg mt-2 text-xs">{refreshError}</p>
            {/if}
            <div class="mt-3 flex flex-wrap gap-2">
              <button
                type="button"
                class="gop-btn gop-btn-primary text-xs"
                onclick={() => void runRefresh()}
              >
                Confirm refresh
              </button>
              <button
                type="button"
                class="gop-btn text-xs"
                onclick={() => (pendingRefresh = false)}
              >
                Cancel
              </button>
            </div>
          </div>
        {/if}

        {#if refreshResult}
          <div class="border-border bg-surface-muted/60 mt-3 rounded-xl border p-4">
            <p class="text-fg text-sm font-medium">{refreshResult.summary}</p>
            <p class="text-fg-muted mt-1 text-xs">
              Finished in {formatDuration(refreshResult.duration_ms)}
            </p>
            {#if refreshResult.output}
              <pre
                class="text-fg-muted mt-2 overflow-x-auto font-mono text-[11px] whitespace-pre-wrap">{refreshResult.output}</pre>
            {/if}
            <ul class="text-fg-muted mt-2 space-y-1 text-xs leading-relaxed">
              {#each refreshResult.notes as note (note)}
                <li>{note}</li>
              {/each}
            </ul>
          </div>
        {/if}
      </section>

      <section class="space-y-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Available updates ({updates.length})</h3>
          {#if updates.length > 0}
            <span class="text-fg-muted text-xs">Downloads and installs inside GOP</span>
          {/if}
        </div>

        {#if updates.length === 0}
          <div class="gop-card">
            <p class="text-fg text-sm font-medium">No firmware updates are offered right now.</p>
            <p class="text-fg-muted mt-1 text-xs leading-relaxed">
              {status.notes.some((note) => note.toLowerCase().includes('no cached'))
                ? 'No cached metadata was found yet. Use Refresh metadata above to check online.'
                : 'fwupd reports that this device is up to date against its signed metadata.'}
            </p>
          </div>
        {:else}
          {#each updates as update (update.id)}
            <article class="gop-card">
              <div class="flex flex-wrap items-start justify-between gap-3">
                <div class="min-w-0">
                  <p class="text-fg text-base font-semibold tracking-tight">{update.name}</p>
                  <p class="text-fg-muted mt-0.5 text-xs">
                    {update.vendor ?? 'Vendor unavailable'} · {versionLine(update)}
                  </p>
                </div>
                <button
                  type="button"
                  class="gop-btn gop-btn-primary text-xs"
                  onclick={() => {
                    pendingInstall = update;
                    installError = null;
                    installResult = null;
                  }}
                  disabled={updatingBlocked()}
                >
                  <Download size={13} /> Download &amp; install
                </button>
              </div>
              <div class="text-fg-muted mt-2 flex flex-wrap gap-x-4 gap-y-1 text-xs">
                {#if update.size_bytes !== null}
                  <span>{formatBytes(update.size_bytes)}</span>
                {/if}
                {#if update.install_duration_seconds !== null}
                  <span>~{formatDuration(update.install_duration_seconds * 1000)}</span>
                {/if}
                {#if update.requires_reboot}
                  <span class="text-warn font-medium">Restart required after install</span>
                {/if}
                <span class="font-mono">ID {update.id.slice(0, 12)}…</span>
              </div>
              {#if update.summary}
                <p class="text-fg mt-2 text-sm leading-relaxed">{update.summary}</p>
              {/if}
              {#if update.description}
                <p class="text-fg-muted mt-1 text-xs leading-relaxed">{update.description}</p>
              {/if}

              {#if pendingInstall?.id === update.id}
                <div class="border-warn/50 bg-warn/5 mt-3 rounded-xl border p-4">
                  {#if installing === update.id}
                    <LoadingState
                      bare
                      compact
                      title="Updating firmware"
                      steps={[
                        'Downloading signed firmware package…',
                        'Verifying vendor signature and checksum…',
                        'Installing firmware — keep the laptop plugged in…',
                      ]}
                      hint="This can take several minutes. Do not power off the laptop."
                    />
                  {:else}
                    <p class="text-fg text-sm font-medium">
                      Download and install firmware for {update.name}?
                    </p>
                    <p class="text-fg-muted mt-1 text-xs leading-relaxed">
                      GOP will run <span class="font-mono">fwupdmgr update</span> for this allowlisted
                      device. The signed package is downloaded and verified by fwupd, then installed.
                      Keep the laptop connected to power and do not turn it off during the update. Administrator
                      approval (polkit) may be requested.
                    </p>
                    {#if installError}
                      <p class="text-fg mt-2 text-xs">{installError}</p>
                    {/if}
                    <div class="mt-3 flex flex-wrap gap-2">
                      <button
                        type="button"
                        class="gop-btn gop-btn-primary text-xs"
                        onclick={() => void runInstall()}
                      >
                        Confirm download &amp; install
                      </button>
                      <button
                        type="button"
                        class="gop-btn text-xs"
                        onclick={() => {
                          pendingInstall = null;
                          installError = null;
                        }}
                      >
                        Cancel
                      </button>
                    </div>
                  {/if}
                </div>
              {/if}
            </article>
          {/each}
        {/if}
      </section>

      {#if installResult}
        <section class="gop-card">
          <div class="flex flex-wrap items-center gap-2">
            <h3 class="gop-section-title">Update result</h3>
            <StatusBadge status={installResult.success ? 'ok' : 'attention'} />
          </div>
          <p class="text-fg mt-2 text-sm leading-relaxed">{installResult.summary}</p>
          <p class="text-fg-muted mt-1 text-xs">
            {installResult.name} · finished in {formatDuration(installResult.duration_ms)}
          </p>
          {#if installResult.output}
            <pre
              class="text-fg-muted mt-2 overflow-x-auto font-mono text-[11px] whitespace-pre-wrap">{installResult.output}</pre>
          {/if}
          <ul class="text-fg-muted mt-2 space-y-1 text-xs leading-relaxed">
            {#each installResult.notes as note (note)}
              <li>{note}</li>
            {/each}
          </ul>
        </section>
      {/if}
    {/if}
  {/if}
</div>
