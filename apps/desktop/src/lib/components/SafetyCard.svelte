<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte';

  interface Props {
    icon: LucideIcon;
    title: string;
    copy: string;
  }

  let { icon: Icon, title, copy }: Props = $props();
</script>

<div class="gop-card-tight flex items-start gap-3">
  <span
    class="border-border bg-accent-soft text-accent flex size-8 shrink-0 items-center justify-center border-2"
  >
    <Icon size={15} />
  </span>
  <div class="min-w-0">
    <p class="text-fg text-sm font-medium">{title}</p>
    <p class="text-fg-muted mt-0.5 text-xs leading-relaxed">{copy}</p>
  </div>
</div>
