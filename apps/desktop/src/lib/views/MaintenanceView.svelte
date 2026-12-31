<script lang="ts">
  import { Activity, Network, RefreshCw, ServerCog, Stethoscope, Wrench } from '@lucide/svelte';

  import {
    asMessage,
    diagnose,
    fetchHardwareSnapshot,
    fetchRescueStatus,
    isTauriRuntime,
    listApps,
    pingHost,
    resolveHost,
    traceHost,
  } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import { formatTimestamp } from '../format';
  import type { NavItem } from '../nav';
  import type {
    AppList,
    DiagnosisReport,
    HardwareSnapshot,
    NetToolResult,
    RescueStatus,
  } from '../types';

  interface Props {
    item: NavItem;
  }

  let { item }: Props = $props();
  let section = $derived(item.id);

  // App Manager
  let apps = $state<AppList | null>(null);
  let appsLoading = $state(false);
  let appsError = $state<string | null>(null);
  let appFilter = $state('');
  let appSource = $state('all');

  async function loadApps(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      appsError = 'Launch the GOP desktop shell to list installed applications.';
      return;
    }
    if (!silent) {
      appsLoading = true;
      appsError = null;
    }
    try {
      apps = await listApps();
      appsError = null;
    } catch (err) {
      if (!silent || !apps) appsError = asMessage(err);
    } finally {
      if (!silent) appsLoading = false;
    }
  }

  let filteredApps = $derived.by(() => {
    if (!apps) return [];
    const needle = appFilter.trim().toLowerCase();
    return apps.apps.filter((app) => {
      if (appSource !== 'all' && app.source !== appSource) return false;
      if (!needle) return true;
      return [app.name, app.version ?? '', app.summary ?? '', app.source]
        .join(' ')
        .toLowerCase()
        .includes(needle);
    });
  });

  // Network Lab
  let network = $state<HardwareSnapshot['network'] | null>(null);
  let networkLoading = $state(false);
  let networkError = $state<string | null>(null);
  let host = $state('');
  let pingCount = $state(4);
  let maxHops = $state(15);
  let netBusy = $state<'ping' | 'trace' | 'resolve' | null>(null);
  let netError = $state<string | null>(null);
  let netResult = $state<NetToolResult | null>(null);

  async function loadNetwork(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      networkError = 'Launch the GOP desktop shell to read network interfaces.';
      return;
    }
    if (!silent) {
      networkLoading = true;
      networkError = null;
    }
    try {
      const snapshot = await fetchHardwareSnapshot();
      network = snapshot.network;
      networkError = null;
    } catch (err) {
      if (!silent || !network) networkError = asMessage(err);
    } finally {
      if (!silent) networkLoading = false;
    }
  }

  async function runNetTool(kind: 'ping' | 'trace' | 'resolve'): Promise<void> {
    if (!isTauriRuntime()) {
      netError = 'Launch the GOP desktop shell to use network tools.';
      return;
    }
    netBusy = kind;
    netError = null;
    netResult = null;
    try {
      if (kind === 'ping') netResult = await pingHost(host, Math.min(10, Math.max(1, pingCount)));
      else if (kind === 'trace')
        netResult = await traceHost(host, Math.min(30, Math.max(1, maxHops)));
      else netResult = await resolveHost(host);
    } catch (err) {
      netError = asMessage(err);
    } finally {
      netBusy = null;
    }
  }

  // Fix Center / Assistant
  let report = $state<DiagnosisReport | null>(null);
  let reportLoading = $state(false);
  let reportError = $state<string | null>(null);

  async function runDiagnose(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      reportError = 'Launch the GOP desktop shell to analyze this machine.';
      return;
    }
    if (!silent) {
      reportLoading = true;
      reportError = null;
    }
    try {
      report = await diagnose();
      reportError = null;
    } catch (err) {
      if (!silent || !report) reportError = asMessage(err);
    } finally {
      if (!silent) reportLoading = false;
    }
  }

  // Rescue Center
  let rescue = $state<RescueStatus | null>(null);
  let rescueLoading = $state(false);
  let rescueError = $state<string | null>(null);

  async function loadRescue(silent = false): Promise<void> {
    if (!isTauriRuntime()) {
      rescueError = 'Launch the GOP desktop shell to inspect the rescue state.';
      return;
    }
    if (!silent) {
      rescueLoading = true;
      rescueError = null;
    }
    try {
      rescue = await fetchRescueStatus();
      rescueError = null;
    } catch (err) {
      if (!silent || !rescue) rescueError = asMessage(err);
    } finally {
      if (!silent) rescueLoading = false;
    }
  }

  $effect(() => {
    if (section === 'apps') {
      return startPolling(() => loadApps(apps !== null), LIVE_INTERVALS.relaxed);
    }
    if (section === 'network-lab') {
      return startPolling(() => loadNetwork(network !== null), LIVE_INTERVALS.normal);
    }
    if (section === 'fix-center' || section === 'assistant') {
      return startPolling(() => runDiagnose(report !== null), LIVE_INTERVALS.slow);
    }
    if (section === 'rescue-center') {
      return startPolling(() => loadRescue(rescue !== null), LIVE_INTERVALS.slow);
    }
  });

  function severityStatus(severity: string): string {
    if (severity === 'warning') return 'attention';
    if (severity === 'attention') return 'attention';
    return 'ok';
  }
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-semibold tracking-tight">{item.label}</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">{item.summary}</p>
    </div>
    {#if section === 'apps'}
      <button
        type="button"
        class="gop-btn text-xs"
        onclick={() => void loadApps()}
        disabled={appsLoading}
      >
        <RefreshCw size={13} class={appsLoading ? 'animate-spin' : ''} /> Refresh
      </button>
    {:else if section === 'network-lab'}
      <button
        type="button"
        class="gop-btn text-xs"
        onclick={() => void loadNetwork()}
        disabled={networkLoading}
      >
        <RefreshCw size={13} class={networkLoading ? 'animate-spin' : ''} /> Refresh interfaces
      </button>
    {:else if section === 'fix-center' || section === 'assistant'}
      <button
        type="button"
        class="gop-btn text-xs"
        onclick={() => void runDiagnose()}
        disabled={reportLoading}
      >
        <RefreshCw size={13} class={reportLoading ? 'animate-spin' : ''} /> Re-analyze
      </button>
    {:else if section === 'rescue-center'}
      <button
        type="button"
        class="gop-btn text-xs"
        onclick={() => void loadRescue()}
        disabled={rescueLoading}
      >
        <RefreshCw size={13} class={rescueLoading ? 'animate-spin' : ''} /> Refresh
      </button>
    {/if}
  </div>

  {#if section === 'apps'}
    {#if appsError}
      <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
        {appsError}
      </div>
    {/if}
    {#if apps}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Package sources</h3>
          <StatusBadge status={apps.status} />
        </div>
        <div class="mt-3 flex flex-wrap gap-2">
          {#each apps.sources as source (source.name)}
            <span class="border-border bg-surface-muted rounded-full border px-2.5 py-1 text-xs">
              {source.name}: {source.available ? 'available' : 'not installed'}
            </span>
          {/each}
        </div>
        <p class="text-fg-muted mt-3 text-xs leading-relaxed">{apps.note}</p>
      </section>

      <section class="gop-card">
        <div class="grid gap-3 sm:grid-cols-[1fr_180px_auto] sm:items-end">
          <label class="block">
            <span class="gop-label">Filter applications</span>
            <input
              class="gop-input mt-1.5 w-full"
              placeholder="Name or version…"
              bind:value={appFilter}
            />
          </label>
          <label class="block">
            <span class="gop-label">Source</span>
            <select class="gop-input mt-1.5 w-full" bind:value={appSource}>
              <option value="all">All sources</option>
              {#each apps.sources as source (source.name)}
                <option value={source.name}>{source.name}</option>
              {/each}
            </select>
          </label>
          <p class="text-fg-muted text-xs">{filteredApps.length} of {apps.apps.length} apps</p>
        </div>
        <div class="mt-3 overflow-x-auto">
          <table class="gop-table">
            <thead>
              <tr>
                <th>Application</th><th>Version</th><th>Source</th><th>Manual uninstall command</th>
              </tr>
            </thead>
            <tbody>
              {#each filteredApps as app (app.source + ':' + app.name)}
                <tr>
                  <td>
                    <div class="font-medium">{app.name}</div>
                    {#if app.summary}<div class="text-fg-muted text-xs">{app.summary}</div>{/if}
                  </td>
                  <td class="font-mono text-xs">{app.version ?? 'Unavailable'}</td>
                  <td>{app.source}</td>
                  <td class="font-mono text-[11px] break-all">{app.uninstall_command}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if apps.apps.length === 0}
          <p class="text-fg-muted mt-3 text-sm">
            No installed packages were reported by available package managers.
          </p>
        {:else if filteredApps.length === 0}
          <p class="text-fg-muted mt-3 text-sm">No applications match the current filter.</p>
        {/if}
      </section>
    {:else if appsLoading}
      <LoadingState
        title="Loading installed applications"
        steps={[
          'Querying available package managers…',
          'Merging installed package lists…',
          'Sorting applications by name…',
        ]}
        hint="Read-only queries. GOP never installs or removes packages from this screen."
        skeleton
      />
    {/if}
  {:else if section === 'network-lab'}
    {#if networkError}
      <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
        {networkError}
      </div>
    {/if}
    {#if network}
      <section class="gop-card">
        <div class="flex items-center gap-2">
          <Network size={16} class="text-fg-muted" />
          <h3 class="gop-section-title">Adapters</h3>
        </div>
        {#if network.adapters.length === 0}
          <p class="text-fg-muted mt-2 text-sm">No network adapters were exposed by the OS.</p>
        {:else}
          <div class="mt-3 overflow-x-auto">
            <table class="gop-table">
              <thead>
                <tr>
                  <th>Adapter</th><th>Kind</th><th>State</th><th>IPv4</th><th>IPv6</th><th>
                    MAC
                  </th><th>Speed</th>
                </tr>
              </thead>
              <tbody>
                {#each network.adapters as adapter (adapter.name)}
                  <tr>
                    <td class="font-medium">{adapter.name}</td>
                    <td>{adapter.kind}</td>
                    <td>{adapter.operstate}</td>
                    <td class="font-mono text-[11px]">
                      {adapter.ipv4.length ? adapter.ipv4.join(', ') : 'None'}
                    </td>
                    <td class="font-mono text-[11px]">
                      {adapter.ipv6.length ? adapter.ipv6.join(', ') : 'None'}
                    </td>
                    <td class="font-mono text-[11px]">{adapter.mac ?? 'Unavailable'}</td>
                    <td>
                      {adapter.speed_mbps !== null ? `${adapter.speed_mbps} Mbps` : 'Unavailable'}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
        <dl class="gop-kv mt-3 sm:grid-cols-2">
          <div>
            <dt>Default gateway</dt>
            <dd>{network.gateway ?? 'Unavailable'}</dd>
          </div>
          <div>
            <dt>DNS servers</dt>
            <dd>{network.dns_servers.length ? network.dns_servers.join(', ') : 'Unavailable'}</dd>
          </div>
        </dl>
      </section>
    {:else if networkLoading}
      <LoadingState
        title="Reading network interfaces"
        steps={[
          'Reading interfaces from the OS…',
          'Resolving default gateway and DNS servers…',
          'Collecting traffic counters…',
        ]}
        hint="Local read-only interface data."
        skeleton
      />
    {/if}

    <section class="gop-card">
      <div class="flex items-center gap-2">
        <Activity size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Diagnostics</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs leading-relaxed">
        Only enter hosts on networks you are authorized to test. Arguments are validated and passed
        without a shell; every tool runs with a short timeout.
      </p>
      <div class="mt-3 grid gap-3 sm:grid-cols-[1fr_120px_120px] sm:items-end">
        <label class="block">
          <span class="gop-label">Host name or IP</span>
          <input
            class="gop-input mt-1.5 w-full font-mono"
            placeholder="example.com"
            bind:value={host}
            onkeydown={(event) => {
              if (event.key === 'Enter') void runNetTool('ping');
            }}
          />
        </label>
        <label class="block">
          <span class="gop-label">Ping count</span>
          <input
            class="gop-input mt-1.5 w-full"
            type="number"
            min="1"
            max="10"
            bind:value={pingCount}
          />
        </label>
        <label class="block">
          <span class="gop-label">Max hops</span>
          <input
            class="gop-input mt-1.5 w-full"
            type="number"
            min="1"
            max="30"
            bind:value={maxHops}
          />
        </label>
      </div>
      <div class="mt-3 flex flex-wrap gap-2">
        <button
          type="button"
          class="gop-btn-primary text-xs"
          disabled={netBusy !== null || !host.trim()}
          onclick={() => void runNetTool('ping')}
        >
          {netBusy === 'ping' ? 'Pinging…' : 'Ping'}
        </button>
        <button
          type="button"
          class="gop-btn text-xs"
          disabled={netBusy !== null || !host.trim()}
          onclick={() => void runNetTool('trace')}
        >
          {netBusy === 'trace' ? 'Tracing…' : 'Trace route'}
        </button>
        <button
          type="button"
          class="gop-btn text-xs"
          disabled={netBusy !== null || !host.trim()}
          onclick={() => void runNetTool('resolve')}
        >
          {netBusy === 'resolve' ? 'Resolving…' : 'Resolve DNS'}
        </button>
      </div>
      {#if netError}
        <p class="text-danger mt-3 text-sm">{netError}</p>
      {/if}
      {#if netResult}
        <div class="border-border mt-4 border-t pt-3">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <p class="text-fg text-sm font-medium">
              {netResult.tool}
              {netResult.target}
            </p>
            <StatusBadge status={netResult.status} />
          </div>
          {#if netResult.note}
            <p class="text-fg-muted mt-1 text-xs">{netResult.note}</p>
          {/if}
          {#if netResult.output}
            <pre
              class="border-border bg-surface-muted mt-2 max-h-72 overflow-auto rounded-lg border p-3 font-mono text-xs whitespace-pre-wrap">{netResult.output}</pre>
          {/if}
        </div>
      {/if}
    </section>
  {:else if section === 'fix-center' || section === 'assistant'}
    {#if section === 'assistant'}
      <section class="gop-card">
        <div class="flex items-center gap-2">
          <Stethoscope size={16} class="text-fg-muted" />
          <h3 class="gop-section-title">How this assistant works</h3>
        </div>
        <p class="text-fg-muted mt-2 text-sm leading-relaxed">
          The assistant reads live snapshots only — storage, memory, thermals, battery, failed
          units, and security checks. Every finding lists the evidence and a confidence level. It
          never changes settings, runs repairs, or guesses hardware specifications.
        </p>
      </section>
    {:else}
      <section class="gop-card">
        <div class="flex items-center gap-2">
          <Wrench size={16} class="text-fg-muted" />
          <h3 class="gop-section-title">Symptom analysis</h3>
        </div>
        <p class="text-fg-muted mt-2 text-sm leading-relaxed">
          Findings are derived from detected data with confidence ratings. Suggestions are guidance
          only; no changes are made without your approval.
        </p>
      </section>
    {/if}
    {#if reportError}
      <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
        {reportError}
      </div>
    {/if}
    {#if reportLoading && !report}
      <LoadingState
        title="Collecting system evidence"
        steps={[
          'Reading hardware and OS snapshots…',
          'Running read-only diagnostic checks…',
          'Compiling findings and suggestions…',
        ]}
        hint="Evidence is collected from live system data on this device only."
        skeleton
      />
    {/if}
    {#if report}
      <p class="text-fg-muted text-xs">
        Generated {formatTimestamp(report.generated_at_ms)} · {report.note}
      </p>
      {#each report.diagnoses as diagnosis (diagnosis.id)}
        <section class="gop-card">
          <div class="flex flex-wrap items-start justify-between gap-2">
            <h3 class="gop-section-title">{diagnosis.title}</h3>
            <div class="flex items-center gap-2">
              <StatusBadge status={severityStatus(diagnosis.severity)} label={diagnosis.severity} />
              <span class="text-fg-muted text-xs">confidence: {diagnosis.confidence}</span>
            </div>
          </div>
          <div class="mt-3 grid gap-4 sm:grid-cols-2">
            <div>
              <p class="gop-label">Evidence</p>
              <ul class="text-fg-muted mt-1.5 space-y-1 text-xs leading-relaxed">
                {#each diagnosis.evidence as line, index (index)}<li>• {line}</li>{/each}
              </ul>
            </div>
            <div>
              <p class="gop-label">Safe next steps</p>
              {#if diagnosis.suggestions.length}
                <ul class="text-fg-muted mt-1.5 space-y-1 text-xs leading-relaxed">
                  {#each diagnosis.suggestions as line, index (index)}<li>• {line}</li>{/each}
                </ul>
              {:else}
                <p class="text-fg-muted mt-1.5 text-xs">
                  No automated suggestion; review manually.
                </p>
              {/if}
            </div>
          </div>
        </section>
      {/each}
    {/if}
  {:else if section === 'rescue-center'}
    {#if rescueError}
      <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
        {rescueError}
      </div>
    {/if}
    {#if rescueLoading && !rescue}
      <LoadingState
        title="Inspecting rescue status"
        steps={['Checking boot mode…', 'Reviewing failed services…', 'Reading recent boot errors…']}
        hint="Read-only inspection. GOP does not change boot or service configuration automatically."
        skeleton
      />
    {/if}
    {#if rescue}
      <section class="gop-card">
        <div class="flex items-center gap-2">
          <ServerCog size={16} class="text-fg-muted" />
          <h3 class="gop-section-title">Startup status</h3>
        </div>
        <dl class="gop-kv mt-3 sm:grid-cols-2">
          <div>
            <dt>Boot mode</dt>
            <dd>{rescue.boot_mode}</dd>
          </div>
          <div>
            <dt>Failed units</dt>
            <dd>{rescue.failed_services.length}</dd>
          </div>
        </dl>
        {#if rescue.failed_services.length}
          <ul class="text-fg-muted mt-2 space-y-1 font-mono text-xs">
            {#each rescue.failed_services as service, index (index)}<li>• {service}</li>{/each}
          </ul>
        {/if}
      </section>

      <section class="gop-card">
        <h3 class="gop-section-title">Recent boot errors</h3>
        {#if rescue.recent_errors.length}
          <pre
            class="border-border bg-surface-muted mt-3 max-h-72 overflow-auto rounded-lg border p-3 font-mono text-xs whitespace-pre-wrap">{rescue.recent_errors.join(
              '\n',
            )}</pre>
        {:else}
          <p class="text-fg-muted mt-2 text-sm">No recent boot errors were reported.</p>
        {/if}
      </section>

      <section class="gop-card">
        <h3 class="gop-section-title">Official repair tools</h3>
        <table class="gop-table mt-3">
          <thead><tr><th>Tool</th><th>Purpose</th><th>Installed</th></tr></thead>
          <tbody>
            {#each rescue.tools as tool (tool.name)}
              <tr>
                <td class="font-mono text-xs">{tool.name}</td>
                <td>{tool.purpose}</td>
                <td>
                  <StatusBadge
                    status={tool.available ? 'ok' : 'unavailable'}
                    label={tool.available ? 'Available' : 'Not installed'}
                  />
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        <ul class="text-fg-muted mt-3 space-y-1 text-xs leading-relaxed">
          {#each rescue.notes as note, index (index)}<li>• {note}</li>{/each}
        </ul>
      </section>
    {/if}
  {/if}
</div>
