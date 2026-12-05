<script lang="ts" module>
  let seq = 0
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/i18n.svelte'
  import Icon from './Icon.svelte'

  let {
    title = '',
    width = '640px',
    onclose,
    children,
    footer,
  }: {
    title?: string
    width?: string
    onclose: () => void
    children: Snippet
    footer?: Snippet
  } = $props()

  const titleId = `mdl-title-${++seq}`
  let dlgEl: HTMLDialogElement | undefined = $state()

  $effect(() => {
    const el = dlgEl
    if (!el) return
    el.setAttribute('closedby', 'any')
    if (!el.open) el.showModal()
    return () => {
      if (el.open) el.close()
    }
  })

  function onCancel(e: Event) {
    e.preventDefault()
    onclose()
  }

  function onBackdropClick(e: MouseEvent) {
    const el = dlgEl
    if (!el || e.target !== el) return
    if (e.clientX === 0 && e.clientY === 0) return
    const r = el.getBoundingClientRect()
    const outside = e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom
    if (outside) onclose()
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dlgEl}
  class="mdl"
  style="--mdl-w:{width}"
  aria-labelledby={title ? titleId : undefined}
  aria-label={title ? undefined : t('Диалог')}
  oncancel={onCancel}
  onclick={onBackdropClick}
>
  <div class="hd">
    <b id={titleId} class="ell">{title}</b>
    <button type="button" class="ghost sm" onclick={onclose} aria-label={t('Закрыть')}>
      <Icon name="x" size={16} />
    </button>
  </div>
  <div class="bd">{@render children()}</div>
  {#if footer}<div class="ft">{@render footer()}</div>{/if}
</dialog>

<style>
  dialog.mdl {
    margin: 6vh auto auto;
    width: min(var(--mdl-w, 640px), calc(100vw - 32px));
    max-width: calc(100vw - 32px);
    max-height: 88dvh;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--bg2);
    color: var(--fg);
    box-shadow: var(--shadow);
    overscroll-behavior: contain;
    overflow: hidden;
  }
  dialog.mdl[open] {
    display: flex;
    flex-direction: column;
  }
  dialog.mdl::backdrop {
    background: rgba(0, 0, 0, 0.55);
    overscroll-behavior: contain;
  }
  .hd {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .bd {
    padding: 16px;
    overflow: auto;
    overscroll-behavior: contain;
    flex: 1;
    min-height: 0;
  }
  .ft {
    padding: 12px 16px;
    border-top: 1px solid var(--line);
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    flex: none;
  }
  @media (max-width: 760px) {
    dialog.mdl {
      margin: auto 0 0;
      width: 100%;
      max-width: 100%;
      max-height: 92dvh;
      border-radius: 14px 14px 0 0;
      border-left: 0;
      border-right: 0;
      border-bottom: 0;
      padding-bottom: env(safe-area-inset-bottom);
    }
    .bd { padding: 12px; }
  }
</style>
