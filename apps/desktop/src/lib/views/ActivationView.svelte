<script lang="ts">
  import { Check, Copy, KeyRound, Play, RefreshCw, ShieldAlert, Terminal } from '@lucide/svelte';

  import {
    asMessage,
    fetchActivationStatus,
    isTauriRuntime,
    refreshActivationStatus,
    runActivationMethod,
  } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { formatTimestamp } from '../format';
  import { startPolling } from '../poll';
  import type { ActivationMethod, ActivationRunResult, ActivationStatus } from '../types';

  let status = $state<ActivationStatus | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let copied = $state<string | null>(null);
  let pendingId = $state<string | null>(null);
  let running = $state(false);
  let runError = $state<string | null>(null);
  let runResult = $state<ActivationRunResult | null>(null);

  let methods = $derived(status?.methods ?? []);
  let pending = $derived(methods.find((method) => method.id === pendingId) ?? null);

  async function load(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to inspect activation status.';
      loading = false;
      return;
    }
    if (!silent) {
      loading = true;
      error = null;
    }
    try {
      status = await fetchActivationStatus();
      error = null;
    } catch (err) {
      if (!silent || !status) error = asMessage(err);
    } finally {
      if (!silent) loading = false;
    }
  }

  async function refresh(): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to inspect activation status.';
      return;
    }
    loading = true;
    error = null;
    try {
      status = await refreshActivationStatus();
      error = null;
    } catch (err) {
      error = asMessage(err);
    } finally {
      loading = false;
    }
  }

  $effect(() => startPolling(() => load(status !== null), 20000));

  function targetLabel(target: string): string {
    if (target === 'windows') return 'Windows';
    if (target === 'office') return 'Office';
    if (target === 'both') return 'Windows + Office';
    return target;
  }

  async function copy(text: string, key: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      copied = key;
      window.setTimeout(() => {
        if (copied === key) copied = null;
      }, 1600);
    } catch {
      error = 'Clipboard is unavailable; select and copy the command manually.';
    }
  }

  function askRun(method: ActivationMethod): void {
    if (!status?.supported || running) return;
    pendingId = method.id;
    runError = null;
    runResult = null;
  }

  async function confirmRun(): Promise<void> {
    const method = pending;
    if (!method || running) return;
    if (!isTauriRuntime()) {
      runError = 'Launch the GOP desktop shell to run activation.';
      return;
    }
    running = true;
    runError = null;
    try {
      runResult = await runActivationMethod(method.id, true);
      pendingId = null;
    } catch (err) {
      runError = asMessage(err);
    } finally {
      running = false;
    }
  }

  function cancelPending(): void {
    if (running) return;
    pendingId = null;
    runError = null;
  }

  function licenseTone(activated: boolean, hasEntries: boolean): string {
    if (activated) return 'ok';
    return hasEntries ? 'attention' : 'unavailable';
  }
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-semibold tracking-tight">Windows &amp; Office Activation</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
        Checks Windows and Office licensing through SoftwareLicensingProduct and runs fixed
        Microsoft Activation Scripts (MAS) methods on Windows. Nothing runs without explicit
        confirmation.
      </p>
    </div>
    <button type="button" class="gop-btn text-xs" onclick={() => void refresh()} disabled={loading}>
      <RefreshCw size={13} class={loading ? 'animate-spin' : ''} /> Refresh
    </button>
  </div>

  {#if error}
    <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
      {error}
    </div>
  {/if}

  {#if loading && !status}
    <LoadingState
      title="Checking activation status"
      steps={[
        'Querying SoftwareLicensingProduct…',
        'Separating Windows and Office licenses…',
        'Preparing fixed MAS methods…',
      ]}
      hint="Read-only licence query. Activation requires explicit confirmation and UAC on Windows."
    />
  {/if}

  {#if status}
    <section class="gop-card">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <KeyRound size={17} class="text-accent" />
          <h3 class="gop-section-title">Activation overview</h3>
        </div>
        <StatusBadge status={status.status} />
      </div>
      <p class="text-fg-muted mt-2 text-sm leading-relaxed">{status.summary}</p>
      <dl class="gop-kv mt-3 sm:grid-cols-4">
        <div>
          <dt>Platform</dt>
          <dd>{status.platform}</dd>
        </div>
        <div>
          <dt>Windows</dt>
          <dd>
            {#if !status.supported}
              Unsupported
            {:else if status.windows_activated}
              Activated
            {:else if status.windows.length > 0}
              Not activated
            {:else}
              No entries
            {/if}
          </dd>
        </div>
        <div>
          <dt>Office</dt>
          <dd>
            {#if !status.supported}
              Unsupported
            {:else if status.office_activated}
              Activated
            {:else if status.office.length > 0}
              Not activated
            {:else}
              No entries
            {/if}
          </dd>
        </div>
        <div>
          <dt>Checked</dt>
          <dd>{formatTimestamp(status.checked_at_ms)}</dd>
        </div>
      </dl>

      {#if !status.supported}
        <div class="border-info/30 bg-info/5 mt-3 rounded-xl border p-3">
          <p class="text-fg flex items-start gap-2 text-xs leading-relaxed">
            <ShieldAlert size={15} class="text-info mt-0.5 shrink-0" />
            <span>
              Activation actions are Windows-only. This build runs on <strong>
                {status.platform}
              </strong>, so the buttons stay disabled — the MAS commands below are still copyable
              for use on a target Windows machine.
            </span>
          </p>
        </div>
      {:else if status.status === 'unavailable'}
        <div class="border-info/30 bg-info/5 mt-3 rounded-xl border p-3">
          <p class="text-fg text-xs leading-relaxed">
            Windows licensing status could not be read completely. See notes below and refresh after
            activating.
          </p>
        </div>
      {/if}

      {#if status.notes.length > 0}
        <ul class="text-fg-muted mt-3 space-y-1 text-xs leading-relaxed">
          {#each status.notes as note, index (index)}
            <li>• {note}</li>
          {/each}
        </ul>
      {/if}
    </section>

    <div class="grid gap-4 lg:grid-cols-2">
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Windows licensing</h3>
          <StatusBadge
            status={status.supported
              ? licenseTone(status.windows_activated, status.windows.length > 0)
              : 'unsupported'}
          />
        </div>
        {#if !status.supported}
          <p class="text-fg-muted mt-2 text-sm leading-relaxed">
            Unsupported on this OS. Run GOP on Windows to read the local licensing state.
          </p>
        {:else if status.windows.length === 0}
          <p class="text-fg-muted mt-2 text-sm leading-relaxed">
            No Windows licensing entries were reported.
          </p>
        {:else}
          <div class="mt-2">
            {#each status.windows as lic, index (index)}
              <div class="border-border border-t py-2 first:border-t-0 first:pt-0">
                <div class="flex flex-wrap items-start justify-between gap-2">
                  <p class="text-fg text-sm font-medium">{lic.name}</p>
                  <StatusBadge status={lic.activated ? 'ok' : 'attention'} label={lic.state} />
                </div>
                <p class="text-fg-muted mt-0.5 text-xs break-words">{lic.description}</p>
                <p class="text-fg-muted mt-1 font-mono text-[10px]">
                  LicenseStatus {lic.license_status ?? '—'}
                  {#if lic.grace_minutes !== null}
                    · grace {Math.max(0, Math.floor(lic.grace_minutes / 1440))}d
                  {/if}
                </p>
              </div>
            {/each}
          </div>
        {/if}
      </section>

      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Office licensing</h3>
          <StatusBadge
            status={status.supported
              ? licenseTone(status.office_activated, status.office.length > 0)
              : 'unsupported'}
          />
        </div>
        {#if !status.supported}
          <p class="text-fg-muted mt-2 text-sm leading-relaxed">
            Unsupported on this OS. Run GOP on Windows to read the local licensing state.
          </p>
        {:else if status.office.length === 0}
          <p class="text-fg-muted mt-2 text-sm leading-relaxed">
            No Office licensing entries were reported (Office may not be installed, or it is a
            Microsoft 365 subscription).
          </p>
        {:else}
          <div class="mt-2">
            {#each status.office as lic, index (index)}
              <div class="border-border border-t py-2 first:border-t-0 first:pt-0">
                <div class="flex flex-wrap items-start justify-between gap-2">
                  <p class="text-fg text-sm font-medium">{lic.name}</p>
                  <StatusBadge status={lic.activated ? 'ok' : 'attention'} label={lic.state} />
                </div>
                <p class="text-fg-muted mt-0.5 text-xs break-words">{lic.description}</p>
                <p class="text-fg-muted mt-1 font-mono text-[10px]">
                  LicenseStatus {lic.license_status ?? '—'}
                  {#if lic.grace_minutes !== null}
                    · grace {Math.max(0, Math.floor(lic.grace_minutes / 1440))}d
                  {/if}
                </p>
              </div>
            {/each}
          </div>
        {/if}
      </section>
    </div>

    <section class="gop-card">
      <h3 class="gop-section-title">Activation methods</h3>
      <p class="text-fg-muted mt-1 text-xs leading-relaxed">
        Every method uses a fixed, allowlisted MAS switch and opens a separate elevated PowerShell
        window (UAC). GOP requires explicit confirmation and never runs free-form shell input.
      </p>
      <div class="mt-3 space-y-3">
        {#each methods as method (method.id)}
          <div class="border-border bg-surface-muted/40 rounded-xl border p-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="flex min-w-0 items-center gap-2">
                <KeyRound size={15} class="text-fg-muted shrink-0" />
                <h4 class="text-fg text-sm font-semibold">{method.label}</h4>
              </div>
              <div class="flex flex-wrap items-center gap-1.5">
                <span
                  class="border-border bg-surface text-fg-muted border px-1.5 py-0.5 font-mono text-[10px]"
                >
                  {targetLabel(method.target)}
                </span>
                {#if method.switches}
                  <span
                    class="border-border bg-surface text-fg-muted border px-1.5 py-0.5 font-mono text-[10px]"
                  >
                    {method.switches}
                  </span>
                {/if}
              </div>
            </div>
            <p class="text-fg-muted mt-1.5 text-xs leading-relaxed">{method.detail}</p>
            <div class="border-border bg-surface mt-2 flex items-start gap-2 rounded-lg border p-2">
              <code class="text-fg min-w-0 flex-1 font-mono text-[11px] break-all">
                {method.powershell}
              </code>
              <button
                type="button"
                class="gop-btn shrink-0 px-2 py-1 text-[10px]"
                aria-label={`Copy command for ${method.label}`}
                onclick={() => void copy(method.powershell, method.id)}
              >
                {#if copied === method.id}
                  <Check size={12} /> Copied
                {:else}
                  <Copy size={12} /> Copy
                {/if}
              </button>
            </div>
            <div class="mt-2.5 flex flex-wrap items-center gap-2">
              <button
                type="button"
                class="gop-btn-primary text-xs"
                disabled={!status.supported || running}
                title={status.supported
                  ? 'Requires explicit confirmation and UAC approval'
                  : 'Available only when GOP runs on Windows'}
                onclick={() => askRun(method)}
              >
                <Play size={13} /> Activate…
              </button>
              {#if !status.supported}
                <span class="text-fg-muted text-[11px]">Windows only</span>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </section>

    {#if pending}
      <section class="border-danger/30 bg-danger/5 rounded-xl border p-4">
        <p class="text-fg flex items-start gap-2 text-sm font-medium">
          <ShieldAlert size={16} class="text-danger mt-0.5 shrink-0" />
          Confirm activation — {pending.label}
        </p>
        <p class="text-fg-muted mt-1.5 text-xs leading-relaxed">
          GOP will open an elevated PowerShell window (UAC prompt) and run this fixed command:
        </p>
        <code
          class="border-border bg-surface mt-2 block rounded-lg border p-2 font-mono text-[11px] break-all"
        >
          {pending.powershell}
        </code>
        <p class="text-fg-muted mt-2 text-xs leading-relaxed">
          The script is downloaded from <span class="font-mono">https://get.activated.win</span>
          (Microsoft Activation Scripts). It requires internet access and administrator approval, changes
          Windows/Office licensing, and may install a KMS renewal scheduled task. Continue only on a machine
          you own or are authorized to administer.
        </p>
        {#if runError}
          <p class="text-danger mt-2 text-sm">{runError}</p>
        {/if}
        <div class="mt-3 flex flex-wrap gap-2">
          <button
            type="button"
            class="gop-btn-danger"
            disabled={running}
            onclick={() => void confirmRun()}
          >
            <ShieldAlert size={14} />
            {running ? 'Opening elevated window…' : 'Confirm & launch elevated'}
          </button>
          <button type="button" class="gop-btn text-xs" disabled={running} onclick={cancelPending}>
            Cancel
          </button>
        </div>
      </section>
    {/if}

    {#if runResult}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Activation window</h3>
          <StatusBadge status={runResult.launched ? 'ok' : 'error'} />
        </div>
        <p class="text-fg-muted mt-2 text-sm leading-relaxed">{runResult.summary}</p>
        <dl class="gop-kv mt-3 sm:grid-cols-3">
          <div>
            <dt>Method</dt>
            <dd>{runResult.label}</dd>
          </div>
          <div>
            <dt>Switch</dt>
            <dd class="font-mono">{runResult.switches || 'interactive menu'}</dd>
          </div>
          <div>
            <dt>Duration</dt>
            <dd>{runResult.duration_ms} ms</dd>
          </div>
        </dl>
        {#if runResult.output}
          <pre
            class="border-border bg-surface-muted mt-2 max-h-40 overflow-auto rounded-lg border p-2 font-mono text-[11px] whitespace-pre-wrap">{runResult.output}</pre>
        {/if}
        {#if runResult.notes.length > 0}
          <ul class="text-fg-muted mt-2 space-y-1 text-xs">
            {#each runResult.notes as note, index (index)}
              <li>• {note}</li>
            {/each}
          </ul>
        {/if}
        <button
          type="button"
          class="gop-btn mt-3 text-xs"
          onclick={() => {
            runResult = null;
            void refresh();
          }}
        >
          <RefreshCw size={13} /> Refresh status
        </button>
      </section>
    {/if}

    <section class="gop-card">
      <div class="flex items-center gap-2">
        <Terminal size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Official MAS one-liner (manual)</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs leading-relaxed">
        Prefer doing it manually? Open PowerShell as Administrator on Windows 8+ and run:
      </p>
      <div
        class="border-border bg-surface-muted/60 mt-2 flex items-start gap-2 rounded-lg border p-2"
      >
        <code class="text-fg min-w-0 flex-1 font-mono text-[12px] break-all">
          {status.mas_command}
        </code>
        <button
          type="button"
          class="gop-btn shrink-0 px-2 py-1 text-[10px]"
          aria-label="Copy MAS one-liner"
          onclick={() => {
            if (status) void copy(status.mas_command, 'manual');
          }}
        >
          {#if copied === 'manual'}
            <Check size={12} /> Copied
          {:else}
            <Copy size={12} /> Copy
          {/if}
        </button>
      </div>
      <p class="text-fg-muted mt-2 text-xs leading-relaxed">
        MAS switches: <span class="font-mono">/K-Windows</span>,
        <span class="font-mono">/K-Office</span>,
        <span class="font-mono">/K-WindowsOffice</span> (Online KMS),
        <span class="font-mono">/HWID</span>,
        <span class="font-mono">/Ohook</span>, <span class="font-mono">/Z-Windows</span>,
        <span class="font-mono">/Z-Office</span>. Unattended form:
        <span class="font-mono">
          &amp; ([ScriptBlock]::Create((irm https://get.activated.win))) /K-Windows
        </span>.
      </p>
    </section>
  {/if}
</div>
