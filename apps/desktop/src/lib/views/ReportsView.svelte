<script lang="ts">
  import { onMount } from 'svelte';
  import { FileText, ShieldCheck } from '@lucide/svelte';

  import { asMessage, fetchRuntimePaths, generateReport, isTauriRuntime } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import { formatBytes, formatTimestamp } from '../format';
  import type { ReportResult, RuntimePaths } from '../types';

  let format = $state<'json' | 'html'>('html');
  let redact = $state(true);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let result = $state<ReportResult | null>(null);
  let runtimePaths = $state<RuntimePaths | null>(null);

  onMount(() => {
    try {
      const stored = localStorage.getItem('gop.report.redact');
      if (stored !== null) redact = stored !== 'false';
    } catch {
      // Local storage can be unavailable; keep the safe default.
    }
    if (isTauriRuntime()) {
      fetchRuntimePaths()
        .then((value) => (runtimePaths = value))
        .catch(() => undefined);
    }
  });

  function setRedact(value: boolean): void {
    redact = value;
    try {
      localStorage.setItem('gop.report.redact', String(value));
    } catch {
      // Preference still applies for this session.
    }
  }

  async function run(): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to generate reports.';
      return;
    }
    loading = true;
    error = null;
    try {
      result = await generateReport(format, redact);
    } catch (err) {
      error = asMessage(err);
    } finally {
      loading = false;
    }
  }
</script>

<div class="space-y-5">
  <div>
    <h2 class="text-fg text-xl font-semibold tracking-tight">Reports</h2>
    <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
      Export a local snapshot of operating system, hardware, and security check results. Sensitive
      identifiers (hostname, MAC addresses, IP addresses, gateway, DNS) are redacted by default.
    </p>
  </div>

  <section class="gop-card">
    <h3 class="gop-section-title">Report options</h3>
    <div class="mt-3 grid gap-4 sm:grid-cols-2">
      <div>
        <p class="gop-label">Format</p>
        <div class="mt-2 flex gap-2">
          <button
            type="button"
            class="gop-btn text-xs {format === 'html' ? 'border-accent text-accent' : ''}"
            onclick={() => (format = 'html')}
          >
            <FileText size={13} /> HTML
          </button>
          <button
            type="button"
            class="gop-btn text-xs {format === 'json' ? 'border-accent text-accent' : ''}"
            onclick={() => (format = 'json')}
          >
            <FileText size={13} /> JSON
          </button>
        </div>
      </div>
      <div>
        <p class="gop-label">Privacy</p>
        <label class="mt-2 flex items-start gap-2 text-sm">
          <input
            type="checkbox"
            checked={redact}
            onchange={(event) => setRedact((event.currentTarget as HTMLInputElement).checked)}
          />
          <span>
            Redact host identifiers
            <span class="text-fg-muted block text-xs">
              Recommended. Uncheck only for local use.
            </span>
          </span>
        </label>
      </div>
    </div>

    <div class="mt-4 flex flex-wrap items-center gap-3">
      <button type="button" class="gop-btn-primary" onclick={() => void run()} disabled={loading}>
        <ShieldCheck size={15} />
        {loading ? 'Generating…' : 'Generate report'}
      </button>
      <p class="text-fg-muted text-xs">
        Saved to {runtimePaths?.reports_dir || '~/GOP Reports/'} on this computer.
      </p>
    </div>

    {#if loading}
      <div class="mt-4">
        <LoadingState
          bare
          compact
          title="Generating report"
          steps={[
            'Collecting OS, hardware, and security data…',
            redact ? 'Redacting host identifiers…' : 'Keeping host identifiers…',
            'Writing local report file…',
          ]}
          hint={redact
            ? 'Redaction is on for this report.'
            : 'Host identifiers will be included — local use only.'}
        />
      </div>
    {/if}

    {#if error}
      <p class="text-danger mt-3 text-sm">{error}</p>
    {/if}

    {#if result}
      <dl class="gop-kv mt-4">
        <div>
          <dt>Saved path</dt>
          <dd class="break-all">{result.path}</dd>
        </div>
        <div>
          <dt>Format</dt>
          <dd>{result.format}</dd>
        </div>
        <div>
          <dt>Size</dt>
          <dd>{formatBytes(result.bytes)}</dd>
        </div>
        <div>
          <dt>Identifiers</dt>
          <dd>{result.redacted ? 'Redacted' : 'Included'}</dd>
        </div>
        <div>
          <dt>Generated</dt>
          <dd>{formatTimestamp(result.generated_at_ms)}</dd>
        </div>
      </dl>
    {/if}
  </section>

  <section class="gop-card">
    <h3 class="gop-section-title">What is included</h3>
    <ul class="text-fg-muted mt-2 space-y-1.5 text-sm">
      <li>• App version and build metadata.</li>
      <li>• OS name, kernel, architecture, hostname (redactable), privilege context.</li>
      <li>• CPU, GPU, memory, storage, network adapters, motherboard, battery summary.</li>
      <li>• Security audit checks with status, detail, and recommendation.</li>
    </ul>
    <p class="text-fg-muted mt-3 text-xs leading-relaxed">
      Reports are written locally only. GOP does not upload reports, include telemetry, or read back
      exported files.
    </p>
  </section>
</div>
