<script lang="ts">
  import { iconFor } from '../icons';
  import type { NavItem } from '../nav';

  interface Props {
    item: NavItem;
    active: boolean;
    onSelect: (id: string) => void;
  }

  let { item, active, onSelect }: Props = $props();

  let Icon = $derived(iconFor(item.icon));
</script>

<button
  type="button"
  class="flex w-full items-center gap-2.5 border-2 px-3 py-2 text-left text-[13px] transition-all {active
    ? 'border-border bg-accent-soft text-fg shadow-brutal-sm font-semibold'
    : 'text-fg-muted hover:bg-surface-muted hover:text-fg border-transparent'}"
  aria-current={active ? 'page' : undefined}
  onclick={() => onSelect(item.id)}
>
  <Icon size={16} strokeWidth={2} class="shrink-0" />
  <span class="truncate">{item.label}</span>
</button>
