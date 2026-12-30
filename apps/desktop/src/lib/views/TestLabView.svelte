<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Camera, Mic, Monitor, Play, Square, Volume2 } from '@lucide/svelte';

  import { asMessage, fetchHardwareSnapshot, isTauriRuntime } from '../api';
  import KeyboardTest from '../components/KeyboardTest.svelte';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import type { HardwareSnapshot } from '../types';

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
  let toneError = $state<string | null>(null);

  function startTone(): void {
    try {
      audioCtx = audioCtx ?? new AudioContext();
      oscillator = audioCtx.createOscillator();
      const gain = audioCtx.createGain();
      gain.gain.value = 0.15;
      oscillator.frequency.value = Math.min(8000, Math.max(20, toneHz));
      oscillator.type = 'sine';
      oscillator.connect(gain).connect(audioCtx.destination);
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
    } catch {
      // Oscillator already stopped.
    }
    oscillator = null;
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

  async function startMic(): Promise<void> {
    try {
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

  function stopMic(): void {
    if (micRaf !== null) cancelAnimationFrame(micRaf);
    micRaf = null;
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
  let videoEl = $state<HTMLVideoElement | null>(null);

  async function startCam(): Promise<void> {
    try {
      camStream = await navigator.mediaDevices.getUserMedia({ video: true });
      camActive = true;
      camError = null;
      if (videoEl) {
        videoEl.srcObject = camStream;
        await videoEl.play().catch(() => undefined);
      }
    } catch (err) {
      camError = asMessage(err);
    }
  }

  function stopCam(): void {
    camStream?.getTracks().forEach((track) => track.stop());
    camStream = null;
    if (videoEl) videoEl.srcObject = null;
    camActive = false;
  }

  function stopAll(): void {
    stopTone();
    stopMic();
    stopCam();
    pattern = null;
  }

  onMount(() => {
    if (!isTauriRuntime()) {
      loadError = 'Launch the GOP desktop shell to read display and peripheral inventories.';
      return;
    }
    return startPolling(async () => {
      try {
        snapshot = await fetchHardwareSnapshot();
        loadError = null;
      } catch (err) {
        if (!snapshot) loadError = asMessage(err);
      }
    }, LIVE_INTERVALS.normal);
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
            class="gop-input mt-1.5 w-32"
            type="number"
            min="20"
            max="8000"
            bind:value={toneHz}
          />
        </label>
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
        {:else}
          <button type="button" class="gop-btn-primary text-xs" onclick={() => void startCam()}>
            <Play size={13} /> Start camera
          </button>
        {/if}
      </div>
      {#if camError}<p class="text-danger mt-2 text-sm">{camError}</p>{/if}
      <video
        bind:this={videoEl}
        class="mt-3 w-full rounded-lg {camActive ? '' : 'hidden'}"
        muted
        playsinline
      ></video>
      {#if snapshot}
        <p class="text-fg-muted mt-2 text-xs">
          Cameras detected: {snapshot.cameras.length ? snapshot.cameras.join(', ') : 'Unavailable'}
        </p>
      {/if}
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
