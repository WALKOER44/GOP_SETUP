<script lang="ts">
  import { FileSearch, RefreshCw, ShieldCheck } from '@lucide/svelte';

  import { analyzeFile, asMessage, isTauriRuntime, runSecurityAudit } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import { formatBytes, formatTimestamp } from '../format';
  import type { FileAnalysis, SecurityAudit } from '../types';

  interface Props {
    onNavigate: (id: string) => void;
  }

  let { onNavigate }: Props = $props();

  let audit = $state<SecurityAudit | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);

  let filePath = $state('');
  let analyzing = $state(false);
  let fileAnalysis = $state<FileAnalysis | null>(null);
  let fileError = $state<string | null>(null);

  async function loadAudit(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to run the local security audit.';
      return;
    }
    if (!silent) {
      loading = true;
      error = null;
    }
    try {
      audit = await runSecurityAudit();
      error = null;
    } catch (err) {
      if (!silent || !audit) error = asMessage(err);
    } finally {
      if (!silent) loading = false;
    }
  }

  async function analyze(): Promise<void> {
    if (!isTauriRuntime()) {
      fileError = 'Launch the GOP desktop shell to analyze files.';
      return;
    }
    analyzing = true;
    fileError = null;
    try {
      fileAnalysis = await analyzeFile(filePath);
    } catch (err) {
      fileError = asMessage(err);
    } finally {
      analyzing = false;
    }
  }

  $effect(() => startPolling(() => loadAudit(audit !== null), LIVE_INTERVALS.relaxed));

  let okCount = $derived(audit?.checks.filter((check) => check.status === 'ok').length ?? 0);
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-semibold tracking-tight">Security Center</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
        Local, read-only checks and file integrity data. GOP never executes files to test them and
        never changes system security settings automatically.
      </p>
    </div>
    <button
      type="button"
      class="gop-btn text-xs"
      onclick={() => void loadAudit()}
      disabled={loading}
    >
      <RefreshCw size={13} class={loading ? 'animate-spin' : ''} /> Run audit
    </button>
  </div>

  {#if error}
    <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
      {error}
    </div>
  {/if}

  {#if loading && !audit}
    <LoadingState
      title="Running local security audit"
      steps={[
        'Checking firewall and update posture…',
        'Reviewing permissions and listening ports…',
        'Inspecting file integrity signals…',
      ]}
      hint="Read-only checks with short command timeouts. GOP never changes security settings automatically."
      skeleton
    />
  {/if}

  {#if audit}
    <section class="gop-card">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <ShieldCheck size={17} class="text-accent" />
          <h3 class="gop-section-title">Posture summary</h3>
        </div>
        <StatusBadge status={audit.overall} />
      </div>
      <p class="text-fg-muted mt-2 text-xs">
        {okCount} of {audit.checks.length} checks OK · generated {formatTimestamp(
          audit.generated_at_ms,
        )}
      </p>
      <p class="text-fg-muted mt-1 text-xs leading-relaxed">{audit.note}</p>
      <button type="button" class="gop-btn mt-3 text-xs" onclick={() => onNavigate('reports')}>
        Export redacted report
      </button>
    </section>

    <div class="grid gap-4 lg:grid-cols-2">
      {#each audit.checks as item (item.id)}
        <section class="gop-card">
          <div class="flex flex-wrap items-start justify-between gap-2">
            <h3 class="gop-section-title">{item.title}</h3>
            <StatusBadge status={item.status} />
          </div>
          <p class="text-fg-muted mt-2 text-sm leading-relaxed">{item.detail}</p>
          {#if item.recommendation}
            <p class="text-fg border-border mt-2 border-t pt-2 text-xs leading-relaxed">
              {item.recommendation}
            </p>
          {/if}
        </section>
      {/each}
    </div>
  {/if}

  <section class="gop-card">
    <div class="flex items-center gap-2">
      <FileSearch size={16} class="text-fg-muted" />
      <h3 class="gop-section-title">File integrity check</h3>
    </div>
    <p class="text-fg-muted mt-1 text-xs leading-relaxed">
      Computes SHA-256, permissions, ownership, and package ownership for a path you choose. The
      file is read, never executed.
    </p>
    <div class="mt-3 flex flex-col gap-2 sm:flex-row">
      <input
        class="gop-input w-full font-mono"
        placeholder="/path/to/file"
        bind:value={filePath}
        onkeydown={(event) => {
          if (event.key === 'Enter') void analyze();
        }}
      />
      <button
        type="button"
        class="gop-btn-primary shrink-0"
        onclick={() => void analyze()}
        disabled={analyzing || !filePath.trim()}
      >
        {analyzing ? 'Hashing…' : 'Analyze'}
      </button>
    </div>
    {#if analyzing}
      <div class="mt-3">
        <LoadingState
          compact
          bare
          title="Hashing file"
          steps={[
            'Reading metadata and permissions…',
            'Computing SHA-256 digest…',
            'Checking package ownership…',
          ]}
          hint="The file is read, never executed."
        />
      </div>
    {/if}
    {#if fileError}
      <p class="text-danger mt-2 text-sm">{fileError}</p>
    {/if}
    {#if fileAnalysis}
      <dl class="gop-kv mt-3">
        <div>
          <dt>Path</dt>
          <dd>{fileAnalysis.path}</dd>
        </div>
        <div>
          <dt>Status</dt>
          <dd>{fileAnalysis.exists ? 'Exists' : 'Missing'}</dd>
        </div>
        {#if fileAnalysis.size_bytes !== null}
          <div>
            <dt>Size</dt>
            <dd>{formatBytes(fileAnalysis.size_bytes)} ({fileAnalysis.size_bytes} bytes)</dd>
          </div>
        {/if}
        {#if fileAnalysis.modified_ms !== null}
          <div>
            <dt>Modified</dt>
            <dd>{formatTimestamp(fileAnalysis.modified_ms)}</dd>
          </div>
        {/if}
        {#if fileAnalysis.permissions}
          <div>
            <dt>Permissions</dt>
            <dd>{fileAnalysis.permissions}</dd>
          </div>
        {/if}
        {#if fileAnalysis.owner}
          <div>
            <dt>Owner</dt>
            <dd>{fileAnalysis.owner}</dd>
          </div>
        {/if}
        {#if fileAnalysis.package_owner}
          <div>
            <dt>Package owner</dt>
            <dd>{fileAnalysis.package_owner}</dd>
          </div>
        {/if}
        {#if fileAnalysis.sha256}
          <div>
            <dt>SHA-256</dt>
            <dd class="break-all">{fileAnalysis.sha256}</dd>
          </div>
        {/if}
      </dl>
      {#if fileAnalysis.notes.length}
        <ul class="text-fg-muted mt-2 space-y-1 text-xs">
          {#each fileAnalysis.notes as note, index (index)}<li>• {note}</li>{/each}
        </ul>
      {/if}
    {/if}
  </section>
</div>
