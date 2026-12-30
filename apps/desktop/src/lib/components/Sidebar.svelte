<script lang="ts">
  import { X } from '@lucide/svelte';

  import { itemsInGroup, navGroups } from '../nav';
  import NavItemButton from './NavItemButton.svelte';

  interface Props {
    activeId: string;
    open: boolean;
    version: string;
    onSelect: (id: string) => void;
    onClose: () => void;
  }

  let { activeId, open, version, onSelect, onClose }: Props = $props();

  let sections = $derived(navGroups.map((group) => ({ group, items: itemsInGroup(group) })));
</script>

{#if open}
  <button
    type="button"
    class="fixed inset-0 z-30 bg-black/55 backdrop-blur-sm lg:hidden"
    aria-label="Close navigation"
    onclick={onClose}
  ></button>
{/if}

<aside
  id="gop-sidebar"
  class="border-border bg-sidebar fixed inset-y-0 left-0 z-40 flex w-72 shrink-0 flex-col border-r transition-transform duration-200 ease-out lg:static lg:translate-x-0 {open
    ? 'translate-x-0'
    : '-translate-x-full'}"
  aria-label="Primary navigation"
>
  <div class="border-border flex h-16 shrink-0 items-center justify-between gap-3 border-b px-4">
    <div class="flex items-center gap-3">
      <div
        class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-teal-300 via-emerald-400 to-emerald-600 text-sm font-black text-slate-950 shadow-sm shadow-emerald-500/20"
        aria-hidden="true"
      >
        G
      </div>
      <div class="min-w-0">
        <p class="text-fg text-sm leading-tight font-semibold tracking-tight">GOP</p>
        <p class="text-fg-muted text-[11px]">PC Intelligence</p>
      </div>
    </div>
    <button
      type="button"
      class="text-fg-muted hover:bg-surface-muted hover:text-fg inline-flex size-8 items-center justify-center rounded-lg transition-colors lg:hidden"
      aria-label="Close navigation"
      onclick={onClose}
    >
      <X size={16} />
    </button>
  </div>

  <nav class="gop-scroll flex-1 space-y-4 overflow-y-auto px-3 py-4">
    {#each sections as section (section.group)}
      <div>
        <p class="text-fg-muted px-3 pb-1.5 text-[10px] font-semibold tracking-[0.16em] uppercase">
          {section.group}
        </p>
        <ul class="space-y-0.5">
          {#each section.items as item (item.id)}
            <li>
              <NavItemButton {item} active={activeId === item.id} {onSelect} />
            </li>
          {/each}
        </ul>
      </div>
    {/each}
  </nav>

  <div class="border-border shrink-0 border-t px-4 py-3.5">
    <div class="text-fg-muted flex items-center justify-between gap-2 text-xs">
      <span class="font-medium">GOP v{version}</span>
      <span
        class="border-border bg-surface-muted rounded-full border px-2 py-0.5 text-[10px] font-medium"
      >
        PRD v1.6
      </span>
    </div>
    <p class="text-fg-muted mt-2 flex items-center gap-1.5 text-[11px]">
      <span class="bg-accent size-1.5 rounded-full" aria-hidden="true"></span>
      Local-only · no telemetry
    </p>
  </div>
</aside>
