<script lang="ts">
  import { onMount } from 'svelte'
  import { api, q } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { bytes, num, date } from '../lib/fmt'
  import { confirmDlg, promptDlg } from '../lib/dialog.svelte'
  import { pickPath } from '../lib/pick'
  import { modelsView } from '../lib/viewState.svelte'
  import Modal from '../components/Modal.svelte'
  import Icon from '../components/Icon.svelte'
  import EmptyState from '../components/EmptyState.svelte'
  import MemSplitCell from '../components/MemSplitCell.svelte'
  import { computeWeightSplit, isStrataArch } from '../lib/memorySplit'

  let models = $state<any[]>([])
  let dirs = $state<any[]>([])
  let presets = $state<any[]>([])
  let backends = $state<any[]>([])
  let scanning = $state(false)
  let showDirs = $state(false)
  let detail = $state<any>(null)
  let edit = $state<any>(null)

  async function load() {
    try {
      ;[models, dirs, presets, backends] = await Promise.all([
        api.get('/api/models'),
        api.get('/api/model-dirs'),
        api.get('/api/presets'),
        api.get('/api/backends').catch(() => []),
      ])
    } catch (e) { app.err(e) }
  }
  onMount(load)

  const hasLlama = $derived(backends.some((b) => b.engine !== 'rusting_strata'))
  const hasStrata = $derived(backends.some((b) => b.engine === 'rusting_strata'))

  const enabledDirsCount = $derived(dirs.filter((d) => d.enabled).length)
  const facetCounts = $derived({
    all: models.length,
    vision: models.filter((m) => m.mmproj_id || m.info?.is_mmproj).length,
    moe: models.filter((m) => !!m.info?.n_expert).length,
    fav: models.filter((m) => m.favorite).length,
  })

  const shown = $derived(
    models
      .filter((m) => {
        if (modelsView.facet === 'fav' && !m.favorite) return false
        if (modelsView.facet === 'vision' && !(m.mmproj_id || m.info?.is_mmproj)) return false
        if (modelsView.facet === 'moe' && !m.info?.n_expert) return false
        if (!modelsView.filter) return true
        const qlow = modelsView.filter.toLowerCase()
        return (
          m.file_name +
          ' ' +
          (m.alias || '') +
          ' ' +
          (m.tags || []).join(' ') +
          ' ' +
          (m.info?.arch || '') +
          ' ' +
          (m.info?.file_type || '')
        )
          .toLowerCase()
          .includes(qlow)
      })
      .sort((a, b) =>
        modelsView.sort === 'size'
          ? b.size - a.size
          : modelsView.sort === 'date'
            ? b.added_at - a.added_at
            : a.file_name.localeCompare(b.file_name),
      ),
  )

  const usedBy = (id: string) => presets.filter((p) => p.model_id === id)

  function resolveEngine(m: any): 'llama_cpp' | 'rusting_strata' {
    if (modelsView.engineMode !== 'auto') return modelsView.engineMode
    const ps = usedBy(m.id)
    if (ps.length > 0) {
      const b = backends.find((x) => x.id === ps[0].backend_id)
      if (b) return b.engine === 'rusting_strata' ? 'rusting_strata' : 'llama_cpp'
    }
    if (hasStrata && isStrataArch(m.info?.arch)) return 'rusting_strata'
    return 'llama_cpp'
  }

  function splitFor(m: any) {
    if (m.info?.is_mmproj || !m.size) return null
    const engine = resolveEngine(m)
    const compareWith = hasLlama && hasStrata ? (engine === 'rusting_strata' ? 'llama_cpp' : 'rusting_strata') : null
    return computeWeightSplit({
      size: m.size,
      arch: m.info?.arch,
      breakdown: m.weight_breakdown,
      system: app.system,
      engine,
      compareWith,
    })
  }

  async function addDir() {
    const picked = await pickPath({ kind: 'dir', title: t('Папка с моделями') })
    const path = picked.supported
      ? picked.path
      : await promptDlg(t('Папка с моделями'), '', t('Полный путь, например D:\\models. Подпапки сканируются.'))
    if (!path) return
    try { await api.post('/api/model-dirs', { path, recursive: true, enabled: true }); await scan() } catch (e) { app.err(e) }
  }
  async function addFile() {
    const picked = await pickPath({ kind: 'file', title: t('Добавить файл .gguf'), filter_name: 'GGUF', ext: 'gguf' })
    const path = picked.supported
      ? picked.path
      : await promptDlg(t('Добавить файл .gguf'), '', t('Полный путь к файлу'))
    if (!path) return
    try { await api.post('/api/models/add-file', { path }); load() } catch (e) { app.err(e) }
  }
  async function delDir(d: any) {
    if (!(await confirmDlg(t('Убрать папку из списка?'), d.path + '\n' + t('Файлы не удаляются.')))) return
    try { await api.del('/api/model-dirs/' + d.id); await scan() } catch (e) { app.err(e) }
  }
  async function toggleDir(d: any) {
    try { await api.put('/api/model-dirs/' + d.id, { ...d, enabled: !d.enabled }); await scan() } catch (e) { app.err(e) }
  }
  async function scan() {
    scanning = true
    try {
      const r = await api.post('/api/models/scan')
      app.toast('success', t('Сканирование завершено'), `+${r.added} · ${t('обновлено')} ${r.updated} · ${t('не найдено')} ${r.missing}` + (r.errors.length ? '\n' + r.errors.join('\n') : ''))
      await load()
    } catch (e) { app.err(e) } finally { scanning = false }
  }
  async function open(m: any) {
    try { detail = await api.get('/api/models/' + m.id) } catch (e) { app.err(e) }
  }
  async function fav(m: any) {
    try { await api.put('/api/models/' + m.id, { favorite: !m.favorite }); m.favorite = !m.favorite } catch (e) { app.err(e) }
  }
  function startEdit(m: any) {
    edit = { id: m.id, alias: m.alias, tags: m.tags.join(', '), notes: m.notes, mmproj_id: m.mmproj_id }
  }
  async function saveEdit() {
    try {
      await api.put('/api/models/' + edit.id, { alias: edit.alias, tags: edit.tags.split(',').map((s: string) => s.trim()).filter(Boolean), notes: edit.notes, mmproj_id: edit.mmproj_id || null })
      edit = null
      load()
    } catch (e) { app.err(e) }
  }
  async function del(m: any, files: boolean) {
    const ok = await confirmDlg(files ? t('Удалить файлы модели с диска?') : t('Убрать модель из списка?'), m.paths.join('\n'), { danger: true, ok: t('Удалить') })
    if (!ok) return
    try { await api.del('/api/models/' + m.id + q({ delete_files: files })); detail = null; load() } catch (e) { app.err(e) }
  }
  const metaStr = (v: any) => (typeof v === 'object' ? JSON.stringify(v) : String(v))
</script>

<div class="page-hd">
  <h1>{t('Модели')}</h1>
  <button class="chip" onclick={() => (showDirs = true)} title={t('Папки с моделями')}>
    <Icon name="folder" size={14} />
    <span class="tabular">{enabledDirsCount} {t('папок')} · {models.length} {t('моделей')}</span>
  </button>
  <span class="sp"></span>
  <button class="primary" disabled={scanning} onclick={scan}>
    {#if scanning}<span class="spin"></span>{:else}<Icon name="refresh" size={15} />{/if}
    {t('Пересканировать')}
  </button>
</div>

{#if dirs.length === 0 && models.length === 0}
  <EmptyState
    icon="models"
    title={t('Модели не добавлены')}
    description={t('Добавьте папку, где лежат .gguf — модели найдутся автоматически, или скачайте готовые кванты с Hugging Face.')}
  >
    {#snippet action()}
      <button class="primary" onclick={addDir}><Icon name="folder" size={15} /> {t('Добавить папку')}</button>
      <button onclick={() => app.go('/hf')}><Icon name="hf" size={15} /> Hugging Face</button>
      <button onclick={addFile}><Icon name="plus" size={15} /> {t('Добавить файл')}</button>
    {/snippet}
  </EmptyState>
{:else}
  <div class="row" style="margin-bottom:10px">
    <input class="search-inp" placeholder={t('Поиск по имени, архитектуре, тегам…')} bind:value={modelsView.filter} />
    <select bind:value={modelsView.sort} aria-label={t('Сортировка')}>
      <option value="name">{t('по имени')}</option>
      <option value="size">{t('по размеру')}</option>
      <option value="date">{t('по дате')}</option>
    </select>
    {#if hasLlama && hasStrata}
      <div class="seg-ctrl" role="group" aria-label={t('Движок')}>
        <button class:on={modelsView.engineMode === 'auto'} onclick={() => (modelsView.engineMode = 'auto')}>{t('Авто')}</button>
        <button class:on={modelsView.engineMode === 'llama_cpp'} onclick={() => (modelsView.engineMode = 'llama_cpp')}>llama.cpp</button>
        <button class:on={modelsView.engineMode === 'rusting_strata'} onclick={() => (modelsView.engineMode = 'rusting_strata')}>Strata</button>
      </div>
    {/if}
  </div>

  <div class="row" style="margin-bottom:12px;gap:6px">
    <button class="chip" class:on={modelsView.facet === 'all'} onclick={() => (modelsView.facet = 'all')}>
      {t('Все')} <span class="tiny dim tabular">{facetCounts.all}</span>
    </button>
    <button class="chip" class:on={modelsView.facet === 'vision'} onclick={() => (modelsView.facet = 'vision')}>
      <Icon name="eye" size={13} /> Vision / mmproj <span class="tiny dim tabular">{facetCounts.vision}</span>
    </button>
    <button class="chip" class:on={modelsView.facet === 'moe'} onclick={() => (modelsView.facet = 'moe')}>
      <Icon name="cpu" size={13} /> MoE <span class="tiny dim tabular">{facetCounts.moe}</span>
    </button>
    <button class="chip" class:on={modelsView.facet === 'fav'} onclick={() => (modelsView.facet = 'fav')}>
      <Icon name="star-fill" size={13} /> {t('Избранные')} <span class="tiny dim tabular">{facetCounts.fav}</span>
    </button>
  </div>

  {#if shown.length === 0}
    <EmptyState
      icon="search"
      title={t('Моделей нет')}
      description={t('Попробуйте сбросить фильтры или изменить поисковый запрос.')}
    >
      {#snippet action()}
        {#if modelsView.filter || modelsView.facet !== 'all'}
          <button onclick={() => { modelsView.filter = ''; modelsView.facet = 'all' }}>{t('Сбросить фильтры')}</button>
        {/if}
      {/snippet}
    </EmptyState>
  {:else}
    <div class="card desk-only" style="padding:0">
      <div class="table-wrapper">
        <table>
          <thead>
            <tr>
              <th style="width:36px"></th>
              <th>{t('Файл')}</th>
              <th>{t('Алиас')}</th>
              <th>{t('Архитектура')}</th>
              <th>{t('Квант')}</th>
              <th>{t('Размер')}</th>
              <th class="msplit-th"><span class="t-vram">VRAM</span> / <span class="t-ram">RAM</span> / <span class="t-ssd">SSD</span></th>
              <th>ctx</th>
              <th>{t('Пресеты')}</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {#each shown as m (m.id)}
              {@const split = splitFor(m)}
              <tr class="click" onclick={() => open(m)}>
                <td>
                  <button
                    class="ghost sm fav-btn"
                    class:on={m.favorite}
                    aria-label={t('Избранные')}
                    onclick={(e) => { e.stopPropagation(); fav(m) }}
                  >
                    <Icon name={m.favorite ? 'star-fill' : 'star'} size={15} />
                  </button>
                </td>
                <td>
                  <div class="ell" style="max-width:340px;font-weight:500" title={m.paths[0]}>{m.file_name}</div>
                  <div class="row tiny" style="margin-top:3px;gap:4px">
                    {#if m.missing}<span class="badge bad">{t('файл не найден')}</span>{/if}
                    {#if m.info.is_mmproj}<span class="badge info">mmproj</span>{/if}
                    {#if m.paths.length > 1}<span class="badge tabular">{m.paths.length} {t('частей')}</span>{/if}
                    {#if m.mmproj_id}<span class="badge info"><Icon name="eye" size={11} /> vision</span>{/if}
                    {#if m.info.n_expert}<span class="badge tabular">MoE {m.info.n_expert_used}/{m.info.n_expert}</span>{/if}
                    {#each m.tags as tg}<span class="badge">{tg}</span>{/each}
                  </div>
                </td>
                <td><code class="small">{m.alias}</code></td>
                <td class="small">{m.info.arch} {m.info.size_label || (m.info.n_params ? num(m.info.n_params) : '')}</td>
                <td>{#if m.info.file_type}<span class="badge acc">{m.info.file_type}</span>{:else}<span class="dim">—</span>{/if}</td>
                <td class="small num">{bytes(m.size)}</td>
                <td><MemSplitCell {split} /></td>
                <td class="small num">{m.info.ctx_max ? num(m.info.ctx_max) : '—'}</td>
                <td class="small num">{usedBy(m.id).length || ''}</td>
                <td style="text-align:right">
                  {#if !m.info.is_mmproj}
                    <button class="sm" onclick={(e) => { e.stopPropagation(); app.go('/presets/new?model=' + m.id) }}>
                      <Icon name="plus" size={13} /> {t('Пресет')}
                    </button>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>

    <div class="mob-only col" style="gap:10px">
      {#each shown as m (m.id)}
        {@const split = splitFor(m)}
        <div class="card mcard" role="button" tabindex="0" onclick={() => open(m)} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); open(m) } }}>
          <div class="row nw">
            <button
              class="ghost sm fav-btn"
              class:on={m.favorite}
              aria-label={t('Избранные')}
              onclick={(e) => { e.stopPropagation(); fav(m) }}
            >
              <Icon name={m.favorite ? 'star-fill' : 'star'} size={15} />
            </button>
            <b class="ell" style="flex:1;font-size:14px">{m.file_name}</b>
            <span class="small muted tabular">{bytes(m.size)}</span>
          </div>
          <div class="row tiny" style="margin-top:6px;gap:5px">
            {#if m.info.file_type}<span class="badge acc">{m.info.file_type}</span>{/if}
            {#if split}<MemSplitCell {split} compact />{/if}
            {#if m.missing}<span class="badge bad">{t('файл не найден')}</span>{/if}
            {#if m.info.is_mmproj}<span class="badge info">mmproj</span>{/if}
            {#if m.mmproj_id}<span class="badge info"><Icon name="eye" size={11} /> vision</span>{/if}
            {#if m.info.n_expert}<span class="badge tabular">MoE {m.info.n_expert_used}/{m.info.n_expert}</span>{/if}
            {#if m.paths.length > 1}<span class="badge tabular">{m.paths.length} {t('частей')}</span>{/if}
          </div>
          <div class="row small" style="margin-top:8px">
            <span class="muted ell">{m.info.arch} {m.info.size_label || ''}{m.info.ctx_max ? ` · ctx ${num(m.info.ctx_max)}` : ''}</span>
            <span class="sp"></span>
            {#if !m.info.is_mmproj}
              <button class="sm" onclick={(e) => { e.stopPropagation(); app.go('/presets/new?model=' + m.id) }}>
                <Icon name="plus" size={13} /> {t('Пресет')}
              </button>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}
{/if}

{#if showDirs}
  <Modal title={t('Папки с моделями')} width="620px" onclose={() => (showDirs = false)}>
    <div class="col">
      {#if dirs.length === 0}
        <div class="dim small">{t('Добавьте папку, где лежат .gguf — модели найдутся автоматически.')}</div>
      {/if}
      {#each dirs as d}
        <div class="row small" style="padding:4px 0;border-bottom:1px solid var(--line)">
          <input type="checkbox" checked={d.enabled} onchange={() => toggleDir(d)} />
          <code class="ell" style="flex:1" title={d.path}>{d.path}</code>
          <span class="dim tabular">{models.filter((m) => m.dir_id === d.id).length} {t('файлов')}</span>
          <button class="ghost sm danger" aria-label={t('Удалить')} onclick={() => delDir(d)}><Icon name="trash" size={14} /></button>
        </div>
      {/each}
    </div>
    {#snippet footer()}
      <button onclick={addFile}><Icon name="plus" size={14} /> {t('Добавить файл')}</button>
      <button class="primary" onclick={addDir}><Icon name="folder" size={14} /> {t('Добавить папку')}</button>
      <span class="sp"></span>
      <button onclick={() => (showDirs = false)}>{t('Закрыть')}</button>
    {/snippet}
  </Modal>
{/if}

{#if detail}
  <Modal title={detail.file_name} width="820px" onclose={() => (detail = null)}>
    <div class="grid g2">
      <div class="kv">
        <span>{t('Алиас')}</span><code>{detail.alias}</code>
        <span>{t('Архитектура')}</span><span>{detail.info.arch}</span>
        <span>{t('Название')}</span><span>{detail.info.name || '—'}</span>
        <span>{t('Параметров')}</span><span class="tabular">{num(detail.info.n_params)} {detail.info.size_label ? `(${detail.info.size_label})` : ''}</span>
        <span>{t('Квантование')}</span><span>{detail.info.file_type || '—'}</span>
        <span>{t('Размер')}</span><span class="tabular">{bytes(detail.size)}</span>
        <span>{t('Макс. контекст')}</span><span class="tabular">{detail.info.ctx_max || '—'}</span>
        <span>{t('Слоёв')}</span><span class="tabular">{detail.info.n_layers}</span>
        <span>embd / ff</span><span class="tabular">{detail.info.n_embd} / {detail.info.n_ff}</span>
        <span>{t('Головы')} (q / kv)</span><span class="tabular">{detail.info.n_head} / {[...new Set(detail.info.n_head_kv)].join(',')}</span>
        {#if detail.info.n_expert}<span>{t('Эксперты')}</span><span class="tabular">{detail.info.n_expert_used} / {detail.info.n_expert} ({bytes(detail.tensor_summary?.expert_bytes)})</span>{/if}
        {#if detail.info.sliding_window}<span>SWA</span><span class="tabular">{detail.info.sliding_window}{detail.info.swa_pattern ? ` / ${detail.info.swa_pattern}` : ''}</span>{/if}
        {#if detail.info.kv_lora_rank}<span>MLA rank</span><span class="tabular">{detail.info.kv_lora_rank}</span>{/if}
        {#if detail.info.ssm_d_state}<span>SSM state</span><span class="tabular">{detail.info.ssm_d_state}</span>{/if}
        <span>{t('Добавлена')}</span><span class="tabular">{date(detail.added_at)}</span>
        {#if detail.hf_repo}<span>HF</span><a href="https://huggingface.co/{detail.hf_repo}" target="_blank" rel="noopener noreferrer">{detail.hf_repo}</a>{/if}
      </div>
      <div class="col">
        <div class="small muted">{t('Файлы')}</div>
        {#each detail.paths as pth}<code class="small" style="word-break:break-all">{pth}</code>{/each}
        {#if usedBy(detail.id).length}
          <div class="small muted">{t('Используется пресетами')}</div>
          <div class="row">{#each usedBy(detail.id) as p}<a href="#/presets/{p.id}" class="badge acc" onclick={() => (detail = null)}>{p.name}</a>{/each}</div>
        {/if}
        {#if detail.notes}<div class="alert">{detail.notes}</div>{/if}
      </div>
    </div>
    {#if detail.info.chat_template}
      <details style="margin-top:12px"><summary class="small">{t('Чат-шаблон')}</summary><pre style="max-height:240px">{detail.info.chat_template}</pre></details>
    {/if}
    {#if detail.meta}
      <details style="margin-top:8px"><summary class="small">{t('Метаданные GGUF')} ({Object.keys(detail.meta).length})</summary>
        <div class="kv mono" style="max-height:300px;overflow:auto;font-size:11.5px">
          {#each Object.entries(detail.meta) as [k, v]}<span>{k}</span><span class="ell" title={metaStr(v)}>{metaStr(v)}</span>{/each}
        </div>
      </details>
    {/if}
    {#snippet footer()}
      <button class="danger" onclick={() => del(detail, true)}>{t('Удалить файлы')}</button>
      <button class="danger" onclick={() => del(detail, false)}>{t('Убрать из списка')}</button>
      <span class="sp"></span>
      <button onclick={() => { startEdit(detail); detail = null }}>{t('Изменить')}</button>
      {#if !detail.info.is_mmproj}<button class="primary" onclick={() => { const id = detail.id; detail = null; app.go('/presets/new?model=' + id) }}><Icon name="plus" size={14} /> {t('Создать пресет')}</button>{/if}
    {/snippet}
  </Modal>
{/if}

{#if edit}
  <Modal title={t('Изменить модель')} width="520px" onclose={() => (edit = null)}>
    <div class="col">
      <label class="field"><span>{t('Алиас')}</span><input bind:value={edit.alias} /></label>
      <label class="field"><span>{t('Теги (через запятую)')}</span><input bind:value={edit.tags} /></label>
      <label class="field"><span>mmproj</span>
        <select bind:value={edit.mmproj_id}><option value={null}>—</option>{#each models.filter((m) => m.info.is_mmproj) as m}<option value={m.id}>{m.file_name}</option>{/each}</select></label>
      <label class="field"><span>{t('Заметки')}</span><textarea rows="3" bind:value={edit.notes} style="font-family:inherit"></textarea></label>
    </div>
    {#snippet footer()}
      <button onclick={() => (edit = null)}>{t('Отмена')}</button>
      <button class="primary" onclick={saveEdit}>{t('Сохранить')}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .fav-btn { padding: 4px; color: var(--fg3); }
  .fav-btn.on { color: var(--warn); }
  .mcard { cursor: pointer; }
  .mcard:hover { border-color: var(--fg3); }
  .msplit-th { white-space: nowrap; }
  .msplit-th .t-vram { color: var(--ok); }
  .msplit-th .t-ram { color: var(--info); }
  .msplit-th .t-ssd { color: var(--strata); }
</style>
