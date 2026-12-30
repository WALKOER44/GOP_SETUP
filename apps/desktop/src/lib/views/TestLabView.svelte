<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Camera, Keyboard, Mic, Monitor, Play, Square, Volume2 } from '@lucide/svelte';

  import { asMessage, fetchHardwareSnapshot, isTauriRuntime } from '../api';
  import { LIVE_INTERVALS, startPolling } from '../poll';
  import type { HardwareSnapshot } from '../types';

  let snapshot = $state<HardwareSnapshot | null>(null);
  let loadError = $state<string | null>(null);

  // Keyboard test
  let lastKey = $state<string | null>(null);
  let pressedCount = $state(0);
  let seenKeys = $state<string[]>([]);

  function onKeyDown(event: KeyboardEvent): void {
    const label = event.key === ' ' ? 'Space' : event.key;
    lastKey = label;
    if (!seenKeys.includes(label)) {
      seenKeys = [...seenKeys, label];
      pressedCount += 1;
    }
    if (event.key === 'Tab') event.preventDefault();
  }

  // Display test
  let pattern = $state<'white' | 'red' | 'green' | 'blue' | 'black' | 'grid' | null>(null);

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

<svelte:window onkeydown={onKeyDown} />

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

  {#if pattern}
    <div
      class="fixed inset-0 z-50 flex cursor-pointer items-center justify-center"
      role="button"
      tabindex="0"
      onclick={() => (pattern = null)}
      onkeydown={(event) => {
        if (event.key === 'Escape') pattern = null;
      }}
      style={pattern === 'grid'
        ? 'background-image: linear-gradient(#000 1px, transparent 1px), linear-gradient(90deg, #000 1px, transparent 1px); background-size: 40px 40px; background-color: #fff;'
        : pattern === 'white'
          ? 'background:#fff'
          : pattern === 'red'
            ? 'background:#ff0000'
            : pattern === 'green'
              ? 'background:#00ff00'
              : pattern === 'blue'
                ? 'background:#0000ff'
                : 'background:#000'}
    >
      <p class="rounded-lg bg-black/70 px-3 py-1.5 text-xs text-white">
        {pattern} pattern · click anywhere or press Esc to close
      </p>
    </div>
  {/if}

  <div class="grid gap-4 lg:grid-cols-2">
    <section class="gop-card">
      <div class="flex items-center gap-2">
        <Keyboard size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Keyboard</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs">Press keys to confirm input events reach the app.</p>
      <div class="mt-3 flex flex-wrap items-center gap-3">
        <span
          class="border-border bg-surface-muted rounded-lg border px-3 py-1.5 font-mono text-sm"
        >
          Last key: {lastKey ?? 'None yet'}
        </span>
        <span class="text-fg-muted text-xs">{pressedCount} distinct keys seen</span>
        <button
          type="button"
          class="gop-btn text-xs"
          onclick={() => {
            lastKey = null;
            seenKeys = [];
            pressedCount = 0;
          }}
        >
          Reset
        </button>
      </div>
      {#if seenKeys.length}
        <p class="text-fg-muted mt-2 font-mono text-[11px] break-words">{seenKeys.join(' · ')}</p>
      {/if}
    </section>

    <section class="gop-card">
      <div class="flex items-center gap-2">
        <Monitor size={16} class="text-fg-muted" />
        <h3 class="gop-section-title">Display patterns</h3>
      </div>
      <p class="text-fg-muted mt-1 text-xs">
        Full-screen solid colors and grid for checking dead pixels, uniformity, and geometry.
      </p>
      <div class="mt-3 flex flex-wrap gap-2">
        {#each ['white', 'red', 'green', 'blue', 'black', 'grid'] as const as color (color)}
          <button type="button" class="gop-btn text-xs" onclick={() => (pattern = color)}>
            {color}
          </button>
        {/each}
      </div>
      {#if snapshot}
        <p class="text-fg-muted mt-2 text-xs">
          Connected displays: {snapshot.displays.length
            ? snapshot.displays.map((d) => d.connector).join(', ')
            : 'Unavailable'}
        </p>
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
      <section class="gop-card">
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
