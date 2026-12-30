<script lang="ts">
  import { statusLabel } from '../format';
  import type { ComponentStatus } from '../types';

  interface Props {
    status: ComponentStatus | string;
    label?: string;
  }

  let { status, label }: Props = $props();

  let tone = $derived(
    status === 'ok'
      ? 'bg-accent-soft text-accent'
      : status === 'attention'
        ? 'bg-warn/10 text-warn'
        : status === 'permission_required'
          ? 'bg-info/10 text-info'
          : status === 'error'
            ? 'bg-danger/10 text-danger'
            : 'border-border bg-surface-muted text-fg-muted border',
  );
</script>

<span class="inline-flex items-center rounded-full px-2.5 py-1 text-[11px] font-semibold {tone}">
  {label ?? statusLabel(status)}
</span>
