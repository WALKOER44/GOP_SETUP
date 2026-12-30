<script lang="ts">
  import { onMount } from 'svelte';
  import { Moon, Sun } from '@lucide/svelte';

  import { fetchAppInfo, fetchRuntimePaths, isTauriRuntime } from '../api';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import type { AppInfo, RuntimePaths } from '../types';

  interface Props {
    theme: 'light' | 'dark';
    onToggleTheme: () => void;
  }

  let { theme, onToggleTheme }: Props = $props();

  let redactDefault = $state(true);
  let info = $state<AppInfo | null>(null);
  let paths = $state<RuntimePaths | null>(null);

  onMount(() => {
    try {
      const stored = localStorage.getItem('gop.report.redact');
      if (stored !== null) redactDefault = stored !== 'false';
    } catch {
      // Keep the safe default.
    }
    if (!isTauriRuntime()) return;
    const stop = startPolling(async () => {
      try {
        info = await fetchAppInfo();
      } catch {
        // Keep the previous value on transient failures.
      }
      try {
        paths = await fetchRuntimePaths();
      } catch {
        // Keep the previous value on transient failures.
      }
    }, LIVE_INTERVALS.relaxed);
    return stop;
  });

  function updateRedact(value: boolean): void {
    redactDefault = value;
    try {
      localStorage.setItem('gop.report.redact', String(value));
    } catch {
      // Preference applies to this session only.
    }
  }
</script>

<div class="space-y-5">
  <div>
    <h2 class="text-fg text-xl font-semibold tracking-tight">Settings</h2>
    <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
      Local preferences only. GOP has no account system, no cloud sync, and no telemetry.
    </p>
  </div>

  <section class="gop-card">
    <h3 class="gop-section-title">Appearance</h3>
    <div class="mt-3 flex items-center justify-between gap-3">
      <div>
        <p class="text-fg text-sm font-medium">Theme</p>
        <p class="text-fg-muted text-xs">Current: {theme === 'dark' ? 'Dark' : 'Light'}</p>
      </div>
      <button type="button" class="gop-btn text-xs" onclick={onToggleTheme}>
        {#if theme === 'dark'}<Sun size={14} /> Switch to light{:else}<Moon size={14} /> Switch to dark{/if}
      </button>
    </div>
  </section>

  <section class="gop-card">
    <h3 class="gop-section-title">Privacy defaults</h3>
    <label class="mt-3 flex items-start gap-2 text-sm">
      <input
        type="checkbox"
        checked={redactDefault}
        onchange={(event) => updateRedact((event.currentTarget as HTMLInputElement).checked)}
      />
      <span>
        Redact host identifiers in exported reports by default
        <span class="text-fg-muted block text-xs">
          Hostname, MAC addresses, local IPs, gateway, and DNS servers are replaced with
          “[redacted]”.
        </span>
      </span>
    </label>
    <p class="text-fg-muted mt-3 text-xs leading-relaxed">
      Reports are saved locally under {paths?.reports_dir || '~/GOP Reports/'}. No report data is
      sent anywhere.
    </p>
  </section>

  <section class="gop-card">
    <h3 class="gop-section-title">Storage and mode</h3>
    <dl class="gop-kv mt-3 sm:grid-cols-2">
      <div>
        <dt>Report location</dt>
        <dd class="font-mono text-xs break-all">{paths?.reports_dir || '~/GOP Reports/'}</dd>
      </div>
      <div>
        <dt>Plugin directory</dt>
        <dd class="font-mono text-xs break-all">
          {paths?.plugins_dir || '~/.local/share/gop/plugins/'}
        </dd>
      </div>
      <div>
        <dt>Cache directory</dt>
        <dd class="font-mono text-xs break-all">{paths?.cache_dir || 'Unavailable'}</dd>
      </div>
      <div>
        <dt>Runtime</dt>
        <dd>{isTauriRuntime() ? 'Tauri desktop shell' : 'Browser preview'}</dd>
      </div>
      <div>
        <dt>Mode</dt>
        <dd>
          {paths
            ? paths.portable
              ? 'Portable (GOP_DATA_DIR)'
              : 'Standard local install'
            : 'Unavailable'}
        </dd>
      </div>
      <div>
        <dt>Edition</dt>
        <dd>Desktop binary / Portable launcher</dd>
      </div>
    </dl>
    <p class="text-fg-muted mt-3 text-xs leading-relaxed">
      Portable mode uses the same binary without an installer; GOP does not write outside the report
      and plugin locations listed above.
    </p>
  </section>

  <section class="gop-card">
    <h3 class="gop-section-title">About</h3>
    <dl class="gop-kv mt-3 sm:grid-cols-2">
      <div>
        <dt>Product</dt>
        <dd>{info?.name ?? 'GOP'}</dd>
      </div>
      <div>
        <dt>Version</dt>
        <dd>{info?.version ?? 'Unavailable outside desktop shell'}</dd>
      </div>
      <div>
        <dt>Build</dt>
        <dd>{info?.phase ?? 'GOP PRD v1.6'}</dd>
      </div>
      <div>
        <dt>Telemetry</dt>
        <dd>None</dd>
      </div>
    </dl>
  </section>
</div>
