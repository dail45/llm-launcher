<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { api } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { bytes, copy, date } from '../lib/fmt'
  import { confirmDlg } from '../lib/dialog.svelte'
  import { startPreset, stopPreset, isAlive, stateTxt, stateCls } from '../lib/actions'
  import ParamField, { type ParamHint } from '../components/ParamField.svelte'
  import MemBar from '../components/MemBar.svelte'
  import Modal from '../components/Modal.svelte'
  import Icon from '../components/Icon.svelte'

  let { id }: { id: string } = $props()
  const isNew = $derived(id === 'new')

  let p = $state<any>(null)
  let models = $state<any[]>([])
  let backends = $state<any[]>([])
  let schema = $state<any>({ params: [] })
  let aliases = $state<any[]>([])
  let alias = $state('')
  let origAlias = ''
  let mem = $state<any>(null)
  let memErr = $state('')
  let cmd = $state<any>(null)
  let shell = $state<'cmd' | 'powershell'>('cmd')
  let pmode = $state<'basic' | 'set' | 'all'>('basic')
  let pgroup = $state('')
  let psearch = $state('')
  let envText = $state('')
  let saving = $state(false)
  let dirty = $state(false)
  let history = $state<any[] | null>(null)
  let ignored = $state<string[]>([])
  let showMoreMenu = $state(false)
  let menuWrap = $state<HTMLElement>()

  const HIDDEN_LLAMA = new Set([
    '--model',
    '--host',
    '--port',
    '--alias',
    '--mmproj',
    '--model-draft',
    '--lora',
    '--api-key',
    '--help',
    '--version',
    '--list-devices',
    '--device',
  ])

  const HIDDEN_STRATA = new Set([
    '--model',
    '--addr',
    '--alias',
    '--mmproj',
    '--draft-model',
    '--lora',
    '--api-key',
    '--open',
    '--models-dir',
    '--help',
    '--version',
    '--device',
  ])

  const STRATA_MAIN_ARCHS = new Set([
    'qwen3',
    'qwen3moe',
    'qwen3next',
    'qwen35',
    'qwen35moe',
    'qwen4exp',
    'sensenova_loop',
    'flint',
  ])

  const STRATA_OWN_FORWARD_ARCHS = new Set([
    'gemma4',
    'deepseek41',
    'glm5-next',
    'hy_v4_flash',
    'kolibri1',
    'gigachat4',
    'inkling2',
    'inkling2_loop',
    'raon1',
  ])

  const STRATA_CTX_PRESETS = [4096, 16384, 32768, 65536, 131072]

  const backend = $derived(backends.find((b) => b.id === p?.backend_id))
  const isStrata = $derived(backend?.engine === 'rusting_strata')
  const hiddenFlags = $derived(isStrata ? HIDDEN_STRATA : HIDDEN_LLAMA)
  const model = $derived(models.find((m) => m.id === p?.model_id))
  const modelArch = $derived((model?.info?.arch || '').toLowerCase())
  const strataArchStatus = $derived<'main' | 'own_forward' | 'unsupported' | null>(
    !isStrata || !modelArch
      ? null
      : STRATA_MAIN_ARCHS.has(modelArch)
        ? 'main'
        : STRATA_OWN_FORWARD_ARCHS.has(modelArch)
          ? 'own_forward'
          : 'unsupported',
  )
  const mainModels = $derived(models.filter((m) => !m.info?.is_mmproj))
  const mmprojs = $derived(models.filter((m) => m.info?.is_mmproj))
  const inst = $derived(p?.id ? app.instances[p.id] : null)
  const groups = $derived([...new Set(schema.params.filter((d: any) => !hiddenFlags.has(d.id)).map((d: any) => d.group))] as string[])
  const activeGroup = $derived(pgroup && groups.includes(pgroup) ? pgroup : groups[0] || '')
  const setCount = $derived(p ? Object.keys(p.args).length : 0)

  const visible = $derived(
    schema.params.filter((d: any) => {
      if (hiddenFlags.has(d.id)) return false
      if (psearch.trim()) {
        const q = psearch.trim().toLowerCase()
        return (d.flags.join(' ') + ' ' + d.description + ' ' + d.id).toLowerCase().includes(q)
      }
      if (pmode === 'basic') return d.basic
      if (pmode === 'set') return p?.args[d.id] !== undefined
      return !activeGroup || d.group === activeGroup
    }),
  )
  const unknownArgs = $derived(p ? Object.keys(p.args).filter((k) => !schema.params.some((d: any) => d.id === k)) : [])

  const paramHints = $derived.by(() => {
    const out: Record<string, ParamHint> = {}
    if (!p || !mem?.estimate) return out
    const fit = mem.estimate.fit
    const af = mem.autofit || {}
    const isNo = fit === 'no' || fit === 'bad'

    if (isStrata) {
      if (isNo) {
        out['--ctx'] = {
          level: 'bad',
          text: af.ctx ? `${t('Не влезет')} · ${t('рек.')} ${af.ctx}` : t('Снизьте ctx'),
        }
        if (af.kv) {
          out['--kv'] = { level: 'bad', text: `${t('рек.')} ${af.kv}` }
        }
      } else if (fit === 'tight') {
        out['--ctx'] = {
          level: 'warn',
          text: af.ctx ? `${t('Впритык')} · ${t('рек.')} ${af.ctx}` : t('Впритык по VRAM'),
        }
        if (af.kv) {
          out['--kv'] = { level: 'warn', text: `${t('рек.')} ${af.kv}` }
        }
      }
      return out
    }

    if (isNo) {
      out['--ctx-size'] = {
        level: 'bad',
        text: af.ctx ? `${t('Не влезет')} · ${t('рек.')} ${af.ctx}` : t('Снизьте ctx'),
      }
      out['--n-gpu-layers'] = {
        level: 'bad',
        text: af.ngl != null ? `${t('Не влезет')} · ${t('рек.')} ${af.ngl}` : t('Снизьте -ngl'),
      }
      if (af.n_cpu_moe != null) {
        out['--n-cpu-moe'] = { level: 'warn', text: `${t('рек.')} ${af.n_cpu_moe}` }
      }
    } else if (fit === 'tight') {
      out['--ctx-size'] = {
        level: 'warn',
        text: af.ctx ? `${t('Впритык')} · ${t('рек.')} ${af.ctx}` : t('Впритык по VRAM'),
      }
      out['--n-gpu-layers'] = {
        level: 'warn',
        text: af.ngl != null ? `${t('Частичный offload')} · ${t('рек.')} ${af.ngl}` : t('Частичный offload'),
      }
      if (!p.args['--cache-type-k']) {
        out['--cache-type-k'] = { level: 'warn', text: t('q8_0 сэкономит VRAM') }
      }
      if (!p.args['--cache-type-v']) {
        out['--cache-type-v'] = { level: 'warn', text: t('q8_0 сэкономит VRAM') }
      }
    } else if (fit === 'good') {
      out['--n-gpu-layers'] = { level: 'ok', text: t('Полностью в GPU') }
    }
    return out
  })

  function blank() {
    return {
      id: '',
      name: '',
      model_id: '',
      backend_id: '',
      args: {},
      extra_args: '',
      system_prompt: '',
      system_prompt_append: false,
      env: {},
      devices: [],
      mmproj_id: null,
      draft_model_id: null,
      lora_ids: [],
      ttl: null,
      pinned: false,
      autostart: false,
      required_features: [],
      group: '',
      icon: null,
      color: null,
      hotkey: null,
      order: 0,
      notes: '',
    }
  }

  function onWinClick(e: MouseEvent) {
    if (showMoreMenu && menuWrap && !menuWrap.contains(e.target as Node)) showMoreMenu = false
  }
  function onWinKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && showMoreMenu) showMoreMenu = false
  }

  onMount(async () => {
    try {
      const [m, b, a] = await Promise.all([api.get('/api/models'), api.get('/api/backends'), api.get('/api/aliases')])
      models = m.sort((x: any, y: any) => x.file_name.localeCompare(y.file_name))
      backends = b
      aliases = a
      let pr: any
      if (isNew) {
        pr = blank()
        pr.backend_id = b.find((x: any) => x.is_default)?.id || b[0]?.id || ''
        const qm = new URLSearchParams(app.route.split('?')[1] || '').get('model')
        if (qm) pr.model_id = qm
        const d = sessionStorage.getItem('lll_draft')
        if (d) {
          sessionStorage.removeItem('lll_draft')
          const r = JSON.parse(d)
          pr.backend_id = r.backend_id
          pr.args = r.imported.args || {}
          pr.extra_args = r.imported.extra_args || ''
          pr.env = r.imported.env || {}
          pr.model_id = r.model_id || ''
          pr.mmproj_id = r.mmproj_id || null
          pr.draft_model_id = r.draft_model_id || null
          pr.lora_ids = r.lora_ids || []
          if (r.imported.devices?.length) pr.devices = r.imported.devices
          ignored = r.imported.ignored || []
          if (!r.model_id && r.imported.model_path) app.toast('warning', t('Модель не найдена среди известных'), r.imported.model_path + '\n' + t('Добавьте папку с ней в «Модели» или выберите вручную.'))
        } else {
          const defBk = b.find((x: any) => x.id === pr.backend_id)
          if (defBk?.engine === 'rusting_strata' && defBk.kind !== 'cpu' && Object.keys(pr.args).length === 0) {
            pr.args['--gpu'] = true
          }
        }
        const mm = models.find((x) => x.id === pr.model_id)
        if (mm) pr.name = mm.alias
      } else {
        pr = await api.get('/api/presets/' + id)
        const pa = a.find((x: any) => x.target_type === 'preset' && x.target_id === id && x.is_primary)
        alias = origAlias = pa?.name || ''
      }
      if (pr.mmproj_id === '') pr.mmproj_id = 'none'
      envText = Object.entries(pr.env || {}).map(([k, v]) => `${k}=${v}`).join('\n')
      p = pr
    } catch (e) { app.err(e) }
  })

  // load schema when backend changes
  $effect(() => {
    const bid = p?.backend_id
    if (!bid) return
    api.get(`/api/backends/${bid}/schema`).then((s) => (schema = s)).catch(() => (schema = { params: [] }))
  })

  // debounced estimate + command preview
  let timer: any
  $effect(() => {
    if (!p) return
    const snap = JSON.stringify(p)
    untrack(() => {
      clearTimeout(timer)
      timer = setTimeout(() => refresh(JSON.parse(snap)), 350)
    })
  })
  async function refresh(pr: any) {
    if (!pr.model_id || !pr.backend_id) { mem = null; cmd = null; return }
    try { mem = await api.post('/api/memory/estimate', { preset: pr }); memErr = '' } catch (e: any) { memErr = e.message; mem = null }
    try { cmd = await api.post('/api/preview-command', pr) } catch { cmd = null }
  }

  function keyFor(flag: string): string {
    const d = schema.params.find((x: any) => x.id === flag || x.flags.includes(flag) || x.neg_flag === flag)
    return d?.id || flag
  }
  function setArg(k: string, v: any) {
    if (v === undefined) delete p.args[k]
    else p.args[k] = v
    dirty = true
  }
  function applyFit(kind: string) {
    const a = mem?.autofit
    if (!a) return
    if (kind === 'ngl' && a.ngl != null) setArg(keyFor('--n-gpu-layers'), a.ngl)
    if (kind === 'ctx' && a.ctx != null) setArg(keyFor(isStrata ? '--ctx' : '--ctx-size'), a.ctx)
    if (kind === 'kv' && a.kv) setArg(keyFor('--kv'), a.kv)
    if (kind === 'moe' && a.n_cpu_moe != null) setArg(keyFor('--n-cpu-moe'), a.n_cpu_moe)
    if (kind === 'split' && a.tensor_split) setArg(keyFor('--tensor-split'), a.tensor_split.map((x: number) => +x.toFixed(2)).join(','))
  }
  function onBackendChange() {
    const bk = backends.find((b) => b.id === p.backend_id)
    if (isNew && bk?.engine === 'rusting_strata' && bk.kind !== 'cpu' && Object.keys(p.args || {}).length === 0) {
      p.args['--gpu'] = true
    }
    dirty = true
  }
  function setNumArg(k: string, raw: string, isFloat = false) {
    const s = raw.trim()
    if (!s) setArg(k, undefined)
    else {
      const n = isFloat ? Number.parseFloat(s) : Number.parseInt(s, 10)
      if (!Number.isNaN(n)) setArg(k, n)
    }
  }
  function onModel() {
    if (!p.name && model) p.name = model.alias
    dirty = true
  }
  function parseEnv() {
    const env: Record<string, string> = {}
    for (const line of envText.split('\n')) {
      const i = line.indexOf('=')
      if (i > 0) env[line.slice(0, i).trim()] = line.slice(i + 1).trim()
    }
    p.env = env
    dirty = true
  }
  function toggleDev(d: string) {
    p.devices = p.devices.includes(d) ? p.devices.filter((x: string) => x !== d) : [...p.devices, d]
    dirty = true
  }

  async function save(andStart = false) {
    if (!p.name.trim()) return app.toast('error', t('Укажите название'))
    if (!p.model_id) return app.toast('error', t('Выберите модель'))
    if (!p.backend_id) return app.toast('error', t('Выберите сборку'))
    parseEnv()
    saving = true
    try {
      const saved = isNew ? await api.post('/api/presets', p) : await api.put('/api/presets/' + p.id, p)
      const a = alias.trim()
      if (a && a !== origAlias) {
        await api.post('/api/aliases', { name: a, target_type: 'preset', target_id: saved.id, is_primary: true })
        origAlias = a
      } else if (!a && origAlias) {
        await api.del('/api/aliases?name=' + encodeURIComponent(origAlias))
        origAlias = ''
      }
      p = saved
      dirty = false
      app.toast('success', t('Сохранено'), inst && isAlive(inst.state) ? t('Перезапустите пресет, чтобы применить изменения') : '')
      if (isNew) app.go('/presets/' + saved.id)
      if (andStart) {
        if (inst && isAlive(inst.state)) await stopPreset(saved.id)
        await startPreset(saved.id, saved.name)
      }
    } catch (e) { app.err(e, t('Не удалось сохранить')) } finally { saving = false }
  }
  async function clonePreset() {
    showMoreMenu = false
    try { const c = await api.post(`/api/presets/${p.id}/clone`); app.go('/presets/' + c.id) } catch (e) { app.err(e) }
  }
  async function del() {
    showMoreMenu = false
    if (!(await confirmDlg(t('Удалить пресет?'), p.name, { danger: true, ok: t('Удалить') }))) return
    try { await api.del('/api/presets/' + p.id); app.go('/presets') } catch (e) { app.err(e) }
  }
  async function showHistory() {
    showMoreMenu = false
    try { history = await api.get(`/api/presets/${p.id}/history`) } catch (e) { app.err(e) }
  }
  async function restore(v: number) {
    try { p = await api.post(`/api/presets/${p.id}/restore/${v}`); history = null; dirty = false; app.toast('success', t('Версия восстановлена')) } catch (e) { app.err(e) }
  }
  async function calibrate() {
    showMoreMenu = false
    try { const r = await api.post(`/api/presets/${p.id}/calibrate`); app.toast('success', t('Калибровка сохранена'), r.message || ''); refresh(p) } catch (e) { app.err(e) }
  }
</script>

<svelte:window onbeforeunload={(e) => { if (dirty) e.preventDefault() }} onclick={onWinClick} onkeydown={onWinKey} />

{#if !p}
  <div class="empty"><span class="spin"></span></div>
{:else}
  <div class="page-hd">
    <a href="#/presets" class="muted row nw" style="gap:4px"><Icon name="chevron-left" size={16} /> {t('Пресеты')}</a>
    <h1 style="margin:0 4px">{isNew ? t('Новый пресет') : p.name}</h1>
    {#if isStrata}<span class="badge strata">RustingStrata</span>{/if}
    {#if inst}<span class="badge {stateCls(inst.state)}">{stateTxt(inst.state)}</span>{/if}
    {#if !isNew}<span class="dim small tabular">v{p.version}</span>{/if}
    {#if dirty}<span class="badge warn">{t('Есть несохранённые изменения')}</span>{/if}
    <span class="sp"></span>
    {#if !isNew && inst && isAlive(inst.state)}
      <button onclick={() => stopPreset(p.id)}><Icon name="stop" size={14} /> {t('Стоп')}</button>
    {/if}
    <button disabled={saving} onclick={() => save(false)}>{t('Сохранить')}</button>
    <button class="primary" disabled={saving} onclick={() => save(true)}>
      <Icon name="play" size={14} />
      {inst && isAlive(inst.state) ? t('Сохранить и перезапустить') : t('Сохранить и запустить')}
    </button>
    {#if !isNew}
      <div class="menu-wrap" bind:this={menuWrap}>
        <button
          aria-haspopup="menu"
          aria-expanded={showMoreMenu}
          aria-label={t('Ещё')}
          title={t('Ещё')}
          onclick={() => (showMoreMenu = !showMoreMenu)}
        >
          <Icon name="more" size={16} />
        </button>
        {#if showMoreMenu}
          <div class="menu-pop" role="menu">
            <button role="menuitem" onclick={showHistory}><Icon name="history" size={14} /> {t('История версий')}</button>
            {#if inst && isAlive(inst.state) && !isStrata}
              <button role="menuitem" onclick={calibrate} title={t('Сравнить оценку с фактическим потреблением VRAM и уточнить коэффициент')}>
                <Icon name="sparkles" size={14} /> {t('Калибровать VRAM')}
              </button>
            {/if}
            <button role="menuitem" onclick={clonePreset}><Icon name="clone" size={14} /> {t('Клонировать')}</button>
            <div class="sep"></div>
            <button role="menuitem" class="danger" onclick={del}><Icon name="trash" size={14} /> {t('Удалить')}</button>
          </div>
        {/if}
      </div>
    {/if}
  </div>

  {#if ignored.length}
    <div class="alert warn" style="margin-bottom:12px">
      {t('Не распознано при импорте (перенесено в доп. аргументы)')}: <code>{ignored.join(' ')}</code>
    </div>
  {/if}

  <div class="grid split-rail">
    <div class="col" style="gap:14px;min-width:0">
      <!-- Section 1: Server Load Config -->
      <div class="card">
        <div class="row" style="margin-bottom:12px">
          <h3 style="margin:0">{t('Конфигурация загрузки сервера')}</h3>
          <span class="badge">{t('требует перезапуска')}</span>
        </div>
        <div class="grid g2">
          <label class="field">
            <span>{t('Название')}</span>
            <input bind:value={p.name} oninput={() => (dirty = true)} />
          </label>
          <div class="field">
            <label class="field">
              <span>{t('Алиас для API (model)')}</span>
              <input bind:value={alias} placeholder={model?.alias || 'qwen3-30b'} oninput={() => (dirty = true)} />
            </label>
            <span class="hint">{t('Имя, по которому клиенты обращаются к модели через роутер')}</span>
          </div>
          <div class="field">
            <label class="field">
              <span>{t('Модель')}</span>
              <select bind:value={p.model_id} onchange={onModel}>
                <option value="">—</option>
                {#each mainModels as m}<option value={m.id}>{m.file_name} ({bytes(m.size)}){m.missing ? ' ⚠' : ''}</option>{/each}
              </select>
            </label>
            {#if model}
              <span class="hint tabular">{model.info.arch} · {model.info.size_label || ''} · {model.info.file_type || ''} · ctx max {model.info.ctx_max || '?'} · {model.info.n_layers} {t('слоёв')}{model.info.n_expert ? ` · MoE ${model.info.n_expert_used}/${model.info.n_expert}` : ''}</span>
            {/if}
          </div>
          <div class="field">
            <label class="field">
              <span>{t('Движок')}</span>
              <select bind:value={p.backend_id} onchange={onBackendChange}>
                {#each backends as b}<option value={b.id}>{b.name} {b.version ? `(${b.version})` : ''}</option>{/each}
              </select>
            </label>
            {#if backend?.features?.filter((f: string) => !f.startsWith('--')).length}
              <span class="hint">{t('Особенности')}: {backend.features.filter((f: string) => !f.startsWith('--')).join(', ')}</span>
            {/if}
          </div>
          {#if strataArchStatus === 'own_forward'}
            <div class="alert info small arch-banner">
              <Icon name="info" size={15} />
              <span>
                <b>{model?.info?.arch}</b>: {t('архитектура выполняется через own-forward в RustingStrata — 1 слот и greedy-сэмплинг (кроме Inkling 2). Лаунчер автоматически проксирует Anthropic /v1/messages.')}
              </span>
            </div>
          {:else if strataArchStatus === 'unsupported'}
            <div class="alert warn small arch-banner">
              <Icon name="warning" size={15} />
              <span>
                <b>{model?.info?.arch}</b>: {t('архитектура пока не поддерживается RustingStrata. Рекомендуется выбрать сборку llama.cpp.')}
              </span>
            </div>
          {/if}
          <label class="field">
            <span>mmproj ({t('зрение/аудио')})</span>
            <select bind:value={p.mmproj_id} onchange={() => (dirty = true)}>
              <option value={null}>{t('Авто (из настроек модели)')}</option>
              <option value="none">— {t('Без mmproj')}</option>
              {#each mmprojs as m}<option value={m.id}>{m.file_name}</option>{/each}
            </select>
          </label>
          <label class="field">
            <span>{t('Draft-модель (speculative)')}</span>
            <select bind:value={p.draft_model_id} onchange={() => (dirty = true)}>
              <option value={null}>—</option>
              {#each mainModels.filter((m) => m.id !== p.model_id) as m}<option value={m.id}>{m.file_name}</option>{/each}
            </select>
          </label>
        </div>
        {#if backend?.devices?.length}
          <div class="field" style="margin-top:12px">
            <span>{t('Устройства (пусто — все)')}</span>
            <div class="row">
              {#each backend.devices as d}
                <label class="chk dev">
                  <input type="checkbox" checked={p.devices.includes(d.id)} onchange={() => toggleDev(d.id)} />
                  <b>{d.id}</b>
                  <span class="dim small tabular">{d.name}{d.total_mib ? ` · ${(d.total_mib / 1024).toFixed(0)} ГиБ` : ''}</span>
                </label>
              {/each}
            </div>
          </div>
        {/if}
      </div>

      <!-- Section 2: Engine Parameters -->
      <div class="card">
        <div class="row" style="margin-bottom:10px">
          <h3 style="margin:0">{t('Параметры движка')}</h3>
          <span class="dim small tabular">{schema.params.length} {t('флагов из --help')}</span>
          <span class="sp"></span>
          <input class="psearch" placeholder={t('Поиск параметра…')} bind:value={psearch} />
        </div>

        <div class="row" style="margin-bottom:10px">
          <div class="seg-ctrl" role="tablist">
            <button type="button" role="tab" aria-selected={pmode === 'basic' && !psearch} class:on={pmode === 'basic' && !psearch} onclick={() => { pmode = 'basic'; psearch = '' }}>
              {t('Основные')}
            </button>
            <button type="button" role="tab" aria-selected={pmode === 'set' && !psearch} class:on={pmode === 'set' && !psearch} onclick={() => { pmode = 'set'; psearch = '' }}>
              {t('Изменённые')} <span class="tabular">({setCount})</span>
            </button>
            <button type="button" role="tab" aria-selected={pmode === 'all' && !psearch} class:on={pmode === 'all' && !psearch} onclick={() => { pmode = 'all'; psearch = '' }}>
              {t('Все флаги')}
            </button>
          </div>
        </div>

        {#if pmode === 'all' && !psearch && groups.length > 0}
          <div class="tabs">
            {#each groups as g}
              <button type="button" class:on={activeGroup === g} onclick={() => (pgroup = g)}>{t(g)}</button>
            {/each}
          </div>
        {/if}

        {#if isStrata && pmode === 'basic' && !psearch}
          <div class="strata-panel col">
            <div class="strata-sec">
              <div class="strata-hd">
                <b>{t('GPU / Compute')}</b>
                <span class="badge strata">RustingStrata</span>
              </div>
              <div class="grid g2">
                <div class="col" style="gap:6px">
                  <label class="chk">
                    <input
                      type="checkbox"
                      checked={Boolean(p.args['--gpu'])}
                      onchange={(e) => setArg('--gpu', e.currentTarget.checked ? true : undefined)}
                    />
                    <span><b>--gpu</b> · {t('Ускорение на GPU')}</span>
                  </label>
                  {#if !p.args['--gpu']}
                    <label class="chk small">
                      <input
                        type="checkbox"
                        checked={Boolean(p.args['--fast-cpu'])}
                        onchange={(e) => setArg('--fast-cpu', e.currentTarget.checked ? true : undefined)}
                      />
                      <span><code>--fast-cpu</code> · {t('Быстрый CPU-путь')}</span>
                    </label>
                  {/if}
                </div>
                <label class="field">
                  <span>{t('Бэкенд')} (<code>--backend</code>)</span>
                  <select
                    value={p.args['--backend'] ?? ''}
                    onchange={(e) => setArg('--backend', e.currentTarget.value || undefined)}
                  >
                    <option value="">{t('Авто (CUDA→Vulkan)')}</option>
                    <option value="cuda">CUDA</option>
                    <option value="vulkan">Vulkan</option>
                    <option value="hip">HIP</option>
                  </select>
                </label>
                <label class="field">
                  <span>{t('Потоки CPU')} (<code>--threads</code>)</span>
                  <input
                    type="number"
                    min="1"
                    value={p.args['--threads'] ?? ''}
                    placeholder={t('авто')}
                    onchange={(e) => setNumArg('--threads', e.currentTarget.value)}
                  />
                </label>
              </div>
            </div>

            <div class="strata-sec">
              <div class="strata-hd">
                <b>{t('MoE и память')}</b>
                {#if mem?.estimate?.moe_vram_pct != null}
                  <span class="badge {mem.estimate.moe_vram_pct >= 70 ? 'ok' : mem.estimate.moe_vram_pct >= 30 ? 'warn' : 'bad'} tabular">
                    {t('MoE в VRAM')}: {Math.round(mem.estimate.moe_vram_pct)}%
                  </span>
                {/if}
              </div>
              <div class="grid g2">
                <label class="field">
                  <span>{t('Запас VRAM, МБ')} (<code>--vram-margin</code>)</span>
                  <input
                    type="number"
                    min="0"
                    step="64"
                    value={p.args['--vram-margin'] ?? ''}
                    placeholder="512"
                    onchange={(e) => setNumArg('--vram-margin', e.currentTarget.value)}
                  />
                </label>
                <label class="field">
                  <span>{t('Кэш диалогов в RAM, МБ')} (<code>--cache-ram</code>)</span>
                  <input
                    type="number"
                    min="0"
                    step="256"
                    value={p.args['--cache-ram'] ?? ''}
                    placeholder="4096"
                    onchange={(e) => setNumArg('--cache-ram', e.currentTarget.value)}
                  />
                </label>
                <label class="field">
                  <span>{t('Пропуск хвоста экспертов')} (<code>--tail-skip</code>)</span>
                  <input
                    type="number"
                    min="0"
                    value={p.args['--tail-skip'] ?? ''}
                    placeholder="0"
                    onchange={(e) => setNumArg('--tail-skip', e.currentTarget.value)}
                  />
                  <span class="hint">{t('Ускоряет MoE ценой небольшого снижения качества')}</span>
                </label>
                <div class="col" style="gap:6px;justify-content:center">
                  <label class="chk small">
                    <input
                      type="checkbox"
                      checked={Boolean(p.args['--fixed-experts'])}
                      onchange={(e) => setArg('--fixed-experts', e.currentTarget.checked ? true : undefined)}
                    />
                    <span><code>--fixed-experts</code> · {t('Фиксировать кэш экспертов')}</span>
                  </label>
                  <label class="chk small">
                    <input
                      type="checkbox"
                      checked={Boolean(p.args['--arena'])}
                      onchange={(e) => setArg('--arena', e.currentTarget.checked ? true : undefined)}
                    />
                    <span><code>--arena</code> · {t('Загрузить веса целиком в RAM')}</span>
                  </label>
                  <label class="chk small">
                    <input
                      type="checkbox"
                      checked={Boolean(p.args['--prefill-cpu'])}
                      onchange={(e) => setArg('--prefill-cpu', e.currentTarget.checked ? true : undefined)}
                    />
                    <span><code>--prefill-cpu</code> · {t('Prefill на CPU')}</span>
                  </label>
                </div>
              </div>
            </div>

            <div class="strata-sec">
              <div class="strata-hd">
                <b>{t('Контекст и KV-кэш')}</b>
                {#if paramHints['--ctx']}
                  <span class="badge {paramHints['--ctx'].level}">{paramHints['--ctx'].text}</span>
                {/if}
              </div>
              <div class="grid g2">
                <div class="field">
                  <label class="field">
                    <span>{t('Контекст')} (<code>--ctx</code>)</span>
                    <input
                      type="number"
                      min="256"
                      step="256"
                      value={p.args['--ctx'] ?? ''}
                      placeholder="4096"
                      onchange={(e) => setNumArg('--ctx', e.currentTarget.value)}
                    />
                  </label>
                  <div class="row" style="gap:4px;margin-top:4px">
                    {#each STRATA_CTX_PRESETS as cval}
                      <button
                        type="button"
                        class="chip tiny"
                        class:on={Number(p.args['--ctx']) === cval}
                        onclick={() => setArg('--ctx', cval)}
                      >{cval >= 1024 ? `${cval / 1024}k` : cval}</button>
                    {/each}
                  </div>
                </div>
                <label class="field">
                  <span>{t('Тип KV-кэша')} (<code>--kv</code>)</span>
                  <select
                    value={p.args['--kv'] ?? ''}
                    onchange={(e) => setArg('--kv', e.currentTarget.value || undefined)}
                  >
                    <option value="">{t('по умолчанию')} (f16)</option>
                    <option value="f16">f16</option>
                    <option value="q8">q8</option>
                    <option value="q4">q4</option>
                    <option value="q2">q2</option>
                    <option value="turbo4">turbo4 (CUDA)</option>
                    <option value="turbo4-3">turbo4-3 (CUDA)</option>
                    <option value="turbo3">turbo3 (CUDA)</option>
                    <option value="turbo2">turbo2 (CUDA)</option>
                  </select>
                  {#if paramHints['--kv']}
                    <span class="hint {paramHints['--kv'].level}">{paramHints['--kv'].text}</span>
                  {/if}
                </label>
                <label class="field">
                  <span>{t('Параллельные слоты')} (<code>--parallel</code>)</span>
                  <input
                    type="number"
                    min="1"
                    value={p.args['--parallel'] ?? ''}
                    placeholder="1"
                    onchange={(e) => setNumArg('--parallel', e.currentTarget.value)}
                  />
                </label>
                <label class="field">
                  <span>{t('Размер чанка prefill')} (<code>--chunk</code>)</span>
                  <input
                    type="number"
                    min="64"
                    step="64"
                    value={p.args['--chunk'] ?? ''}
                    placeholder={t('по умолчанию')}
                    onchange={(e) => setNumArg('--chunk', e.currentTarget.value)}
                  />
                </label>
              </div>
            </div>

            <div class="strata-sec">
              <div class="strata-hd"><b>{t('Speculative (MTP)')}</b></div>
              <div class="grid g3">
                <label class="field">
                  <span>MTP (<code>--mtp</code>)</span>
                  <input
                    type="number"
                    min="0"
                    max="4"
                    value={p.args['--mtp'] ?? ''}
                    placeholder={t('авто')}
                    onchange={(e) => setNumArg('--mtp', e.currentTarget.value)}
                  />
                  <span class="hint">{t('0 = выкл, пусто = калибровка, 1..4')}</span>
                </label>
                <label class="field">
                  <span>{t('MTP-модель')} (<code>--mtp-model</code>)</span>
                  <input
                    value={p.args['--mtp-model'] ?? ''}
                    placeholder={t('путь к GGUF')}
                    onchange={(e) => setArg('--mtp-model', e.currentTarget.value.trim() || undefined)}
                  />
                </label>
                <label class="field">
                  <span>{t('Тип спекуляции')} (<code>--spec-type</code>)</span>
                  <select
                    value={p.args['--spec-type'] ?? ''}
                    onchange={(e) => setArg('--spec-type', e.currentTarget.value || undefined)}
                  >
                    <option value="">{t('по умолчанию')}</option>
                    <option value="none">none</option>
                    <option value="suffix">suffix</option>
                    <option value="ngram-simple">ngram-simple</option>
                    <option value="ngram-cache">ngram-cache</option>
                  </select>
                </label>
              </div>
            </div>

            <div class="strata-sec">
              <div class="strata-hd"><b>{t('Сэмплинг и thinking')}</b></div>
              <div class="grid g2">
                <label class="field">
                  <span>Thinking (<code>--think</code>)</span>
                  <select
                    value={p.args['--think'] === undefined ? '' : String(p.args['--think'])}
                    onchange={(e) => setArg('--think', e.currentTarget.value || undefined)}
                  >
                    <option value="">{t('по умолчанию')}</option>
                    <option value="true">true</option>
                    <option value="false">false</option>
                  </select>
                </label>
                <label class="field">
                  <span>{t('Сохранять thinking')} (<code>--preserve-thinking</code>)</span>
                  <select
                    value={p.args['--preserve-thinking'] === undefined ? '' : String(p.args['--preserve-thinking'])}
                    onchange={(e) => setArg('--preserve-thinking', e.currentTarget.value || undefined)}
                  >
                    <option value="">{t('по умолчанию')}</option>
                    <option value="true">true</option>
                    <option value="false">false</option>
                  </select>
                </label>
                <label class="field">
                  <span>{t('Бюджет thinking')} (<code>--thinking-budget</code>)</span>
                  <input
                    type="number"
                    min="0"
                    step="256"
                    value={p.args['--thinking-budget'] ?? ''}
                    placeholder={t('без лимита')}
                    onchange={(e) => setNumArg('--thinking-budget', e.currentTarget.value)}
                  />
                </label>
                <label class="field">
                  <span>{t('Температура')} (<code>--temp</code>)</span>
                  <input
                    type="number"
                    min="0"
                    max="2"
                    step="0.05"
                    value={p.args['--temp'] ?? ''}
                    placeholder="0.7"
                    onchange={(e) => setNumArg('--temp', e.currentTarget.value, true)}
                  />
                </label>
              </div>
            </div>
          </div>
        {:else if schema.params.length === 0}
          <div class="alert warn">{t('Схема параметров недоступна — пересканируйте сборку.')}</div>
        {:else if visible.length === 0}
          <div class="small muted" style="padding:14px 4px">
            {psearch ? t('Параметры по запросу не найдены.') : pmode === 'set' ? t('Нет изменённых параметров — используются значения по умолчанию.') : t('Нет параметров в этой категории.')}
          </div>
        {:else}
          <div class="params">
            {#each visible as d (d.id)}
              <ParamField def={d} value={p.args[d.id]} hint={paramHints[d.id] || null} onchange={(v) => setArg(d.id, v)} />
            {/each}
          </div>
        {/if}

        {#if unknownArgs.length}
          <div class="alert warn small" style="margin-top:10px">
            {t('Флаги не поддерживаются этой сборкой')}:
            {#each unknownArgs as k}
              <code>{k}</code>
              <button class="ghost sm" aria-label={t('Удалить')} onclick={() => setArg(k, undefined)}><Icon name="x" size={12} /></button>
            {/each}
          </div>
        {/if}

        <details class="extra-det" open={Boolean(p.extra_args || envText)}>
          <summary class="small muted row">
            <Icon name="chevron-right" size={14} class="sum-ico" />
            <span>{t('Дополнительные аргументы и переменные окружения')}</span>
          </summary>
          <div class="grid g2" style="margin-top:10px">
            <label class="field">
              <span>{t('Дополнительные аргументы')}</span>
              <textarea rows="3" bind:value={p.extra_args} oninput={() => (dirty = true)} placeholder="--some-new-flag 1"></textarea>
              <span class="hint">{t('Добавляются в конец команды как есть')}</span>
            </label>
            <label class="field">
              <span>{t('Переменные окружения')}</span>
              <textarea rows="3" bind:value={envText} onchange={parseEnv} placeholder="GGML_CUDA_ENABLE_UNIFIED_MEMORY=1"></textarea>
            </label>
          </div>
        </details>
      </div>

      <!-- Section 3: Router & Prompt Policy -->
      <div class="card col" style="gap:12px">
        <div class="row">
          <h3 style="margin:0">{t('Политика роутера и промпта')}</h3>
          <span class="badge ok">{t('применяется без перезапуска')}</span>
        </div>

        <div class="field" style="max-width:300px">
          <label class="field">
            <span>{t('Выгружать при простое, сек')}</span>
            <input type="number" min="0" value={p.ttl ?? ''} placeholder={t('по умолчанию')} onchange={(e) => { const v = e.currentTarget.value; p.ttl = v === '' ? null : +v; dirty = true }} />
          </label>
          <span class="hint">0 — {t('никогда')}</span>
        </div>

        <div class="col" style="gap:8px">
          <label class="field">
            <span>{t('Инструкции для модели')}</span>
            <textarea rows="5" bind:value={p.system_prompt} oninput={() => (dirty = true)} placeholder={t('Пусто — не добавлять инструкции пресета')} style="font-family:inherit"></textarea>
          </label>
          <label class="switch">
            <input type="checkbox" bind:checked={p.system_prompt_append} onchange={() => (dirty = true)} />
            {t('Добавлять к промпту клиента')}
          </label>
          <div class="hint small muted">
            {p.system_prompt_append
              ? t('Сначала инструкции пресета, затем системный промпт чата или API-клиента. Оба сохраняются.')
              : t('Промпт пресета используется, только если чат или API-клиент не передал свой системный промпт.')}
          </div>
          <div class="small dim">{t('Применяется к следующему запросу через лаунчер без перезапуска модели.')}</div>
        </div>

        <div class="grid g2">
          <label class="field">
            <span>{t('Группа')}</span>
            <input bind:value={p.group} oninput={() => (dirty = true)} />
          </label>
          <div class="field">
            <span>{t('Иконка / цвет')}</span>
            <div class="row nw">
              <input style="width:64px" bind:value={p.icon} oninput={() => (dirty = true)} placeholder="🧠" aria-label={t('Иконка')} />
              <input type="color" value={p.color || '#7c8cff'} onchange={(e) => { p.color = e.currentTarget.value; dirty = true }} style="width:44px;height:34px;padding:2px" aria-label={t('Цвет')} />
              {#if p.color}<button type="button" class="ghost sm" aria-label={t('Сбросить цвет')} onclick={() => { p.color = null; dirty = true }}><Icon name="x" size={14} /></button>{/if}
            </div>
          </div>
        </div>

        <div class="row" style="gap:18px">
          <label class="chk"><input type="checkbox" bind:checked={p.pinned} onchange={() => (dirty = true)} /> {t('Закреплён (не выгружать)')}</label>
          <label class="chk"><input type="checkbox" bind:checked={p.autostart} onchange={() => (dirty = true)} /> {t('Запускать при старте лаунчера')}</label>
        </div>

        <label class="field">
          <span>{t('Заметки')}</span>
          <textarea rows="2" bind:value={p.notes} oninput={() => (dirty = true)} style="font-family:inherit"></textarea>
        </label>
      </div>
    </div>

    <!-- Sticky Right Rail -->
    <div class="side col" style="gap:14px;min-width:0">
      <div class="card">
        <div class="row">
          <h3 style="margin:0">{t('Память')}</h3>
          <span class="sp"></span>
          {#if mem?.running}<span class="badge info">{t('запущен')}</span>{/if}
        </div>
        {#if memErr}<div class="alert bad small" style="margin-top:8px">{memErr}</div>{/if}
        {#if mem}
          <div style="margin-top:10px"><MemBar est={mem.estimate} /></div>
          <div class="row" style="margin-top:12px">
            {#if isStrata}
              {#if mem.autofit.ctx != null}<button class="sm" onclick={() => applyFit('ctx')}>{t('макс.')} --ctx {mem.autofit.ctx}</button>{/if}
              {#if mem.autofit.kv}<button class="sm" onclick={() => applyFit('kv')}>--kv {mem.autofit.kv}</button>{/if}
            {:else}
              {#if mem.autofit.ngl != null}<button class="sm" onclick={() => applyFit('ngl')}>-ngl {mem.autofit.ngl}</button>{/if}
              {#if mem.autofit.ctx != null}<button class="sm" onclick={() => applyFit('ctx')}>{t('макс.')} ctx {mem.autofit.ctx}</button>{/if}
              {#if mem.autofit.n_cpu_moe != null}<button class="sm" onclick={() => applyFit('moe')}>--n-cpu-moe {mem.autofit.n_cpu_moe}</button>{/if}
              {#if mem.autofit.tensor_split}<button class="sm" onclick={() => applyFit('split')}>split {mem.autofit.tensor_split.map((x: number) => x.toFixed(2)).join(',')}</button>{/if}
            {/if}
          </div>
          <div class="tiny dim" style="margin-top:6px">{t('Кнопки подбирают максимум, который влезает с запасом.')}</div>
        {:else if !memErr}
          <div class="dim small" style="margin-top:8px">{t('Выберите модель и сборку')}</div>
        {/if}
      </div>

      {#if cmd}
        <div class="card">
          <div class="row">
            <h3 style="margin:0">{t('Команда')}</h3>
            <span class="sp"></span>
            <select bind:value={shell} style="padding:2px 6px" aria-label={t('Формат команды')}>
              <option value="cmd">cmd</option>
              <option value="powershell">PowerShell</option>
            </select>
            <button class="sm" aria-label={t('Копировать команду')} title={t('Копировать команду')} onclick={() => { copy(cmd[shell]); app.toast('success', t('Скопировано')) }}>
              <Icon name="copy" size={14} />
            </button>
          </div>
          <pre style="margin-top:8px;max-height:260px">{cmd[shell]}</pre>
          {#each cmd.warnings as w}<div class="alert warn small" style="margin-top:6px">{w}</div>{/each}
        </div>
      {/if}

      {#if inst?.error_hint || inst?.error}
        <div class="alert bad small">{inst.error_hint || inst.error}</div>
      {/if}
    </div>
  </div>
{/if}

{#if history}
  <Modal title={t('История версий')} onclose={() => (history = null)}>
    {#if history.length === 0}<div class="empty">{t('Нет сохранённых версий')}</div>{/if}
    <div class="table-wrapper">
      <table>
        <tbody>
          {#each history as h}
            <tr>
              <td class="num">v{h.version}</td>
              <td class="small muted num">{date(h.updated_at)}</td>
              <td class="small mono ell" style="max-width:320px">{Object.entries(h.args).map(([k, v]) => `${k} ${v}`).join(' ')}</td>
              <td><button class="sm" onclick={() => restore(h.version)}>{t('Восстановить')}</button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </Modal>
{/if}

<style>
  .side { position: sticky; top: 12px; }
  .params {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(260px, 100%), 1fr));
    gap: 6px;
  }
  .psearch { flex: 1; min-width: 140px; max-width: 260px; width: 100%; }
  .dev { padding: 6px 10px; border: 1px solid var(--line); border-radius: 7px; }
  .extra-det { margin-top: 12px; padding-top: 10px; border-top: 1px solid var(--line); }
  .extra-det summary { cursor: pointer; list-style: none; }
  .extra-det summary::-webkit-details-marker { display: none; }
  .extra-det[open] > summary :global(.sum-ico) { transform: rotate(90deg); }
  .extra-det summary :global(.sum-ico) { transition: transform 0.15s; flex: none; }
  .arch-banner { grid-column: 1 / -1; display: flex; align-items: flex-start; gap: 8px; }
  .strata-panel { gap: 10px; }
  .strata-sec {
    background: var(--bg3);
    border: 1px solid var(--line);
    border-radius: var(--r);
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .strata-hd {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 13px;
  }
  @media (max-width: 1024px) {
    .side { position: static; }
  }
  @media (max-width: 760px) {
    .strata-sec :global(.g2),
    .strata-sec :global(.g3) {
      grid-template-columns: 1fr;
    }
  }
</style>
