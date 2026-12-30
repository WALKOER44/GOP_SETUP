<script lang="ts">
  import { onMount } from 'svelte';

  import { fetchAppInfo, isTauriRuntime, type AppInfoState } from './lib/appInfo';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Topbar from './lib/components/Topbar.svelte';
  import { dashboardItem, findNavItem } from './lib/nav';
  import DashboardView from './lib/views/DashboardView.svelte';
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

  type Theme = 'light' | 'dark';

  let theme = $state<Theme>(
    typeof document !== 'undefined' && document.documentElement.classList.contains('dark')
      ? 'dark'
      : 'light',
  );
  let activeId = $state<string>(dashboardItem.id);
  let mobileNavOpen = $state(false);
  let appInfo = $state<AppInfoState>({ status: 'loading' });

  let activeItem = $derived(findNavItem(activeId));
  let appVersion = $derived(appInfo.status === 'ready' ? appInfo.info.version : '—');

  $effect(() => {
    document.documentElement.classList.toggle('dark', theme === 'dark');
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      // Storage can be unavailable; the theme still applies for this session.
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
    mobileNavOpen = false;
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === 'Escape') mobileNavOpen = false;
  }}
/>

<a class="gop-skip-link" href="#gop-main">Skip to main content</a>

<div class="bg-bg text-fg flex h-screen overflow-hidden">
  <Sidebar
    {activeId}
    open={mobileNavOpen}
    version={appVersion}
    onSelect={selectItem}
    onClose={() => (mobileNavOpen = false)}
  />

  <div class="flex min-w-0 flex-1 flex-col">
    <Topbar
      title={activeItem.label}
      group={activeItem.group}
      {theme}
      menuOpen={mobileNavOpen}
      onToggleTheme={toggleTheme}
      onOpenMenu={() => (mobileNavOpen = true)}
    />

    <main
      id="gop-main"
      tabindex="-1"
      class="gop-scroll flex-1 overflow-y-auto px-4 py-5 outline-none sm:px-6 lg:px-8 lg:py-8"
    >
      <div class="mx-auto w-full max-w-6xl">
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
        {:else if ['driver-scan', 'driver-manager', 'driver-history'].includes(activeItem.id)}
          <DriversView item={activeItem} />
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
        {:else if activeItem.id === 'settings'}
          <SettingsView {theme} onToggleTheme={toggleTheme} />
        {:else}
          <PlaceholderView
            item={activeItem}
            onBackToDashboard={() => selectItem(dashboardItem.id)}
          />
        {/if}
      </div>
    </main>
  </div>
</div>
