<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import {
    BatteryCharging,
    Camera,
    Check,
    ClipboardCheck,
    Mic,
    Monitor,
    Play,
    Square,
    Thermometer,
    Volume2,
    Wifi,
  } from '@lucide/svelte';

  import {
    asMessage,
    fetchHardwareSnapshot,
    fetchQuickTelemetry,
    isTauriRuntime,
    pingHost,
  } from '../api';
  import KeyboardTest from '../components/KeyboardTest.svelte';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import type { HardwareSnapshot, QuickTelemetry } from '../types';

  let snapshot = $state<HardwareSnapshot | null>(null);
  let loadError = $state<string | null>(null);

  // Display test
  type ScreenPattern =
    'white' | 'black' | 'gray' | 'red' | 'green' | 'blue' | 'grid' | 'checker' | 'gradient';

  interface ScreenPatternDef {
    id: ScreenPattern;
    label: string;
    hint: string;
    swatch: string;
  }

  const screenPatterns: ScreenPatternDef[] = [
    { id: 'white', label: 'White', hint: 'dead pixels', swatch: 'background:#ffffff' },
    { id: 'black', label: 'Black', hint: 'backlight bleed', swatch: 'background:#000000' },
    { id: 'gray', label: 'Gray 50%', hint: 'uniformity', swatch: 'background:#808080' },
    { id: 'red', label: 'Red', hint: 'stuck pixels', swatch: 'background:#ff0000' },
    { id: 'green', label: 'Green', hint: 'stuck pixels', swatch: 'background:#00ff00' },
    { id: 'blue', label: 'Blue', hint: 'stuck pixels', swatch: 'background:#0000ff' },
    {
      id: 'grid',
      label: 'Grid',
      hint: 'geometry / scaling',
      swatch:
        'background-color:#ffffff;background-image:linear-gradient(#000 1px, transparent 1px),linear-gradient(90deg, #000 1px, transparent 1px);background-size:8px 8px;',
    },
    {
      id: 'checker',
      label: 'Checker',
      hint: 'sharpness',
      swatch:
        'background:conic-gradient(#000 25%, #fff 0 50%, #000 0 75%, #fff 0) 0 0 / 12px 12px;',
    },
    {
      id: 'gradient',
      label: 'Gradient',
      hint: 'color banding',
      swatch: 'background:linear-gradient(90deg, #000, #fff)',
    },
  ];

  let pattern = $state<ScreenPattern | null>(null);
  let activePattern = $derived(
    pattern ? (screenPatterns.find((item) => item.id === pattern) ?? null) : null,
  );

  function patternStyle(id: ScreenPattern): string {
    switch (id) {
      case 'white':
        return 'background:#ffffff';
      case 'black':
        return 'background:#000000';
      case 'gray':
        return 'background:#808080';
      case 'red':
        return 'background:#ff0000';
      case 'green':
        return 'background:#00ff00';
      case 'blue':
        return 'background:#0000ff';
      case 'grid':
        return 'background-color:#ffffff;background-image:linear-gradient(#000 1px, transparent 1px),linear-gradient(90deg, #000 1px, transparent 1px);background-size:40px 40px;';
      case 'checker':
        return 'background:conic-gradient(#000 25%, #fff 0 50%, #000 0 75%, #fff 0);background-size:60px 60px;';
      case 'gradient':
        return 'background:linear-gradient(90deg, #000000, #ffffff);';
    }
  }

  function stepPattern(delta: number): void {
    if (!pattern) return;
    const index = screenPatterns.findIndex((item) => item.id === pattern);
    const nextIndex = (index + delta + screenPatterns.length) % screenPatterns.length;
    pattern = screenPatterns[nextIndex].id;
  }

  function onWindowKeyDown(event: KeyboardEvent): void {
    if (!pattern) return;
    if (event.key === 'Escape') {
      pattern = null;
      event.preventDefault();
    } else if (event.key === 'ArrowRight') {
      stepPattern(1);
      event.preventDefault();
    } else if (event.key === 'ArrowLeft') {
      stepPattern(-1);
      event.preventDefault();
    }
  }

  // Audio tone
  let audioCtx: AudioContext | null = null;
  let oscillator: OscillatorNode | null = null;
  let tonePlaying = $state(false);
  let toneHz = $state(440);
  let toneVolume = $state(0.15);
  let toneChannel = $state<'both' | 'left' | 'right'>('both');
  let tonePanner: StereoPannerNode | null = null;
  let toneError = $state<string | null>(null);

  function panValue(channel: 'both' | 'left' | 'right'): number {
    if (channel === 'left') return -1;
    if (channel === 'right') return 1;
    return 0;
  }

  function applyChannel(): void {
    if (tonePanner) tonePanner.pan.value = panValue(toneChannel);
  }

  function startTone(): void {
    try {
      stopTone();
      audioCtx = audioCtx ?? new AudioContext();
      if (audioCtx.state === 'suspended') void audioCtx.resume();
      oscillator = audioCtx.createOscillator();
      const gain = audioCtx.createGain();
      gain.gain.value = Math.min(0.8, Math.max(0.01, toneVolume));
      oscillator.frequency.value = Math.min(8000, Math.max(20, toneHz));
      oscillator.type = 'sine';
      tonePanner = audioCtx.createStereoPanner();
      tonePanner.pan.value = panValue(toneChannel);
      oscillator.connect(gain).connect(tonePanner).connect(audioCtx.destination);
      oscillator.start();
      tonePlaying = true;
      toneError = null;
    } catch (err) {
      toneError = asMessage(err);
    }
  }

  function stopTone(): void {
    try {
      oscillator?.stop();
      oscillator?.disconnect();
      tonePanner?.disconnect();
    } catch {
      // Oscillator already stopped.
    }
    oscillator = null;
    tonePanner = null;
    tonePlaying = false;
  }

  // Microphone test
  let micStream: MediaStream | null = null;
  let micActive = $state(false);
  let micLevel = $state(0);
  let micError = $state<string | null>(null);
  let micAnalyser: AnalyserNode | null = null;
  let micCtx: AudioContext | null = null;
  let micRaf: number | null = null;
  let micRecorder: MediaRecorder | null = null;
  let micChunks: Blob[] = [];
  let micRecording = $state(false);
  let micRecordedUrl = $state<string | null>(null);
  let micRecordNote = $state<string | null>(null);

  function clearRecording(): void {
    if (micRecordedUrl) URL.revokeObjectURL(micRecordedUrl);
    micRecordedUrl = null;
    micRecordNote = null;
  }

  async function startMic(): Promise<void> {
    try {
      if (typeof navigator.mediaDevices?.getUserMedia !== 'function') {
        micError = 'Microphone capture is not available in this webview context.';
        return;
      }
      micStream = await navigator.mediaDevices.getUserMedia({ audio: true });
      micCtx = new AudioContext();
      micAnalyser = micCtx.createAnalyser();
      micAnalyser.fftSize = 512;
      micCtx.createMediaStreamSource(micStream).connect(micAnalyser);
      micActive = true;
      micError = null;
      const data = new Uint8Array(micAnalyser.frequencyBinCount);
      const tick = (): void => {
        if (!micAnalyser) return;
        micAnalyser.getByteTimeDomainData(data);
        let sum = 0;
        for (let i = 0; i < data.length; i += 1) {
          const v = (data[i] - 128) / 128;
          sum += v * v;
        }
        micLevel = Math.min(100, Math.round(Math.sqrt(sum / data.length) * 200));
        micRaf = requestAnimationFrame(tick);
      };
      tick();
    } catch (err) {
      micError = asMessage(err);
    }
  }

  function startMicRecording(): void {
    if (!micStream || micRecording || typeof MediaRecorder === 'undefined') {
      if (typeof MediaRecorder === 'undefined') {
        micRecordNote = 'MediaRecorder is not available in this webview.';
      }
      return;
    }
    try {
      clearRecording();
      micChunks = [];
      micRecorder = new MediaRecorder(micStream);
      micRecorder.ondataavailable = (event) => {
        if (event.data.size > 0) micChunks.push(event.data);
      };
      micRecorder.onstop = () => {
        const blob = new Blob(micChunks, {
          type: micRecorder?.mimeType || 'audio/webm',
        });
        clearRecording();
        micRecordedUrl = URL.createObjectURL(blob);
        micRecordNote = 'Rekaman 3 detik siap diputar (lokal, tidak diunggah).';
        micRecording = false;
      };
      micRecording = true;
      micRecordNote = 'Merekam 3 detik…';
      micRecorder.start();
      window.setTimeout(() => {
        if (micRecorder && micRecorder.state === 'recording') micRecorder.stop();
      }, 3000);
    } catch (err) {
      micRecording = false;
      micRecordNote = asMessage(err);
    }
  }

  function stopMic(): void {
    if (micRaf !== null) cancelAnimationFrame(micRaf);
    micRaf = null;
    if (micRecorder && micRecorder.state === 'recording') {
      micRecorder.onstop = null;
      micRecorder.stop();
    }
    micRecorder = null;
    micRecording = false;
    clearRecording();
    micStream?.getTracks().forEach((track) => track.stop());
    micStream = null;
    micAnalyser = null;
    micCtx?.close().catch(() => undefined);
    micCtx = null;
    micActive = false;
    micLevel = 0;
  }

  // Webcam test
  let camStream: MediaStream | null = null;
  let camActive = $state(false);
  let camError = $state<string | null>(null);
  let camInfo = $state<string | null>(null);
  let camSnapshotUrl = $state<string | null>(null);
  let videoEl = $state<HTMLVideoElement | null>(null);
  let canvasEl = $state<HTMLCanvasElement | null>(null);

  async function startCam(): Promise<void> {
    try {
      if (typeof navigator.mediaDevices?.getUserMedia !== 'function') {
        camError = 'Camera capture is not available in this webview context.';
        return;
      }
      camStream = await navigator.mediaDevices.getUserMedia({ video: true });
      camActive = true;
      camError = null;
      const track = camStream.getVideoTracks()[0];
      const settings = track?.getSettings();
      camInfo =
        settings?.width && settings?.height
          ? `${settings.width}×${settings.height}${track?.label ? ` · ${track.label}` : ''}`
          : (track?.label ?? null);
      if (videoEl) {
        videoEl.srcObject = camStream;
        await videoEl.play().catch(() => undefined);
      }
    } catch (err) {
      camError = asMessage(err);
    }
  }

  function captureCamFrame(): void {
    if (!videoEl || !canvasEl || videoEl.videoWidth === 0) return;
    canvasEl.width = videoEl.videoWidth;
    canvasEl.height = videoEl.videoHeight;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;
    ctx.drawImage(videoEl, 0, 0, canvasEl.width, canvasEl.height);
    if (camSnapshotUrl) URL.revokeObjectURL(camSnapshotUrl);
    canvasEl.toBlob((blob) => {
      if (!blob) return;
      if (camSnapshotUrl) URL.revokeObjectURL(camSnapshotUrl);
      camSnapshotUrl = URL.createObjectURL(blob);
    }, 'image/png');
  }

  function clearCamSnapshot(): void {
    if (camSnapshotUrl) URL.revokeObjectURL(camSnapshotUrl);
    camSnapshotUrl = null;
  }

  function stopCam(): void {
    camStream?.getTracks().forEach((track) => track.stop());
    camStream = null;
    if (videoEl) videoEl.srcObject = null;
    camActive = false;
    camInfo = null;
    clearCamSnapshot();
  }

  // Mouse / touchpad test
  let mouseLeft = $state(0);
  let mouseRight = $state(0);
  let mouseMiddle = $state(0);
  let mouseScroll = $state(0);
  let mouseLast = $state('Move the pointer here and click, right-click, or scroll.');

  function mouseDown(event: PointerEvent): void {
    event.preventDefault();
    if (event.button === 0) mouseLeft += 1;
    else if (event.button === 1) mouseMiddle += 1;
    else if (event.button === 2) mouseRight += 1;
    mouseLast = `Button ${event.button} pressed at ${Math.round(event.offsetX)}, ${Math.round(event.offsetY)}`;
  }

  function mouseWheel(event: WheelEvent): void {
    event.preventDefault();
    mouseScroll += Math.round(event.deltaY);
    mouseLast = `Scroll delta ${Math.round(event.deltaY)} (total ${mouseScroll})`;
  }

  function resetMouseTest(): void {
    mouseLeft = 0;
    mouseRight = 0;
    mouseMiddle = 0;
    mouseScroll = 0;
    mouseLast = 'Move the pointer here and click, right-click, or scroll.';
  }

  // Quick telemetry: thermal monitor, battery drain test, ping stability, port checklist.
  let quick = $state<QuickTelemetry | null>(null);

  let thermalRunning = $state(false);
  let thermalDuration = $state(30);
  let thermalRemaining = $state(0);
  let thermalError = $state<string | null>(null);
  let thermalTimer: number | null = null;
  type ThermalSample = {
    temp: number;
    usage: number;
    mhz: number | null;
    maxMhz: number | null;
    ts: number;
  };
  let thermalSamples = $state<ThermalSample[]>([]);

  let thermalStats = $derived.by(() => {
    const temps = thermalSamples.map((sample) => sample.temp);
    if (temps.length === 0) return null;
    const min = Math.min(...temps);
    const max = Math.max(...temps);
    const avg = temps.reduce((a, b) => a + b, 0) / temps.length;
    const peakUsage = Math.max(...thermalSamples.map((sample) => sample.usage));
    const last = thermalSamples[thermalSamples.length - 1];
    const ratio = last.mhz !== null && last.maxMhz ? last.mhz / last.maxMhz : null;
    const throttling = ratio !== null && ratio < 0.75 && last.usage >= 50;
    return { min, max, avg, peakUsage, throttling, ratio, count: temps.length };
  });

  function stopThermal(): void {
    if (thermalTimer !== null) window.clearTimeout(thermalTimer);
    thermalTimer = null;
    thermalRunning = false;
    thermalRemaining = 0;
  }

  function startThermal(): void {
    if (thermalRunning) return;
    stopThermal();
    thermalRunning = true;
    thermalError = null;
    thermalSamples = [];
    const end = Date.now() + thermalDuration * 1000;
    thermalRemaining = thermalDuration;
    const tick = async () => {
      if (!thermalRunning) return;
      try {
        const sample = await fetchQuickTelemetry();
        quick = sample;
        if (sample.cpu_temperature_c !== null) {
          thermalSamples = [
            ...thermalSamples,
            {
              temp: sample.cpu_temperature_c,
              usage: sample.cpu_usage_percent,
              mhz: sample.cpu_current_mhz,
              maxMhz: sample.cpu_max_mhz,
              ts: sample.timestamp_ms,
            },
          ];
        }
      } catch (err) {
        thermalError = asMessage(err);
      }
      const left = Math.max(0, Math.ceil((end - Date.now()) / 1000));
      thermalRemaining = left;
      if (Date.now() >= end) {
        stopThermal();
        return;
      }
      thermalTimer = window.setTimeout(() => void tick(), 1000);
    };
    void tick();
  }

  let drainRunning = $state(false);
  let drainDuration = $state(60);
  let drainRemaining = $state(0);
  let drainError = $state<string | null>(null);
  let drainTimer: number | null = null;
  type DrainSample = {
    ts: number;
    capacity: number | null;
    power: number | null;
    state: string | null;
  };
  let drainSamples = $state<DrainSample[]>([]);

  let drainStats = $derived.by(() => {
    if (drainSamples.length < 2) return null;
    const withCap = drainSamples.filter((sample) => sample.capacity !== null);
    if (withCap.length < 2) return null;
    const powers = drainSamples
      .map((sample) => sample.power)
      .filter((value): value is number => value !== null);
    const avgPower = powers.length ? powers.reduce((a, b) => a + b, 0) / powers.length : null;
    const first = withCap[0];
    const last = withCap[withCap.length - 1];
    if (first.capacity === null || last.capacity === null) return null;
    const elapsedSec = Math.max(1, (last.ts - first.ts) / 1000);
    const drop = first.capacity - last.capacity;
    const ratePerHour = (drop / elapsedSec) * 3600;
    const discharging = drainSamples.some(
      (sample) => sample.state?.toLowerCase() === 'discharging',
    );
    return {
      drop,
      elapsedSec: Math.round(elapsedSec),
      ratePerHour,
      avgPower,
      discharging,
      firstCapacity: first.capacity,
      lastCapacity: last.capacity,
      state: last.state,
    };
  });

  let drainVerdict = $derived.by(() => {
    if (!drainStats) return null;
    if (!drainStats.discharging && drainStats.drop <= 0) {
      return 'Baterai tidak discharge — cabut charger lalu ulangi untuk uji drain.';
    }
    if (drainStats.ratePerHour >= 25) {
      return `Drain tinggi (estimasi ${drainStats.ratePerHour.toFixed(1)}%/jam). Cek charger/aplikasi berat.`;
    }
    if (drainStats.drop <= 0) return 'Belum ada penurunan capacity pada sampel singkat ini.';
    return `Drain wajar untuk sampel singkat (estimasi ${drainStats.ratePerHour.toFixed(1)}%/jam).`;
  });

  function stopDrain(): void {
    if (drainTimer !== null) window.clearTimeout(drainTimer);
    drainTimer = null;
    drainRunning = false;
    drainRemaining = 0;
  }

  function startDrain(): void {
    if (drainRunning) return;
    stopDrain();
    drainRunning = true;
    drainError = null;
    drainSamples = [];
    const end = Date.now() + drainDuration * 1000;
    drainRemaining = drainDuration;
    const tick = async () => {
      if (!drainRunning) return;
      try {
        const sample = await fetchQuickTelemetry();
        quick = sample;
        if (!sample.battery.present) {
          drainError = 'Baterai tidak terdeteksi — uji drain hanya untuk laptop dengan baterai.';
          stopDrain();
          return;
        }
        drainSamples = [
          ...drainSamples,
          {
            ts: sample.timestamp_ms,
            capacity: sample.battery.capacity_percent,
            power: sample.battery.power_w,
            state: sample.battery.state,
          },
        ];
      } catch (err) {
        drainError = asMessage(err);
      }
      const left = Math.max(0, Math.ceil((end - Date.now()) / 1000));
      drainRemaining = left;
      if (Date.now() >= end) {
        stopDrain();
        return;
      }
      drainTimer = window.setTimeout(() => void tick(), 2000);
    };
    void tick();
  }

  let pingTarget = $state('1.1.1.1');
  let pingRunning = $state(false);
  let pingError = $state<string | null>(null);
  let pingOutput = $state<string | null>(null);
  let pingSummary = $state<{
    sent: number;
    received: number;
    loss: number;
    min: number;
    avg: number;
    max: number;
    jitter: number;
  } | null>(null);

  async function runPing(): Promise<void> {
    if (pingRunning) return;
    pingRunning = true;
    pingError = null;
    try {
      const result = await pingHost(pingTarget.trim(), 8);
      pingOutput = result.output;
      if (result.status === 'unavailable') {
        pingError = result.note ?? 'ping tidak tersedia di sistem ini.';
        pingSummary = null;
        return;
      }
      const times: number[] = [];
      for (const line of result.output.split('\n')) {
        const match = line.match(/time[=<]\s*([\d.]+)\s*ms/i);
        if (match) {
          const value = Number.parseFloat(match[1]);
          if (Number.isFinite(value)) times.push(value);
        }
      }
      const sent = 8;
      const received = times.length;
      if (received === 0) {
        pingSummary = null;
        pingError =
          result.note ??
          'Tidak ada balasan ping (host tidak merespons atau akses jaringan ditolak).';
        return;
      }
      const min = Math.min(...times);
      const max = Math.max(...times);
      const avg = times.reduce((a, b) => a + b, 0) / received;
      let jitterSum = 0;
      for (let i = 1; i < times.length; i += 1) jitterSum += Math.abs(times[i] - times[i - 1]);
      const jitter = times.length > 1 ? jitterSum / (times.length - 1) : 0;
      pingSummary = {
        sent,
        received,
        loss: Math.max(0, sent - received),
        min,
        avg,
        max,
        jitter,
      };
    } catch (err) {
      pingError = asMessage(err);
      pingSummary = null;
    } finally {
      pingRunning = false;
    }
  }

  const portChecks = [
    { id: 'usb-a', label: 'USB-A', hint: 'Colok flashdisk/mouse, pastikan terdeteksi.' },
    { id: 'usb-c', label: 'USB-C', hint: 'Uji data dan charging di tiap port USB-C.' },
    { id: 'hdmi', label: 'HDMI / display', hint: 'Sambungkan monitor/TV, cek sinyal gambar.' },
    { id: 'card', label: 'Card reader', hint: 'Masukkan kartu SD, pastikan terbaca.' },
    { id: 'audio', label: 'Jack audio', hint: 'Colok headset, tes kiri/kanan lewat audio tone.' },
    { id: 'wifi', label: 'Stabilitas Wi-Fi', hint: 'Jalankan Ping stability di kartu ping.' },
    {
      id: 'bluetooth',
      label: 'Bluetooth pairing',
      hint: 'Pair perangkat via pengaturan OS, cek terhubung.',
    },
  ];
  const PORT_KEY = 'gop.testlab.ports';

  function readPortChecks(): Record<string, boolean> {
    try {
      if (typeof localStorage === 'undefined') return {};
      const raw = localStorage.getItem(PORT_KEY);
      if (!raw) return {};
      const parsed: unknown = JSON.parse(raw);
      if (parsed && typeof parsed === 'object') return parsed as Record<string, boolean>;
    } catch {
      // Fall back to an empty checklist when storage is unavailable or corrupt.
    }
    return {};
  }

  let portDone = $state<Record<string, boolean>>(readPortChecks());
  let portCount = $derived(portChecks.filter((check) => portDone[check.id]).length);

  function togglePort(id: string): void {
    portDone = { ...portDone, [id]: !portDone[id] };
    try {
      localStorage.setItem(PORT_KEY, JSON.stringify(portDone));
    } catch {
      // Storage can be unavailable; the checklist still works this session.
    }
  }

  function resetPorts(): void {
    portDone = {};
    try {
      localStorage.removeItem(PORT_KEY);
    } catch {
      // Ignore storage failures.
    }
  }

  function stopAll(): void {
    stopTone();
    stopMic();
    stopCam();
    stopThermal();
    stopDrain();
    resetMouseTest();
    pattern = null;
  }

  onMount(() => {
    if (!isTauriRuntime()) {
      loadError = 'Launch the GOP desktop shell to read display and peripheral inventories.';
      return;
    }
    void fetchQuickTelemetry()
      .then((value) => (quick = value))
      .catch(() => undefined);
    return startPolling(async () => {
      try {
        snapshot = await fetchHardwareSnapshot();
        loadError = null;
      } catch (err) {
        if (!snapshot) loadError = asMessage(err);
      }
    }, LIVE_INTERVALS.slow);
  });

  onDestroy(() => stopAll());
</script>

<svelte:window onkeydown={onWindowKeyDown} />

<div class="space-y-5">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-fg text-xl font-bold tracking-tight">Hardware Test Lab</h2>
      <p class="text-fg-muted mt-1 max-w-3xl text-sm leading-relaxed">
        Check keyboard input, screen patterns (dead pixels, uniformity, geometry), audio output,
        microphone, and camera right here. Every test starts only when you press start and stops
        immediately when you press stop.
      </p>
    </div>
    <button type="button" class="gop-btn text-xs" onclick={stopAll}>Stop all tests</button>
  </div>

  {#if loadError}
    <div class="border-border bg-surface-muted/60 rounded-xl border border-dashed p-4 text-sm">
      {loadError}
    </div>
  {/if}

  {#if pattern && activePattern}
    <div
      class="fixed inset-0 z-50 flex flex-col"
      style={patternStyle(pattern)}
      role="dialog"
      aria-modal="true"
      aria-label={`Display test pattern: ${activePattern.label}`}
    >
      <div class="pointer-events-none flex justify-center p-4">
        <div
          class="border-border bg-surface text-fg shadow-brutal pointer-events-auto flex flex-wrap items-center justify-center gap-2 border-2 px-3 py-2"
        >
          <span class="font-mono text-[10px] font-semibold tracking-wider uppercase">
            {activePattern.label} · {activePattern.hint}
          </span>
          <span class="text-fg-muted font-mono text-[10px]">
            {screenPatterns.findIndex((item) => item.id === pattern) + 1}/{screenPatterns.length}
          </span>
          <button type="button" class="gop-btn px-2.5 py-1 text-xs" onclick={() => stepPattern(-1)}>
            ← Prev
          </button>
          <button type="button" class="gop-btn px-2.5 py-1 text-xs" onclick={() => stepPattern(1)}>
            Next →
          </button>
          <button
            type="button"
            class="gop-btn-primary px-2.5 py-1 text-xs"
            onclick={() => (pattern = null)}
          >
            Close · Esc
          </button>
        </div>
      </div>
      <button
        type="button"
        class="w-full flex-1 cursor-pointer"
        aria-label="Close pattern test"
        onclick={() => (pattern = null)}
      ></button>
      <p class="pointer-events-none pb-3 text-center font-mono text-[10px] tracking-wide uppercase">
        <span class="border-border bg-surface text-fg border-2 px-2 py-1">
          ←/→ switch pattern · Esc close
        </span>
      </p>
    </div>
  {/if}

  <KeyboardTest disabled={pattern !== null} />

  <div class="grid gap-4 lg:grid-cols-2">
    <section class="gop-card lg:col-span-2">
      <div class="flex items-center gap-2">
        <Monitor size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Screen test</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs">
        Open a full-screen pattern to check dead or stuck pixels, backlight bleed, uniformity, color
        banding, and geometry. Use ←/→ to switch patterns and Esc or click the background to exit.
      </p>
      <div class="mt-3 grid grid-cols-3 gap-2 sm:grid-cols-5">
        {#each screenPatterns as item (item.id)}
          <button
            type="button"
            class="border-border bg-surface hover:bg-surface-muted shadow-brutal-sm flex flex-col overflow-hidden border-2 text-left transition-all active:translate-x-[2px] active:translate-y-[2px] active:shadow-none"
            onclick={() => (pattern = item.id)}
          >
            <span
              class="border-border block h-10 w-full border-b-2"
              style={item.swatch}
              aria-hidden="true"
            ></span>
            <span class="px-2 py-1.5">
              <span class="text-fg block font-mono text-[10px] font-semibold uppercase">
                {item.label}
              </span>
              <span class="text-fg-muted block truncate text-[10px]">{item.hint}</span>
            </span>
          </button>
        {/each}
      </div>
      {#if snapshot}
        <div class="text-fg-muted mt-3 space-y-1 text-xs">
          {#if snapshot.displays.length}
            {#each snapshot.displays as display (display.connector)}
              <p class="font-mono text-[11px]">
                {display.connector} · {display.connected ? 'connected' : 'disconnected'}
                {#if display.enabled !== null}
                  · {display.enabled ? 'enabled' : 'disabled'}
                {/if}
                {#if display.modes.length}
                  · {display.modes.length} mode(s)
                {/if}
              </p>
            {/each}
          {:else}
            <p>Connected displays: Unavailable</p>
          {/if}
        </div>
      {/if}
    </section>

    <section class="gop-card">
      <div class="flex items-center gap-2">
        <Volume2 size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Audio tone</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs">
        Plays a sine wave at low volume through the default output device.
      </p>
      <div class="mt-3 flex flex-wrap items-end gap-3">
        <label class="block">
          <span class="gop-label">Frequency (Hz)</span>
          <input
            class="gop-input mt-1.5 w-28"
            type="number"
            min="20"
            max="8000"
            bind:value={toneHz}
          />
        </label>
        <label class="block">
          <span class="gop-label">Volume ({Math.round(toneVolume * 100)}%)</span>
          <input
            class="mt-2 w-28 accent-[var(--gop-accent)]"
            type="range"
            min="0.01"
            max="0.6"
            step="0.01"
            bind:value={toneVolume}
            oninput={() => {
              if (tonePlaying) startTone();
            }}
          />
        </label>
        <div>
          <span class="gop-label block">Channel</span>
          <div class="mt-1 flex gap-1">
            {#each [['both', 'Both'], ['left', 'Left'], ['right', 'Right']] as const as entry (entry[0])}
              <button
                type="button"
                class="gop-btn px-2 py-1 text-[11px] {toneChannel === entry[0]
                  ? 'gop-btn-primary'
                  : ''}"
                onclick={() => {
                  toneChannel = entry[0];
                  applyChannel();
                }}
              >
                {entry[1]}
              </button>
            {/each}
          </div>
        </div>
        {#if tonePlaying}
          <button type="button" class="gop-btn text-xs" onclick={stopTone}>
            <Square size={13} /> Stop tone
          </button>
        {:else}
          <button type="button" class="gop-btn-primary text-xs" onclick={startTone}>
            <Play size={13} /> Play tone
          </button>
        {/if}
      </div>
      <div class="mt-2 flex flex-wrap gap-1.5">
        {#each [440, 1000, 4000] as preset (preset)}
          <button
            type="button"
            class="gop-btn px-2 py-0.5 text-[11px]"
            onclick={() => {
              toneHz = preset;
              if (tonePlaying) startTone();
            }}
          >
            {preset} Hz
          </button>
        {/each}
        <span class="text-fg-muted self-center text-[11px]">
          Try Left/Right to verify both speakers.
        </span>
      </div>
      {#if toneError}<p class="text-danger mt-2 text-sm">{toneError}</p>{/if}
      {#if snapshot}
        <p class="text-fg-muted mt-2 text-xs">
          Output devices: {snapshot.audio.length ? snapshot.audio.join(', ') : 'Unavailable'}
        </p>
      {/if}
    </section>

    <section class="gop-card">
      <div class="flex items-center gap-2">
        <Mic size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Microphone</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs">
        Requests microphone permission and shows an input level meter. Nothing is recorded.
      </p>
      <div class="mt-3 flex flex-wrap items-center gap-3">
        {#if micActive}
          <button type="button" class="gop-btn text-xs" onclick={stopMic}>
            <Square size={13} /> Stop microphone
          </button>
          <div class="bg-border h-2 w-40 overflow-hidden rounded-full">
            <div
              class="bg-accent h-full rounded-full transition-[width] duration-75"
              style={`width: ${micLevel}%`}
            ></div>
          </div>
          <span class="text-fg-muted font-mono text-xs">{micLevel}%</span>
        {:else}
          <button type="button" class="gop-btn-primary text-xs" onclick={() => void startMic()}>
            <Play size={13} /> Start microphone
          </button>
        {/if}
      </div>
      {#if micActive}
        <div class="mt-3 flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="gop-btn text-xs"
            onclick={startMicRecording}
            disabled={micRecording || typeof MediaRecorder === 'undefined'}
          >
            <Mic size={13} />
            {micRecording ? 'Merekam…' : 'Rekam 3 detik'}
          </button>
          {#if micRecordedUrl}
            <audio controls src={micRecordedUrl} class="h-8 max-w-full"></audio>
            <button type="button" class="gop-btn text-xs" onclick={clearRecording}> Hapus </button>
          {/if}
        </div>
        {#if micRecordNote}
          <p class="text-fg-muted mt-1 text-xs">{micRecordNote}</p>
        {/if}
      {/if}
      {#if micError}<p class="text-danger mt-2 text-sm">{micError}</p>{/if}
    </section>

    <section class="gop-card">
      <div class="flex items-center gap-2">
        <Camera size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Webcam</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs">
        Requests camera permission and shows a local preview. Nothing is captured or uploaded.
      </p>
      <div class="mt-3 flex flex-wrap gap-2">
        {#if camActive}
          <button type="button" class="gop-btn text-xs" onclick={stopCam}>
            <Square size={13} /> Stop camera
          </button>
          <button type="button" class="gop-btn text-xs" onclick={captureCamFrame}>
            Capture snapshot
          </button>
          <button type="button" class="gop-btn text-xs" onclick={clearCamSnapshot}>
            Clear snapshot
          </button>
        {:else}
          <button type="button" class="gop-btn-primary text-xs" onclick={() => void startCam()}>
            <Play size={13} /> Start camera
          </button>
        {/if}
      </div>
      {#if camError}<p class="text-danger mt-2 text-sm">{camError}</p>{/if}
      {#if camInfo}<p class="text-fg-muted mt-2 text-xs">Stream: {camInfo}</p>{/if}
      <video
        bind:this={videoEl}
        class="mt-3 w-full rounded-lg {camActive ? '' : 'hidden'}"
        muted
        playsinline
      ></video>
      <canvas bind:this={canvasEl} class="hidden"></canvas>
      {#if camSnapshotUrl}
        <img
          src={camSnapshotUrl}
          alt="Local camera snapshot preview"
          class="mt-3 w-full rounded-lg"
        />
        <p class="text-fg-muted mt-1 text-xs">Local snapshot only — not saved or uploaded.</p>
      {/if}
      {#if snapshot}
        <p class="text-fg-muted mt-2 text-xs">
          Cameras detected: {snapshot.cameras.length ? snapshot.cameras.join(', ') : 'Unavailable'}
        </p>
      {/if}
    </section>

    <section class="gop-card">
      <div class="flex items-center gap-2">
        <Monitor size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Mouse &amp; touchpad</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs">
        Click, right-click, middle-click, and scroll inside the pad to verify pointing input.
      </p>
      <div
        role="application"
        aria-label="Mouse and touchpad test pad"
        class="border-border bg-surface-muted/50 mt-3 flex h-28 cursor-crosshair items-center justify-center rounded-lg border-2 border-dashed p-3 text-center text-xs select-none"
        onpointerdown={mouseDown}
        onwheel={mouseWheel}
        oncontextmenu={(event) => event.preventDefault()}
      >
        <span class="text-fg-muted">{mouseLast}</span>
      </div>
      <div class="text-fg-muted mt-2 flex flex-wrap gap-x-4 gap-y-1 font-mono text-[11px]">
        <span>Left {mouseLeft}</span>
        <span>Right {mouseRight}</span>
        <span>Middle {mouseMiddle}</span>
        <span>Scroll {mouseScroll}</span>
        <button type="button" class="gop-btn px-2 py-0.5 text-[11px]" onclick={resetMouseTest}>
          Reset
        </button>
      </div>
    </section>

    {#if snapshot?.battery.present}
      <section class="gop-card">
        <h3 class="gop-section-title">Battery</h3>
        <div class="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-xs">
          <span class="text-fg font-semibold">
            {snapshot.battery.health_percent !== null
              ? `${snapshot.battery.health_percent.toFixed(1)}% health`
              : 'Health unavailable'}
          </span>
          {#if snapshot.battery.cycle_count !== null}
            <span class="text-fg-muted">{snapshot.battery.cycle_count} cycles</span>
          {/if}
          {#if snapshot.battery.power_now_w !== null}
            <span class="text-fg-muted">{snapshot.battery.power_now_w.toFixed(2)} W</span>
          {/if}
          {#if snapshot.battery.state}
            <span class="text-fg-muted">{snapshot.battery.state}</span>
          {/if}
          {#if snapshot.battery.capacity_percent !== null}
            <span class="text-fg-muted">
              {snapshot.battery.capacity_percent.toFixed(0)}% charge
            </span>
          {/if}
        </div>
        <p class="text-fg-muted mt-2 text-xs">
          Detailed battery &amp; charging telemetry is on the Laptop Checkup page.
        </p>
      </section>
    {/if}

    <section class="gop-card">
      <div class="flex items-center gap-2">
        <Thermometer size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Thermal &amp; fan monitor</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs leading-relaxed">
        Sampling cepat tiap 1 detik: suhu CPU, usage, clock, dan fan. Untuk melihat throttling,
        jalankan beban kerja nyata saat monitor aktif. Data tetap lokal.
      </p>
      <div class="mt-3 flex flex-wrap items-center gap-2">
        {#each [30, 60] as seconds (seconds)}
          <button
            type="button"
            class="gop-btn px-2 py-1 text-[11px] {thermalDuration === seconds
              ? 'gop-btn-primary'
              : ''}"
            onclick={() => (thermalDuration = seconds)}
            disabled={thermalRunning}
          >
            {seconds}s
          </button>
        {/each}
        {#if thermalRunning}
          <button type="button" class="gop-btn text-xs" onclick={stopThermal}>
            <Square size={13} /> Stop ({thermalRemaining}s)
          </button>
        {:else}
          <button type="button" class="gop-btn-primary text-xs" onclick={startThermal}>
            <Play size={13} /> Mulai monitor
          </button>
        {/if}
      </div>
      {#if quick}
        <div class="mt-3 grid grid-cols-2 gap-2 text-xs sm:grid-cols-4">
          <div class="gop-card-tight">
            <p class="gop-label">Suhu CPU</p>
            <p class="text-fg mt-1 text-base font-semibold">
              {quick.cpu_temperature_c !== null ? `${quick.cpu_temperature_c.toFixed(1)} °C` : '—'}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Usage</p>
            <p class="text-fg mt-1 text-base font-semibold">
              {quick.cpu_usage_percent.toFixed(0)}%
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Clock</p>
            <p class="text-fg mt-1 text-base font-semibold">
              {quick.cpu_current_mhz !== null
                ? `${(quick.cpu_current_mhz / 1000).toFixed(2)} GHz`
                : '—'}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Fan</p>
            <p class="text-fg mt-1 text-xs font-medium">
              {quick.fans.length
                ? quick.fans.map((fan) => `${fan.label} ${fan.rpm} RPM`).join(' · ')
                : 'Tidak diekspos'}
            </p>
          </div>
        </div>
      {/if}
      {#if thermalError}<p class="text-danger mt-2 text-sm">{thermalError}</p>{/if}
      {#if thermalStats}
        <div class="border-border bg-surface-muted/40 mt-3 rounded-lg border p-3 text-xs">
          <p class="text-fg font-medium">
            {thermalStats.count} sampel · min {thermalStats.min.toFixed(1)} °C · avg {thermalStats.avg.toFixed(
              1,
            )} °C · max {thermalStats.max.toFixed(1)} °C · peak load {thermalStats.peakUsage.toFixed(
              0,
            )}%
          </p>
          {#if thermalStats.throttling}
            <p class="text-danger mt-1">
              Indikasi thermal throttling: clock {((thermalStats.ratio ?? 0) * 100).toFixed(0)}%
              dari max saat load tinggi.
            </p>
          {:else}
            <p class="text-fg-muted mt-1">Tidak ada indikasi throttling jelas pada sampel ini.</p>
          {/if}
        </div>
      {/if}
    </section>

    <section class="gop-card">
      <div class="flex items-center gap-2">
        <BatteryCharging size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Battery drain test</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs leading-relaxed">
        Sampling baterai tiap 2 detik. Cabut charger untuk hasil drain; sampel pendek hanya indikasi
        awal, bukan pengganti uji pemakaian berjam-jam.
      </p>
      <div class="mt-3 flex flex-wrap items-center gap-2">
        {#each [30, 60, 120] as seconds (seconds)}
          <button
            type="button"
            class="gop-btn px-2 py-1 text-[11px] {drainDuration === seconds
              ? 'gop-btn-primary'
              : ''}"
            onclick={() => (drainDuration = seconds)}
            disabled={drainRunning}
          >
            {seconds}s
          </button>
        {/each}
        {#if drainRunning}
          <button type="button" class="gop-btn text-xs" onclick={stopDrain}>
            <Square size={13} /> Stop ({drainRemaining}s)
          </button>
        {:else}
          <button type="button" class="gop-btn-primary text-xs" onclick={startDrain}>
            <Play size={13} /> Mulai drain test
          </button>
        {/if}
      </div>
      {#if quick?.battery.present}
        <div class="text-fg-muted mt-3 flex flex-wrap gap-x-4 gap-y-1 text-xs">
          <span class="text-fg font-semibold">
            {quick.battery.capacity_percent !== null
              ? `${quick.battery.capacity_percent.toFixed(0)}%`
              : 'Capacity —'}
          </span>
          {#if quick.battery.power_w !== null}
            <span>{quick.battery.power_w.toFixed(2)} W</span>
          {/if}
          {#if quick.battery.state}<span>{quick.battery.state}</span>{/if}
          {#if quick.battery.voltage_v !== null}
            <span>{quick.battery.voltage_v.toFixed(2)} V</span>
          {/if}
        </div>
      {/if}
      {#if drainError}<p class="text-danger mt-2 text-sm">{drainError}</p>{/if}
      {#if drainStats}
        <div class="border-border bg-surface-muted/40 mt-3 rounded-lg border p-3 text-xs">
          <p class="text-fg font-medium">
            {drainStats.firstCapacity.toFixed(0)}% → {drainStats.lastCapacity.toFixed(0)}% dalam
            {drainStats.elapsedSec}s · avg power
            {drainStats.avgPower !== null ? `${drainStats.avgPower.toFixed(2)} W` : '—'}
          </p>
          {#if drainVerdict}<p class="text-fg-muted mt-1">{drainVerdict}</p>{/if}
        </div>
      {/if}
    </section>

    <section class="gop-card lg:col-span-2">
      <div class="flex items-center gap-2">
        <Wifi size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Ping stability</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs leading-relaxed">
        kirim 8 paket ICMP untuk cek latency, jitter, dan packet loss Wi-Fi/jaringan. Hasil
        bergantung pada akses jaringan dan host tujuan.
      </p>
      <div class="mt-3 flex flex-wrap items-center gap-2">
        <input
          class="gop-input w-56"
          bind:value={pingTarget}
          placeholder="1.1.1.1 atau hostname"
          aria-label="Ping target"
        />
        <button
          type="button"
          class="gop-btn-primary text-xs"
          onclick={() => void runPing()}
          disabled={pingRunning || !isTauriRuntime()}
        >
          <Play size={13} />
          {pingRunning ? 'Mengukur…' : 'Test ping (8x)'}
        </button>
      </div>
      {#if pingError}<p class="text-danger mt-2 text-sm">{pingError}</p>{/if}
      {#if pingSummary}
        <div class="mt-3 grid grid-cols-2 gap-2 text-xs sm:grid-cols-5">
          <div class="gop-card-tight">
            <p class="gop-label">Average</p>
            <p class="text-fg mt-1 text-base font-semibold">{pingSummary.avg.toFixed(1)} ms</p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Min / Max</p>
            <p class="text-fg mt-1 text-sm font-semibold">
              {pingSummary.min.toFixed(1)} / {pingSummary.max.toFixed(1)} ms
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Jitter</p>
            <p class="text-fg mt-1 text-base font-semibold">{pingSummary.jitter.toFixed(1)} ms</p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Loss</p>
            <p class="text-fg mt-1 text-base font-semibold">
              {pingSummary.loss}/{pingSummary.sent}
            </p>
          </div>
          <div class="gop-card-tight">
            <p class="gop-label">Received</p>
            <p class="text-fg mt-1 text-base font-semibold">{pingSummary.received}</p>
          </div>
        </div>
      {/if}
      {#if pingOutput}
        <details class="mt-2">
          <summary class="text-fg-muted cursor-pointer text-xs">Raw output</summary>
          <pre
            class="text-fg-muted mt-2 overflow-x-auto font-mono text-[11px] whitespace-pre-wrap">{pingOutput}</pre>
        </details>
      {/if}
    </section>

    <section class="gop-card lg:col-span-2">
      <div class="flex flex-wrap items-start justify-between gap-2">
        <div>
          <div class="flex items-center gap-2">
            <ClipboardCheck size={16} class="text-fg-muted" />
            <h3 class="gop-section-title">Guided port &amp; connectivity check</h3>
          </div>
          <p class="text-fg-muted mt-1 text-xs leading-relaxed">
            Centang setelah mencoba perangkat nyata di tiap port. Progres tersimpan lokal di
            perangkat ini.
          </p>
        </div>
        <span class="text-fg-muted font-mono text-xs">{portCount}/{portChecks.length} selesai</span>
      </div>
      <div class="mt-3 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
        {#each portChecks as check (check.id)}
          <button
            type="button"
            class="flex items-start gap-2 rounded-lg border-2 p-3 text-left transition-colors {portDone[
              check.id
            ]
              ? 'border-accent bg-accent/10'
              : 'border-border bg-surface-muted/40 hover:bg-surface-muted'}"
            onclick={() => togglePort(check.id)}
            aria-pressed={!!portDone[check.id]}
          >
            <span
              class="mt-0.5 flex size-4 shrink-0 items-center justify-center rounded border-2 border-current"
            >
              {#if portDone[check.id]}<Check size={11} />{/if}
            </span>
            <span>
              <span class="text-fg block text-sm font-medium">{check.label}</span>
              <span class="text-fg-muted mt-0.5 block text-[11px] leading-relaxed">
                {check.hint}
              </span>
            </span>
          </button>
        {/each}
      </div>
      <button type="button" class="gop-btn mt-3 text-xs" onclick={resetPorts}>
        Reset checklist
      </button>
    </section>

    {#if snapshot}
      <section class="gop-card lg:col-span-2">
        <h3 class="gop-section-title">USB devices</h3>
        {#if snapshot.usb.length}
          <table class="gop-table mt-3">
            <thead><tr><th>Device</th><th>Manufacturer</th><th>IDs</th><th>Speed</th></tr></thead>
            <tbody>
              {#each snapshot.usb as device (device.id)}
                <tr>
                  <td>{device.name ?? 'Unnamed USB device'}</td>
                  <td>{device.manufacturer ?? 'Unavailable'}</td>
                  <td class="font-mono text-xs">{device.vendor_id}:{device.product_id}</td>
                  <td>
                    {device.speed_mbps !== null ? `${device.speed_mbps} Mbps` : 'Unavailable'}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <p class="text-fg-muted mt-2 text-sm">No USB devices exposed by sysfs.</p>
        {/if}
      </section>

      <section class="gop-card">
        <h3 class="gop-section-title">Bluetooth</h3>
        {#if snapshot.bluetooth.length}
          <ul class="text-fg-muted mt-2 space-y-1 text-sm">
            {#each snapshot.bluetooth as controller (controller)}<li>• {controller}</li>{/each}
          </ul>
        {:else}
          <p class="text-fg-muted mt-2 text-sm">No Bluetooth controllers exposed by the OS.</p>
        {/if}
      </section>
    {/if}
  </div>
</div>
