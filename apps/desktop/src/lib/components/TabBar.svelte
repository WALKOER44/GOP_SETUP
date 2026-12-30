<script lang="ts">
  import type { NavItem } from '../nav';

  interface Props {
    items: NavItem[];
    activeId: string;
    label: string;
    onSelect: (id: string) => void;
  }

  let { items, activeId, label, onSelect }: Props = $props();
</script>

<div class="gop-tabbar flex flex-wrap gap-1" role="tablist" aria-label={`${label} sections`}>
  {#each items as item (item.id)}
    <button
      type="button"
      role="tab"
      aria-selected={activeId === item.id}
      class="border-2 px-3 py-1.5 text-xs font-semibold transition-all {activeId === item.id
        ? 'border-border bg-accent shadow-brutal-sm text-[var(--gop-accent-contrast)]'
        : 'border-border/40 text-fg-muted hover:bg-surface hover:text-fg'}"
      onclick={() => onSelect(item.id)}
    >
      {item.tabLabel ?? item.label}
    </button>
  {/each}
</div>
