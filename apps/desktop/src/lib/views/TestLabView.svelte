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

  function stopAll(): void {
    stopTone();
    stopMic();
    stopCam();
    resetMouseTest();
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
