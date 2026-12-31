<script lang="ts">
  import { onMount } from 'svelte';
  import { Info, RefreshCw, Stethoscope } from '@lucide/svelte';

  import { asMessage, fetchCheckup, isTauriRuntime } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import RingGauge from '../components/RingGauge.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { formatTimestamp } from '../format';
  import type { CheckupItem, CheckupReport } from '../types';

  interface Props {
    onNavigate: (id: string) => void;
  }

  let { onNavigate }: Props = $props();

  let report = $state<CheckupReport | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);

  async function load(): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to run the laptop checkup.';
      return;
    }
    loading = true;
    error = null;
    try {
      report = await fetchCheckup();
    } catch (err) {
      error = asMessage(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
  });

  let tone = $derived<'accent' | 'warn' | 'danger'>(
    !report ? 'accent' : report.score >= 86 ? 'accent' : report.score >= 70 ? 'warn' : 'danger',
  );
  let issues = $derived(report?.items.filter((item) => item.status === 'attention') ?? []);

  function itemTone(item: CheckupItem): string {
    if (item.status === 'ok') return 'border-border bg-surface-muted/60';
    if (item.status === 'attention') return 'border-warn/50 bg-warn/5';
    return 'border-border bg-surface-muted/40 border-dashed';
  }
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg flex items-center gap-2 text-xl font-semibold tracking-tight">
        <Stethoscope size={20} class="text-accent" /> Laptop Checkup
      </h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
        One-click, read-only health check for storage, memory, temperature, battery, security,
        drivers, and firmware. GOP never changes settings or installs anything from here.
      </p>
    </div>
    <button
      type="button"
      class="gop-btn text-xs"
      onclick={() => void load()}
      disabled={loading || !isTauriRuntime()}
    >
      <RefreshCw size={13} class={loading ? 'animate-spin' : ''} /> Scan again
    </button>
  </div>

  {#if error}
    <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
      <p class="text-fg flex items-start gap-2">
        <Info size={16} class="text-fg-muted mt-0.5 shrink-0" />{error}
      </p>
    </div>
  {/if}

  {#if loading && !report}
    <LoadingState
      title="Checking your laptop"
      steps={[
        'Reading storage, memory, and temperature sensors…',
        'Checking battery health and charge cycles…',
        'Reviewing local security checks and drivers…',
        'Putting together plain-language advice…',
      ]}
      hint="Read-only checkup. Nothing is modified or installed."
      skeleton
    />
  {:else if report}
    {#if loading}
      <LoadingState
        compact
        title="Re-running the checkup"
        steps={['Refreshing sensors and checks…']}
      />
    {/if}

    <section class="gop-card flex flex-wrap items-center gap-6">
      <RingGauge
        value={report.score}
        label="Health score"
        display={`${report.score}`}
        sublabel={report.verdict}
        {tone}
        size={132}
      />
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-2">
          <StatusBadge status={report.status} label={report.verdict} />
          <span class="text-fg-muted text-xs">{report.device_name}</span>
        </div>
        <p class="text-fg mt-3 text-base leading-snug font-medium">{report.headline}</p>
        <p class="text-fg-muted mt-1 text-xs">
          Checked {formatTimestamp(report.generated_at_ms)} · {issues.length} item(s) need attention
        </p>
      </div>
    </section>

    <div class="grid gap-3 md:grid-cols-2">
      {#each report.items as item (item.id)}
        <article class={`rounded-xl border p-4 ${itemTone(item)}`}>
          <div class="flex flex-wrap items-start justify-between gap-2">
            <div class="min-w-0">
              <p class="gop-label">{item.label}</p>
              <p class="text-fg mt-1 text-lg font-semibold tracking-tight">{item.value}</p>
            </div>
            <StatusBadge status={item.status} />
          </div>
          <p class="text-fg-muted mt-2 text-sm leading-relaxed">{item.detail}</p>
          {#if item.advice}
            <p class="text-fg mt-2 text-sm leading-relaxed">{item.advice}</p>
          {/if}
          {#if item.action_view && item.action_label}
            <button
              type="button"
              class="gop-btn mt-3 text-xs"
              onclick={() => onNavigate(item.action_view ?? 'dashboard')}
            >
              {item.action_label}
            </button>
          {/if}
        </article>
      {/each}
    </div>

    <section class="gop-card">
      <h3 class="gop-section-title">About this checkup</h3>
      <ul class="text-fg-muted mt-2 space-y-1 text-xs leading-relaxed">
        {#each report.notes as note (note)}
          <li class="flex items-start gap-2">
            <span class="bg-fg-muted/50 mt-1.5 size-1 shrink-0 rounded-full"></span>
            <span>{note}</span>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</div>
