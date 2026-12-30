<script lang="ts">
  import { ArrowLeft, CircleDot } from '@lucide/svelte';

  import { iconFor } from '../icons';
  import type { NavItem } from '../nav';

  interface Props {
    item: NavItem;
    onBackToDashboard: () => void;
  }

  let { item, onBackToDashboard }: Props = $props();

  let Icon = $derived(iconFor(item.icon));
</script>

<section class="mx-auto max-w-2xl">
  <div class="border-border bg-surface rounded-2xl border p-6 sm:p-8">
    <div class="flex items-start gap-4">
      <div
        class="bg-accent-soft text-accent flex size-12 shrink-0 items-center justify-center rounded-xl"
      >
        <Icon size={22} />
      </div>
      <div class="min-w-0">
        <p class="text-fg-muted text-[11px] font-medium tracking-[0.14em] uppercase">
          {item.group}
        </p>
        <h2 class="text-fg mt-1 text-xl font-semibold tracking-tight sm:text-2xl">
          {item.label}
        </h2>
        <span
          class="border-border bg-surface-muted text-fg-muted mt-2 inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11px] font-semibold"
        >
          <CircleDot size={12} />
          {item.phase}
        </span>
      </div>
    </div>

    <p class="text-fg-muted mt-5 text-sm leading-relaxed">
      {item.summary}
    </p>

    <div class="border-border bg-surface-muted/60 mt-6 rounded-xl border border-dashed p-4">
      <p class="text-fg text-sm font-medium">Screen not available</p>
      <p class="text-fg-muted mt-1.5 text-xs leading-relaxed">
        This screen has no implementation in the current build. Every implemented screen reports
        real data from the OS or states honestly that data is unavailable.
      </p>
    </div>

    <button
      type="button"
      class="border-border bg-surface text-fg hover:border-accent/40 hover:text-accent mt-6 inline-flex items-center gap-2 rounded-lg border px-3.5 py-2 text-sm font-medium transition-colors"
      onclick={onBackToDashboard}
    >
      <ArrowLeft size={15} />
      Back to Dashboard
    </button>
  </div>
</section>
