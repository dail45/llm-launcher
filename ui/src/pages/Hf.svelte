<script lang="ts">
  import { onMount } from 'svelte'
  import { api, q } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { bytes, num, speed, date } from '../lib/fmt'
  import { confirmDlg } from '../lib/dialog.svelte'
  import { renderMarkdown } from '../lib/markdown'
  import { hfView } from '../lib/viewState.svelte'
  import MemBar from '../components/MemBar.svelte'
  import Modal from '../components/Modal.svelte'
  import Icon from '../components/Icon.svelte'
  import MemSplitCell from '../components/MemSplitCell.svelte'
  import EmptyState from '../components/EmptyState.svelte'
  import { computeWeightSplit } from '../lib/memorySplit'

  let query = $state(localStorage.getItem('lll_hf_q') || '')
  let hits = $state<any[]>([])
  let searching = $state(false)
  let repo = $state<string | null>(null)
  let files = $state<any[]>([])
  let filesLoading = $state(false)
  let readme = $state('')
  let showReadme = $state(false)
  let est = $state<any>(null)
  let estFor = $state('')
  let estCtx = $state(8192)
  let estLoading = $state(false)
  let backends = $state<any[]>([])
  let estBackend = $state('')
  let clearingDone = $state(false)
  let isCompact = $state(false)

  const selectedEngine = $derived<'llama_cpp' | 'rusting_strata'>(
    backends.find((b) => b.id === estBackend)?.engine === 'rusting_strata' ? 'rusting_strata' : 'llama_cpp',
  )

  const dls = $derived(Object.values(app.downloads).sort((a: any, b: any) => b.created_at - a.created_at) as any[])
  const activeCount = $derived(dls.filter((d) => d.status === 'running' || d.status === 'queued' || d.status === 'paused').length)
  const doneCount = $derived(dls.filter((d) => d.status === 'done').length)
  const failedCount = $derived(dls.filter((d) => d.status === 'failed').length)
  const filteredDls = $derived(
    dls.filter((d) => {
      if (hfView.dlFilter === 'active') return d.status === 'running' || d.status === 'queued' || d.status === 'paused'
      if (hfView.dlFilter === 'done') return d.status === 'done'
      if (hfView.dlFilter === 'failed') return d.status === 'failed'
      return true
    }),
  )

  onMount(() => {
    const mq = window.matchMedia('(max-width: 1024px)')
    const syncMq = () => (isCompact = mq.matches)
    syncMq()
    mq.addEventListener('change', syncMq)

    api
      .get('/api/backends')
      .then((b) => {
        backends = b
        estBackend = backends.find((x) => x.is_default)?.id || backends[0]?.id || ''
      })
      .catch(() => {})
    if (query) search()

    return () => mq.removeEventListener('change', syncMq)
  })

  async function search(e?: Event) {
    e?.preventDefault()
    localStorage.setItem('lll_hf_q', query)
    searching = true
    try { hits = await api.get('/api/hf/search' + q({ q: query, sort: hfView.sort, limit: 50 })) } catch (er) { app.err(er) } finally { searching = false }
  }
  async function openRepo(id: string) {
    repo = id
    files = []
    readme = ''
    est = null
    filesLoading = true
    try { files = await api.get('/api/hf/files' + q({ repo: id, backend: estBackend })) } catch (e) { app.err(e) } finally { filesLoading = false }
  }
  async function loadReadme() {
    showReadme = true
    if (!readme) try { readme = (await api.get('/api/hf/readme' + q({ repo }))).readme } catch (e) { app.err(e) }
  }
  async function estimate(f: any) {
    estFor = f.name
    estLoading = true
    try { est = await api.post('/api/hf/estimate', { repo, parts: f.parts, n_ctx: estCtx, backend_id: estBackend || null }) } catch (e) { app.err(e); est = null } finally { estLoading = false }
  }
  async function dl(f: any, withMmproj = true) {
    const parts = [...f.parts]
    if (withMmproj) {
      const mm = files.find((x) => x.is_mmproj && !x.local_model_id)
      if (mm && !f.is_mmproj && (await confirmDlg(t('Скачать и mmproj?'), t('В репозитории есть проектор для зрения: {f}', { f: mm.name }), { ok: t('Да, вместе') }))) parts.push(...mm.parts)
    }
    try {
      const r = await api.post('/api/hf/download', { repo, parts })
      app.toast('success', t('Добавлено в загрузки'), r.length ? `${r.length} ${t('файл(ов)')}` : t('файлы уже скачаны'))
      hfView.tab = 'downloads'
    } catch (e) { app.err(e) }
  }

  async function pause(d: any) { try { await api.post(`/api/downloads/${d.id}/pause`) } catch (e) { app.err(e) } }
  async function resume(d: any) { try { await api.post(`/api/downloads/${d.id}/resume`) } catch (e) { app.err(e) } }
  async function remove(d: any) {
    const partial = d.status !== 'done'
    if (partial && !(await confirmDlg(t('Отменить загрузку?'), d.file + '\n' + t('Недокачанный файл будет удалён.'), { danger: true }))) return
    try { await api.del(`/api/downloads/${d.id}` + q({ delete_partial: partial })); delete app.downloads[d.id] } catch (e) { app.err(e) }
  }
  async function clearCompleted() {
    const done = dls.filter((d) => d.status === 'done')
    if (!done.length) return
    clearingDone = true
    try {
      for (const d of done) {
        await api.del(`/api/downloads/${d.id}` + q({ delete_partial: false }))
        delete app.downloads[d.id]
      }
      app.toast('success', t('Завершённые загрузки очищены'))
    } catch (e) { app.err(e) } finally { clearingDone = false }
  }
</script>

<div class="page-hd">
  <h1>Hugging Face</h1>
</div>

<div class="tabs">
  <button class:on={hfView.tab === 'search'} onclick={() => (hfView.tab = 'search')}>{t('Поиск')}</button>
  <button class:on={hfView.tab === 'downloads'} onclick={() => (hfView.tab = 'downloads')}>
    {t('Загрузки')}
    {#if dls.filter((d) => d.status === 'running').length}
      <span class="badge info tabular">{dls.filter((d) => d.status === 'running').length}</span>
    {/if}
  </button>
</div>

{#if hfView.tab === 'search'}
  {#if !repo}
    <form class="row" onsubmit={search} style="margin-bottom:12px">
      <input class="search-inp" placeholder={t('Например: qwen3 gguf, unsloth, bartowski…')} bind:value={query} style="max-width:520px" />
      <select bind:value={hfView.sort} onchange={() => search()} aria-label={t('Сортировка')}>
        <option value="downloads">{t('по скачиваниям')}</option>
        <option value="likes">{t('по лайкам')}</option>
        <option value="trendingScore">{t('в тренде')}</option>
        <option value="lastModified">{t('по обновлению')}</option>
        <option value="createdAt">{t('новые')}</option>
      </select>
      <button class="primary" disabled={searching}>
        {#if searching}<span class="spin"></span>{:else}<Icon name="search" size={14} />{/if}
        {t('Найти')}
      </button>
    </form>
    {#if !hits.length && !searching}
      <EmptyState
        icon="hf"
        title={t('Поиск GGUF на Hugging Face')}
        description={t('Ищите GGUF-репозитории. Для закрытых моделей укажите HF-токен в настройках.')}
      />
    {:else}
      <div class="card" style="padding:0">
        <div class="table-wrapper">
          <table>
            <tbody>
              {#each hits as h (h.id)}
                <tr class="click" onclick={() => openRepo(h.id)}>
                  <td>
                    <b>{h.id}</b>
                    {#if h.gated}<span class="badge warn" style="margin-left:6px">gated</span>{/if}
                    <div class="row tiny" style="margin-top:3px;gap:4px">
                      {#each h.tags.filter((x: string) => !x.includes(':') && x !== 'gguf').slice(0, 6) as tg}<span class="badge">{tg}</span>{/each}
                    </div>
                  </td>
                  <td class="small muted num"><span class="row nw" style="gap:4px"><Icon name="download" size={13} />{num(h.downloads)}</span></td>
                  <td class="small muted num">♥ {num(h.likes)}</td>
                  <td class="small dim num">{h.last_modified?.slice(0, 10)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </div>
    {/if}
  {:else}
    <div class="row" style="margin-bottom:12px">
      <button class="ghost" aria-label={t('Назад')} onclick={() => { repo = null; est = null }}><Icon name="chevron-left" size={16} /></button>
      <h2 style="margin:0;word-break:break-word">{repo}</h2>
      <a href="https://huggingface.co/{repo}" target="_blank" rel="noopener noreferrer" class="small row" style="gap:3px">{t('на сайте')} <Icon name="external" size={12} /></a>
      <span class="sp"></span>
      <button onclick={loadReadme}><Icon name="info" size={14} /> README</button>
    </div>
    <div class="row small" style="margin-bottom:10px">
      <span class="muted">{t('Оценка для')}:</span>
      <label class="row nw" style="gap:4px">
        <span>ctx</span>
        <input type="number" bind:value={estCtx} style="width:94px" step="1024" />
      </label>
      <select bind:value={estBackend} onchange={() => repo && openRepo(repo)} aria-label={t('Движок')}>
        {#each backends as b}<option value={b.id}>{b.name}</option>{/each}
      </select>
    </div>

    <div class="grid" class:split-rail={!!est && !isCompact}>
      <div class="card" style="padding:0;min-width:0">
        {#if filesLoading}<div class="empty"><span class="spin"></span></div>{/if}
        {#if !filesLoading && files.length}
          <div class="table-wrapper">
            <table>
              <thead>
                <tr>
                  <th>{t('Файл')}</th>
                  <th>{t('Размер')}</th>
                  <th class="msplit-th"><span class="t-vram">VRAM</span> / <span class="t-ram">RAM</span> / <span class="t-ssd">SSD</span></th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {#each files as f (f.name)}
                  <tr>
                    <td>
                      <div class="ell" style="max-width:420px;font-weight:500" title={f.name}>{f.name}</div>
                      <div class="row tiny" style="margin-top:3px;gap:4px">
                        {#if f.quant}<span class="badge acc">{f.quant}</span>{/if}
                        {#if f.parts.length > 1}<span class="badge tabular">{f.parts.length} {t('частей')}</span>{/if}
                        {#if f.is_mmproj}<span class="badge info">mmproj</span>{/if}
                        {#if f.local_model_id}<span class="badge ok">{t('скачано')}</span>{/if}
                      </div>
                    </td>
                    <td class="small num">{bytes(f.size)}</td>
                    <td>
                      {#if !f.is_mmproj}
                        <MemSplitCell split={computeWeightSplit({ size: f.size, system: app.system, engine: selectedEngine })} />
                      {/if}
                    </td>
                    <td style="text-align:right">
                      <div class="row nw" style="justify-content:flex-end">
                        {#if !f.is_mmproj}
                          <button class="sm" disabled={estLoading && estFor === f.name} onclick={() => estimate(f)}>
                            {estLoading && estFor === f.name ? '…' : t('Оценить')}
                          </button>
                        {/if}
                        <button class="sm primary" disabled={!!f.local_model_id} aria-label={t('Скачать')} title={t('Скачать')} onclick={() => dl(f)}>
                          <Icon name="download" size={14} />
                        </button>
                      </div>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
        {#if !filesLoading && !files.length}<div class="empty">{t('GGUF-файлов не найдено')}</div>{/if}
      </div>

      {#if est && !isCompact}
        <div class="card est-rail">
          <div class="row nw">
            <b class="ell small">{estFor}</b>
            <span class="sp"></span>
            <button class="ghost sm" aria-label={t('Закрыть')} onclick={() => (est = null)}><Icon name="x" size={14} /></button>
          </div>
          <div class="small muted tabular" style="margin:6px 0">{est.info.arch} · {est.info.n_layers} {t('слоёв')} · ctx max {est.info.ctx_max || '?'}</div>
          <MemBar est={est.estimate} />
          <div class="kv small" style="margin-top:10px">
            {#if est.max_ngl != null}<span>{t('Макс. -ngl')}</span><span class="tabular">{est.max_ngl}</span>{/if}
            <span>{t('Макс. контекст')}</span><span class="tabular">{est.max_ctx ?? '—'}</span>
            {#if est.n_cpu_moe != null}<span>--n-cpu-moe</span><span class="tabular">{est.n_cpu_moe}</span>{/if}
            {#if est.kv_suggest != null}<span>{t('Реком. --kv')}</span><span class="tabular"><code>{est.kv_suggest}</code></span>{/if}
          </div>
        </div>
      {/if}
    </div>
  {/if}
{:else}
  <div class="row" style="margin-bottom:10px;gap:6px">
    <button class="chip" class:on={hfView.dlFilter === 'all'} onclick={() => (hfView.dlFilter = 'all')}>
      {t('Все')} <span class="tiny dim tabular">{dls.length}</span>
    </button>
    <button class="chip" class:on={hfView.dlFilter === 'active'} onclick={() => (hfView.dlFilter = 'active')}>
      {t('Активные')} <span class="tiny dim tabular">{activeCount}</span>
    </button>
    <button class="chip" class:on={hfView.dlFilter === 'done'} onclick={() => (hfView.dlFilter = 'done')}>
      {t('Завершённые')} <span class="tiny dim tabular">{doneCount}</span>
    </button>
    <button class="chip" class:on={hfView.dlFilter === 'failed'} onclick={() => (hfView.dlFilter = 'failed')}>
      {t('Ошибки')} <span class="tiny dim tabular">{failedCount}</span>
    </button>
    <span class="sp"></span>
    {#if doneCount > 0}
      <button class="sm" disabled={clearingDone} onclick={clearCompleted}>
        {#if clearingDone}<span class="spin"></span>{:else}<Icon name="trash" size={13} />{/if}
        {t('Очистить завершённые')}
      </button>
    {/if}
  </div>

  {#if !filteredDls.length}
    <EmptyState
      icon="download"
      title={t('Загрузок нет')}
      description={dls.length ? t('Нет загрузок в выбранной категории.') : t('Найдите GGUF-модель во вкладке «Поиск», чтобы начать загрузку.')}
    />
  {:else}
    <div class="card" style="padding:0">
      <div class="table-wrapper">
        <table>
          <tbody>
            {#each filteredDls as d (d.id)}
              <tr>
                <td>
                  <div class="ell" style="max-width:420px;font-weight:500">{d.file}</div>
                  <div class="tiny dim tabular">{d.repo || ''} · {date(d.created_at)}</div>
                  {#if d.error}<div class="tiny bad">{d.error}</div>{/if}
                </td>
                <td style="min-width:180px;width:32%">
                  <div class="bar"><div style="width:{d.total ? (d.done / d.total) * 100 : 0}%;background:{d.status === 'failed' ? 'var(--bad)' : d.status === 'done' ? 'var(--ok)' : 'var(--acc)'}"></div></div>
                  <div class="tiny muted tabular" style="margin-top:3px">
                    {bytes(d.done)} / {bytes(d.total)}
                    {d.status === 'running' ? '· ' + speed(d.speed_bps) : ''}
                    {#if d.status === 'running' && d.speed_bps > 0}· {Math.round((d.total - d.done) / d.speed_bps / 60)} {t('мин')}{/if}
                  </div>
                </td>
                <td><span class="badge {d.status === 'done' ? 'ok' : d.status === 'failed' ? 'bad' : d.status === 'running' ? 'info' : ''}">{t(d.status)}</span></td>
                <td style="text-align:right">
                  <div class="row nw" style="justify-content:flex-end">
                    {#if d.status === 'running' || d.status === 'queued'}
                      <button class="sm" aria-label={t('Пауза')} title={t('Пауза')} onclick={() => pause(d)}><Icon name="pause" size={13} /></button>
                    {/if}
                    {#if d.status === 'paused' || d.status === 'failed'}
                      <button class="sm" aria-label={t('Продолжить')} title={t('Продолжить')} onclick={() => resume(d)}><Icon name="play" size={13} /></button>
                    {/if}
                    <button class="sm ghost" aria-label={t('Удалить')} title={t('Удалить')} onclick={() => remove(d)}><Icon name="x" size={14} /></button>
                  </div>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  {/if}
{/if}

{#if est && isCompact}
  <Modal title={estFor} width="520px" onclose={() => (est = null)}>
    <div class="small muted tabular" style="margin-bottom:8px">{est.info.arch} · {est.info.n_layers} {t('слоёв')} · ctx max {est.info.ctx_max || '?'}</div>
    <MemBar est={est.estimate} />
    <div class="kv small" style="margin-top:12px">
      {#if est.max_ngl != null}<span>{t('Макс. -ngl')}</span><span class="tabular">{est.max_ngl}</span>{/if}
      <span>{t('Макс. контекст')}</span><span class="tabular">{est.max_ctx ?? '—'}</span>
      {#if est.n_cpu_moe != null}<span>--n-cpu-moe</span><span class="tabular">{est.n_cpu_moe}</span>{/if}
      {#if est.kv_suggest != null}<span>{t('Реком. --kv')}</span><span class="tabular"><code>{est.kv_suggest}</code></span>{/if}
    </div>
  </Modal>
{/if}

{#if showReadme}
  <Modal title="README — {repo}" width="860px" onclose={() => (showReadme = false)}>
    {#if !readme}
      <div class="empty"><span class="spin"></span></div>
    {:else}
      <div class="md-body">{@html renderMarkdown(readme)}</div>
    {/if}
  </Modal>
{/if}

<style>
  .est-rail { align-self: start; position: sticky; top: 12px; }
  .msplit-th { white-space: nowrap; }
  .msplit-th .t-vram { color: var(--ok); }
  .msplit-th .t-ram { color: var(--info); }
  .msplit-th .t-ssd { color: var(--strata); }
</style>
