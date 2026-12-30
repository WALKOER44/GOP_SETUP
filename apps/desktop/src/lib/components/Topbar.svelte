<script lang="ts">
  import { Menu, Moon, Sun } from '@lucide/svelte';

  interface Props {
    title: string;
    group: string;
    theme: 'light' | 'dark';
    menuOpen: boolean;
    onToggleTheme: () => void;
    onOpenMenu: () => void;
  }

  let { title, group, theme, menuOpen, onToggleTheme, onOpenMenu }: Props = $props();
</script>

<header
  class="border-border bg-bg/80 flex h-16 shrink-0 items-center justify-between gap-4 border-b px-4 backdrop-blur sm:px-6 lg:px-8"
>
  <div class="flex min-w-0 items-center gap-3">
    <button
      type="button"
      class="border-border bg-surface text-fg-muted hover:text-fg inline-flex size-9 shrink-0 items-center justify-center rounded-lg border transition-colors lg:hidden"
      aria-label="Open navigation"
      aria-controls="gop-sidebar"
      aria-expanded={menuOpen}
      onclick={onOpenMenu}
    >
      <Menu size={18} />
    </button>
    <div class="min-w-0">
      <p class="text-fg-muted text-[11px] font-medium tracking-[0.14em] uppercase">{group}</p>
      <h1 class="text-fg truncate text-base font-semibold">{title}</h1>
    </div>
  </div>

  <div class="flex shrink-0 items-center gap-2">
    <span
      class="border-border bg-surface text-fg-muted hidden items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-medium sm:inline-flex"
    >
      <span class="bg-accent size-1.5 rounded-full" aria-hidden="true"></span>
      PRD v1.6 · Local desktop
    </span>
    <button
      type="button"
      class="border-border bg-surface text-fg-muted hover:border-accent/40 hover:text-fg inline-flex size-9 items-center justify-center rounded-lg border transition-colors"
      aria-label={theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
      title={theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
      onclick={onToggleTheme}
    >
      {#if theme === 'dark'}
        <Sun size={17} />
      {:else}
        <Moon size={17} />
      {/if}
    </button>
  </div>
</header>
