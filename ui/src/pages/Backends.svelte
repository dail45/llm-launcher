<script lang="ts">
  import { onMount } from 'svelte'
  import { api, q } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { bytes } from '../lib/fmt'
  import { confirmDlg, promptDlg } from '../lib/dialog.svelte'
  import { pickPath } from '../lib/pick'
  import { backendsView } from '../lib/viewState.svelte'
  import Modal from '../components/Modal.svelte'
  import Icon from '../components/Icon.svelte'
  import EmptyState from '../components/EmptyState.svelte'

  let backends = $state<any[]>([])
  let sources = $state<any[]>([])
  let updates = $state<any[]>([])
  let busy = $state<Record<string, boolean>>({})
  let form = $state<any>(null)
  let src = $state<any>(null)
  let releases = $state<any[]>([])
  let openReleases = $state<Record<string, boolean>>({})
  let relLoading = $state(false)

  const jobs = $derived(
    Object.values(app.jobs)
      .filter((j: any) => j.kind === 'backend_install')
      .sort((a: any, b: any) => b.created_at - a.created_at)
      .slice(0, 5) as any[],
  )

  function engineFamily(b: any): string {
    if (b?.engine === 'rusting_strata') return 'RustingStrata'
    const hay = `${b?.source_repo || ''} ${b?.name || ''} ${b?.dir || ''}`.toLowerCase()
    if (hay.includes('rustingstrata') || hay.includes('strata')) return 'RustingStrata'
    return 'llama.cpp'
  }

  function isStrataSrc(s: any): boolean {
    if (!s) return false
    if (s.engine === 'rusting_strata') return true
    return (s.repo || '').toLowerCase().includes('rustingstrata')
  }

  function accelCls(kind: string): string {
    const k = (kind || '').toLowerCase()
    if (k === 'cuda') return 'ok'
    if (k === 'vulkan' || k === 'rocm') return 'info'
    if (k === 'sycl') return 'acc'
    return ''
  }

  function accelLabel(kind: string): string {
    const k = (kind || '').toLowerCase()
    if (k === 'cuda') return 'CUDA'
    if (k === 'vulkan') return 'Vulkan'
    if (k === 'rocm') return 'ROCm'
    if (k === 'sycl') return 'SYCL'
    if (k === 'cpu') return 'CPU'
    return kind || 'other'
  }

  function explainBackendError(err: string): { hint: string; action: 'github' | 'rescan' } {
    const low = (err || '').toLowerCase()
    if (low.includes('cudart') || low.includes('cublas') || low.includes('dll') || low.includes('0xc0000135')) {
      return {
        hint: t('Не хватает системных DLL (например, CUDA runtime). Установите сборку с GitHub вместе с CUDA runtime или выберите Vulkan.'),
        action: 'github',
      }
    }
    if (low.includes('not found') || low.includes('enoent') || low.includes('не удается найти') || low.includes('cannot find')) {
      return {
        hint: t('Исполняемый файл движка не найден в указанной папке. Проверьте путь или переустановите сборку.'),
        action: 'github',
      }
    }
    if (low.includes('permission') || low.includes('access denied') || low.includes('отказано в доступе')) {
      return {
        hint: t('Нет прав на запуск бинарника. Проверьте антивирус, права папки или выберите другой каталог.'),
        action: 'rescan',
      }
    }
    if (low.includes('architecture') || low.includes('unsupported') || low.includes('illegal instruction') || low.includes('avx')) {
      return {
        hint: t('Сборка несовместима с вашим CPU/GPU. Попробуйте Vulkan или CPU-сборку без AVX-512.'),
        action: 'github',
      }
    }
    return {
      hint: t('Проверьте путь к папке и попробуйте пересканировать движок.'),
      action: 'rescan',
    }
  }

  function pickRecommendedAsset(rels: any[], gpus: any[], onlyWin: boolean, strata: boolean): { rel: any; asset: any; gpuName: string } | null {
    if (!rels.length) return null
    const rel = rels.find((r) => !r.prerelease) || rels[0]
    const assets = (rel.assets || []).filter((a: any) => (!onlyWin || a.windows) && !a.is_cudart)
    if (!assets.length) return null

    const gpuNames = (gpus || []).map((g: any) => String(g.name || '')).filter(Boolean)
    const joined = gpuNames.join(' ').toLowerCase()
    let prefs: string[] = ['cpu', 'vulkan']
    let gpuName = gpuNames[0] || t('Ваша система (CPU)')

    const preferWin = onlyWin || (typeof navigator !== 'undefined' && /win/i.test(navigator.userAgent || ''))

    if (strata) {
      const preferred = preferWin
        ? assets.find((a: any) => a.name.toLowerCase().endsWith('.exe')) || assets.find((a: any) => a.windows) || assets[0]
        : assets.find((a: any) => a.name.toLowerCase().includes('linux')) || assets[0]
      return { rel, asset: preferred, gpuName }
    }

    const osAssets = preferWin ? assets.filter((a: any) => a.windows) : assets
    const pool = osAssets.length ? osAssets : assets

    if (joined.includes('nvidia') || joined.includes('geforce') || joined.includes('rtx') || joined.includes('gtx') || joined.includes('quadro') || joined.includes('tesla')) {
      prefs = ['cuda', 'vulkan']
    } else if (joined.includes('amd') || joined.includes('radeon')) {
      prefs = ['rocm', 'vulkan']
    } else if (joined.includes('intel') || joined.includes('arc')) {
      prefs = ['vulkan', 'sycl']
    }

    for (const k of prefs) {
      const match = pool.find((a: any) => (a.kind || '').toLowerCase() === k)
      if (match) return { rel, asset: match, gpuName }
    }
    return { rel, asset: pool[0], gpuName }
  }

  const recommended = $derived(pickRecommendedAsset(releases, app.system?.gpus || [], backendsView.onlyWin, isStrataSrc(src)))

  async function load() {
    try {
      ;[backends, sources] = await Promise.all([api.get('/api/backends'), api.get('/api/github/sources')])
    } catch (e) { app.err(e) }
  }
  onMount(() => {
    load()
    api.get('/api/github/updates').then((u) => (updates = u)).catch(() => {})
  })
  // reload backends when an install job finishes
  let doneJobs = new Set<string>()
  $effect(() => {
    for (const j of Object.values(app.jobs) as any[]) if (j.status === 'done' && !doneJobs.has(j.id)) { doneJobs.add(j.id); load() }
  })

  async function save() {
    busy.form = true
    try {
      const isStrata = form.engine === 'rusting_strata'
      const body = {
        name: form.name,
        dir: form.dir,
        engine: form.engine || 'llama_cpp',
        kind: isStrata ? null : form.kind || null,
        color: form.color || null,
        notes: form.notes || '',
      }
      if (form.id) await api.put('/api/backends/' + form.id, body)
      else await api.post('/api/backends', body)
      form = null
      load()
    } catch (e) { app.err(e) } finally { busy.form = false }
  }
  async function browseDir() {
    if (!form) return
    busy.pick = true
    try {
      const title = form.engine === 'rusting_strata' ? t('Папка с rustingstrata.exe') : t('Папка с llama-server.exe')
      const res = await pickPath({ kind: 'dir', title, start_dir: form.dir || undefined })
      if (!res.supported) {
        app.toast('info', t('Системный выбор папки недоступен'), t('Введите путь вручную (доступно только локально на Windows).'))
        return
      }
      if (res.path) {
        form.dir = res.path
        if (!form.name) {
          const base = res.path.replace(/[\\/]+$/, '').split(/[\\/]/).pop()
          if (base) form.name = base
        }
      }
    } finally {
      busy.pick = false
    }
  }
  async function rescan(b: any) {
    busy[b.id] = true
    try { await api.post(`/api/backends/${b.id}/rescan`); app.toast('success', t('Сборка просканирована'), b.name); load() } catch (e) { app.err(e) } finally { busy[b.id] = false }
  }
  async function setDefault(b: any) {
    try { await api.post(`/api/backends/${b.id}/default`); load() } catch (e) { app.err(e) }
  }
  async function del(b: any) {
    if (!(await confirmDlg(t('Удалить сборку?'), b.name + (b.managed ? '\n' + t('Файлы, установленные лаунчером, тоже будут удалены.') : ''), { danger: true, ok: t('Удалить') }))) return
    try { await api.del('/api/backends/' + b.id + q({ delete_files: b.managed })); load() } catch (e) { app.err(e) }
  }
  async function openSrc(s: any) {
    src = s
    releases = []
    openReleases = {}
    relLoading = true
    try {
      releases = await api.get('/api/github/releases' + q({ repo: s.repo }))
      const rec = pickRecommendedAsset(releases, app.system?.gpus || [], backendsView.onlyWin, isStrataSrc(s))
      if (!rec && releases[0]) openReleases[releases[0].tag] = true
    } catch (e) { app.err(e) } finally { relLoading = false }
  }
  async function addSrc() {
    const repo = await promptDlg(t('Репозиторий GitHub'), '', t('Формат owner/repo, например ggml-org/llama.cpp'))
    if (!repo) return
    try { await api.post('/api/github/sources', { repo, name: '', asset_pattern: '' }); load() } catch (e) { app.err(e) }
  }
  async function delSrc(s: any) {
    if (!(await confirmDlg(t('Убрать источник?'), s.repo))) return
    try { await api.del('/api/github/sources/' + s.id); load() } catch (e) { app.err(e) }
  }
  function cudaVer(name: string) {
    return name.match(/cu(?:da)?[-_]?(\d+\.\d+)/i)?.[1]
  }
  async function install(rel: any, a: any) {
    const strata = isStrataSrc(src)
    const extra: string[] = []
    if (!strata && !a.is_standalone && a.kind === 'cuda' && !a.is_cudart) {
      const v = cudaVer(a.name)
      const rt = rel.assets.find((x: any) => x.is_cudart && (!v || cudaVer(x.name) === v))
      if (rt && (await confirmDlg(t('Добавить CUDA runtime?'), t('Для CUDA-сборки нужны DLL рантайма: {f}. Скачать вместе (рекомендуется, если CUDA Toolkit не установлен)?', { f: rt.name }), { ok: t('Да') }))) extra.push(rt.url)
    }
    const defName = strata ? `${src.name || 'RustingStrata'} ${rel.tag}` : `${src.name || src.repo} ${rel.tag} ${a.kind}`
    const name = await promptDlg(t('Название сборки'), defName)
    if (name === null) return
    try {
      await api.post('/api/github/install', {
        repo: src.repo,
        tag: rel.tag,
        asset_name: a.name,
        asset_url: a.url,
        extra_urls: extra,
        name,
        engine: src.engine || (strata ? 'rusting_strata' : null),
      })
      app.toast('info', t('Установка запущена'), a.name)
      src = null
      backendsView.tab = 'local'
    } catch (e) { app.err(e) }
  }
  function openGithubTab() {
    backendsView.tab = 'github'
    if (!src && sources.length) openSrc(sources[0])
  }
  const kinds = ['cuda', 'rocm', 'vulkan', 'cpu', 'sycl', 'other']
</script>

<div class="page-hd">
  <div>
    <h1>{t('Движки')}</h1>
    <div class="small muted">{t('Сборки llama.cpp, форки и RustingStrata для запуска моделей.')}</div>
  </div>
  <span class="sp"></span>
  <button class="primary" onclick={() => (form = { name: '', dir: '', engine: 'llama_cpp', kind: '', color: '', notes: '' })}>
    <Icon name="plus" size={15} />
    {t('Добавить движок')}
  </button>
</div>

{#if updates.length}
  <div class="alert info" style="margin-bottom:12px">
    {#each updates as u}
      <div class="row small" style="padding:2px 0">
        <span><b>{u.backend_name}</b>: <code class="tabular">{u.current}</code> → <code class="tabular">{u.latest}</code> <span class="dim">({u.repo})</span></span>
        <span class="sp"></span>
        <button class="sm" onclick={() => { backendsView.tab = 'github'; const s = sources.find((x) => x.repo === u.repo); if (s) openSrc(s) }}>{t('Обновить')}</button>
      </div>
    {/each}
  </div>
{/if}

<div class="tabs">
  <button class:on={backendsView.tab === 'local'} onclick={() => (backendsView.tab = 'local')}>{t('Установленные')} ({backends.length})</button>
  <button class:on={backendsView.tab === 'github'} onclick={() => openGithubTab()}>{t('Скачать с GitHub')}</button>
</div>

{#each jobs.filter((j) => j.status === 'running' || j.status === 'failed') as j (j.id)}
  {@const hint = j.status === 'failed' ? explainBackendError(j.message || '') : null}
  <div class="card" style="margin-bottom:10px">
    <div class="row small">
      <b>{j.title}</b>
      <span class="sp"></span>
      <span class="badge {j.status === 'failed' ? 'bad' : 'info'}">{t(j.status)}</span>
    </div>
    {#if j.progress != null}<div class="bar" style="margin-top:6px"><div style="width:{j.progress * 100}%;background:var(--acc)"></div></div>{/if}
    <div class="tiny muted" style="margin-top:4px">{j.message}</div>
    {#if hint}
      <div class="alert bad small row" style="margin-top:8px">
        <Icon name="warning" size={15} />
        <span style="flex:1">{hint.hint}</span>
        <button class="sm" onclick={() => openGithubTab()}>{t('Скачать с GitHub')}</button>
      </div>
    {/if}
  </div>
{/each}

{#if backendsView.tab === 'local'}
  {#if backends.length === 0}
    <EmptyState
      icon="engines"
      title={t('Движки не установлены')}
      description={t('Укажите папку с llama-server.exe (например, распакованный релиз) или скачайте сборку с GitHub. Можно добавить несколько: CUDA, Vulkan, ROCm, форки.')}
    >
      {#snippet action()}
        <button class="primary" onclick={() => openGithubTab()}><Icon name="download" size={15} /> {t('Скачать с GitHub')}</button>
        <button onclick={() => (form = { name: '', dir: '', engine: 'llama_cpp', kind: '', color: '', notes: '' })}><Icon name="folder" size={15} /> {t('Добавить движок')}</button>
      {/snippet}
    </EmptyState>
  {:else}
    <div class="cards">
      {#each backends as b (b.id)}
        {@const fam = engineFamily(b)}
        {@const feats = (b.features || []).filter((f: string) => !f.startsWith('--'))}
        {@const errInfo = b.scan_error ? explainBackendError(b.scan_error) : null}
        <div class="card eng-card" style={b.color ? `border-top:3px solid ${b.color}` : ''}>
          <div class="row nw">
            <b class="ell">{b.name}</b>
            {#if b.is_default}<span class="badge acc">{t('по умолчанию')}</span>{/if}
            <span class="sp"></span>
            {#if fam === 'RustingStrata' && (!b.kind || b.kind === 'other')}
              <span class="badge strata">CUDA + Vulkan</span>
            {:else}
              <span class="badge {accelCls(b.kind)}">{accelLabel(b.kind)}</span>
            {/if}
          </div>
          <div class="row tiny" style="margin-top:6px;gap:5px">
            <span class="badge {fam === 'RustingStrata' ? 'strata' : ''}">{fam}</span>
            {#if b.bench_bin}<span class="badge ok"><Icon name="check" size={11} /> bench</span>{/if}
            {#each feats as f}<span class="badge info">{f}</span>{/each}
          </div>
          <div class="kv small" style="margin-top:10px">
            <span>{t('Версия')}</span><span class="tabular">{b.version || '—'} {b.commit ? `(${b.commit})` : ''}</span>
            {#if b.source_repo}<span>GitHub</span><span class="ell">{b.source_repo} {b.release_tag || ''}</span>{/if}
            <span>{t('Папка')}</span><code class="ell" title={b.dir}>{b.dir}</code>
            <span>{t('Устройства')}</span><span>{b.devices.length ? b.devices.map((d: any) => `${d.id}: ${d.name}`).join('; ') : '—'}</span>
          </div>
          {#if b.scan_error && errInfo}
            <div class="alert bad small" style="margin-top:8px">
              <div class="row nw" style="align-items:flex-start">
                <Icon name="warning" size={15} />
                <div class="col" style="gap:4px;min-width:0;flex:1">
                  <div style="word-break:break-word">{b.scan_error}</div>
                  <div class="tiny muted">{errInfo.hint}</div>
                  <div class="row" style="margin-top:2px">
                    {#if errInfo.action === 'github'}
                      <button class="sm" onclick={() => openGithubTab()}>{t('Скачать с GitHub')}</button>
                    {/if}
                    <button class="sm" disabled={busy[b.id]} onclick={() => rescan(b)}>{t('Пересканировать')}</button>
                  </div>
                </div>
              </div>
            </div>
          {/if}
          {#if b.notes}<div class="small muted" style="margin-top:6px">{b.notes}</div>{/if}
          <div class="row" style="margin-top:auto;padding-top:10px">
            <button class="sm" disabled={busy[b.id]} onclick={() => rescan(b)}>
              {#if busy[b.id]}<span class="spin"></span>{:else}<Icon name="refresh" size={13} />{/if}
              {t('Пересканировать')}
            </button>
            {#if !b.is_default}<button class="sm" onclick={() => setDefault(b)}>{t('По умолчанию')}</button>{/if}
            <button class="sm" onclick={() => (form = { ...b, engine: b.engine || (fam === 'RustingStrata' ? 'rusting_strata' : 'llama_cpp'), kind: b.kind })}><Icon name="edit" size={13} /> {t('Изменить')}</button>
            <span class="sp"></span>
            <button class="sm ghost danger" aria-label={t('Удалить')} title={t('Удалить')} onclick={() => del(b)}><Icon name="trash" size={14} /></button>
          </div>
        </div>
      {/each}
    </div>
  {/if}
{:else}
  <div class="grid split-aside">
    <div class="card col" style="gap:4px">
      <div class="tiny muted" style="padding:2px 6px 4px;text-transform:uppercase;letter-spacing:.04em">{t('Источники релизов')}</div>
      {#each sources as s}
        <div class="row nw src" class:on={src?.id === s.id}>
          <button class="ghost" style="flex:1;justify-content:flex-start;overflow:hidden" onclick={() => openSrc(s)}><span class="ell">{s.name || s.repo}</span></button>
          <button class="ghost sm" aria-label={t('Убрать источник?')} onclick={() => delSrc(s)}><Icon name="x" size={13} /></button>
        </div>
      {/each}
      <button class="sm" style="margin-top:6px" onclick={addSrc}><Icon name="plus" size={14} /> {t('Репозиторий')}</button>
    </div>
    <div style="min-width:0">
      {#if !src}
        <EmptyState
          icon="download"
          title={t('Выберите источник')}
          description={t('Выберите источник слева. Официальный llama.cpp, RustingStrata и форки (например, с turbo3 или bonsai) публикуют готовые Windows-сборки в релизах.')}
        />
      {:else}
        <div class="row" style="margin-bottom:10px">
          <b>{src.repo}</b>
          <a class="small row" style="gap:3px" href="https://github.com/{src.repo}/releases" target="_blank" rel="noopener noreferrer">releases <Icon name="external" size={12} /></a>
          <span class="sp"></span>
          <label class="chk small"><input type="checkbox" bind:checked={backendsView.onlyWin} /> {t('только Windows')}</label>
        </div>
        {#if relLoading}<div class="empty"><span class="spin"></span></div>{/if}
        {#if !relLoading && !releases.length}
          <EmptyState icon="engines" title={t('Релизов не найдено')} description={t('Релизов с файлами не найдено. Сборку форка можно собрать самостоятельно и добавить папкой.')} />
        {/if}

        {#if !relLoading && recommended}
          <div class="card rec-card" style="margin-bottom:12px">
            <div class="row">
              <span class="badge acc"><Icon name="sparkles" size={12} /> {t('Рекомендуемая сборка для вашего GPU')}</span>
              <span class="small muted ell">{recommended.gpuName}</span>
              <span class="sp"></span>
              {#if isStrataSrc(src)}
                <span class="badge strata">CUDA + Vulkan</span>
              {:else}
                <span class="badge {accelCls(recommended.asset.kind)}">{accelLabel(recommended.asset.kind)}</span>
              {/if}
            </div>
            <div class="row" style="margin-top:8px">
              <div style="min-width:0;flex:1">
                <div class="ell" style="font-weight:600" title={recommended.asset.name}>{recommended.asset.name}</div>
                <div class="tiny muted tabular">{recommended.rel.tag} · {bytes(recommended.asset.size)} · {recommended.rel.published_at?.slice(0, 10)}</div>
              </div>
              <button class="primary" onclick={() => install(recommended.rel, recommended.asset)}>
                <Icon name="download" size={15} />
                {t('Установить')}
              </button>
            </div>
          </div>
        {/if}

        {#each releases.slice(0, backendsView.showAll ? 30 : 5) as rel (rel.tag)}
          {@const assets = rel.assets.filter((a: any) => !backendsView.onlyWin || a.windows)}
          <details
            class="card"
            style="margin-bottom:8px"
            open={!!openReleases[rel.tag]}
            ontoggle={(e) => {
              openReleases[rel.tag] = (e.currentTarget as HTMLDetailsElement).open
            }}
          >
            <summary class="row">
              <Icon name="chevron-right" size={14} class="sum-ico" />
              <b>{rel.tag}</b>
              {#if rel.prerelease}<span class="badge warn">pre</span>{/if}
              <span class="dim small ell">{rel.name !== rel.tag ? rel.name : ''} · {rel.published_at?.slice(0, 10)}</span>
              <span class="sp"></span>
              <span class="tiny dim tabular">{assets.length} {t('файлов')}</span>
            </summary>
            <div class="table-wrapper" style="margin-top:8px">
              <table>
                <tbody>
                  {#each assets as a}
                    <tr>
                      <td class="small ell" style="max-width:420px" title={a.name}>{a.name}</td>
                      <td>
                        {#if isStrataSrc(src)}
                          <span class="badge strata">CUDA + Vulkan</span>
                        {:else}
                          <span class="badge {accelCls(a.kind)}">{accelLabel(a.kind)}</span>
                        {/if}
                        {#if a.is_standalone}<span class="badge">{t('бинарник')}</span>{/if}
                        {#if a.is_cudart}<span class="badge info">runtime</span>{/if}
                      </td>
                      <td class="small num">{bytes(a.size)}</td>
                      <td style="text-align:right">
                        {#if !a.is_cudart}
                          <button class="sm primary" onclick={() => install(rel, a)}>
                            <Icon name="download" size={13} />
                            {t('Установить')}
                          </button>
                        {/if}
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          </details>
        {/each}
        {#if releases.length > 5 && !backendsView.showAll}
          <button onclick={() => (backendsView.showAll = true)}>{t('Показать больше')}</button>
        {/if}
      {/if}
    </div>
  </div>
{/if}

{#if form}
  <Modal title={form.id ? t('Изменить движок') : t('Добавить движок')} width="560px" onclose={() => (form = null)}>
    <div class="col">
      <div class="grid g2">
        <label class="field"><span>{t('Название')}</span><input bind:value={form.name} placeholder={form.engine === 'rusting_strata' ? 'RustingStrata v1.5' : 'llama.cpp CUDA b6500'} /></label>
        <label class="field"><span>{t('Движок')}</span>
          <select bind:value={form.engine}>
            <option value="llama_cpp">llama.cpp</option>
            <option value="rusting_strata">RustingStrata</option>
          </select>
        </label>
      </div>
      <label class="field">
        <span>{form.engine === 'rusting_strata' ? t('Папка с rustingstrata.exe') : t('Папка с llama-server.exe')}</span>
        <div class="row nw" style="gap:6px">
          <input bind:value={form.dir} style="flex:1;min-width:0" placeholder={form.engine === 'rusting_strata' ? 'C:\\RustingStrata' : 'C:\\llama.cpp\\build\\bin\\Release'} />
          <button type="button" disabled={busy.pick} onclick={browseDir} title={t('Выбрать папку')}>
            {#if busy.pick}<span class="spin"></span>{:else}<Icon name="folder" size={14} />{/if}
            {t('Обзор…')}
          </button>
        </div>
        {#if form.engine === 'rusting_strata'}
          <span class="hint">{t('Один бинарник автоматически поддерживает CUDA (NVRTC) и Vulkan — выбор типа сборки не требуется.')}</span>
        {/if}
      </label>
      {#if form.engine === 'rusting_strata'}
        <label class="field"><span>{t('Цвет')}</span><input type="color" bind:value={form.color} style="height:34px;padding:2px;max-width:120px" /></label>
      {:else}
        <div class="grid g2">
          <label class="field"><span>{t('Тип')}</span>
            <select bind:value={form.kind}><option value="">{t('определить автоматически')}</option>{#each kinds as k}<option value={k}>{k}</option>{/each}</select></label>
          <label class="field"><span>{t('Цвет')}</span><input type="color" bind:value={form.color} style="height:34px;padding:2px" /></label>
        </div>
      {/if}
      <label class="field"><span>{t('Заметки')}</span><textarea rows="2" bind:value={form.notes} style="font-family:inherit"></textarea></label>
    </div>
    {#snippet footer()}
      <button onclick={() => (form = null)}>{t('Отмена')}</button>
      <button class="primary" disabled={!form.name || !form.dir || busy.form} onclick={save}>{busy.form ? '…' : t('Сохранить')}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .eng-card { display: flex; flex-direction: column; }
  .src.on { background: var(--bg4); border-radius: 6px; }
  .rec-card {
    border-color: color-mix(in srgb, var(--acc) 55%, var(--line));
    background: linear-gradient(180deg, color-mix(in srgb, var(--acc) 9%, var(--bg2)), var(--bg2));
  }
  summary { cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  details[open] > summary :global(.sum-ico) { transform: rotate(90deg); }
  summary :global(.sum-ico) { transition: transform 0.15s; flex: none; }
</style>
