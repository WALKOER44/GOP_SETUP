<script lang="ts">
  import { tick } from 'svelte';
  import { Search } from '@lucide/svelte';

  import { navSections, sectionItems, type NavItem } from '../nav';

  interface Props {
    open: boolean;
    onClose: () => void;
    onSelect: (id: string) => void;
  }

  let { open, onClose, onSelect }: Props = $props();

  interface Entry {
    item: NavItem;
    section: string;
    haystack: string;
  }

  const entries: Entry[] = [];
  for (const section of navSections) {
    for (const item of sectionItems(section)) {
      if (item.id === 'assistant') continue;
      entries.push({
        item,
        section: section.label,
        haystack:
          `${item.label} ${item.tabLabel ?? ''} ${section.label} ${item.summary}`.toLowerCase(),
      });
    }
  }

  let query = $state('');
  let activeIndex = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);

  let filtered = $derived.by(() => {
    const tokens = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (tokens.length === 0) return entries;
    return entries.filter((entry) => tokens.every((token) => entry.haystack.includes(token)));
  });

  $effect(() => {
    if (open) {
      query = '';
      activeIndex = 0;
      void tick().then(() => inputEl?.focus());
    }
  });

  $effect(() => {
    if (activeIndex >= filtered.length) {
      activeIndex = Math.max(0, filtered.length - 1);
    }
  });

  function choose(id: string): void {
    onSelect(id);
    onClose();
  }

  function onWindowKeydown(event: KeyboardEvent): void {
    if (!open) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      onClose();
      return;
    }
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      if (filtered.length) activeIndex = (activeIndex + 1) % filtered.length;
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      if (filtered.length) activeIndex = (activeIndex - 1 + filtered.length) % filtered.length;
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const pick = filtered[activeIndex];
      if (pick) choose(pick.item.id);
    }
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

{#if open}
  <div class="fixed inset-0 z-[60] flex items-start justify-center px-4 pt-[12vh]">
    <button
      type="button"
      class="absolute inset-0 bg-black/45"
      aria-label="Close search"
      onclick={onClose}
    ></button>
    <div
      class="border-border bg-surface shadow-brutal relative w-full max-w-xl border-2"
      role="dialog"
      aria-modal="true"
      aria-label="Search pages"
    >
      <div class="border-border flex items-center gap-2 border-b-2 px-3">
        <Search size={15} class="text-fg-muted shrink-0" />
        <input
          bind:this={inputEl}
          bind:value={query}
          class="text-fg placeholder:text-fg-muted/70 w-full bg-transparent px-1 py-3 text-sm outline-none"
          placeholder="Search pages — CPU, cleanup, keyboard, reports…"
          aria-label="Search pages"
          autocomplete="off"
          spellcheck="false"
        />
        <kbd
          class="border-border bg-surface-muted text-fg-muted hidden shrink-0 border px-1.5 py-0.5 font-mono text-[10px] sm:inline"
        >
          Esc
        </kbd>
      </div>

      <div
        class="gop-scroll max-h-[52vh] overflow-y-auto p-1.5"
        role="listbox"
        aria-label="Search results"
      >
        {#each filtered as entry, index (entry.item.id)}
          <button
            type="button"
            role="option"
            aria-selected={index === activeIndex}
            class="flex w-full items-center justify-between gap-3 border-2 px-3 py-2 text-left transition-colors {index ===
            activeIndex
              ? 'border-border bg-accent-soft text-fg'
              : 'text-fg-muted hover:bg-surface-muted hover:text-fg border-transparent'}"
            onclick={() => choose(entry.item.id)}
            onmouseenter={() => (activeIndex = index)}
          >
            <span class="min-w-0">
              <span class="text-fg block truncate text-sm font-medium">
                {entry.item.label}
              </span>
              <span class="text-fg-muted block truncate text-xs">{entry.item.summary}</span>
            </span>
            <span
              class="border-border bg-surface text-fg-muted hidden shrink-0 border px-1.5 py-0.5 font-mono text-[10px] sm:inline"
            >
              {entry.section}
            </span>
          </button>
        {:else}
          <p class="text-fg-muted px-3 py-6 text-center text-sm">
            No page matches “{query.trim()}”.
          </p>
        {/each}
      </div>

      <div
        class="border-border text-fg-muted flex items-center justify-between gap-2 border-t-2 px-3 py-2 font-mono text-[10px]"
      >
        <span>↑↓ navigate · Enter open · Esc close</span>
        <span>{filtered.length} page(s)</span>
      </div>
    </div>
  </div>
{/if}
