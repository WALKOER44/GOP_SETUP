import type { LucideIcon } from '@lucide/svelte';
import {
  Activity,
  BadgeCheck,
  Boxes,
  ChartPie,
  CircuitBoard,
  ClockArrowUp,
  Copy,
  Cpu,
  FileSearch,
  FileText,
  FlaskConical,
  FolderSearch,
  FolderTree,
  HardDrive,
  KeyRound,
  Keyboard,
  LayoutDashboard,
  LifeBuoy,
  MemoryStick,
  Monitor,
  Network,
  Puzzle,
  RefreshCw,
  Router,
  ScanSearch,
  Settings,
  ShieldCheck,
  Sparkles,
  Stethoscope,
  Trash,
  Workflow,
  Wrench,
} from '@lucide/svelte';

import type { NavIcon } from './nav';

type IconComponent = LucideIcon;

/** Maps navigation icon keys to Lucide Svelte components. */
export const navIcons: Record<NavIcon, IconComponent> = {
  dashboard: LayoutDashboard,
  cpu: Cpu,
  gpu: Monitor,
  ram: MemoryStick,
  storage: HardDrive,
  network: Network,
  motherboard: CircuitBoard,
  peripherals: Keyboard,
  performance: Activity,
  relationship: Workflow,
  'test-lab': FlaskConical,
  'storage-overview': ChartPie,
  'space-analyzer': FolderSearch,
  'folder-explorer': FolderTree,
  'large-files': FileSearch,
  duplicates: Copy,
  cleanup: Trash,
  'driver-scan': ScanSearch,
  'driver-manager': BadgeCheck,
  'driver-history': ClockArrowUp,
  apps: Boxes,
  'network-lab': Router,
  'fix-center': Wrench,
  'rescue-center': LifeBuoy,
  'security-center': ShieldCheck,
  assistant: Sparkles,
  plugins: Puzzle,
  reports: FileText,
  updates: RefreshCw,
  checkup: Stethoscope,
  activation: KeyRound,
  settings: Settings,
};

export function iconFor(key: NavIcon): IconComponent {
  return navIcons[key];
}
