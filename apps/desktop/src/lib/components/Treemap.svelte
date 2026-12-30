<script lang="ts">
  import { formatBytes } from '../format';
  import { layoutTreemap } from '../treemap';
  import type { FolderNode } from '../types';

  interface Props {
    nodes: readonly FolderNode[];
  }

  let { nodes }: Props = $props();

  const WIDTH = 1000;
  const HEIGHT = 360;
  const palette = [
    '#0f766e',
    '#0d9488',
    '#0e7490',
    '#0369a1',
    '#1d4ed8',
    '#4338ca',
    '#6d28d9',
    '#a21caf',
    '#be185d',
    '#b45309',
    '#c2410c',
    '#475569',
  ];

  let rects = $derived(
    layoutTreemap(
      nodes.map((node) => ({
        key: node.path,
        label: node.name,
        value: node.size_bytes,
      })),
      WIDTH,
      HEIGHT,
    ),
  );

  function truncateLabel(label: string, width: number): string {
    const maxChars = Math.max(3, Math.floor((width - 16) / 7));
    return label.length > maxChars ? `${label.slice(0, maxChars - 1)}…` : label;
  }
</script>

{#if rects.length === 0}
  <p class="text-fg-muted text-sm">No subfolders with measurable size were found at this level.</p>
{:else}
  <figure>
    <svg
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      class="border-border bg-surface-muted h-auto w-full rounded-xl border"
      role="img"
      aria-label={`Folder treemap of ${rects.length} folders sized by disk usage`}
    >
      {#each rects as rect, index (rect.key)}
        <g>
          <title>{rect.key} — {formatBytes(rect.value)}</title>
          <rect
            x={rect.x}
            y={rect.y}
            width={rect.width}
            height={rect.height}
            rx="3"
            fill={palette[index % palette.length]}
            stroke="var(--gop-surface)"
            stroke-width="2"
          />
          {#if rect.width >= 72 && rect.height >= 26}
            <text
              x={rect.x + 8}
              y={rect.y + 18}
              fill="#ffffff"
              font-size="13"
              font-weight="600"
              pointer-events="none"
            >
              {truncateLabel(rect.label, rect.width)}
            </text>
          {/if}
          {#if rect.width >= 72 && rect.height >= 46}
            <text
              x={rect.x + 8}
              y={rect.y + 35}
              fill="#ffffff"
              fill-opacity="0.88"
              font-size="11"
              pointer-events="none"
            >
              {formatBytes(rect.value)}
            </text>
          {/if}
        </g>
      {/each}
    </svg>
    <figcaption class="mt-3">
      <ul class="grid gap-1.5 sm:grid-cols-2 xl:grid-cols-3" aria-label="Treemap legend">
        {#each rects.slice(0, 12) as rect, index (rect.key)}
          <li class="flex min-w-0 items-center gap-2 text-xs" title={rect.key}>
            <span
              class="size-2.5 shrink-0 rounded-sm"
              style={`background:${palette[index % palette.length]}`}
              aria-hidden="true"
            ></span>
            <span class="text-fg truncate font-medium">{rect.label}</span>
            <span class="text-fg-muted ml-auto shrink-0 font-mono">
              {formatBytes(rect.value)}
            </span>
          </li>
        {/each}
      </ul>
      {#if rects.length > 12}
        <p class="text-fg-muted mt-2 text-xs">
          +{rects.length - 12} smaller folder(s) not listed in the legend.
        </p>
      {/if}
    </figcaption>
  </figure>
{/if}
