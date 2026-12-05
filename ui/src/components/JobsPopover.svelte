<script lang="ts">
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { bytes, speed } from '../lib/fmt'
  import Icon from './Icon.svelte'
  import Modal from './Modal.svelte'

  let { compact = false }: { compact?: boolean } = $props()

  let open = $state(false)
  let wrapEl: HTMLDivElement | undefined = $state()
  let isMobile = $state(false)

  const allJobs = $derived(
    Object.values(app.jobs).sort((a: any, b: any) => (b.created_at || 0) - (a.created_at || 0)) as any[],
  )
  const allDownloads = $derived(
    Object.values(app.downloads).sort((a: any, b: any) => (b.created_at || 0) - (a.created_at || 0)) as any[],
  )

  const runningJobs = $derived(allJobs.filter((j) => j.status === 'running'))
  const runningDownloads = $derived(allDownloads.filter((d) => d.status === 'running' || d.status === 'queued'))
  const failedRecent = $derived([
    ...allJobs.filter((j) => j.status === 'failed').slice(0, 3).map((j) => ({ type: 'job' as const, item: j })),
    ...allDownloads.filter((d) => d.status === 'failed').slice(0, 3).map((d) => ({ type: 'dl' as const, item: d })),
  ])
  const activeCount = $derived(runningJobs.length + runningDownloads.length)
  const hasFailures = $derived(failedRecent.length > 0)

  function jobHref(kind?: string): string {
    if (!kind) return '#/backends'
    if (kind.includes('bench') || kind.includes('perplexity') || kind.includes('quality')) return '#/bench'
    if (kind.includes('hf') || kind.includes('download')) return '#/hf'
    return '#/backends'
  }

  function toggle() {
    isMobile = typeof window !== 'undefined' && window.innerWidth <= 760
    open = !open
  }

  function close() {
    open = false
  }

  function onWinClick(e: MouseEvent) {
    if (!open || isMobile) return
    if (wrapEl && e.target instanceof Node && !wrapEl.contains(e.target)) {
      open = false
    }
  }

  function onWinKey(e: KeyboardEvent) {
    if (open && !isMobile && e.key === 'Escape') open = false
  }
</script>

<svelte:window onclick={onWinClick} onkeydown={onWinKey} />

<div class="jobs-wrap" bind:this={wrapEl}>
  <button
    type="button"
    class="ghost sm jobs-btn"
    class:active={activeCount > 0}
    class:compact
    aria-expanded={open}
    aria-label={t('Активные задачи')}
    title={t('Активные задачи')}
    onclick={toggle}
  >
    <span class="jico">
      <Icon name="jobs" size={15} />
      {#if activeCount > 0}<i class="jpulse"></i>{/if}
    </span>
    {#if !compact}
      <span class="jtxt">{t('Задачи')}</span>
    {/if}
    {#if activeCount > 0}
      <span class="badge info tabular">{activeCount}</span>
    {:else if hasFailures}
      <span class="badge bad tabular">{failedRecent.length}</span>
    {/if}
  </button>

  {#if open && !isMobile}
    <div class="jobs-pop" role="dialog" aria-label={t('Активные задачи')}>
      <div class="jhd">
        <b>{t('Активные задачи')}</b>
        <span class="sp"></span>
        {#if activeCount > 0}<span class="badge info tabular">{activeCount}</span>{/if}
        <button type="button" class="ghost sm" onclick={close} aria-label={t('Закрыть')}>
          <Icon name="x" size={14} />
        </button>
      </div>
      <div class="jbd">
        {@render body()}
      </div>
    </div>
  {/if}
</div>

{#if open && isMobile}
  <Modal title={t('Активные задачи')} width="520px" onclose={close}>
    {@render body()}
  </Modal>
{/if}

{#snippet body()}
  <div class="col" style="gap:10px">
    {#if runningJobs.length === 0 && runningDownloads.length === 0 && failedRecent.length === 0}
      <div class="empty-jobs small muted">{t('Нет активных задач и загрузок')}</div>
    {/if}

    {#if runningJobs.length > 0}
      <div class="jsec">
        <div class="tiny dim jlbl">{t('Фоновые задачи')}</div>
        {#each runningJobs as j (j.id)}
          <a class="jitem" href={jobHref(j.kind)} onclick={close}>
            <div class="row nw small">
              <b class="ell">{j.title || j.kind}</b>
              <span class="sp"></span>
              {#if j.progress != null}<span class="tiny muted tabular">{Math.round(j.progress * 100)}%</span>{/if}
            </div>
            {#if j.progress != null}
              <div class="bar thin"><div style="width:{j.progress * 100}%;background:var(--acc)"></div></div>
            {/if}
            {#if j.message}<div class="tiny muted ell">{j.message}</div>{/if}
          </a>
        {/each}
      </div>
    {/if}

    {#if runningDownloads.length > 0}
      <div class="jsec">
        <div class="tiny dim jlbl">{t('Загрузки')}</div>
        {#each runningDownloads as d (d.id)}
          <a class="jitem" href="#/hf" onclick={close}>
            <div class="row nw small">
              <b class="ell">{d.file}</b>
              <span class="sp"></span>
              <span class="tiny muted tabular">{d.total ? Math.round((d.done / d.total) * 100) : 0}%</span>
            </div>
            <div class="bar thin">
              <div style="width:{d.total ? (d.done / d.total) * 100 : 0}%;background:var(--info)"></div>
            </div>
            <div class="tiny muted tabular">
              {bytes(d.done)} / {bytes(d.total)}{#if d.speed_bps > 0} · {speed(d.speed_bps)}{/if}
            </div>
          </a>
        {/each}
      </div>
    {/if}

    {#if failedRecent.length > 0}
      <div class="jsec">
        <div class="tiny bad jlbl">{t('Недавние ошибки')}</div>
        {#each failedRecent as f (f.type + ':' + f.item.id)}
          <a class="jitem err" href={f.type === 'dl' ? '#/hf' : jobHref(f.item.kind)} onclick={close}>
            <div class="row nw small">
              <b class="ell">{f.type === 'dl' ? f.item.file : (f.item.title || f.item.kind)}</b>
              <span class="sp"></span>
              <span class="badge bad">{t('Ошибка')}</span>
            </div>
            {#if f.item.error || f.item.message}
              <div class="tiny bad ell">{f.item.error || f.item.message}</div>
            {/if}
          </a>
        {/each}
      </div>
    {/if}

    <div class="row tiny jlinks">
      <a href="#/hf" onclick={close}>{t('Загрузки')}</a>
      <span class="dim">·</span>
      <a href="#/backends" onclick={close}>{t('Движки')}</a>
      <span class="dim">·</span>
      <a href="#/bench" onclick={close}>{t('Бенчмарки')}</a>
    </div>
  </div>
{/snippet}

<style>
  .jobs-wrap { position: relative; display: inline-flex; }
  .jobs-btn { gap: 6px; padding: 4px 8px; }
  .jobs-btn.compact { padding: 3px 6px; }
  .jobs-btn.active { color: var(--fg); background: var(--info-bg); border-color: color-mix(in srgb, var(--info) 35%, transparent); }
  .jico { position: relative; display: inline-flex; align-items: center; }
  .jpulse {
    position: absolute;
    top: -2px;
    right: -3px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--info);
    animation: pulse 1.2s infinite;
  }
  .jobs-pop {
    position: fixed;
    left: 14px;
    bottom: 62px;
    width: 340px;
    max-width: calc(100vw - 28px);
    max-height: min(460px, calc(100dvh - 100px));
    background: var(--bg2);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    box-shadow: var(--shadow);
    z-index: 60;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .jhd {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px 12px;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }
  .jbd { padding: 10px 12px; overflow: auto; }
  .jsec { display: flex; flex-direction: column; gap: 6px; }
  .jlbl { text-transform: uppercase; letter-spacing: 0.04em; font-weight: 600; }
  .jitem {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 10px;
    border-radius: var(--r);
    background: var(--bg3);
    border: 1px solid var(--line);
    color: var(--fg);
    text-decoration: none;
  }
  .jitem:hover { border-color: var(--fg3); text-decoration: none; }
  .jitem.err { border-color: color-mix(in srgb, var(--bad) 45%, var(--line)); }
  .bar.thin { height: 5px; }
  .empty-jobs { text-align: center; padding: 14px 8px; }
  .jlinks { justify-content: center; padding-top: 4px; border-top: 1px solid var(--line); }
</style>
