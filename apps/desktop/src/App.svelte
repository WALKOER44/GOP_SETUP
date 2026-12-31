<script lang="ts">
  import { onMount } from 'svelte';

  import { fetchAppInfo, isTauriRuntime, type AppInfoState } from './lib/appInfo';
  import CommandPalette from './lib/components/CommandPalette.svelte';
  import DynamicIsland from './lib/components/DynamicIsland.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import TabBar from './lib/components/TabBar.svelte';
  import Topbar from './lib/components/Topbar.svelte';
  import {
    dashboardItem,
    findNavItem,
    sectionForItem,
    sectionItems,
    type NavSection,
  } from './lib/nav';
  import ActivationView from './lib/views/ActivationView.svelte';
  import CheckupView from './lib/views/CheckupView.svelte';
  import DashboardView from './lib/views/DashboardView.svelte';
  import DriverManagerView from './lib/views/DriverManagerView.svelte';
  import DriversView from './lib/views/DriversView.svelte';
  import HardwareView from './lib/views/HardwareView.svelte';
  import MaintenanceView from './lib/views/MaintenanceView.svelte';
  import PerformanceView from './lib/views/PerformanceView.svelte';
  import PlaceholderView from './lib/views/PlaceholderView.svelte';
  import PluginsView from './lib/views/PluginsView.svelte';
  import RelationshipView from './lib/views/RelationshipView.svelte';
  import ReportsView from './lib/views/ReportsView.svelte';
  import SecurityView from './lib/views/SecurityView.svelte';
  import SettingsView from './lib/views/SettingsView.svelte';
  import StorageView from './lib/views/StorageView.svelte';
  import TestLabView from './lib/views/TestLabView.svelte';
  import UpdatesView from './lib/views/UpdatesView.svelte';

  const THEME_KEY = 'gop.theme';
  const NAV_KEY = 'gop.nav.active';
  const TABS_KEY = 'gop.nav.tabs';

  type Theme = 'light' | 'dark';

  function readStoredActiveId(): string {
    try {
      if (typeof localStorage === 'undefined') return dashboardItem.id;
      const stored = localStorage.getItem(NAV_KEY);
      if (stored) return findNavItem(stored).id;
    } catch {
      // Fall back to the default page when storage is unavailable.
    }
    return dashboardItem.id;
  }

  function readStoredTabs(): Record<string, string> {
    try {
      if (typeof localStorage === 'undefined') return {};
      const raw = localStorage.getItem(TABS_KEY);
      if (!raw) return {};
      const parsed: unknown = JSON.parse(raw);
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {};
      const entries = Object.entries(parsed).filter(
        (entry): entry is [string, string] => typeof entry[1] === 'string',
      );
      return Object.fromEntries(entries);
    } catch {
      return {};
    }
  }

  let theme = $state<Theme>(
    typeof document !== 'undefined' && document.documentElement.classList.contains('dark')
      ? 'dark'
      : 'light',
  );
  let activeId = $state<string>(readStoredActiveId());
  let lastTabBySection = $state<Record<string, string>>(readStoredTabs());
  let mobileNavOpen = $state(false);
  let paletteOpen = $state(false);
  let appInfo = $state<AppInfoState>({ status: 'loading' });
  let mainEl = $state<HTMLElement | null>(null);

  let activeItem = $derived(findNavItem(activeId));
  let activeSection = $derived(sectionForItem(activeId));
  let activeTabs = $derived(sectionItems(activeSection));
  let activeViewKey = $derived(viewKeyFor(activeItem.id));
  let appVersion = $derived(appInfo.status === 'ready' ? appInfo.info.version : '—');

  $effect(() => {
    document.documentElement.classList.toggle('dark', theme === 'dark');
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      // Storage can be unavailable; the theme still applies for this session.
    }
  });

  $effect(() => {
    // Reset scroll position whenever the visible page changes.
    void activeId;
    mainEl?.scrollTo({ top: 0 });
  });

  $effect(() => {
    // Persist the active page and each section's last sub-tab so reopening the
    // app lands back where the operator left off.
    try {
      localStorage.setItem(NAV_KEY, activeId);
      localStorage.setItem(TABS_KEY, JSON.stringify(lastTabBySection));
    } catch {
      // Storage can be unavailable; navigation still works for this session.
    }
  });

  async function refreshAppInfo(): Promise<void> {
    if (!isTauriRuntime()) {
      appInfo = {
        status: 'unavailable',
        reason:
          'Tauri IPC is not available in this browser preview. Launch the desktop shell to reach the Rust core.',
      };
      return;
    }

    appInfo = { status: 'loading' };
    try {
      appInfo = { status: 'ready', info: await fetchAppInfo() };
    } catch (error) {
      appInfo = {
        status: 'unavailable',
        reason: error instanceof Error ? error.message : String(error),
      };
    }
  }

  onMount(() => {
    void refreshAppInfo();
  });

  function toggleTheme(): void {
    theme = theme === 'dark' ? 'light' : 'dark';
  }

  function selectItem(id: string): void {
    activeId = id;
    const section = sectionForItem(id);
    lastTabBySection = { ...lastTabBySection, [section.key]: id };
    mobileNavOpen = false;
  }

  /** Sub-tabs handled by the same view component share a key so switching
   *  between them keeps state/polling alive instead of remounting. */
  function viewKeyFor(id: string): string {
    if (['cpu', 'gpu', 'ram', 'storage', 'network', 'motherboard', 'peripherals'].includes(id)) {
      return 'hardware';
    }
    if (
      [
        'storage-overview',
        'space-analyzer',
        'folder-explorer',
        'large-files',
        'duplicates',
        'cleanup',
      ].includes(id)
    ) {
      return 'storage';
    }
    if (['driver-scan', 'driver-history'].includes(id)) return 'drivers';
    if (['apps', 'network-lab', 'fix-center', 'rescue-center', 'assistant'].includes(id)) {
      return 'maintenance';
    }
    return id;
  }

  function selectSection(section: NavSection): void {
    const remembered = lastTabBySection[section.key];
    const target =
      remembered && section.itemIds.includes(remembered) ? remembered : section.itemIds[0];
    selectItem(target);
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === 'Escape') {
      mobileNavOpen = false;
      paletteOpen = false;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
      event.preventDefault();
      paletteOpen = !paletteOpen;
    }
  }}
/>

<a class="gop-skip-link" href="#gop-main">Skip to main content</a>

<DynamicIsland />
<CommandPalette open={paletteOpen} onClose={() => (paletteOpen = false)} onSelect={selectItem} />

<div class="bg-bg text-fg flex h-screen overflow-hidden">
  <Sidebar
    activeSectionKey={activeSection.key}
    open={mobileNavOpen}
    version={appVersion}
    onSelect={selectSection}
    onClose={() => (mobileNavOpen = false)}
  />

  <div class="flex min-w-0 flex-1 flex-col">
    <Topbar
      title={activeItem.label}
      group={activeSection.label}
      {theme}
      menuOpen={mobileNavOpen}
      onToggleTheme={toggleTheme}
      onOpenMenu={() => (mobileNavOpen = true)}
      onOpenPalette={() => (paletteOpen = true)}
    />

    <main
      bind:this={mainEl}
      id="gop-main"
      tabindex="-1"
      class="gop-scroll flex-1 overflow-y-auto px-4 py-5 outline-none sm:px-6 lg:px-8 lg:py-8"
    >
      <div class="mx-auto w-full max-w-6xl">
        {#if activeTabs.length > 1}
          <div class="mb-5">
            <TabBar
              items={activeTabs}
              {activeId}
              label={activeSection.label}
              onSelect={selectItem}
            />
          </div>
        {/if}

        {#key activeViewKey}
          <div class="gop-page-enter">
            {#if activeItem.id === dashboardItem.id}
              <DashboardView {appInfo} onRetry={refreshAppInfo} onNavigate={selectItem} />
            {:else if ['cpu', 'gpu', 'ram', 'storage', 'network', 'motherboard', 'peripherals'].includes(activeItem.id)}
              <HardwareView item={activeItem} />
            {:else if activeItem.id === 'performance'}
              <PerformanceView />
            {:else if activeItem.id === 'relationship'}
              <RelationshipView />
            {:else if ['storage-overview', 'space-analyzer', 'folder-explorer', 'large-files', 'duplicates', 'cleanup'].includes(activeItem.id)}
              <StorageView item={activeItem} />
            {:else if ['driver-scan', 'driver-history'].includes(activeItem.id)}
              <DriversView item={activeItem} />
            {:else if activeItem.id === 'driver-manager'}
              <DriverManagerView />
            {:else if activeItem.id === 'checkup'}
              <CheckupView onNavigate={selectItem} />
            {:else if ['apps', 'network-lab', 'fix-center', 'rescue-center', 'assistant'].includes(activeItem.id)}
              <MaintenanceView item={activeItem} />
            {:else if activeItem.id === 'security-center'}
              <SecurityView onNavigate={selectItem} />
            {:else if activeItem.id === 'test-lab'}
              <TestLabView />
            {:else if activeItem.id === 'reports'}
              <ReportsView />
            {:else if activeItem.id === 'plugins'}
              <PluginsView />
            {:else if activeItem.id === 'updates'}
              <UpdatesView />
            {:else if activeItem.id === 'activation'}
              <ActivationView />
            {:else if activeItem.id === 'settings'}
              <SettingsView {theme} onToggleTheme={toggleTheme} />
            {:else}
              <PlaceholderView
                item={activeItem}
                onBackToDashboard={() => selectItem(dashboardItem.id)}
              />
            {/if}
          </div>
        {/key}
      </div>
    </main>
  </div>
</div>
