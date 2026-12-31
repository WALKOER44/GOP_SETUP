<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    /** Short uppercase-style label describing the operation. */
    title?: string;
    /** Optional rotating stage messages; cycles while mounted (unless reduced motion). */
    steps?: string[];
    /** Muted secondary hint shown under the bar. */
    hint?: string | null;
    /** Show three shimmer placeholder lines (hidden in compact mode). */
    skeleton?: boolean;
    /** Drop the card chrome when nested inside an existing card. */
    bare?: boolean;
    /** Denser single-row variant for inline refreshes. */
    compact?: boolean;
    /** Optional actions (e.g. Cancel) rendered in the footer. */
    children?: Snippet;
  }

  let {
    title = 'Working…',
    steps = [],
    hint = null,
    skeleton = false,
    bare = false,
    compact = false,
    children,
  }: Props = $props();

  let index = $state(0);
  let reducedMotion = $state(false);

  const stepCount = $derived(steps.length);
  const currentStep = $derived(stepCount > 0 ? steps[index % stepCount] : title);
  const statusText = $derived(hint ? `${title} — ${hint}` : title);

  $effect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const query = window.matchMedia('(prefers-reduced-motion: reduce)');
    reducedMotion = query.matches;
    const onChange = (event: MediaQueryListEvent) => {
      reducedMotion = event.matches;
    };
    query.addEventListener('change', onChange);
    return () => query.removeEventListener('change', onChange);
  });

  $effect(() => {
    if (reducedMotion || stepCount < 2) {
      index = 0;
      return;
    }
    const timer = window.setInterval(() => {
      index = (index + 1) % stepCount;
    }, 1400);
    return () => window.clearInterval(timer);
  });
</script>

<div
  class={['gop-loader', bare ? 'gop-loader-bare' : '', compact ? 'gop-loader-compact' : '']}
  aria-busy="true"
>
  <span class="sr-only" role="status" aria-live="polite">{statusText}</span>

  <div class="flex items-start gap-3" aria-hidden="true">
    <div class="gop-loader-blocks">
      <span></span><span></span><span></span><span></span>
    </div>
    <div class="min-w-0 flex-1">
      <p class="gop-loader-title">{title}</p>
      <p class="gop-loader-step">
        {#key currentStep}
          <span class="gop-loader-step-text">{currentStep}</span>
        {/key}
      </p>
    </div>
  </div>

  <div class="gop-loader-track" aria-hidden="true">
    <div class="gop-loader-bar"></div>
  </div>

  {#if skeleton && !compact}
    <div class="gop-loader-skeleton" aria-hidden="true">
      <span class="gop-skel-line" style="width: 82%"></span>
      <span class="gop-skel-line" style="width: 64%"></span>
      <span class="gop-skel-line" style="width: 73%"></span>
    </div>
  {/if}

  {#if hint || children}
    <div class="gop-loader-foot">
      {#if hint}
        <p class="gop-loader-hint" aria-hidden="true">{hint}</p>
      {/if}
      {#if children}
        {@render children()}
      {/if}
    </div>
  {/if}
</div>
