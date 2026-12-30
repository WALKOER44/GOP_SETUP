<script lang="ts">
  import { onMount } from 'svelte';
  import { ChevronDown } from '@lucide/svelte';

  import { formatBytes, formatMhz, formatRate } from '../format';
  import { subscribePerformance } from '../livePerf';
  import type { PerformanceSnapshot } from '../types';

  let perf = $state<PerformanceSnapshot | null>(null);
  let panelPerf = $state<PerformanceSnapshot | null>(null);
  let expanded = $state(false);
  let root = $state<HTMLDivElement | null>(null);

  onMount(() =>
    subscribePerformance((snapshot) => {
      if (snapshot) perf = snapshot;
    }),
  );

  function onDocumentClick(event: MouseEvent): void {
    if (!expanded) return;
    if (root && event.target instanceof Node && !root.contains(event.target)) {
      expanded = false;
    }
  }

  function onWindowKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') expanded = false;
  }

  // Only refresh the expanded panel while it is visible; the collapsed pill
  // renders just CPU/RAM so closed panels do not churn DOM every tick.
  $effect(() => {
    if (expanded && perf) panelPerf = perf;
  });

  let cpuText = $derived(perf ? `${Math.round(perf.cpu.usage_percent)}%` : '—');
  let memText = $derived(perf ? `${Math.round(perf.memory.usage_percent)}%` : '—');
</script>

<svelte:document onclick={onDocumentClick} />
<svelte:window onkeydown={onWindowKeydown} />

<div class="pointer-events-none fixed inset-x-0 top-2.5 z-50 flex justify-center">
  <div bind:this={root} class="pointer-events-auto max-w-[92vw]">
    <div
      class="overflow-hidden rounded-full border border-[#f5f3ec]/20 bg-[#14130f] text-[#f5f3ec] shadow-[0_10px_28px_rgba(0,0,0,0.28)] transition-[width,border-radius] duration-300 ease-out motion-reduce:transition-none {expanded
        ? 'w-[430px] rounded-[26px]'
        : 'w-[208px] rounded-full'}"
    >
      <button
        type="button"
        class="flex w-full items-center justify-between gap-2 px-3.5 py-2 text-left"
        aria-expanded={expanded}
        aria-controls="gop-island-panel"
        aria-label="Toggle live system overview"
        onclick={() => (expanded = !expanded)}
      >
        <span
          class="flex min-w-0 items-center gap-2 font-mono text-[11px] font-semibold tracking-wide"
        >
          <span class="size-2 shrink-0 rounded-full bg-[#9cbfa6]" aria-hidden="true"></span>
          <span class="truncate">
            CPU {cpuText} <span class="opacity-40">·</span> RAM {memText}
          </span>
        </span>
        <ChevronDown
          size={14}
          class="shrink-0 opacity-70 transition-transform duration-300 motion-reduce:transition-none {expanded
            ? 'rotate-180'
            : ''}"
        />
      </button>

      <div
        id="gop-island-panel"
        class="grid transition-[grid-template-rows] duration-300 ease-out motion-reduce:transition-none {expanded
          ? 'grid-rows-[1fr]'
          : 'grid-rows-[0fr]'}"
      >
        <div class="overflow-hidden">
          <div class="border-t border-[#f5f3ec]/15 px-3.5 pt-3 pb-3.5">
            {#if panelPerf}
              <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
                <div class="border border-[#f5f3ec]/15 bg-white/5 px-2.5 py-2">
                  <p class="font-mono text-[9px] tracking-[0.14em] text-[#f5f3ec]/50 uppercase">
                    CPU
                  </p>
                  <p class="mt-1 font-mono text-sm font-semibold">
                    {Math.round(panelPerf.cpu.usage_percent)}%
                  </p>
                  <p class="mt-0.5 truncate font-mono text-[10px] text-[#f5f3ec]/55">
                    {formatMhz(panelPerf.cpu.current_mhz)}
                  </p>
                </div>
                <div class="border border-[#f5f3ec]/15 bg-white/5 px-2.5 py-2">
                  <p class="font-mono text-[9px] tracking-[0.14em] text-[#f5f3ec]/50 uppercase">
                    Memory
                  </p>
                  <p class="mt-1 font-mono text-sm font-semibold">
                    {Math.round(panelPerf.memory.usage_percent)}%
                  </p>
                  <p class="mt-0.5 truncate font-mono text-[10px] text-[#f5f3ec]/55">
                    {formatBytes(panelPerf.memory.used_bytes)} / {formatBytes(
                      panelPerf.memory.total_bytes,
                    )}
                  </p>
                </div>
                <div class="border border-[#f5f3ec]/15 bg-white/5 px-2.5 py-2">
                  <p class="font-mono text-[9px] tracking-[0.14em] text-[#f5f3ec]/50 uppercase">
                    Network
                  </p>
                  <p class="mt-1 truncate font-mono text-sm font-semibold">
                    ↓ {formatRate(panelPerf.network.rx_bytes_per_sec)}
                  </p>
                  <p class="mt-0.5 truncate font-mono text-[10px] text-[#f5f3ec]/55">
                    ↑ {formatRate(panelPerf.network.tx_bytes_per_sec)}
                  </p>
                </div>
                <div class="border border-[#f5f3ec]/15 bg-white/5 px-2.5 py-2">
                  <p class="font-mono text-[9px] tracking-[0.14em] text-[#f5f3ec]/50 uppercase">
                    Disk
                  </p>
                  <p class="mt-1 truncate font-mono text-sm font-semibold">
                    R {formatRate(panelPerf.disk_io.read_bytes_per_sec)}
                  </p>
                  <p class="mt-0.5 truncate font-mono text-[10px] text-[#f5f3ec]/55">
                    W {formatRate(panelPerf.disk_io.write_bytes_per_sec)}
                  </p>
                </div>
              </div>
              <p class="mt-2.5 font-mono text-[10px] tracking-wide text-[#f5f3ec]/50">
                {panelPerf.cpu.temperature_c !== null
                  ? `CPU ${panelPerf.cpu.temperature_c.toFixed(1)} °C`
                  : 'CPU temp Unavailable'} · {panelPerf.sensors.temperatures.length +
                  panelPerf.sensors.fans.length} sensors · live 1.5s
              </p>
            {:else}
              <p class="text-[11px] text-[#f5f3ec]/60">
                Performance counters are unavailable in this context.
              </p>
            {/if}
          </div>
        </div>
      </div>
    </div>
  </div>
</div>
