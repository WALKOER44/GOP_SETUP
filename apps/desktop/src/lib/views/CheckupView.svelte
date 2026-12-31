<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import {
    Camera,
    Check,
    Copy,
    FileText,
    Info,
    QrCode,
    RefreshCw,
    Stethoscope,
    Trash2,
    X,
  } from '@lucide/svelte';

  import { asMessage, exportQcReport, fetchCheckup, isTauriRuntime } from '../api';
  import LoadingState from '../components/LoadingState.svelte';
  import RingGauge from '../components/RingGauge.svelte';
  import StatusBadge from '../components/StatusBadge.svelte';
  import { formatTimestamp } from '../format';
  import type { CheckupItem, CheckupReport, QcReportInput } from '../types';

  interface Props {
    onNavigate: (id: string) => void;
  }

  let { onNavigate }: Props = $props();

  type Role = 'pembeli' | 'toko' | 'teknisi';
  const ROLE_KEY = 'gop.checkup.role';

  function readRole(): Role {
    try {
      if (typeof localStorage === 'undefined') return 'pembeli';
      const stored = localStorage.getItem(ROLE_KEY);
      if (stored === 'toko' || stored === 'teknisi') return stored;
    } catch {
      // Fall back to the default role when storage is unavailable.
    }
    return 'pembeli';
  }

  function readBatchLabel(): string {
    try {
      if (typeof localStorage === 'undefined') return '';
      return localStorage.getItem('gop.checkup.batch') ?? '';
    } catch {
      return '';
    }
  }

  function updateBatchLabel(value: string): void {
    batchLabel = value;
    try {
      localStorage.setItem('gop.checkup.batch', value);
    } catch {
      // Storage can be unavailable; the batch label still applies this session.
    }
  }

  function onBatchInput(event: Event): void {
    const target = event.currentTarget as HTMLInputElement | null;
    if (target) updateBatchLabel(target.value);
  }

  let role = $state<Role>(readRole());
  let batchLabel = $state<string>(readBatchLabel());
  let copiedLabel = $state(false);
  let report = $state<CheckupReport | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let copied = $state(false);

  function selectRole(next: Role): void {
    role = next;
    try {
      localStorage.setItem(ROLE_KEY, next);
    } catch {
      // Storage can be unavailable; the choice still applies for this session.
    }
  }

  async function load(): Promise<void> {
    if (!isTauriRuntime()) {
      error = 'Launch the GOP desktop shell to run the laptop checkup.';
      return;
    }
    loading = true;
    error = null;
    try {
      report = await fetchCheckup();
    } catch (err) {
      error = asMessage(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
  });

  let tone = $derived<'accent' | 'warn' | 'danger'>(
    !report ? 'accent' : report.score >= 86 ? 'accent' : report.score >= 70 ? 'warn' : 'danger',
  );
  let issues = $derived(report?.items.filter((item) => item.status === 'attention') ?? []);
  let redFlags = $derived([
    ...issues.map((item) => ({ key: `item-${item.id}`, label: item.label, detail: item.detail })),
    ...(report?.consistency
      .filter((check) => check.status === 'attention')
      .map((check) => ({ key: `check-${check.id}`, label: check.label, detail: check.detail })) ??
      []),
  ]);
  let buyerVerdict = $derived.by(() => {
    if (!report) return { label: 'Memeriksa…', tone: 'accent' as const };
    if (report.score >= 85 && report.items.every((item) => item.status !== 'attention')) {
      return { label: 'Layak', tone: 'accent' as const };
    }
    if (report.score >= 65) return { label: 'Nego', tone: 'warn' as const };
    return { label: 'Skip', tone: 'danger' as const };
  });
  let storeGrade = $derived.by(() => {
    if (!report) return '—';
    if (report.score >= 90 && redFlags.length === 0) return 'A';
    if (report.score >= 75) return 'B';
    return 'C';
  });

  let visibleItems = $derived.by(() => {
    if (!report) return [];
    if (role === 'teknisi') return report.items;
    if (role === 'toko') {
      return report.items.filter((item) => item.status !== 'unavailable');
    }
    return report.items.filter((item) => item.status === 'attention' || item.status === 'ok');
  });

  function batteryRuntime(minutes: number | null): string {
    if (minutes === null) return 'Unavailable';
    const h = Math.floor(minutes / 60);
    const m = minutes % 60;
    return h > 0 ? `${h}j ${m}m` : `${m}m`;
  }

  function itemTone(item: CheckupItem): string {
    if (item.status === 'ok') return 'border-border bg-surface-muted/60';
    if (item.status === 'attention') return 'border-warn/50 bg-warn/5';
    return 'border-border bg-surface-muted/40 border-dashed';
  }

  function buildSummary(data: CheckupReport): string {
    const lines: string[] = [];
    lines.push(`GOP QC Report — ${data.device_name}`);
    lines.push(`Waktu: ${formatTimestamp(data.generated_at_ms)}`);
    lines.push(
      `Fingerprint: ${data.fingerprint} (${formatTimestamp(data.fingerprint_created_at_ms)})`,
    );
    if (role === 'toko' && batchLabel.trim()) lines.push(`Batch: ${batchLabel.trim()}`);
    lines.push(
      `Skor: ${data.score}/100 — ${data.verdict}` +
        (role === 'pembeli'
          ? ` · Vonis pembeli: ${buyerVerdict.label}`
          : role === 'toko'
            ? ` · Grade toko: ${storeGrade}`
            : ''),
    );
    if (data.battery.present) {
      lines.push(
        `Baterai: health ${data.battery.health_percent?.toFixed(1) ?? '—'}% · wear ${data.battery.wear_percent?.toFixed(1) ?? '—'}% · cycles ${data.battery.cycle_count ?? '—'} · state ${data.battery.state ?? '—'}`,
      );
    }
    if (data.ram.total_bytes > 0) {
      lines.push(`RAM: ${(data.ram.total_bytes / 1024 ** 3).toFixed(1)} GB`);
    }
    const flags = data.items.filter((item) => item.status === 'attention');
    if (flags.length > 0) {
      lines.push('Red flags:');
      for (const item of flags) {
        lines.push(`- ${item.label}: ${item.value} — ${item.detail}`);
      }
    } else {
      lines.push('Red flags: none');
    }
    if (role !== 'pembeli') {
      lines.push('Checklist:');
      for (const item of data.items) {
        if (role === 'toko' && item.status === 'unavailable') continue;
        lines.push(`- [${item.status}] ${item.label}: ${item.value}`);
      }
    }
    lines.push('Read-only checkup by GOP; verify physical/ownership items manually.');
    return lines.join('\n');
  }

  // Guided Photo QC (camera captures stay local in memory until export).
  interface PhotoStep {
    id: string;
    label: string;
    tip: string;
  }

  const photoSteps: PhotoStep[] = [
    {
      id: 'engsel',
      label: 'Engsel',
      tip: 'Foto kedua engsel kiri dan kanan saat layar dibuka ±90°. Cek celah, bengkok, atau retak.',
    },
    {
      id: 'sudut',
      label: 'Sudut chassis',
      tip: 'Foto keempat sudut bodi. Perhatikan penyok, retak, atau celah casing.',
    },
    {
      id: 'baut',
      label: 'Baut stripped',
      tip: 'Foto baut casing. Pastikan kepala baut tidak dol/stripped dan tidak ada bekas bongkar.',
    },
    {
      id: 'segel',
      label: 'Segel garansi',
      tip: 'Foto segel/stiker garansi. Segel sobek atau utuh bisa memengaruhi klaim servis.',
    },
    {
      id: 'bawah',
      label: 'Bagian bawah',
      tip: 'Foto seluruh bagian bawah: kaki karet, ventilasi, dan label seri perangkat.',
    },
  ];

  let photos = $state<Record<string, string>>({});
  let activePhoto = $state<string | null>(null);
  let camStream: MediaStream | null = null;
  let camError = $state<string | null>(null);
  let videoEl = $state<HTMLVideoElement | null>(null);
  let exporting = $state(false);
  let exportError = $state<string | null>(null);
  let exportResult = $state<{ path: string; qr: boolean; photos: number } | null>(null);
  let copiedPath = $state(false);

  let activeStep = $derived(
    activePhoto ? (photoSteps.find((step) => step.id === activePhoto) ?? null) : null,
  );
  let capturedCount = $derived(photoSteps.filter((step) => photos[step.id]).length);

  function stopCamera(): void {
    camStream?.getTracks().forEach((track) => track.stop());
    camStream = null;
    if (videoEl) videoEl.srcObject = null;
  }

  function closePhoto(): void {
    stopCamera();
    activePhoto = null;
    camError = null;
  }

  async function openPhoto(stepId: string): Promise<void> {
    stopCamera();
    camError = null;
    activePhoto = stepId;
    try {
      if (typeof navigator.mediaDevices?.getUserMedia !== 'function') {
        camError = 'Kamera tidak tersedia di webview ini.';
        return;
      }
      await tick();
      camStream = await navigator.mediaDevices.getUserMedia({
        video: { width: { ideal: 1280 }, height: { ideal: 960 } },
        audio: false,
      });
      if (videoEl) {
        videoEl.srcObject = camStream;
        await videoEl.play().catch(() => undefined);
      }
    } catch (err) {
      stopCamera();
      camError = asMessage(err);
    }
  }

  function capturePhoto(): void {
    if (!activePhoto || !videoEl || videoEl.videoWidth === 0) {
      camError = 'Belum ada frame kamera. Tunggu preview muncul lalu coba lagi.';
      return;
    }
    const maxWidth = 1280;
    const scale = Math.min(1, maxWidth / videoEl.videoWidth);
    const canvas = document.createElement('canvas');
    canvas.width = Math.round(videoEl.videoWidth * scale);
    canvas.height = Math.round(videoEl.videoHeight * scale);
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      camError = 'Canvas 2D tidak tersedia di webview ini.';
      return;
    }
    ctx.drawImage(videoEl, 0, 0, canvas.width, canvas.height);
    photos = { ...photos, [activePhoto]: canvas.toDataURL('image/jpeg', 0.78) };
    closePhoto();
  }

  function removePhoto(stepId: string): void {
    const next = { ...photos };
    delete next[stepId];
    photos = next;
  }

  function buildExportInput(data: CheckupReport): QcReportInput {
    const roleVerdict =
      role === 'pembeli'
        ? `Vonis: ${buyerVerdict.label}`
        : role === 'toko'
          ? `Grade ${storeGrade}`
          : 'Teknisi — raw log';
    const flags = redFlags.map((flag) => `${flag.label}: ${flag.detail}`);
    const checklist = visibleItems.map(
      (item) => `[${item.status}] ${item.label}: ${item.value} — ${item.detail}`,
    );
    const batteryLine = data.battery.present
      ? [
          data.battery.health_percent !== null
            ? `health ${data.battery.health_percent.toFixed(1)}%`
            : null,
          data.battery.wear_percent !== null
            ? `wear ${data.battery.wear_percent.toFixed(1)}%`
            : null,
          data.battery.cycle_count !== null ? `${data.battery.cycle_count} cycles` : null,
          data.battery.state ? `state ${data.battery.state}` : null,
          data.battery.power_w !== null ? `${data.battery.power_w.toFixed(2)} W` : null,
        ]
          .filter(Boolean)
          .join(' · ')
      : null;
    return {
      role,
      role_verdict: roleVerdict,
      device_name: data.device_name,
      score: data.score,
      verdict: data.verdict,
      headline: data.headline,
      fingerprint: data.fingerprint,
      generated_at_ms: data.generated_at_ms,
      generated_label: formatTimestamp(data.generated_at_ms),
      battery_line: batteryLine && batteryLine.length > 0 ? batteryLine : null,
      red_flags: flags,
      checklist,
      notes: [
        ...(role === 'toko' && batchLabel.trim() ? [`Batch toko: ${batchLabel.trim()}`] : []),
        ...data.notes,
      ],
      photos: photoSteps
        .filter((step) => photos[step.id])
        .map((step) => ({ label: step.label, data_url: photos[step.id] })),
    };
  }

  async function exportReport(): Promise<void> {
    if (!report) return;
    exporting = true;
    exportError = null;
    try {
      const result = await exportQcReport(buildExportInput(report));
      exportResult = {
        path: result.path,
        qr: result.qr_available,
        photos: result.photos_included,
      };
    } catch (err) {
      exportError = asMessage(err);
    } finally {
      exporting = false;
    }
  }

  async function copyReportPath(): Promise<void> {
    if (!exportResult) return;
    try {
      await navigator.clipboard.writeText(exportResult.path);
      copiedPath = true;
      window.setTimeout(() => (copiedPath = false), 1800);
    } catch {
      exportError = 'Clipboard tidak tersedia; salin path laporan secara manual.';
    }
  }

  function buildStoreLabel(data: CheckupReport): string {
    const lines: string[] = [];
    lines.push(`[GOP QC] ${batchLabel.trim() || 'Tanpa batch'} · ${data.device_name}`);
    lines.push(`Grade ${storeGrade} · Skor ${data.score}/100 · ${data.verdict}`);
    lines.push(`Fingerprint: ${data.fingerprint} · ${formatTimestamp(data.generated_at_ms)}`);
    if (data.battery.present) {
      lines.push(
        `Baterai: health ${data.battery.health_percent?.toFixed(1) ?? '—'}% · wear ${data.battery.wear_percent?.toFixed(1) ?? '—'}% · cycles ${data.battery.cycle_count ?? '—'} · ${data.battery.state ?? 'state —'}`,
      );
    }
    if (redFlags.length > 0) {
      lines.push('Red flags:');
      for (const flag of redFlags) lines.push(`- ${flag.label}: ${flag.detail}`);
    } else {
      lines.push('Red flags: none');
    }
    lines.push('Read-only checkup by GOP; verifikasi fisik, segel, dan ownership manual.');
    return lines.join('\n');
  }

  async function copyStoreLabel(): Promise<void> {
    if (!report) return;
    try {
      await navigator.clipboard.writeText(buildStoreLabel(report));
      copiedLabel = true;
      window.setTimeout(() => (copiedLabel = false), 1800);
    } catch {
      exportError = 'Clipboard tidak tersedia; salin label secara manual.';
    }
  }

  onDestroy(() => {
    stopCamera();
  });

  async function copySummary(): Promise<void> {
    if (!report) return;
    try {
      await navigator.clipboard.writeText(buildSummary(report));
      copied = true;
      window.setTimeout(() => (copied = false), 1800);
    } catch {
      error = 'Clipboard is unavailable; select the checklist text manually.';
    }
  }
</script>

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg flex items-center gap-2 text-xl font-semibold tracking-tight">
        <Stethoscope size={20} class="text-accent" /> Laptop Checkup
      </h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
        One-click, read-only health check for battery, storage, memory, thermals, security, drivers,
        firmware, and ownership hints. Nothing is changed or installed.
      </p>
    </div>
    <div class="flex flex-wrap gap-2">
      {#if report}
        <button type="button" class="gop-btn text-xs" onclick={() => void copySummary()}>
          {#if copied}<Check size={13} /> Ringkasan tersalin{:else}<Copy size={13} /> Copy ringkasan QC{/if}
        </button>
        <button
          type="button"
          class="gop-btn-primary text-xs"
          onclick={() => void exportReport()}
          disabled={exporting}
        >
          {#if exporting}
            <RefreshCw size={13} class="animate-spin" /> Menyusun laporan…
          {:else}
            <QrCode size={13} /> Laporan QC + QR
          {/if}
        </button>
      {/if}
      <button
        type="button"
        class="gop-btn text-xs"
        onclick={() => void load()}
        disabled={loading || !isTauriRuntime()}
      >
        <RefreshCw size={13} class={loading ? 'animate-spin' : ''} /> Scan again
      </button>
    </div>
  </div>

  <div class="flex flex-wrap items-center gap-2">
    <span class="gop-label">Mode peran</span>
    <div class="border-border bg-surface inline-flex overflow-hidden rounded-lg border-2">
      {#each [['pembeli', 'Pembeli'], ['toko', 'Toko / Seller'], ['teknisi', 'Teknisi']] as const as entry (entry[0])}
        <button
          type="button"
          class="px-3 py-1.5 font-mono text-[10px] font-semibold uppercase transition-colors {role ===
          entry[0]
            ? 'bg-accent text-bg'
            : 'text-fg-muted hover:bg-surface-muted'}"
          onclick={() => selectRole(entry[0])}
        >
          {entry[1]}
        </button>
      {/each}
    </div>
    {#if role === 'pembeli' && report}
      <span class="text-fg-muted text-xs">Vonis: {buyerVerdict.label}</span>
    {:else if role === 'toko' && report}
      <span class="text-fg-muted text-xs">Grade: {storeGrade}</span>
    {:else if role === 'teknisi' && report}
      <span class="text-fg-muted text-xs">Raw findings + fingerprint + ownership</span>
    {/if}
  </div>

  {#if error}
    <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
      <p class="text-fg flex items-start gap-2">
        <Info size={16} class="text-fg-muted mt-0.5 shrink-0" />{error}
      </p>
    </div>
  {/if}

  {#if exportError}
    <div class="border-danger/50 bg-danger/5 rounded-xl border p-4 text-sm">
      <p class="text-fg">{exportError}</p>
    </div>
  {/if}

  {#if exportResult}
    <div class="border-accent/60 bg-accent/5 rounded-xl border-2 p-4 text-sm">
      <div class="flex flex-wrap items-start justify-between gap-2">
        <div class="min-w-0">
          <p class="text-fg flex items-center gap-2 font-medium">
            <FileText size={15} class="text-accent shrink-0" /> Laporan QC tersimpan lokal
          </p>
          <p class="text-fg-muted mt-1 font-mono text-[11px] break-all">{exportResult.path}</p>
          <p class="text-fg-muted mt-1 text-xs">
            {exportResult.photos} foto bukti · {exportResult.qr
              ? 'QR siap di laporan'
              : 'QR tidak tersedia (qrencode belum terpasang)'} · tidak diunggah
          </p>
        </div>
        <button type="button" class="gop-btn text-xs" onclick={() => void copyReportPath()}>
          {#if copiedPath}<Check size={13} /> Tersalin{:else}<Copy size={13} /> Copy path{/if}
        </button>
      </div>
    </div>
  {/if}

  {#if loading && !report}
    <LoadingState
      title="Checking your laptop"
      steps={[
        'Reading storage, memory, and temperature sensors…',
        'Measuring battery health, wear, cycles, and power draw…',
        'Reviewing security checks, drivers, and firmware identity…',
        'Comparing specs and building the device fingerprint…',
      ]}
      hint="Read-only checkup. Nothing is modified or installed."
      skeleton
    />
  {:else if report}
    {#if loading}
      <LoadingState
        compact
        title="Re-running the checkup"
        steps={['Refreshing sensors and checks…']}
      />
    {/if}

    <section class="gop-card flex flex-wrap items-center gap-6">
      <RingGauge
        value={report.score}
        label="Health score"
        display={`${report.score}`}
        sublabel={report.verdict}
        {tone}
        size={132}
      />
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-2">
          <StatusBadge status={report.status} label={report.verdict} />
          <span class="text-fg-muted text-xs">{report.device_name}</span>
          {#if role === 'pembeli'}
            <StatusBadge
              status={buyerVerdict.tone === 'accent'
                ? 'ok'
                : buyerVerdict.tone === 'warn'
                  ? 'attention'
                  : 'error'}
              label={`Vonis: ${buyerVerdict.label}`}
            />
          {:else if role === 'toko'}
            <StatusBadge
              status={storeGrade === 'A' ? 'ok' : storeGrade === 'B' ? 'attention' : 'error'}
              label={`Grade ${storeGrade}`}
            />
          {/if}
        </div>
        <p class="text-fg mt-3 text-base leading-snug font-medium">{report.headline}</p>
        <p class="text-fg-muted mt-1 text-xs">
          Checked {formatTimestamp(report.generated_at_ms)} · {issues.length} item(s) need attention
        </p>
        <p class="text-fg-muted mt-1 font-mono text-[11px]">
          Device fingerprint: <span class="text-fg">{report.fingerprint}</span> · {formatTimestamp(
            report.fingerprint_created_at_ms,
          )}
        </p>
      </div>
    </section>

    {#if role === 'toko' && report}
      <section class="gop-card">
        <h3 class="gop-section-title">Batch &amp; label toko</h3>
        <p class="text-fg-muted mt-1 text-xs leading-relaxed">
          Tandai batch/seri lalu salin label ringkas untuk grup toko atau label fisik. Batch ikut
          masuk ke ringkasan QC dan laporan HTML.
        </p>
        <div class="mt-3 flex flex-wrap items-center gap-2">
          <input
            class="gop-input w-64"
            placeholder="Batch / seri, mis. LOT-2027-01 T490"
            value={batchLabel}
            oninput={onBatchInput}
            aria-label="Batch atau seri"
          />
          <button type="button" class="gop-btn text-xs" onclick={() => void copyStoreLabel()}>
            {#if copiedLabel}
              <Check size={13} /> Tersalin
            {:else}
              <Copy size={13} /> Copy label toko
            {/if}
          </button>
        </div>
      </section>
    {/if}

    <!-- Battery & telemetry -->
    {#if report.battery.present}
      <section class="gop-card">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="gop-section-title">Battery &amp; charging</h3>
          <StatusBadge status={(report.battery.health_percent ?? 100) < 80 ? 'attention' : 'ok'} />
        </div>
        <div class="mt-3 grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
          <div class="gop-card-tight">
            <p class="gop-label">Health</p>
            <p class="text-fg mt-1 text-lg font-semibold">
              {report.battery.health_percent !== null
                ? `${report.battery.health_percent.toFixed(1)}%`
                : '—'}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Wear</p>
            <p class="text-fg mt-1 text-lg font-semibold">
              {report.battery.wear_percent !== null
                ? `${report.battery.wear_percent.toFixed(1)}%`
                : '—'}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Cycles</p>
            <p class="text-fg mt-1 text-lg font-semibold">
              {report.battery.cycle_count ?? '—'}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Charge</p>
            <p class="text-fg mt-1 text-lg font-semibold">
              {report.battery.capacity_percent !== null
                ? `${report.battery.capacity_percent.toFixed(0)}%`
                : '—'}
            </p>
            <p class="text-fg-muted text-[11px]">{report.battery.state ?? 'state unknown'}</p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Power draw</p>
            <p class="text-fg mt-1 text-lg font-semibold">
              {report.battery.power_w !== null ? `${report.battery.power_w.toFixed(2)} W` : '—'}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Runtime est.</p>
            <p class="text-fg mt-1 text-lg font-semibold">
              {batteryRuntime(report.battery.runtime_estimate_minutes)}
            </p>
          </div>
        </div>
        <p class="text-fg-muted mt-3 text-xs leading-relaxed">
          {report.battery.manufacturer ?? 'Vendor unavailable'}
          {report.battery.model ?? ''}
          {report.battery.technology ? ` · ${report.battery.technology}` : ''}
          {report.battery.voltage_v !== null ? ` · ${report.battery.voltage_v.toFixed(2)} V` : ''}
          {#if report.battery.note}
            · {report.battery.note}{/if}
        </p>
      </section>
    {/if}

    <!-- Red flags (buyer & seller) -->
    {#if role !== 'teknisi' && redFlags.length > 0}
      <section class="gop-card">
        <h3 class="gop-section-title">Red flags ({redFlags.length})</h3>
        <ul class="mt-3 space-y-2">
          {#each redFlags as flag (flag.key)}
            <li class="border-warn/50 bg-warn/5 rounded-lg border p-3">
              <p class="text-fg text-sm font-medium">
                {flag.label}
              </p>
              <p class="text-fg-muted mt-0.5 text-xs leading-relaxed">{flag.detail}</p>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <!-- Checklist -->
    <div class="grid gap-3 md:grid-cols-2">
      {#each visibleItems as item (item.id)}
        <article class={`rounded-xl border p-4 ${itemTone(item)}`}>
          <div class="flex flex-wrap items-start justify-between gap-2">
            <div class="min-w-0">
              <p class="gop-label">{item.label}</p>
              <p class="text-fg mt-1 text-lg font-semibold tracking-tight">{item.value}</p>
            </div>
            {#if item.status === 'ok' && role === 'pembeli'}
              <StatusBadge status="ok" label="OK" />
            {:else}
              <StatusBadge status={item.status} />
            {/if}
          </div>
          <p class="text-fg-muted mt-2 text-sm leading-relaxed">{item.detail}</p>
          {#if item.advice}
            <p class="text-fg mt-2 text-sm leading-relaxed">{item.advice}</p>
          {/if}
          {#if item.action_view && item.action_label && role !== 'pembeli'}
            <button
              type="button"
              class="gop-btn mt-3 text-xs"
              onclick={() => onNavigate(item.action_view ?? 'dashboard')}
            >
              {item.action_label}
            </button>
          {/if}
        </article>
      {/each}
    </div>

    {#if role === 'pembeli' && issues.length === 0}
      <p class="text-fg-muted text-sm">
        Tidak ada masalah menonjol. Tetap cek fisik (foto kondisi, segel, baut) sebelum transaksi.
      </p>
    {/if}

    <section class="gop-card">
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h3 class="gop-section-title flex items-center gap-2">
            <Camera size={15} class="text-accent" /> Guided Photo QC ({capturedCount}/{photoSteps.length})
          </h3>
          <p class="text-fg-muted mt-1 max-w-2xl text-xs leading-relaxed">
            Ambil foto bukti dengan frame panduan. Foto tetap lokal di memori sampai kamu export
            laporan QC — tidak ada upload.
          </p>
        </div>
        <StatusBadge
          status={capturedCount === photoSteps.length ? 'ok' : 'attention'}
          label={`${capturedCount}/${photoSteps.length} foto`}
        />
      </div>
      <div class="mt-3 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
        {#each photoSteps as step (step.id)}
          <div class="border-border bg-surface-muted/40 rounded-lg border p-3">
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <p class="text-fg text-sm font-semibold">{step.label}</p>
                <p class="text-fg-muted mt-1 text-[11px] leading-relaxed">{step.tip}</p>
              </div>
              {#if photos[step.id]}
                <img
                  src={photos[step.id]}
                  alt={`Foto ${step.label}`}
                  class="border-border size-16 shrink-0 rounded-md border object-cover"
                />
              {/if}
            </div>
            <div class="mt-2 flex gap-1.5">
              <button
                type="button"
                class="gop-btn px-2 py-1 text-[11px]"
                onclick={() => void openPhoto(step.id)}
              >
                <Camera size={12} />
                {photos[step.id] ? 'Ulangi' : 'Ambil foto'}
              </button>
              {#if photos[step.id]}
                <button
                  type="button"
                  class="gop-btn px-2 py-1 text-[11px]"
                  aria-label={`Hapus foto ${step.label}`}
                  onclick={() => removePhoto(step.id)}
                >
                  <Trash2 size={12} />
                </button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </section>

    {#if role === 'teknisi'}
      <section class="gop-card">
        <h3 class="gop-section-title">Hardware detail</h3>
        <dl class="gop-kv mt-3">
          <div>
            <dt>RAM total</dt>
            <dd>{(report.ram.total_bytes / 1024 ** 3).toFixed(1)} GB</dd>
          </div>
          <div>
            <dt>RAM modules</dt>
            <dd>
              {report.ram.modules_detected > 0
                ? `${report.ram.modules_detected} reported`
                : `Not exposed (${report.ram.modules_status})`}
            </dd>
          </div>
          <div>
            <dt>ECC</dt>
            <dd>
              {report.ram.ecc_exposed === true
                ? 'EDAC exposed'
                : report.ram.ecc_exposed === null
                  ? 'Not exposed by OS'
                  : 'Unavailable'}
            </dd>
          </div>
          <div>
            <dt>Fans</dt>
            <dd>
              {report.fans.length > 0
                ? report.fans.map((fan) => `${fan.label} ${fan.rpm} RPM`).join(' · ')
                : 'Not exposed'}
            </dd>
          </div>
          <div>
            <dt>Multitouch</dt>
            <dd>
              {report.input_readiness.multitouch
                ? 'ABS_MT exposed'
                : report.input_readiness.touchpad_detected
                  ? 'Not exposed'
                  : 'No touchpad detected'}
            </dd>
          </div>
          <div>
            <dt>Fingerprint / face IR</dt>
            <dd>
              {report.input_readiness.fingerprint_detected
                ? 'Fingerprint detected'
                : 'No fingerprint'}
              · {report.input_readiness.ir_camera_hint ? 'IR camera hint' : 'no IR hint'}
            </dd>
          </div>
        </dl>
        <p class="text-fg-muted mt-2 text-xs leading-relaxed">{report.ram.note}</p>
        <p class="text-fg-muted mt-1 text-xs leading-relaxed">
          {report.input_readiness.note}
        </p>
      </section>

      <section class="gop-card">
        <h3 class="gop-section-title">Spec vs OS consistency</h3>
        <ul class="mt-3 space-y-2">
          {#each report.consistency as check (check.id)}
            <li class="border-border bg-surface-muted/40 rounded-lg border p-3">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <p class="text-fg text-sm font-medium">{check.label}</p>
                <StatusBadge status={check.status} />
              </div>
              <p class="text-fg-muted mt-1 text-xs leading-relaxed">{check.detail}</p>
            </li>
          {/each}
        </ul>
      </section>

      <section class="gop-card">
        <h3 class="gop-section-title">Lock &amp; ownership checklist</h3>
        <ul class="mt-3 space-y-2">
          {#each report.ownership as check (check.id)}
            <li class="border-border bg-surface-muted/40 rounded-lg border p-3">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <p class="text-fg text-sm font-medium">{check.label}</p>
                <StatusBadge status={check.status} />
              </div>
              <p class="text-fg-muted mt-1 text-xs leading-relaxed">{check.detail}</p>
              {#if check.advice}
                <p class="text-fg-muted mt-1 text-xs leading-relaxed">{check.advice}</p>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if role !== 'pembeli'}
      <section class="gop-card">
        <h3 class="gop-section-title">About this checkup</h3>
        <ul class="text-fg-muted mt-2 space-y-1 text-xs leading-relaxed">
          {#each report.notes as note (note)}
            <li class="flex items-start gap-2">
              <span class="bg-fg-muted/50 mt-1.5 size-1 shrink-0 rounded-full"></span>
              <span>{note}</span>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {/if}

  {#if activeStep}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
      role="dialog"
      aria-modal="true"
      aria-label="Guided photo capture"
    >
      <div class="border-border bg-surface w-full max-w-2xl rounded-2xl border-2 p-4 shadow-2xl">
        <div class="flex items-start justify-between gap-2">
          <div>
            <p class="gop-label">Guided Photo QC</p>
            <h3 class="text-fg text-lg font-semibold">{activeStep.label}</h3>
            <p class="text-fg-muted mt-1 text-xs leading-relaxed">{activeStep.tip}</p>
          </div>
          <button type="button" class="gop-btn px-2 py-1 text-xs" onclick={closePhoto}>
            <X size={13} /> Tutup
          </button>
        </div>
        <div
          class="border-accent/70 relative mt-3 overflow-hidden rounded-xl border-2 border-dashed bg-black"
        >
          <video
            bind:this={videoEl}
            class="block max-h-[55vh] w-full object-contain"
            autoplay
            muted
            playsinline
          ></video>
          <div
            class="pointer-events-none absolute inset-5 rounded-xl border-2 border-dashed border-white/80"
          ></div>
          <div class="pointer-events-none absolute inset-x-0 bottom-0 flex justify-center p-3">
            <span class="rounded bg-black/65 px-2 py-1 font-mono text-[10px] text-white">
              Posisikan objek di dalam frame lalu ambil foto
            </span>
          </div>
        </div>
        {#if camError}
          <p class="text-danger mt-2 text-sm">{camError}</p>
        {/if}
        <div class="mt-3 flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="gop-btn-primary text-xs"
            onclick={capturePhoto}
            disabled={!!camError}
          >
            <Camera size={13} /> Ambil foto
          </button>
          <button type="button" class="gop-btn text-xs" onclick={closePhoto}>Batal</button>
          {#if activePhoto && photos[activePhoto]}
            <span class="text-fg-muted text-xs">Foto tersimpan — ambil ulang atau tutup.</span>
          {/if}
        </div>
      </div>
    </div>
  {/if}
</div>
