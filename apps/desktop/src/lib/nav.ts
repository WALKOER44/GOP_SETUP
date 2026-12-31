export type NavGroup =
  'Overview' | 'Hardware' | 'Storage' | 'Drivers' | 'Maintenance' | 'Security' | 'Tools' | 'System';

export type NavIcon =
  | 'dashboard'
  | 'cpu'
  | 'gpu'
  | 'ram'
  | 'storage'
  | 'network'
  | 'motherboard'
  | 'peripherals'
  | 'performance'
  | 'relationship'
  | 'test-lab'
  | 'storage-overview'
  | 'space-analyzer'
  | 'folder-explorer'
  | 'large-files'
  | 'duplicates'
  | 'cleanup'
  | 'driver-scan'
  | 'driver-manager'
  | 'driver-history'
  | 'apps'
  | 'network-lab'
  | 'fix-center'
  | 'rescue-center'
  | 'security-center'
  | 'assistant'
  | 'plugins'
  | 'reports'
  | 'updates'
  | 'checkup'
  | 'activation'
  | 'settings';

export interface NavItem {
  id: string;
  label: string;
  /** Compact label used in section tab bars; falls back to `label`. */
  tabLabel?: string;
  group: NavGroup;
  icon: NavIcon;
  /** Roadmap phase from GOP PRD v1.6 where this screen becomes functional. */
  phase: string;
  summary: string;
}

export const navGroups: readonly NavGroup[] = [
  'Overview',
  'Hardware',
  'Storage',
  'Drivers',
  'Maintenance',
  'Security',
  'Tools',
  'System',
];

export const dashboardItem: NavItem = {
  id: 'dashboard',
  label: 'Dashboard',
  group: 'Overview',
  icon: 'dashboard',
  phase: 'Phase 1',
  summary: 'Shell status, foundation checklist, and build metadata returned by the Rust core.',
};

export const navItems: readonly NavItem[] = [
  dashboardItem,
  {
    id: 'cpu',
    label: 'CPU Explorer',
    tabLabel: 'CPU',
    group: 'Hardware',
    icon: 'cpu',
    phase: 'Phase 3–4',
    summary:
      'Model, vendor, topology, clock, cache, instruction set, virtualization, and per-thread usage when the OS API exposes it.',
  },
  {
    id: 'gpu',
    label: 'GPU Explorer',
    tabLabel: 'GPU',
    group: 'Hardware',
    icon: 'gpu',
    phase: 'Phase 3–4',
    summary:
      'Integrated and dedicated GPUs with VRAM, clocks, usage, temperatures, and driver details when available.',
  },
  {
    id: 'ram',
    label: 'RAM Explorer',
    tabLabel: 'RAM',
    group: 'Hardware',
    icon: 'ram',
    phase: 'Phase 3–4',
    summary:
      'Total, used, and available memory plus module details only when firmware or the OS actually provides them.',
  },
  {
    id: 'storage',
    label: 'Storage Explorer',
    tabLabel: 'Drives',
    group: 'Hardware',
    icon: 'storage',
    phase: 'Phase 3–4',
    summary:
      'Drives, capacity, interface, partitions, filesystems, and health data where the device supports SMART or NVMe telemetry.',
  },
  {
    id: 'network',
    label: 'Network Explorer',
    tabLabel: 'Network',
    group: 'Hardware',
    icon: 'network',
    phase: 'Phase 3–4',
    summary:
      'Wi-Fi, Ethernet, and Bluetooth adapters with link speed, addresses, and identifiers redacted by default in reports.',
  },
  {
    id: 'motherboard',
    label: 'Motherboard',
    tabLabel: 'Motherboard',
    group: 'Hardware',
    icon: 'motherboard',
    phase: 'Phase 3–4',
    summary:
      'System vendor, board model, chipset, and BIOS/UEFI version and date when exposed by the platform.',
  },
  {
    id: 'peripherals',
    label: 'Peripherals',
    tabLabel: 'Peripherals',
    group: 'Hardware',
    icon: 'peripherals',
    phase: 'Phase 3–4',
    summary:
      'Keyboard, touchpad, webcam, microphone, display, audio, USB, battery, and sensor inventory when detected.',
  },
  {
    id: 'performance',
    label: 'Performance Monitor',
    group: 'Hardware',
    icon: 'performance',
    phase: 'Phase 5',
    summary:
      'Live CPU, memory, disk, network, temperature, and fan counters sampled from OS interfaces.',
  },
  {
    id: 'relationship',
    label: 'Relationship View',
    tabLabel: 'Relationships',
    group: 'Hardware',
    icon: 'relationship',
    phase: 'Phase 4',
    summary:
      'Interactive component diagram backed only by relationships the OS and hardware data can actually support.',
  },
  {
    id: 'test-lab',
    label: 'Hardware Test Lab',
    group: 'Hardware',
    icon: 'test-lab',
    phase: 'Phase 8',
    summary:
      'Keyboard, screen, audio, microphone, webcam, touchpad, Bluetooth, USB, and display tests with explicit consent and stop controls.',
  },
  {
    id: 'storage-overview',
    label: 'Storage Overview',
    tabLabel: 'Overview',
    group: 'Storage',
    icon: 'storage-overview',
    phase: 'Phase 6',
    summary:
      'Capacity, used, and free space per volume with clear classification rules rather than guessed category totals.',
  },
  {
    id: 'space-analyzer',
    label: 'Space Analyzer',
    tabLabel: 'Space Analyzer',
    group: 'Storage',
    icon: 'space-analyzer',
    phase: 'Phase 6',
    summary: 'Read-only treemap, bar, and folder-tree views of what is using disk space.',
  },
  {
    id: 'folder-explorer',
    label: 'Folder Explorer',
    tabLabel: 'Folders',
    group: 'Storage',
    icon: 'folder-explorer',
    phase: 'Phase 6',
    summary:
      'Nested folder sizes with file counts, cancellable progress, and open-in-file-manager actions.',
  },
  {
    id: 'large-files',
    label: 'Large File Finder',
    tabLabel: 'Large Files',
    group: 'Storage',
    icon: 'large-files',
    phase: 'Phase 6',
    summary:
      'Filter large files by size, type, location, and date. Details only — nothing is deleted here.',
  },
  {
    id: 'duplicates',
    label: 'Duplicate Finder',
    tabLabel: 'Duplicates',
    group: 'Storage',
    icon: 'duplicates',
    phase: 'Phase 7',
    summary:
      'Size and name prefilter followed by SHA-256 confirmation. Duplicate files are never removed automatically.',
  },
  {
    id: 'cleanup',
    label: 'Cleanup Wizard',
    tabLabel: 'Cleanup',
    group: 'Storage',
    icon: 'cleanup',
    phase: 'Phase 7',
    summary:
      'Scan, analyze, recommend, review, confirm, then clean. Personal and system files stay protected by default.',
  },
  {
    id: 'driver-scan',
    label: 'Driver Scan',
    tabLabel: 'Device Scan',
    group: 'Drivers',
    icon: 'driver-scan',
    phase: 'Phase 9',
    summary:
      'Hardware ID inventory and matching against OS version, architecture, and subsystem instead of model names alone.',
  },
  {
    id: 'driver-manager',
    label: 'Driver Manager',
    tabLabel: 'Firmware',
    group: 'Drivers',
    icon: 'driver-manager',
    phase: 'Phase 9–11',
    summary:
      'Signed firmware updates from fwupd/LVFS. Check automatically, then download and install in-app with explicit confirmation.',
  },
  {
    id: 'driver-history',
    label: 'Driver History',
    tabLabel: 'History',
    group: 'Drivers',
    icon: 'driver-history',
    phase: 'Phase 11',
    summary:
      'Record of downloads, verified packages, installation results, and recovery guidance when an update fails.',
  },
  {
    id: 'apps',
    label: 'App Manager',
    tabLabel: 'Apps',
    group: 'Maintenance',
    icon: 'apps',
    phase: 'Phase 12',
    summary:
      'Installed applications with version, size, publisher, and source where available. Uninstall only through official OS mechanisms.',
  },
  {
    id: 'network-lab',
    label: 'Network Lab',
    tabLabel: 'Network Lab',
    group: 'Maintenance',
    icon: 'network-lab',
    phase: 'Phase 12',
    summary:
      'Adapters, IP, DNS, gateway, ping, and traceroute tools intended only for networks the operator is authorized to test.',
  },
  {
    id: 'fix-center',
    label: 'Fix Center',
    tabLabel: 'Fix Center',
    group: 'Maintenance',
    icon: 'fix-center',
    phase: 'Phase 12',
    summary:
      'Symptom analysis based only on detected data, with likely causes, confidence, and safe steps. No changes without approval.',
  },
  {
    id: 'rescue-center',
    label: 'Rescue Center',
    tabLabel: 'Rescue Center',
    group: 'Maintenance',
    icon: 'rescue-center',
    phase: 'Phase 12',
    summary:
      'Startup diagnosis, official OS repair tools, configuration backup, and restore options where the platform supports them.',
  },
  {
    id: 'security-center',
    label: 'Security Center',
    group: 'Security',
    icon: 'security-center',
    phase: 'Phase 13',
    summary:
      'File hashes and integrity, publisher/signature checks, and OS security integration. Files are never executed to test them.',
  },
  {
    id: 'assistant',
    label: 'Smart Assistant',
    group: 'Tools',
    icon: 'assistant',
    phase: 'Phase 12',
    summary:
      'Explains detected symptoms with confidence levels and safe next steps, without making changes on its own.',
  },
  {
    id: 'plugins',
    label: 'Plugin Manager',
    tabLabel: 'Plugins',
    group: 'Tools',
    icon: 'plugins',
    phase: 'Phase 14',
    summary:
      'Signed plugins with declared permissions, publisher metadata, and automatic disable on invalid metadata.',
  },
  {
    id: 'checkup',
    label: 'Laptop Checkup',
    tabLabel: 'Checkup',
    group: 'System',
    icon: 'checkup',
    phase: 'Phase 11',
    summary:
      'One-click read-only health check for storage, memory, temperature, battery, security, drivers, and firmware.',
  },
  {
    id: 'reports',
    label: 'Reports',
    tabLabel: 'Reports',
    group: 'System',
    icon: 'reports',
    phase: 'Phase 13',
    summary:
      'HTML and JSON exports for hardware, drivers, diagnostics, performance, and security findings with sensitive identifiers redacted by default.',
  },
  {
    id: 'updates',
    label: 'Updates',
    tabLabel: 'Updates',
    group: 'System',
    icon: 'updates',
    phase: 'Phase 14',
    summary:
      'Signed update manifests with OS and architecture checks, checksum verification, and staged rollout.',
  },
  {
    id: 'activation',
    label: 'Windows Activation',
    tabLabel: 'Activation',
    group: 'System',
    icon: 'activation',
    phase: 'Phase 14',
    summary:
      'Check Windows and Office activation status and launch fixed Microsoft Activation Scripts (MAS) Online KMS, HWID, or Ohook methods with explicit approval on Windows.',
  },
  {
    id: 'settings',
    label: 'Settings',
    tabLabel: 'Settings',
    group: 'System',
    icon: 'settings',
    phase: 'Phase 14',
    summary: 'Application preferences, cache limits, privacy defaults, and portable-mode options.',
  },
];

/** Top-level sidebar entries; same-function pages are grouped as sub-tabs. */
export interface NavSection {
  /** Stable key for sidebar active state and remembering the last sub-tab. */
  key: string;
  label: string;
  icon: NavIcon;
  /** Nav item ids rendered as sub-tabs; the first is the section's default page. */
  itemIds: readonly string[];
}

export const navSections: readonly NavSection[] = [
  { key: 'dashboard', label: 'Dashboard', icon: 'dashboard', itemIds: ['dashboard'] },
  {
    key: 'hardware',
    label: 'Hardware',
    icon: 'cpu',
    itemIds: [
      'cpu',
      'gpu',
      'ram',
      'storage',
      'network',
      'motherboard',
      'peripherals',
      'relationship',
    ],
  },
  { key: 'performance', label: 'Performance', icon: 'performance', itemIds: ['performance'] },
  {
    key: 'storage',
    label: 'Storage',
    icon: 'storage-overview',
    itemIds: [
      'storage-overview',
      'space-analyzer',
      'folder-explorer',
      'large-files',
      'duplicates',
      'cleanup',
    ],
  },
  {
    key: 'drivers',
    label: 'Drivers',
    icon: 'driver-scan',
    itemIds: ['driver-scan', 'driver-manager', 'driver-history'],
  },
  {
    key: 'maintenance',
    label: 'Maintenance',
    icon: 'fix-center',
    itemIds: ['apps', 'network-lab', 'fix-center', 'rescue-center'],
  },
  { key: 'test-lab', label: 'Test Lab', icon: 'test-lab', itemIds: ['test-lab'] },
  { key: 'security', label: 'Security', icon: 'security-center', itemIds: ['security-center'] },
  {
    key: 'system',
    label: 'System',
    icon: 'settings',
    itemIds: ['checkup', 'reports', 'plugins', 'updates', 'activation', 'settings'],
  },
];

/** Returns the sidebar section that owns the given nav item id. */
export function sectionForItem(id: string): NavSection {
  return navSections.find((section) => section.itemIds.includes(id)) ?? navSections[0];
}

/** Resolves a section's item ids to their full NavItem definitions in order. */
export function sectionItems(section: NavSection): NavItem[] {
  return section.itemIds
    .map((id) => navItems.find((item) => item.id === id))
    .filter((item): item is NavItem => item !== undefined);
}

export function findNavItem(id: string): NavItem {
  return navItems.find((item) => item.id === id) ?? dashboardItem;
}

export function itemsInGroup(group: NavGroup): readonly NavItem[] {
  return navItems.filter((item) => item.group === group);
}
