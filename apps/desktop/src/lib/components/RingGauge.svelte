<script lang="ts">
  interface Props {
    /** Percentage 0–100, or null when the OS interface does not expose a value. */
    value: number | null;
    label: string;
    /** Override the center readout (defaults to the rounded percentage). */
    display?: string;
    sublabel?: string;
    tone?: 'accent' | 'info' | 'warn' | 'danger';
    /** Outer diameter in pixels. */
    size?: number;
  }

  let { value, label, display, sublabel, tone = 'accent', size = 96 }: Props = $props();

  const RADIUS = 42;
  const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

  let clamped = $derived(
    value === null || !Number.isFinite(value) ? 0 : Math.min(100, Math.max(0, value)),
  );
  let dashOffset = $derived(CIRCUMFERENCE * (1 - clamped / 100));
  let centerText = $derived(display ?? (value === null ? '—' : `${Math.round(clamped)}%`));
  let toneColor = $derived(
    tone === 'info'
      ? 'var(--gop-info)'
      : tone === 'warn'
        ? 'var(--gop-warn)'
        : tone === 'danger'
          ? 'var(--gop-danger)'
          : 'var(--gop-accent)',
  );
  let ariaLabel = $derived(
    value === null || !Number.isFinite(value)
      ? `${label}: Unavailable`
      : `${label}: ${Math.round(clamped)}%`,
  );
</script>

<div class="flex flex-col items-center gap-1.5">
  <p class="gop-label leading-none">{label}</p>
  <div class="relative shrink-0" style={`width: ${size}px; height: ${size}px;`}>
    <svg viewBox="0 0 100 100" class="size-full -rotate-90" role="img" aria-label={ariaLabel}>
      <circle
        cx="50"
        cy="50"
        r={RADIUS}
        fill="none"
        stroke="var(--gop-surface-muted)"
        stroke-width="11"
      />
      <circle
        cx="50"
        cy="50"
        r={RADIUS}
        fill="none"
        stroke={toneColor}
        stroke-width="11"
        stroke-dasharray={CIRCUMFERENCE}
        stroke-dashoffset={dashOffset}
        stroke-linecap="butt"
        class="transition-[stroke-dashoffset] duration-300 ease-out motion-reduce:transition-none"
      />
    </svg>
    <div class="pointer-events-none absolute inset-0 flex items-center justify-center">
      <span class="text-fg font-mono text-xl leading-none font-bold tabular-nums">
        {centerText}
      </span>
    </div>
  </div>
  {#if sublabel}
    <p class="text-fg-muted max-w-full truncate text-center font-mono text-[10px] leading-tight">
      {sublabel}
    </p>
  {/if}
</div>
