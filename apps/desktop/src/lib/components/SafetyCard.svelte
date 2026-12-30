<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte';

  interface Props {
    icon: LucideIcon;
    title: string;
    copy: string;
  }

  let { icon: Icon, title, copy }: Props = $props();
</script>

<div class="border-border bg-surface flex items-start gap-3 rounded-2xl border p-4">
  <span
    class="bg-accent-soft text-accent flex size-8 shrink-0 items-center justify-center rounded-lg"
  >
    <Icon size={15} />
  </span>
  <div class="min-w-0">
    <p class="text-fg text-sm font-medium">{title}</p>
    <p class="text-fg-muted mt-0.5 text-xs leading-relaxed">{copy}</p>
  </div>
</div>
