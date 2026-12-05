<script lang="ts">
  import { t } from '../lib/i18n.svelte'

  let {
    fit,
    note = '',
    detail = '',
  }: {
    fit: 'good' | 'tight' | 'bad' | string
    note?: string
    detail?: string
  } = $props()

  const cls = $derived(fit === 'good' ? 'ok' : fit === 'tight' ? 'warn' : 'bad')
  const label = $derived(
    fit === 'good'
      ? t('Полностью в GPU')
      : fit === 'tight'
        ? t('Частичный offload')
        : t('Не влезет (OOM)'),
  )
</script>

<span class="badge {cls} vram-badge" title={note || label}>
  <span class="vdot"></span>
  <span>{label}</span>
  {#if detail}<span class="detail tabular">· {detail}</span>{/if}
</span>

<style>
  .vram-badge { gap: 5px; }
  .vdot { width: 6px; height: 6px; border-radius: 50%; background: currentColor; flex: none; }
  .detail { opacity: 0.85; font-weight: 400; }
</style>
