<script module lang="ts">
  const MAX_HIST = 30
  const telemetry = $state<{
    gpuVramPct: Record<number, number[]>
    ramPct: number[]
    cpuPct: number[]
    lastTs: number
  }>({
    gpuVramPct: {},
    ramPct: [],
    cpuPct: [],
    lastTs: 0,
  })
</script>

<script lang="ts">
  import { onMount } from 'svelte'
  import { api } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { bytes, ago, dur, pct, copy } from '../lib/fmt'
  import { startPreset, stopPreset, stateCls, stateTxt, isAlive } from '../lib/actions'
  import Icon from '../components/Icon.svelte'
  import EmptyState from '../components/EmptyState.svelte'
  import Sparkline from '../components/Sparkline.svelte'

  let presets = $state<any[]>([])
  let aliases = $state<any[]>([])
  let backends = $state<any[]>([])
  let reqs = $state<any[]>([])
  let busy = $state<Record<string, boolean>>({})
  let updates = $state<any[]>([])
  let gameBusy = $state(false)
  let reqLoading = $state(false)
  let mounted = $state(false)
  let nowSec = $state(Math.floor(Date.now() / 1000))
  let prevTotalReqs = -1

  const insts = $derived(Object.values(app.instances).sort((a: any, b: any) => (b.started_at || 0) - (a.started_at || 0)) as any[])
  const runningCount = $derived(insts.filter((i) => isAlive(i.state)).length)
  const activeReqs = $derived(insts.reduce((s, i) => s + (i.active_requests || 0), 0))
  const totalReqs = $derived(insts.reduce((s, i) => s + (i.requests_total || 0), 0))

  const host = $derived(app.status.router_bind === '127.0.0.1' ? '127.0.0.1' : app.status.lan_ip || location.hostname)
  const routerPort = $derived(app.status.router_port || 8080)
  const openaiUrl = $derived(`http://${host}:${routerPort}/v1`)
  const anthropicUrl = $derived(`http://${host}:${routerPort}/v1/messages`)

  const backendMap = $derived(Object.fromEntries(backends.map((b: any) => [b.id, b])) as Record<string, any>)

  const activeJobs = $derived(
    Object.values(app.jobs).filter((j: any) => j && ['running', 'queued', 'pending', 'downloading'].includes(j.status)) as any[],
  )
  const activeDownloads = $derived(
    Object.values(app.downloads).filter((d: any) => d && ['running', 'queued', 'downloading'].includes(d.status)) as any[],
  )

  const sortedPresets = $derived.by(() => {
    return [...presets].sort((a, b) => {
      const ia = app.instances[a.id]
      const ib = app.instances[b.id]
      const ra = ia && isAlive(ia.state) ? 2 : 0
      const rb = ib && isAlive(ib.state) ? 2 : 0
      const pa = (ia?.pinned ? 2 : 0) + (a.favorite ? 1 : 0)
      const pb = (ib?.pinned ? 2 : 0) + (b.favorite ? 1 : 0)
      if (rb + pb !== ra + pa) return rb + pb - (ra + pa)
      return (a.name || '').localeCompare(b.name || '')
    })
  })

  // Record hardware telemetry samples into module-level ring buffer when system snapshot timestamp advances
  $effect(() => {
    const sys = app.system
    if (!sys) return
    const ts = Number(sys.ts || 0)
    const hasData = (sys.gpus && sys.gpus.length > 0) || (sys.ram_total || 0) > 0
    if (!hasData) return
    if (ts > 0 && ts === telemetry.lastTs) return
    if (ts === 0 && telemetry.ramPct.length > 0) return

    telemetry.lastTs = ts || Date.now()
    const gpus = sys.gpus || []
    for (let idx = 0; idx < gpus.length; idx++) {
      const g = gpus[idx]
      const key = g.index ?? idx
      const v = pct(g.used_bytes || 0, g.total_bytes || 0)
      const prev = telemetry.gpuVramPct[key] || []
      telemetry.gpuVramPct[key] = [...prev, v].slice(-MAX_HIST)
    }
    const rPct = pct(sys.ram_used || 0, sys.ram_total || 0)
    telemetry.ramPct = [...telemetry.ramPct, rPct].slice(-MAX_HIST)
    const cPct = Math.min(100, Math.max(0, Number(sys.cpu_usage || 0)))
    telemetry.cpuPct = [...telemetry.cpuPct, cPct].slice(-MAX_HIST)
  })

  // Auto-refresh recent requests when total instance request counter increases
  $effect(() => {
    const cur = totalReqs
    if (!mounted) {
      prevTotalReqs = cur
      return
    }
    if (prevTotalReqs >= 0 && cur > prevTotalReqs) {
      prevTotalReqs = cur
      refreshReqs()
    } else {
      prevTotalReqs = cur
    }
  })

  function aliasesFor(i: any): string[] {
    const pid = i.preset_id || i.id
    const list = aliases
      .filter((a) => a.target_type === 'preset' && a.target_id === pid)
      .sort((a, b) => (b.is_primary ? 1 : 0) - (a.is_primary ? 1 : 0))
      .map((a) => a.name)
    if (!list.length && i.alias) return [i.alias]
    return list
  }

  function engineInfo(i: any): { engine: string; isStrata: boolean; backend: string } {
    const b = i.backend_id ? backendMap[i.backend_id] : null
    const isStrata = i.engine === 'rusting_strata' || b?.engine === 'rusting_strata'
    const engine = isStrata ? 'RustingStrata' : 'llama.cpp'
    const backend = b ? (b.name || b.kind || '') : ''
    return { engine, isStrata, backend }
  }

  function ttlRemaining(i: any): string {
    if (i.pinned) return '∞'
    if (!i.ttl || i.ttl <= 0) return '—'
    const last = i.last_used || i.started_at || nowSec
    const rem = Math.max(0, i.ttl - Math.max(0, nowSec - last))
    return dur(rem)
  }

  async function copyText(text: string, label?: string) {
    await copy(text)
    app.toast('info', t('Скопировано'), label || text)
  }

  async function refreshReqs() {
    if (reqLoading) return
    reqLoading = true
    try {
      reqs = await api.get('/api/router/requests?limit=10')
    } catch (e) {
      app.err(e)
    } finally {
      reqLoading = false
    }
  }

  async function toggleGameMode() {
    if (gameBusy) return
    gameBusy = true
    try {
      if (app.game?.active) {
        await api.post('/api/gamemode/deactivate')
      } else {
        await api.post('/api/gamemode/activate')
      }
    } catch (e) {
      app.err(e)
    } finally {
      gameBusy = false
    }
  }

  onMount(() => {
    const timer = setInterval(() => {
      nowSec = Math.floor(Date.now() / 1000)
    }, 1000)

    ;(async () => {
      try {
        const [pr, al, bk, rq] = await Promise.all([
          api.get('/api/presets').catch(() => []),
          api.get('/api/aliases').catch(() => []),
          api.get('/api/backends').catch(() => []),
          api.get('/api/router/requests?limit=10').catch(() => []),
        ])
        presets = Array.isArray(pr) ? pr : []
        aliases = Array.isArray(al) ? al : []
        backends = Array.isArray(bk) ? bk : []
        reqs = Array.isArray(rq) ? rq : []
      } catch (e) {
        app.err(e)
      } finally {
        mounted = true
      }
      api.get('/api/github/updates').then((u) => (updates = Array.isArray(u) ? u : [])).catch(() => {})
    })()

    return () => clearInterval(timer)
  })

  async function toggle(p: any) {
    busy[p.id] = true
    const i = app.instances[p.id]
    if (i && isAlive(i.state)) await stopPreset(p.id)
    else await startPreset(p.id, p.name)
    busy[p.id] = false
  }

  async function pin(i: any) {
    try {
      await api.post(`/api/instances/${i.id}/pin`, { pinned: !i.pinned })
    } catch (e) {
      app.err(e)
    }
  }

  function jobPct(x: any): number {
    if (x.progress != null && Number.isFinite(x.progress)) {
      return x.progress <= 1 ? Math.round(x.progress * 100) : Math.round(x.progress)
    }
    if (x.total_bytes > 0) return Math.round(pct(x.downloaded_bytes || 0, x.total_bytes))
    return 0
  }
</script>

<div class="page-hd">
  <h1>{t('Дашборд')}</h1>
  <span class="sp"></span>
  <div class="row status-pills">
    <span class="badge {app.sseOk ? 'ok' : 'bad'}">
      <span class="dot {app.sseOk ? 'ready' : 'failed'}"></span>
      {app.sseOk ? t('Онлайн') : t('Офлайн')}
    </span>
    <span class="badge {runningCount > 0 ? 'acc' : ''}">
      <Icon name="instances" size={12} />
      {t('Инстансов')}: {runningCount}
    </span>
    {#if activeReqs > 0}
      <span class="badge warn">
        <span class="spin" style="width:10px;height:10px;border-width:1.5px"></span>
        {t('В работе')}: {activeReqs}
      </span>
    {/if}
    <button
      type="button"
      class="sm game-pill"
      class:primary={app.game?.active}
      disabled={gameBusy}
      onclick={toggleGameMode}
      title={t('Игровой режим')}
    >
      <Icon name="gamepad" size={13} />
      {app.game?.active ? t('Игровой режим: ВКЛ') : t('Игровой режим')}
    </button>
  </div>
</div>

{#if updates.length}
  <div class="alert info" style="margin-bottom:12px">
    {t('Доступны обновления сборок')}: {updates.map((u) => `${u.backend_name} ${u.current} → ${u.latest}`).join(', ')} — <a href="#/backends">{t('открыть')}</a>
  </div>
{/if}

<!-- Section 1: Router Status Hero Strip -->
<section class="card hero-card">
  <div class="hero-endpoints">
    <div class="ep-pill">
      <span class="badge acc ep-tag">OpenAI</span>
      <code class="ell ep-url">{openaiUrl}</code>
      <button type="button" class="sm ghost" onclick={() => copyText(openaiUrl)} title={t('Копировать')}>
        <Icon name="copy" size={13} />
      </button>
    </div>
    <div class="ep-pill">
      <span class="badge info ep-tag">Anthropic</span>
      <code class="ell ep-url">{anthropicUrl}</code>
      <button type="button" class="sm ghost" onclick={() => copyText(anthropicUrl)} title={t('Копировать')}>
        <Icon name="copy" size={13} />
      </button>
    </div>
  </div>
  <div class="tiny dim" style="margin-top:6px">
    {t('Укажите алиас модели в поле model — лаунчер сам запустит нужный пресет.')}
  </div>
</section>

<!-- Active Downloads / Jobs Strip -->
{#if activeJobs.length > 0 || activeDownloads.length > 0}
  <section class="card jobs-strip">
    <div class="row nw" style="margin-bottom:8px">
      <Icon name="download" size={15} />
      <b class="small">{t('Активные загрузки и задачи')}</b>
      <span class="badge info">{activeJobs.length + activeDownloads.length}</span>
      <span class="sp"></span>
      <a class="tiny" href="#/hf">{t('Открыть загрузки')}</a>
    </div>
    <div class="col" style="gap:6px">
      {#each activeDownloads as d (d.id)}
        {@const p = jobPct(d)}
        <div class="job-row">
          <div class="row nw small">
            <span class="ell">{d.file_name || d.repo_id || d.id}</span>
            <span class="sp"></span>
            <span class="dim tiny tabular">{p}%</span>
          </div>
          <div class="bar" style="height:5px;margin-top:4px">
            <div style="width:{p}%;background:var(--info)"></div>
          </div>
        </div>
      {/each}
      {#each activeJobs as j (j.id)}
        {@const p = jobPct(j)}
        <div class="job-row">
          <div class="row nw small">
            <span class="ell">{j.title || j.kind || j.id}</span>
            <span class="sp"></span>
            <span class="dim tiny tabular">{p > 0 ? `${p}%` : j.status}</span>
          </div>
          {#if p > 0}
            <div class="bar" style="height:5px;margin-top:4px">
              <div style="width:{p}%;background:var(--acc)"></div>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </section>
{/if}

<!-- Active Instances -->
<div class="sec-hd">
  <h2>{t('Запущенные инстансы')}</h2>
  <span class="sp"></span>
  <a class="tiny" href="#/instances">{t('Все инстансы')}</a>
</div>

{#if insts.length === 0}
  <EmptyState
    icon="instances"
    title={t('Нет запущенных инстансов')}
    description={t('Запустите пресет ниже или отправьте запрос в роутер — модель поднимется автоматически.')}
  >
    {#snippet action()}
      <a class="btn sm primary" href="#/presets">{t('Открыть пресеты')}</a>
      <a class="btn sm" href="#/chat">{t('Открыть чат')}</a>
    {/snippet}
  </EmptyState>
{:else}
  <div class="cards">
    {#each insts as i (i.id)}
      {@const instAliases = aliasesFor(i)}
      {@const primaryAlias = instAliases[0] || i.preset_name}
      {@const eng = engineInfo(i)}
      <div class="card inst-card">
        <div class="row nw">
          <span class="dot {i.state}"></span>
          <b class="ell">{i.preset_name}</b>
          <span class="sp"></span>
          <span class="badge {eng.isStrata ? 'strata' : ''}">{eng.engine}</span>
          {#if eng.backend}<span class="badge" title={eng.backend}>{eng.backend}</span>{/if}
          <span class="badge {stateCls(i.state)}">{stateTxt(i.state)}</span>
        </div>

        <div class="row alias-row">
          <span class="dim tiny">{t('Алиасы (model)')}:</span>
          {#if instAliases.length}
            {#each instAliases as a, idx}
              <button
                type="button"
                class="sm mono alias-chip"
                class:primary={idx === 0}
                title={t('Нажмите, чтобы скопировать имя для поля model в API')}
                onclick={() => copyText(a)}
              >{a}</button>
            {/each}
          {:else}
            <button
              type="button"
              class="sm mono ghost alias-chip"
              title={t('Алиасы не заданы — в API используется имя пресета (нажмите, чтобы скопировать)')}
              onclick={() => copyText(i.preset_name)}
            >{i.preset_name} <span class="dim">({t('по умолчанию')})</span></button>
            <a class="tiny" href="#/aliases">{t('+ Алиас')}</a>
          {/if}
        </div>

        <div class="inst-metrics">
          <div class="m-cell">
            <span class="dim tiny">{t('Память')}</span>
            <span class="small tabular">
              {i.vram_bytes ? `VRAM ${bytes(i.vram_bytes)}` : 'VRAM —'}
              {#if i.ram_bytes} · RAM {bytes(i.ram_bytes)}{/if}
            </span>
          </div>
          <div class="m-cell">
            <span class="dim tiny">{t('Скорость')}</span>
            <span class="small tabular">{i.last_tps ? `${i.last_tps.toFixed(1)} tok/s` : '—'}</span>
          </div>
          <div class="m-cell">
            <span class="dim tiny">{t('Запросов')}</span>
            <span class="small tabular">
              {i.requests_total ?? 0}{#if i.active_requests} <span class="warn">({t('активно')} {i.active_requests})</span>{/if}
            </span>
          </div>
          <div class="m-cell">
            <span class="dim tiny">{isAlive(i.state) ? t('До выгрузки (TTL)') : t('Порт')}</span>
            <span class="small tabular">
              {#if isAlive(i.state)}
                {ttlRemaining(i)} <span class="dim tiny">({ago(i.last_used)})</span>
              {:else}
                {i.port}{i.pid ? ` · PID ${i.pid}` : ''}
              {/if}
            </span>
          </div>
          {#if i.offloaded}
            <div class="m-cell">
              <span class="dim tiny">{eng.isStrata ? t('Эксперты в VRAM') : t('Слои на GPU')}</span>
              <span class="small tabular">{i.offloaded}</span>
            </div>
          {/if}
          {#if i.expert_hit_pct != null}
            <div class="m-cell">
              <span class="dim tiny">{t('Кэш экспертов')}</span>
              <span class="small tabular">{i.expert_hit_pct.toFixed(1)}% hit</span>
            </div>
          {/if}
          {#if i.mtp_accept_pct != null}
            <div class="m-cell">
              <span class="dim tiny">MTP drafts</span>
              <span class="small tabular">{i.mtp_accept_pct.toFixed(1)}%</span>
            </div>
          {/if}
          {#if isAlive(i.state)}
            <div class="m-cell">
              <span class="dim tiny">{t('Порт')}</span>
              <span class="small tabular">{i.port}{i.pid ? ` · PID ${i.pid}` : ''}</span>
            </div>
          {/if}
        </div>

        {#if i.error_hint || i.error}
          <div class="alert bad small" style="margin-top:8px">{i.error_hint || i.error}</div>
        {/if}

        <div class="row inst-acts">
          {#if isAlive(i.state)}
            <button type="button" class="sm" onclick={() => stopPreset(i.id)}>
              <Icon name="stop" size={12} /> {t('Стоп')}
            </button>
            <button
              type="button"
              class="sm"
              class:primary={i.pinned}
              onclick={() => pin(i)}
              title={t('Закреплённый инстанс не выгружается по TTL и при нехватке памяти')}
            >
              <Icon name="pin" size={12} /> {i.pinned ? t('Закреплён') : t('Закрепить')}
            </button>
            <a class="btn sm" href="#/chat?model={encodeURIComponent(primaryAlias)}">
              <Icon name="chat" size={12} /> {t('Открыть в чате')}
            </a>
            {#if i.engine === 'rusting_strata' && i.webui_enabled}
              <a class="btn sm" href="http://127.0.0.1:{i.port}/" target="_blank" rel="noopener noreferrer">
                Strata WebUI <Icon name="external" size={12} />
              </a>
            {/if}
          {:else}
            <button type="button" class="sm" onclick={() => startPreset(i.id, i.preset_name)}>
              <Icon name="play" size={12} /> {t('Запустить снова')}
            </button>
            <button type="button" class="sm ghost" onclick={() => api.del(`/api/instances/${i.id}`)} title={t('Удалить')}>
              <Icon name="x" size={12} />
            </button>
          {/if}
          <span class="sp"></span>
          <a class="small" href="#/instances?id={i.id}">{t('Логи')}</a>
        </div>
      </div>
    {/each}
  </div>
{/if}

<!-- Section 2: Hardware Telemetry -->
<div class="sec-hd">
  <h2>{t('Телеметрия железа')}</h2>
</div>

<div class="grid hw-grid">
  {#each app.system.gpus || [] as g, idx (g.index ?? idx)}
    {@const vramPct = pct(g.used_bytes || 0, g.total_bytes || 0)}
    {@const hist = telemetry.gpuVramPct[g.index ?? idx] || []}
    <div class="card hw-card">
      <div class="row nw">
        <b class="ell">{g.name}</b>
        <span class="sp"></span>
        {#if g.vendor}<span class="badge">{g.vendor}</span>{/if}
        {#if g.source}<span class="badge info">{g.source}</span>{/if}
      </div>
      <div class="hw-val tabular">
        {bytes(g.used_bytes)} <span class="dim small">/ {bytes(g.total_bytes)}</span>
        <span class="dim small" style="margin-left:auto">{Math.round(vramPct)}%</span>
      </div>
      <div class="bar"><div style="width:{vramPct}%;background:var(--acc)"></div></div>
      <div class="spark-wrap">
        <Sparkline values={hist} color="var(--acc)" max={100} height={28} label={`${g.name} VRAM %`} />
      </div>
      <div class="row small muted hw-meta tabular">
        {#if g.util != null}<span>{t('Загрузка')} {Math.round(g.util)}%</span>{/if}
        {#if g.temp_c != null}<span>{g.temp_c}°C</span>{/if}
        {#if g.power_w != null}<span>{Math.round(g.power_w)} W</span>{/if}
        {#if g.clock_mhz != null}<span>{Math.round(g.clock_mhz)} MHz</span>{/if}
      </div>
    </div>
  {/each}

  <div class="card hw-card">
    <div class="row nw">
      <b>RAM & CPU</b>
      <span class="sp"></span>
      <span class="dim small ell" style="max-width:65%">{app.system.cpu_name || '—'}</span>
    </div>
    <div class="hw-val tabular">
      {bytes(app.system.ram_used)} <span class="dim small">/ {bytes(app.system.ram_total)}</span>
      <span class="dim small" style="margin-left:auto">{Math.round(pct(app.system.ram_used || 0, app.system.ram_total || 0))}%</span>
    </div>
    <div class="bar"><div style="width:{pct(app.system.ram_used || 0, app.system.ram_total || 0)}%;background:var(--ok)"></div></div>
    <div class="spark-wrap">
      <Sparkline values={telemetry.ramPct} color="var(--ok)" max={100} height={28} label="RAM %" />
    </div>
    {#if (app.system.swap_total || 0) > 0}
      <div class="swap-row">
        <div class="row nw tiny dim tabular">
          <span>Swap</span>
          <span class="sp"></span>
          <span>{bytes(app.system.swap_used)} / {bytes(app.system.swap_total)}</span>
        </div>
        <div class="bar" style="height:4px;margin-top:3px">
          <div style="width:{pct(app.system.swap_used || 0, app.system.swap_total || 0)}%;background:var(--warn)"></div>
        </div>
      </div>
    {/if}
    <div class="row small muted hw-meta tabular">
      <span>CPU {Math.round(app.system.cpu_usage || 0)}%</span>
      {#if app.system.cpu_physical || app.system.cpu_logical}
        <span>{app.system.cpu_physical}C/{app.system.cpu_logical}T</span>
      {/if}
    </div>
  </div>
</div>

<!-- Section 3: Quick Actions & Recent Activity -->
<div class="sec-hd">
  <h2>{t('Быстрый запуск')}</h2>
  <span class="sp"></span>
  <a class="tiny" href="#/presets">{t('Управление пресетами')}</a>
</div>

{#if sortedPresets.length === 0}
  <EmptyState
    icon="presets"
    title={t('Пресетов пока нет')}
    description={t('Добавьте движок и папку с моделями, затем создайте первый пресет.')}
  >
    {#snippet action()}
      <a class="btn sm" href="#/backends">{t('Движки')}</a>
      <a class="btn sm" href="#/models">{t('Модели')}</a>
      <a class="btn sm primary" href="#/presets/new">{t('Создать пресет')}</a>
    {/snippet}
  </EmptyState>
{:else}
  <div class="row quick-row">
    {#each sortedPresets as p (p.id)}
      {@const i = app.instances[p.id]}
      <button type="button" class="qs" class:on={i && isAlive(i.state)} disabled={busy[p.id]} onclick={() => toggle(p)}>
        {#if busy[p.id]}<span class="spin"></span>{:else}<span class="dot {i?.state || ''}"></span>{/if}
        <span class="ell">{p.icon || ''} {p.name}</span>
      </button>
    {/each}
  </div>
{/if}

<div class="sec-hd">
  <h2>{t('Последние запросы')}</h2>
  <span class="sp"></span>
  <button type="button" class="sm ghost" disabled={reqLoading} onclick={refreshReqs} title={t('Обновить')}>
    <Icon name="refresh" size={14} /> {t('Обновить')}
  </button>
  <a class="tiny" href="#/analytics">{t('Аналитика')}</a>
</div>

{#if reqs.length === 0}
  <div class="card empty small">{t('Запросов через роутер пока не было.')}</div>
{:else}
  <div class="card" style="padding:0">
    <div class="table-wrapper">
      <table>
        <thead>
          <tr>
            <th>{t('Время')}</th>
            <th>{t('Модель')}</th>
            <th>{t('Клиент')}</th>
            <th>{t('Статус')}</th>
            <th>{t('Токены')}</th>
            <th>tok/s</th>
            <th>{t('Задержка')}</th>
          </tr>
        </thead>
        <tbody>
          {#each reqs as r}
            <tr>
              <td class="small tabular">{r.ts ? new Date(r.ts * 1000).toLocaleTimeString() : '—'}</td>
              <td><code>{r.alias || r.model || '—'}</code></td>
              <td class="small muted">{r.principal || r.user || 'local'}{r.ip ? ` · ${r.ip}` : ''}</td>
              <td><span class="badge {r.status < 400 ? 'ok' : 'bad'}">{r.status}</span></td>
              <td class="small tabular">
                {r.prompt_tokens ?? '—'}{#if r.cached_tokens} <span class="info tiny">({r.cached_tokens})</span>{/if} / {r.completion_tokens ?? '—'}
              </td>
              <td class="small tabular">{r.tps ? r.tps.toFixed(1) : '—'}</td>
              <td class="small tabular">
                {r.ms != null ? `${r.ms} ${t('мс')}` : '—'}
                {#if r.ttft_ms > 0}<span class="dim tiny"> · TTFT {r.ttft_ms}</span>{/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
{/if}

<style>
  .status-pills { gap: 6px; }
  .game-pill { padding: 3px 9px; font-size: 12px; }
  .hero-card { margin-bottom: 12px; }
  .hero-endpoints {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }
  .ep-pill {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    background: var(--bg3);
    border: 1px solid var(--line);
    border-radius: var(--r);
    padding: 5px 6px 5px 8px;
  }
  .ep-tag { flex: none; }
  .ep-url { flex: 1; min-width: 0; font-size: 12px; }
  .jobs-strip { margin-bottom: 12px; }
  .job-row { min-width: 0; }

  .sec-hd {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 18px 0 10px;
  }
  .sec-hd h2 { margin: 0; }

  .inst-card { display: flex; flex-direction: column; gap: 0; min-width: 0; }
  .alias-row { margin-top: 8px; gap: 6px; }
  .alias-chip { padding: 2px 8px; font-size: 12px; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .inst-metrics {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px 12px;
    margin-top: 10px;
    padding: 8px 10px;
    background: var(--bg3);
    border-radius: var(--r);
  }
  .m-cell { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .inst-acts { margin-top: 10px; gap: 6px; }

  .hw-grid {
    grid-template-columns: repeat(auto-fit, minmax(min(280px, 100%), 1fr));
  }
  .hw-card { min-width: 0; }
  .hw-val {
    display: flex;
    align-items: baseline;
    gap: 6px;
    font-size: 19px;
    font-weight: 600;
    margin: 6px 0;
  }
  .spark-wrap { margin-top: 8px; }
  .swap-row { margin-top: 6px; }
  .hw-meta { margin-top: 8px; gap: 10px; }

  .quick-row { gap: 8px; }
  .qs { padding: 8px 13px; max-width: 100%; }
  .qs.on { border-color: var(--ok); }

  @media (max-width: 900px) {
    .hero-endpoints { grid-template-columns: 1fr; }
  }
  @media (max-width: 480px) {
    .inst-metrics { grid-template-columns: 1fr; }
  }
</style>
