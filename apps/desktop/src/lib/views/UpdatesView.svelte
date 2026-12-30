<script lang="ts">
  import { RefreshCw } from '@lucide/svelte';

  import { asMessage, fetchUpdateStatus, isTauriRuntime } from '../api';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import type { UpdateStatus } from '../types';

  let status = $state<UpdateStatus | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);

  async function load(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to read local update status.';
      return;
    }
    if (!silent) {
      loading = true;
      error = null;
    }
    try {
      status = await fetchUpdateStatus();
      error = null;
    } catch (err) {
      if (!silent || !status) error = asMessage(err);
    } finally {
      if (!silent) loading = false;
    }
  }

  $effect(() => startPolling(() => load(status !== null), LIVE_INTERVALS.relaxed));
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-semibold tracking-tight">Updates</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
        Updates require a signed manifest checked against OS and architecture, with checksum
        verification and explicit approval before anything is downloaded.
      </p>
    </div>
    <button type="button" class="gop-btn text-xs" onclick={() => void load()} disabled={loading}>
      <RefreshCw size={13} class={loading ? 'animate-spin' : ''} /> Refresh
    </button>
  </div>

  {#if error}
    <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
      {error}
    </div>
  {/if}

  {#if status}
    <section class="gop-card">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h3 class="gop-section-title">Update status</h3>
        <StatusBadge status={status.status} />
      </div>
      <dl class="gop-kv mt-3 sm:grid-cols-2">
        <div>
          <dt>Current version</dt>
          <dd>{status.current_version}</dd>
        </div>
        <div>
          <dt>Update channel</dt>
          <dd>{status.channel ?? 'Not configured'}</dd>
        </div>
        <div>
          <dt>Online check performed</dt>
          <dd>{status.checked_online ? 'Yes' : 'No'}</dd>
        </div>
      </dl>
      <p class="text-fg-muted mt-3 text-sm leading-relaxed">{status.detail}</p>
    </section>

    <section class="gop-card">
      <h3 class="gop-section-title">Signing requirements</h3>
      <ul class="text-fg-muted mt-2 space-y-1.5 text-sm">
        <li>• Manifest must be signed by a trusted GOP release key.</li>
        <li>• Manifest must declare supported OS versions and CPU architectures.</li>
        <li>• Package checksum is verified before installation starts.</li>
        <li>• Nothing downloads or installs without your explicit approval.</li>
      </ul>
      <p class="text-fg-muted mt-3 text-xs">
        This build performs no online update check and contacts no server.
      </p>
    </section>
  {/if}
</div>
