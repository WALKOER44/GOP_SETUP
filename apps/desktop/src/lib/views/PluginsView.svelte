<script lang="ts">
  import { RefreshCw } from '@lucide/svelte';

  import { asMessage, isTauriRuntime, listPlugins } from '../api';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import type { PluginList } from '../types';

  let data = $state<PluginList | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);

  async function load(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to inspect plugin manifests.';
      return;
    }
    if (!silent) {
      loading = true;
      error = null;
    }
    try {
      data = await listPlugins();
      error = null;
    } catch (err) {
      if (!silent || !data) error = asMessage(err);
    } finally {
      if (!silent) loading = false;
    }
  }

  $effect(() => startPolling(() => load(data !== null), LIVE_INTERVALS.slow));
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-semibold tracking-tight">Plugin Manager</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
        Plugins must ship a manifest with declared permissions and a verified publisher signature.
        Files without valid metadata or an unverified signature are automatically disabled.
      </p>
    </div>
    <button type="button" class="gop-btn text-xs" onclick={() => void load()} disabled={loading}>
      <RefreshCw size={13} class={loading ? 'animate-spin' : ''} /> Rescan
    </button>
  </div>

  {#if error}
    <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
      {error}
    </div>
  {/if}

  {#if data}
    <section class="gop-card">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h3 class="gop-section-title">Plugin directory</h3>
        <StatusBadge status="unavailable" label="Signature verification not configured" />
      </div>
      <p class="text-fg-muted mt-2 font-mono text-xs break-all">
        {data.plugins_dir || 'Unavailable'}
      </p>
      <p class="text-fg-muted mt-2 text-xs leading-relaxed">{data.note}</p>
    </section>

    {#if data.plugins.length === 0}
      <section class="gop-card">
        <h3 class="gop-section-title">Installed plugins</h3>
        <p class="text-fg-muted mt-2 text-sm">
          No plugin manifests were found. Every plugin stays disabled until a trusted signing key is
          configured and verification succeeds.
        </p>
      </section>
    {:else}
      <section class="gop-card">
        <h3 class="gop-section-title">Discovered manifests ({data.plugins.length})</h3>
        <div class="mt-3 overflow-x-auto">
          <table class="gop-table">
            <thead>
              <tr>
                <th>Plugin</th><th>Version</th><th>Permissions</th><th>Status</th><th>
                  Enabled
                </th><th>Note</th>
              </tr>
            </thead>
            <tbody>
              {#each data.plugins as plugin (plugin.id)}
                <tr>
                  <td>
                    <div class="font-medium">{plugin.name}</div>
                    <div class="text-fg-muted font-mono text-xs">{plugin.id}</div>
                  </td>
                  <td class="font-mono text-xs">{plugin.version ?? 'Unavailable'}</td>
                  <td class="text-xs">
                    {plugin.permissions.length ? plugin.permissions.join(', ') : 'None declared'}
                  </td>
                  <td>
                    <StatusBadge
                      status={plugin.status === 'unverified' ? 'attention' : 'error'}
                      label={plugin.status}
                    />
                  </td>
                  <td>{plugin.enabled ? 'Yes' : 'No'}</td>
                  <td class="text-fg-muted text-xs">{plugin.note ?? '—'}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {/if}
  {/if}
</div>
