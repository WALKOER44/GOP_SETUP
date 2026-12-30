<script lang="ts">
  import { iconFor } from '../icons';
  import { sectionItems, type NavSection } from '../nav';

  interface Props {
    section: NavSection;
    active: boolean;
    onSelect: (section: NavSection) => void;
  }

  let { section, active, onSelect }: Props = $props();

  let Icon = $derived(iconFor(section.icon));
  let count = $derived(sectionItems(section).length);
</script>

<button
  type="button"
  class="flex w-full items-center gap-2.5 border-2 px-3 py-2 text-left text-[13px] transition-all {active
    ? 'border-border bg-accent-soft text-fg shadow-brutal-sm font-semibold'
    : 'text-fg-muted hover:bg-surface-muted hover:text-fg border-transparent'}"
  aria-current={active ? 'page' : undefined}
  title={count > 1 ? `${count} pages in ${section.label}` : section.label}
  onclick={() => onSelect(section)}
>
  <Icon size={16} strokeWidth={2} class="shrink-0" />
  <span class="flex-1 truncate">{section.label}</span>
  {#if count > 1}
    <span
      class="border-border bg-surface text-fg-muted border px-1.5 font-mono text-[10px] leading-4"
      aria-label={`${count} pages`}
    >
      {count}
    </span>
  {/if}
</button>
