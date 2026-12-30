<script lang="ts">
  import { Menu, Moon, Search, Sun } from '@lucide/svelte';

  interface Props {
    title: string;
    group: string;
    theme: 'light' | 'dark';
    menuOpen: boolean;
    onToggleTheme: () => void;
    onOpenMenu: () => void;
    onOpenPalette: () => void;
  }

  let { title, group, theme, menuOpen, onToggleTheme, onOpenMenu, onOpenPalette }: Props = $props();
</script>

<header
  class="border-border bg-surface flex h-16 shrink-0 items-center justify-between gap-4 border-b-2 px-4 sm:px-6 lg:px-8"
>
  <div class="flex min-w-0 items-center gap-3">
    <button
      type="button"
      class="border-border bg-surface text-fg hover:bg-surface-muted shadow-brutal-sm inline-flex size-9 shrink-0 items-center justify-center border-2 transition-all active:translate-x-[2px] active:translate-y-[2px] active:shadow-none lg:hidden"
      aria-label="Open navigation"
      aria-controls="gop-sidebar"
      aria-expanded={menuOpen}
      onclick={onOpenMenu}
    >
      <Menu size={18} />
    </button>
    <div class="min-w-0">
      <p class="text-fg-muted font-mono text-[10px] font-semibold tracking-[0.16em] uppercase">
        {group}
      </p>
      <h1 class="text-fg truncate text-base font-bold">{title}</h1>
    </div>
  </div>

  <div class="flex shrink-0 items-center gap-2">
    <button
      type="button"
      class="border-border bg-surface text-fg-muted hover:bg-surface-muted hover:text-fg shadow-brutal-sm inline-flex items-center gap-1.5 border-2 px-2.5 py-1.5 font-mono text-[10px] transition-colors"
      aria-label="Search pages"
      title="Search pages (Ctrl+K)"
      onclick={onOpenPalette}
    >
      <Search size={13} />
      <span class="hidden sm:inline">Search</span>
      <kbd class="border-border bg-surface-muted hidden border px-1 text-[9px] md:inline">
        Ctrl K
      </kbd>
    </button>
    <span
      class="border-border bg-accent-soft text-fg shadow-brutal-sm inline-flex items-center gap-1.5 border-2 px-3 py-1.5 font-mono text-[10px] font-semibold tracking-wider uppercase"
      title="Data pada halaman ini diperbarui otomatis secara berkala"
    >
      <span class="bg-accent border-border inline-flex size-2 border" aria-hidden="true"></span>
      Realtime
    </span>
    <span
      class="border-border bg-surface text-fg-muted hidden items-center gap-1.5 border-2 px-3 py-1.5 font-mono text-[10px] font-medium tracking-wide uppercase lg:inline-flex"
    >
      PRD v1.6 · Local desktop
    </span>
    <button
      type="button"
      class="border-border bg-surface text-fg hover:bg-surface-muted shadow-brutal-sm inline-flex size-9 items-center justify-center border-2 transition-all active:translate-x-[2px] active:translate-y-[2px] active:shadow-none"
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
