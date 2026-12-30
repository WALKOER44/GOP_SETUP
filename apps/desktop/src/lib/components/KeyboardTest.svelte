<script lang="ts">
  interface Props {
    /** Pause capture while another full-screen test overlay is open. */
    disabled?: boolean;
  }

  let { disabled = false }: Props = $props();

  interface KeyDef {
    code: string;
    label: string;
    /** Relative flex-grow width; defaults to 1. */
    width?: number;
  }

  const rows: KeyDef[][] = [
    [
      { code: 'Escape', label: 'Esc' },
      { code: 'F1', label: 'F1' },
      { code: 'F2', label: 'F2' },
      { code: 'F3', label: 'F3' },
      { code: 'F4', label: 'F4' },
      { code: 'F5', label: 'F5' },
      { code: 'F6', label: 'F6' },
      { code: 'F7', label: 'F7' },
      { code: 'F8', label: 'F8' },
      { code: 'F9', label: 'F9' },
      { code: 'F10', label: 'F10' },
      { code: 'F11', label: 'F11' },
      { code: 'F12', label: 'F12' },
    ],
    [
      { code: 'Backquote', label: '`' },
      { code: 'Digit1', label: '1' },
      { code: 'Digit2', label: '2' },
      { code: 'Digit3', label: '3' },
      { code: 'Digit4', label: '4' },
      { code: 'Digit5', label: '5' },
      { code: 'Digit6', label: '6' },
      { code: 'Digit7', label: '7' },
      { code: 'Digit8', label: '8' },
      { code: 'Digit9', label: '9' },
      { code: 'Digit0', label: '0' },
      { code: 'Minus', label: '-' },
      { code: 'Equal', label: '=' },
      { code: 'Backspace', label: 'Backspace', width: 2 },
    ],
    [
      { code: 'Tab', label: 'Tab', width: 1.5 },
      { code: 'KeyQ', label: 'Q' },
      { code: 'KeyW', label: 'W' },
      { code: 'KeyE', label: 'E' },
      { code: 'KeyR', label: 'R' },
      { code: 'KeyT', label: 'T' },
      { code: 'KeyY', label: 'Y' },
      { code: 'KeyU', label: 'U' },
      { code: 'KeyI', label: 'I' },
      { code: 'KeyO', label: 'O' },
      { code: 'KeyP', label: 'P' },
      { code: 'BracketLeft', label: '[' },
      { code: 'BracketRight', label: ']' },
      { code: 'Backslash', label: '\\', width: 1.5 },
    ],
    [
      { code: 'CapsLock', label: 'Caps', width: 1.75 },
      { code: 'KeyA', label: 'A' },
      { code: 'KeyS', label: 'S' },
      { code: 'KeyD', label: 'D' },
      { code: 'KeyF', label: 'F' },
      { code: 'KeyG', label: 'G' },
      { code: 'KeyH', label: 'H' },
      { code: 'KeyJ', label: 'J' },
      { code: 'KeyK', label: 'K' },
      { code: 'KeyL', label: 'L' },
      { code: 'Semicolon', label: ';' },
      { code: 'Quote', label: "'" },
      { code: 'Enter', label: 'Enter', width: 2.25 },
    ],
    [
      { code: 'ShiftLeft', label: 'Shift', width: 2.25 },
      { code: 'KeyZ', label: 'Z' },
      { code: 'KeyX', label: 'X' },
      { code: 'KeyC', label: 'C' },
      { code: 'KeyV', label: 'V' },
      { code: 'KeyB', label: 'B' },
      { code: 'KeyN', label: 'N' },
      { code: 'KeyM', label: 'M' },
      { code: 'Comma', label: ',' },
      { code: 'Period', label: '.' },
      { code: 'Slash', label: '/' },
      { code: 'ShiftRight', label: 'Shift', width: 2.75 },
    ],
    [
      { code: 'ControlLeft', label: 'Ctrl', width: 1.25 },
      { code: 'MetaLeft', label: 'Win', width: 1.25 },
      { code: 'AltLeft', label: 'Alt', width: 1.25 },
      { code: 'Space', label: 'Space', width: 6.25 },
      { code: 'AltRight', label: 'Alt', width: 1.25 },
      { code: 'MetaRight', label: 'Win', width: 1.25 },
      { code: 'ContextMenu', label: 'Menu', width: 1.25 },
      { code: 'ControlRight', label: 'Ctrl', width: 1.25 },
    ],
  ];

  const arrowKeys: KeyDef[] = [
    { code: 'ArrowLeft', label: '←' },
    { code: 'ArrowDown', label: '↓' },
    { code: 'ArrowRight', label: '→' },
    { code: 'ArrowUp', label: '↑' },
  ];

  const allKeys = [...rows.flat(), ...arrowKeys];
  const knownCodes = new Set(allKeys.map((key) => key.code));

  let seen = $state<Record<string, boolean>>({});
  let pressed = $state<Record<string, boolean>>({});
  let lastKey = $state<{ key: string; code: string } | null>(null);
  let seenCount = $derived(Object.keys(seen).length);

  function isInteractiveTarget(target: EventTarget | null): boolean {
    return (
      target instanceof HTMLElement && target.closest('button, input, textarea, select, a') !== null
    );
  }

  function handleKeyDown(event: KeyboardEvent): void {
    if (disabled) return;
    const code = event.code;
    if (!knownCodes.has(code)) return;

    if (
      code === 'Tab' ||
      (!isInteractiveTarget(event.target) &&
        (code === 'Space' ||
          code === 'ArrowUp' ||
          code === 'ArrowDown' ||
          code === 'ArrowLeft' ||
          code === 'ArrowRight'))
    ) {
      event.preventDefault();
    }

    const keyLabel = event.key === ' ' ? 'Space' : event.key;
    lastKey = { key: keyLabel, code };
    if (event.repeat) return;
    if (!seen[code]) seen = { ...seen, [code]: true };
    pressed = { ...pressed, [code]: true };
  }

  function handleKeyUp(event: KeyboardEvent): void {
    if (disabled) return;
    const code = event.code;
    if (!pressed[code]) return;
    const next = { ...pressed };
    delete next[code];
    pressed = next;
  }

  function clearPressed(): void {
    pressed = {};
  }

  function reset(): void {
    seen = {};
    pressed = {};
    lastKey = null;
  }

  function keyClass(code: string): string {
    if (pressed[code]) return 'border-accent bg-accent text-[var(--gop-accent-contrast)]';
    if (seen[code]) return 'border-border bg-accent-soft text-fg';
    return 'border-border bg-surface text-fg-muted';
  }
</script>

<svelte:window onkeydown={handleKeyDown} onkeyup={handleKeyUp} onblur={clearPressed} />

<section class="gop-card">
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h3 class="gop-section-title">Keyboard</h3>
      <p class="text-fg-muted mt-1 text-xs">
        Press keys on the physical keyboard — the virtual key lights up when the OS delivers the
        event. Tested keys stay tinted.
      </p>
    </div>
    <button type="button" class="gop-btn text-xs" onclick={reset}>Reset</button>
  </div>

  <div class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 text-xs">
    <span class="text-fg-muted">
      Tested <span class="text-fg font-mono font-semibold">{seenCount}</span> /
      <span class="text-fg font-mono font-semibold">{allKeys.length}</span> keys
    </span>
    {#if lastKey}
      <span class="text-fg-muted">
        Last key:
        <kbd
          class="border-border bg-surface-muted text-fg ml-1 inline-flex min-w-6 items-center justify-center border-2 px-1.5 py-0.5 font-mono text-[11px] font-semibold"
        >
          {lastKey.key === ' ' ? 'Space' : lastKey.key}
        </kbd>
        <span class="ml-1.5 font-mono text-[10px]">{lastKey.code}</span>
      </span>
    {:else}
      <span class="text-fg-muted">Last key: none yet</span>
    {/if}
  </div>

  <div class="mt-2 flex flex-wrap items-center gap-3 font-mono text-[10px] tracking-wide uppercase">
    <span class="text-fg-muted inline-flex items-center gap-1.5">
      <span class="border-border bg-surface size-2.5 border-2" aria-hidden="true"></span>
      Untested
    </span>
    <span class="text-fg-muted inline-flex items-center gap-1.5">
      <span class="border-border bg-accent-soft size-2.5 border-2" aria-hidden="true"></span>
      Tested
    </span>
    <span class="text-fg-muted inline-flex items-center gap-1.5">
      <span class="border-accent bg-accent size-2.5 border-2" aria-hidden="true"></span>
      Pressed
    </span>
  </div>

  <div class="gop-scroll mt-3 overflow-x-auto pb-2">
    <div
      class="border-border bg-surface-muted min-w-[720px] space-y-1.5 border-2 p-2"
      role="group"
      aria-label="Virtual keyboard layout"
    >
      {#each rows as row, rowIndex (rowIndex)}
        <div class="flex gap-1.5">
          {#each row as key (key.code)}
            <kbd
              class="border-2 px-1 py-0.5 text-center font-mono text-[10px] leading-none font-semibold transition-none sm:text-[11px] {keyClass(
                key.code,
              )}"
              style={`flex: ${key.width ?? 1} 1 0%; height: ${rowIndex === 0 ? '1.75rem' : '2.25rem'}; display: flex; align-items: center; justify-content: center;`}
            >
              {key.label}
            </kbd>
          {/each}
        </div>
      {/each}
      <div class="flex gap-1.5">
        <div class="flex-1"></div>
        <div class="flex gap-1.5">
          {#each arrowKeys as key (key.code)}
            <kbd
              class="border-2 px-1 py-0.5 text-center font-mono text-[11px] leading-none font-semibold {keyClass(
                key.code,
              )}"
              style="width: 2.25rem; height: 2.25rem; display: flex; align-items: center; justify-content: center;"
            >
              {key.label}
            </kbd>
          {/each}
        </div>
      </div>
    </div>
  </div>
</section>
