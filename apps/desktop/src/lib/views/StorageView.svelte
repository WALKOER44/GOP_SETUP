<script lang="ts">
  import { onMount } from 'svelte';
  import { RefreshCw, ShieldAlert, Trash2 } from '@lucide/svelte';

  import {
    asMessage,
    cancelStorageScan,
    deleteCleanupCandidates,
    fetchHardwareSnapshot,
    findDuplicates,
    isTauriRuntime,
    scanCleanup,
    scanStorage,
  } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import Treemap from '../components/Treemap.svelte';
  import { formatBytes, formatDuration, formatPercent, formatTimestamp } from '../format';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import type { NavItem } from '../nav';
  import type {
    CleanupResult,
    CleanupScan,
    DuplicateReport,
    FolderNode,
    HardwareSnapshot,
    StorageScan,
  } from '../types';

  interface Props {
    item: NavItem;
  }

  let { item }: Props = $props();
  let section = $derived(item.id);

  // Hardware-backed overview
  let hardware = $state<HardwareSnapshot | null>(null);
  let hardwareError = $state<string | null>(null);

  // Disk scan
  let root = $state('');
  let thresholdMb = $state(10);
  let scan = $state<StorageScan | null>(null);
  let scanning = $state(false);
  let scanError = $state<string | null>(null);

  // Duplicates
  let dupRoot = $state('');
  let dupMinMb = $state(1);
  let dupReport = $state<DuplicateReport | null>(null);
  let dupLoading = $state(false);
  let dupError = $state<string | null>(null);

  // Cleanup
  let cleanup = $state<CleanupScan | null>(null);
  let cleanupLoading = $state(false);
  let cleanupError = $state<string | null>(null);
  let selected = $state<string[]>([]);
  let confirmStage = $state(false);
  let deleting = $state(false);
  let deleteResult = $state<CleanupResult | null>(null);

  onMount(() => {
    const stopHardware = startPolling(async () => {
      if (!isTauriRuntime()) {
        hardwareError = 'Launch the GOP desktop shell to read storage data.';
        return;
      }
      try {
        hardware = await fetchHardwareSnapshot();
        hardwareError = null;
      } catch (err) {
        if (!hardware) hardwareError = asMessage(err);
      }
    }, LIVE_INTERVALS.slow);

    const stopCleanup = startPolling(
      async () => {
        if (
          !isTauriRuntime() ||
          section !== 'cleanup' ||
          confirmStage ||
          deleting ||
          cleanupLoading ||
          cleanup === null
        ) {
          return;
        }
        try {
          cleanup = await scanCleanup();
          selected = selected.filter((path) =>
            cleanup?.candidates.some((candidate) => candidate.path === path),
          );
          cleanupError = null;
        } catch {
          // Keep the last known list; manual rescan reports errors.
        }
      },
      15000,
      { immediate: false },
    );

    return () => {
      stopHardware();
      stopCleanup();
    };
  });

  async function runScan(): Promise<void> {
    if (!isTauriRuntime()) {
      scanError = 'Launch the GOP desktop shell to analyze disk usage.';
      return;
    }
    scanning = true;
    scanError = null;
    try {
      scan = await scanStorage(root, Math.max(0, thresholdMb) * 1024 * 1024);
    } catch (err) {
      scanError = asMessage(err);
    } finally {
      scanning = false;
    }
  }

  async function cancelScan(): Promise<void> {
    try {
      await cancelStorageScan();
    } catch (err) {
      scanError = asMessage(err);
    }
  }

  async function runDuplicates(): Promise<void> {
    if (!isTauriRuntime()) {
      dupError = 'Launch the GOP desktop shell to search for duplicates.';
      return;
    }
    dupLoading = true;
    dupError = null;
    try {
      dupReport = await findDuplicates(dupRoot, Math.max(1, dupMinMb) * 1024 * 1024);
    } catch (err) {
      dupError = asMessage(err);
    } finally {
      dupLoading = false;
    }
  }

  async function runCleanupScan(): Promise<void> {
    if (!isTauriRuntime()) {
      cleanupError = 'Launch the GOP desktop shell to scan cleanup candidates.';
      return;
    }
    cleanupLoading = true;
    cleanupError = null;
    confirmStage = false;
    try {
      cleanup = await scanCleanup();
      selected = selected.filter((path) => cleanup?.candidates.some((c) => c.path === path));
    } catch (err) {
      cleanupError = asMessage(err);
    } finally {
      cleanupLoading = false;
    }
  }

  function toggleSelected(path: string): void {
    selected = selected.includes(path) ? selected.filter((p) => p !== path) : [...selected, path];
    confirmStage = false;
  }

  let selectedBytes = $derived(
    cleanup?.candidates
      .filter((candidate) => selected.includes(candidate.path))
      .reduce((sum, candidate) => sum + candidate.size_bytes, 0) ?? 0,
  );

  async function confirmDelete(): Promise<void> {
    deleting = true;
    cleanupError = null;
    try {
      deleteResult = await deleteCleanupCandidates(selected, true);
      selected = [];
      confirmStage = false;
      cleanup = await scanCleanup();
    } catch (err) {
      cleanupError = asMessage(err);
    } finally {
      deleting = false;
    }
  }

  interface FlatFolder {
    node: FolderNode;
    depth: number;
  }

  function flatten(nodes: FolderNode[], depth = 0): FlatFolder[] {
    const out: FlatFolder[] = [];
    for (const node of nodes) {
      out.push({ node, depth });
      out.push(...flatten(node.children, depth + 1));
    }
    return out;
  }

  let flatFolders = $derived(scan ? flatten(scan.entries) : []);
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-semibold tracking-tight">{item.label}</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">{item.summary}</p>
    </div>
    {#if section === 'storage-overview'}
      <button
        type="button"
        class="gop-btn text-xs"
        onclick={async () => {
          try {
            hardware = await fetchHardwareSnapshot();
            hardwareError = null;
          } catch (err) {
            hardwareError = asMessage(err);
          }
        }}
      >
        <RefreshCw size={13} /> Refresh
      </button>
    {/if}
  </div>

  {#if section === 'storage-overview'}
    {#if hardwareError}
      <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
        {hardwareError}
      </div>
    {/if}
    {#if hardware}
      {#if hardware.storage.length === 0}
        <p class="text-fg-muted text-sm">No physical drives were exposed by the OS.</p>
      {/if}
      <div class="space-y-4">
        {#each hardware.storage as drive (drive.id)}
          <section class="gop-card">
            <div class="flex flex-wrap items-start justify-between gap-2">
              <div>
                <h3 class="gop-section-title">{drive.vendor ?? ''} {drive.model ?? drive.id}</h3>
                <p class="text-fg-muted text-xs">
                  {drive.interface} · {formatBytes(drive.size_bytes)}
                  {#if drive.rotational !== null}· {drive.rotational ? 'HDD' : 'SSD'}{/if}
                </p>
              </div>
              <StatusBadge status={drive.status} />
            </div>
            {#if drive.partitions.length}
              <table class="gop-table mt-3">
                <thead>
                  <tr>
                    <th>Partition</th><th>Mount</th><th>Filesystem</th><th>Used</th><th>
                      Capacity
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {#each drive.partitions as part (part.name)}
                    <tr>
                      <td class="font-mono text-xs">{part.name}</td>
                      <td class="font-mono text-xs">{part.mount_point ?? 'Not mounted'}</td>
                      <td>{part.filesystem ?? '—'}</td>
                      <td>
                        {#if part.used_bytes !== null && part.size_bytes}
                          <div class="flex items-center gap-2">
                            <div class="bg-border h-1.5 w-24 overflow-hidden rounded-full">
                              <div
                                class="bg-accent h-full rounded-full"
                                style={`width: ${Math.min(100, (part.used_bytes / part.size_bytes) * 100)}%`}
                              ></div>
                            </div>
                            <span class="text-xs">
                              {formatBytes(part.used_bytes)}
                              ({formatPercent((part.used_bytes / part.size_bytes) * 100)})
                            </span>
                          </div>
                        {:else}
                          <span class="text-fg-muted text-xs">Unavailable</span>
                        {/if}
                      </td>
                      <td>
                        {part.size_bytes !== null ? formatBytes(part.size_bytes) : 'Unavailable'}
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            {:else}
              <p class="text-fg-muted mt-3 text-sm">No partitions exposed.</p>
            {/if}
            <p class="text-fg-muted border-border mt-3 border-t pt-2 text-xs">
              Used space is computed from mounted filesystems; unmounted partitions show no usage.
            </p>
          </section>
        {/each}
      </div>
    {:else if !hardwareError}
      <LoadingState
        title="Loading volumes"
        steps={[
          'Reading mounted filesystems…',
          'Matching partitions to block devices…',
          'Computing used space…',
        ]}
        hint="Read-only storage overview from OS interfaces."
        skeleton
      />
    {/if}
  {:else if section === 'duplicates'}
    <section class="gop-card">
      <div class="grid gap-3 sm:grid-cols-[1fr_180px_auto] sm:items-end">
        <label class="block">
          <span class="gop-label">Folder to scan</span>
          <input
            class="gop-input mt-1.5 w-full font-mono"
            bind:value={dupRoot}
            placeholder="Leave blank for home directory"
          />
        </label>
        <label class="block">
          <span class="gop-label">Minimum size (MB)</span>
          <input class="gop-input mt-1.5 w-full" type="number" min="1" bind:value={dupMinMb} />
        </label>
        <button
          type="button"
          class="gop-btn-primary"
          onclick={() => void runDuplicates()}
          disabled={dupLoading}
        >
          {dupLoading ? 'Searching…' : 'Find duplicates'}
        </button>
      </div>
      <p class="text-fg-muted mt-2 text-xs leading-relaxed">
        Files are grouped by size first, then confirmed with SHA-256. Nothing is deleted here — this
        screen lists confirmed matches for manual review only.
      </p>
      {#if dupLoading}
        <div class="mt-3">
          <LoadingState
            bare
            compact
            title="Searching for duplicates"
            steps={[
              'Grouping files by size…',
              'Hashing candidate groups with SHA-256…',
              'Confirming duplicate sets…',
            ]}
            hint="Read-only scan. Nothing is deleted from this screen."
          >
            <button type="button" class="gop-btn text-xs" onclick={() => void cancelStorageScan()}>
              Cancel search
            </button>
          </LoadingState>
        </div>
      {/if}
      {#if dupError}
        <p class="text-danger mt-3 text-sm">{dupError}</p>
      {/if}
    </section>

    {#if dupReport}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Results</h3>
          <StatusBadge status={dupReport.status} />
        </div>
        <dl class="gop-kv mt-3 sm:grid-cols-4">
          <div>
            <dt>Files scanned</dt>
            <dd>{dupReport.scanned_files}</dd>
          </div>
          <div>
            <dt>Duplicate groups</dt>
            <dd>{dupReport.groups.length}</dd>
          </div>
          <div>
            <dt>Reclaimable</dt>
            <dd>{formatBytes(dupReport.reclaimable_bytes)}</dd>
          </div>
          <div>
            <dt>Duration</dt>
            <dd>{formatDuration(dupReport.duration_ms)}</dd>
          </div>
        </dl>
        {#if dupReport.note}
          <p class="text-fg-muted mt-2 text-xs">{dupReport.note}</p>
        {/if}
      </section>
      {#each dupReport.groups as group (group.hash)}
        <section class="gop-card">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h3 class="gop-section-title">
              {group.files.length} copies · {formatBytes(group.size_bytes)} each
            </h3>
            <span class="text-fg-muted font-mono text-[11px]">
              sha256 {group.hash.slice(0, 16)}…
            </span>
          </div>
          <ul class="mt-3 space-y-1.5">
            {#each group.files as file (file.path)}
              <li
                class="border-border bg-surface-muted rounded-lg border px-3 py-2 font-mono text-xs break-all"
              >
                {file.path}
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    {:else if !dupLoading}
      <p class="text-fg-muted text-sm">No duplicate search run yet.</p>
    {/if}
  {:else if section === 'cleanup'}
    <section class="gop-card">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 class="gop-section-title">Cleanup wizard: scan → review → confirm → clean</h3>
          <p class="text-fg-muted mt-1 text-xs">
            Only application caches in ~/.cache and items in your Trash are scanned. System folders
            are excluded.
          </p>
        </div>
        <button
          type="button"
          class="gop-btn text-xs"
          onclick={() => void runCleanupScan()}
          disabled={cleanupLoading}
        >
          <RefreshCw size={13} class={cleanupLoading ? 'animate-spin' : ''} />
          {cleanupLoading ? 'Scanning…' : 'Scan candidates'}
        </button>
      </div>
      {#if cleanupError}
        <p class="text-danger mt-3 text-sm">{cleanupError}</p>
      {/if}
      {#if cleanup}
        <ul class="text-fg-muted mt-3 space-y-1 text-xs">
          {#each cleanup.notes as note, index (index)}<li>• {note}</li>{/each}
        </ul>
      {/if}
    </section>

    {#if cleanupLoading && !cleanup}
      <LoadingState
        title="Scanning cleanup candidates"
        steps={[
          'Checking ~/.cache application caches…',
          'Measuring Trash contents…',
          'Building the cleanup candidate list…',
        ]}
        hint="Scan only — nothing is deleted until you review and confirm."
        skeleton
      />
    {:else if cleanupLoading}
      <LoadingState
        compact
        title="Refreshing cleanup candidates"
        steps={['Re-checking application caches…', 'Updating Trash measurements…']}
      />
    {/if}

    {#if cleanup}
      {#if cleanup.candidates.length === 0}
        <p class="text-fg-muted text-sm">No cleanup candidates found in cache or Trash.</p>
      {:else}
        <section class="gop-card">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h3 class="gop-section-title">Candidates</h3>
            <span class="text-fg-muted text-xs">
              {selected.length} selected · {formatBytes(selectedBytes)} (total {formatBytes(
                cleanup.total_bytes,
              )})
            </span>
          </div>
          <table class="gop-table mt-3">
            <thead>
              <tr><th></th><th>Item</th><th>Category</th><th>Size</th><th>Files</th></tr>
            </thead>
            <tbody>
              {#each cleanup.candidates as candidate (candidate.path)}
                <tr>
                  <td>
                    <input
                      type="checkbox"
                      aria-label={`Select ${candidate.label}`}
                      checked={selected.includes(candidate.path)}
                      onchange={() => toggleSelected(candidate.path)}
                    />
                  </td>
                  <td>
                    <div class="font-medium">{candidate.label}</div>
                    <div class="text-fg-muted font-mono text-[11px] break-all">
                      {candidate.path}
                    </div>
                    {#if candidate.note}<div class="text-fg-muted mt-0.5 text-xs">
                        {candidate.note}
                      </div>{/if}
                  </td>
                  <td>{candidate.category}</td>
                  <td>{formatBytes(candidate.size_bytes)}</td>
                  <td>{candidate.file_count}</td>
                </tr>
              {/each}
            </tbody>
          </table>

          <div class="mt-4 flex flex-wrap items-center gap-2">
            <button
              type="button"
              class="gop-btn text-xs"
              onclick={() => {
                selected = cleanup?.candidates.map((c) => c.path) ?? [];
                confirmStage = false;
              }}
            >
              Select all
            </button>
            <button
              type="button"
              class="gop-btn text-xs"
              onclick={() => {
                selected = [];
                confirmStage = false;
              }}
            >
              Clear
            </button>
            <button
              type="button"
              class="gop-btn text-xs"
              disabled={selected.length === 0}
              onclick={() => (confirmStage = true)}
            >
              <Trash2 size={13} /> Review &amp; delete selected
            </button>
          </div>

          {#if confirmStage && selected.length > 0}
            <div class="border-danger/30 bg-danger/5 mt-4 rounded-xl border p-4">
              <p class="text-fg flex items-start gap-2 text-sm font-medium">
                <ShieldAlert size={16} class="text-danger mt-0.5 shrink-0" />
                Permanent deletion — confirm to continue
              </p>
              <p class="text-fg-muted mt-1.5 text-xs leading-relaxed">
                {selected.length} item(s), {formatBytes(selectedBytes)}. Selected cache folders and
                Trash items will be removed from disk. This cannot be undone by GOP.
              </p>
              {#if deleting}
                <div class="mt-3">
                  <LoadingState
                    bare
                    compact
                    title="Deleting selected items"
                    steps={['Removing cache folders and Trash items…', 'Releasing disk space…']}
                    hint="Keep GOP open until the deletion result appears."
                  />
                </div>
              {/if}
              <div class="mt-3 flex flex-wrap gap-2">
                <button
                  type="button"
                  class="gop-btn-danger"
                  disabled={deleting}
                  onclick={() => void confirmDelete()}
                >
                  <Trash2 size={14} />
                  {deleting ? 'Deleting…' : 'Confirm permanent deletion'}
                </button>
                <button
                  type="button"
                  class="gop-btn text-xs"
                  onclick={() => (confirmStage = false)}
                >
                  Cancel
                </button>
              </div>
            </div>
          {/if}
        </section>
      {/if}
    {:else if !cleanupLoading}
      <p class="text-fg-muted text-sm">Run a scan to list safe cleanup candidates.</p>
    {/if}

    {#if deleteResult}
      <section class="gop-card">
        <h3 class="gop-section-title">Cleanup result</h3>
        <p class="text-fg mt-2 text-sm">
          Freed {formatBytes(deleteResult.freed_bytes)} across {deleteResult.deleted_files} file(s).
        </p>
        {#if deleteResult.errors.length}
          <ul class="text-danger mt-2 space-y-1 text-xs">
            {#each deleteResult.errors as message, index (index)}<li>• {message}</li>{/each}
          </ul>
        {/if}
      </section>
    {/if}
  {:else}
    <section class="gop-card">
      <div class="grid gap-3 sm:grid-cols-[1fr_180px_auto] sm:items-end">
        <label class="block">
          <span class="gop-label">Folder to analyze</span>
          <input
            class="gop-input mt-1.5 w-full font-mono"
            bind:value={root}
            placeholder="Leave blank for home directory"
          />
        </label>
        <label class="block">
          <span class="gop-label">Large file threshold (MB)</span>
          <input class="gop-input mt-1.5 w-full" type="number" min="0" bind:value={thresholdMb} />
        </label>
        <button
          type="button"
          class="gop-btn-primary"
          onclick={() => void runScan()}
          disabled={scanning}
        >
          {scanning ? 'Scanning…' : 'Analyze'}
        </button>
      </div>
      {#if scanning}
        <div class="mt-4">
          <LoadingState
            bare
            title="Analyzing disk usage"
            steps={[
              'Walking the folder tree…',
              'Measuring file sizes…',
              'Grouping largest folders and files…',
            ]}
            hint="Read-only traversal. Symlinks are not followed; nothing is modified."
          >
            <button type="button" class="gop-btn text-xs" onclick={() => void cancelScan()}>
              Cancel scan
            </button>
          </LoadingState>
        </div>
      {/if}
      {#if scanError}
        <p class="text-danger mt-3 text-sm">{scanError}</p>
      {/if}
      <p class="text-fg-muted mt-2 text-xs">
        Read-only traversal. Symlinks are not followed; unreadable paths are listed as notes.
      </p>
    </section>

    {#if scan}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Scan summary</h3>
          <StatusBadge status={scan.status} />
        </div>
        <dl class="gop-kv mt-3 sm:grid-cols-4">
          <div>
            <dt>Total size</dt>
            <dd>{formatBytes(scan.total_bytes)}</dd>
          </div>
          <div>
            <dt>Files</dt>
            <dd>{scan.file_count}</dd>
          </div>
          <div>
            <dt>Directories</dt>
            <dd>{scan.dir_count}</dd>
          </div>
          <div>
            <dt>Duration</dt>
            <dd>{formatDuration(scan.duration_ms)}</dd>
          </div>
        </dl>
        <p class="text-fg-muted mt-2 font-mono text-[11px] break-all">Root: {scan.root}</p>
        {#if scan.cancelled}
          <p class="text-warn mt-2 text-xs">Scan was cancelled — totals are partial.</p>
        {/if}
        {#if scan.truncated}
          <p class="text-warn mt-2 text-xs">Entry limit reached — results are truncated.</p>
        {/if}
        {#if scan.errors.length}
          <details class="mt-2 text-xs">
            <summary class="text-fg-muted cursor-pointer">
              {scan.errors.length} traversal note(s)
            </summary>
            <ul class="text-fg-muted mt-1 space-y-1">
              {#each scan.errors as message, index (index)}<li>• {message}</li>{/each}
            </ul>
          </details>
        {/if}
      </section>

      {#if section === 'space-analyzer'}
        <section class="gop-card">
          <h3 class="gop-section-title">Space treemap</h3>
          <p class="text-fg-muted mt-1 text-xs leading-relaxed">
            Rectangle area is proportional to folder size at the scan root (largest directories, up
            to 12 per level). Hover a tile for its full path. Files directly in the root are counted
            in totals but are not drawn as tiles.
          </p>
          <div class="mt-3">
            <Treemap nodes={scan.entries} />
          </div>
        </section>
      {/if}

      {#if section === 'large-files'}
        <section class="gop-card">
          <h3 class="gop-section-title">Largest files ({scan.largest_files.length})</h3>
          {#if scan.largest_files.length}
            <table class="gop-table mt-3">
              <thead>
                <tr><th>Name</th><th>Size</th><th>Type</th><th>Modified</th><th>Path</th></tr>
              </thead>
              <tbody>
                {#each scan.largest_files as file (file.path)}
                  <tr>
                    <td class="font-medium">{file.name}</td>
                    <td>{formatBytes(file.size_bytes)}</td>
                    <td>{file.extension ?? '—'}</td>
                    <td class="text-xs">{formatTimestamp(file.modified_ms)}</td>
                    <td class="font-mono text-[11px] break-all">{file.path}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else}
            <p class="text-fg-muted mt-2 text-sm">No files above the threshold were found.</p>
          {/if}
        </section>
      {:else}
        <section class="gop-card">
          <h3 class="gop-section-title">Folders</h3>
          {#if flatFolders.length}
            <div class="mt-3 space-y-1.5">
              {#each flatFolders as row (row.node.path)}
                <div
                  class="border-border bg-surface-muted/50 grid grid-cols-[minmax(0,1fr)_110px_90px] items-center gap-2 rounded-lg border px-3 py-2"
                  style={`margin-left: ${row.depth * 18}px`}
                >
                  <div class="min-w-0">
                    <p class="text-fg truncate text-sm font-medium">{row.node.name}</p>
                    {#if section === 'folder-explorer'}
                      <p class="text-fg-muted font-mono text-[10px] break-all">{row.node.path}</p>
                    {/if}
                    <div class="bg-border mt-1 h-1.5 overflow-hidden rounded-full">
                      <div
                        class="bg-accent h-full rounded-full"
                        style={`width: ${scan.total_bytes ? Math.min(100, (row.node.size_bytes / scan.total_bytes) * 100) : 0}%`}
                      ></div>
                    </div>
                  </div>
                  <p class="text-fg text-right font-mono text-xs">
                    {formatBytes(row.node.size_bytes)}
                  </p>
                  <p class="text-fg-muted text-right text-xs">{row.node.file_count} files</p>
                </div>
              {/each}
            </div>
          {:else}
            <p class="text-fg-muted mt-2 text-sm">No subdirectories found in this root.</p>
          {/if}
        </section>
      {/if}
    {:else if !scanning}
      <p class="text-fg-muted text-sm">Choose a folder and run the analysis to see results.</p>
    {/if}
  {/if}
</div>
