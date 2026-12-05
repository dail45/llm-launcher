<script lang="ts">
  import { api, q, download } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { num } from '../lib/fmt'
  import { confirmDlg } from '../lib/dialog.svelte'
  import { analyticsView } from '../lib/viewState.svelte'
  import Icon from '../components/Icon.svelte'
  import EmptyState from '../components/EmptyState.svelte'

  type ChartMode = 'tokens' | 'groups' | 'speed' | 'cache'

  const periods: [string, string, number, number][] = [
    ['24h', '24 ч', 86400, 3600],
    ['7d', '7 дней', 7 * 86400, 86400],
    ['30d', '30 дней', 30 * 86400, 86400],
    ['90d', '90 дней', 90 * 86400, 86400],
    ['365d', 'Год', 365 * 86400, 7 * 86400],
  ]
  const groupBy: [string, string][] = [
    ['model', 'Модель'],
    ['preset', 'Пресет'],
    ['alias', 'Алиас'],
    ['engine', 'Движок'],
    ['user', 'Пользователь (API-ключ)'],
  ]
  const chartModes: [ChartMode, string][] = [
    ['tokens', 'Токены'],
    ['groups', 'По группам'],
    ['speed', 'Скорость и TTFT'],
    ['cache', 'Кэш и объём'],
  ]
  const palette = ['#7c8cff', '#3ecf8e', '#f2b84b', '#4fb3ff', '#ef5a5a', '#c78bff', '#5fd4c8', '#ff9d6b', '#a4abb8']

  let filter = $state<{ key: string; label: string } | null>(null)
  let data = $state<any>(null)
  let loading = $state(false)
  let hover = $state<any>(null)

  const range = $derived.by(() => {
    const p = periods.find((x) => x[0] === analyticsView.period) || periods[1]
    const now = Math.floor(Date.now() / 1000)
    const tz = -new Date().getTimezoneOffset() * 60
    const from = Math.floor((now - p[2] + tz) / p[3]) * p[3] - tz + p[3]
    return { from, to: now + 1, bucket: p[3], tz }
  })

  async function load() {
    loading = true
    try {
      data = await api.get('/api/analytics' + q({ ...range, group: analyticsView.group, filter: filter?.key }))
    } catch (e) {
      app.err(e)
    } finally {
      loading = false
    }
  }

  $effect(() => {
    localStorage.setItem('lll_an_period', analyticsView.period)
    localStorage.setItem('lll_an_group', analyticsView.group)
    localStorage.setItem('lll_an_mode', analyticsView.mode)
  })

  $effect(() => {
    void range
    void analyticsView.group
    void filter
    load()
  })

  function setGroup(g: string) {
    analyticsView.group = g
    filter = null
    hover = null
  }

  function setMode(m: ChartMode) {
    analyticsView.mode = m
    hover = null
  }

  // Truthful metric helpers (prompt already includes cached)
  const totalTokens = (x: any): number => (x?.prompt || 0) + (x?.completion || 0)
  const newPrompt = (x: any): number => Math.max(0, (x?.prompt || 0) - (x?.cached || 0))
  const cacheHitPct = (x: any): number | null =>
    (x?.prompt || 0) > 0 ? Math.min(100, Math.max(0, ((x.cached || 0) / x.prompt) * 100)) : null
  const errorRatePct = (x: any): number | null =>
    (x?.requests || 0) > 0 ? ((x.errors || 0) / x.requests) * 100 : null
  const avgLatencyMs = (x: any): number | null =>
    (x?.requests || 0) > 0 ? (x.ms || 0) / x.requests : null

  const label = (g: any) => (analyticsView.group === 'user' && !g.key ? t('без ключа') : g.label || g.key || '—')
  const tot = $derived(
    data?.totals || { requests: 0, prompt: 0, cached: 0, completion: 0, errors: 0, ms: 0, avg_tps: null, avg_ttft_ms: null, avg_pp_tps: null },
  )
  const groups = $derived((data?.groups || []) as any[])
  const grandTotalTokens = $derived(Math.max(1, totalTokens(tot)))
  const maxGroupTok = $derived(Math.max(1, ...groups.map((g) => totalTokens(g))))

  const top = $derived(groups.slice(0, 8).map((g) => g.key))
  const color = (key: string) => {
    const i = top.indexOf(key)
    return i < 0 ? palette[8] : palette[i]
  }

  function niceMax(v: number): number {
    if (!Number.isFinite(v) || v <= 0) return 1
    const exp = Math.floor(Math.log10(v))
    const base = Math.pow(10, exp)
    const f = v / base
    if (f <= 1) return base
    if (f <= 2) return 2 * base
    if (f <= 5) return 5 * base
    return 10 * base
  }

  // Bucket aggregation with exact sample-weighted averages for avg_tps and avg_ttft_ms
  const buckets = $derived.by(() => {
    if (!data) return []
    const out: any[] = []
    for (let b = range.from; b < range.to; b += range.bucket) {
      out.push({
        t: b,
        input: 0,
        cached: 0,
        output: 0,
        requests: 0,
        errors: 0,
        ms: 0,
        tpsSum: 0,
        tpsCnt: 0,
        ttftSum: 0,
        ttftCnt: 0,
        by: {} as Record<string, number>,
      })
    }
    const idx = new Map(out.map((x, i) => [x.t, i]))
    for (const s of data.series || []) {
      const i = idx.get(s.t)
      if (i === undefined) continue
      const o = out[i]
      const pr = s.prompt || 0
      const ca = s.cached || 0
      const co = s.completion || 0
      o.input += Math.max(0, pr - ca)
      o.cached += ca
      o.output += co
      o.requests += s.requests || 0
      o.errors += s.errors || 0
      o.ms += s.ms || 0
      const tc = s.tps_cnt != null ? s.tps_cnt : s.avg_tps > 0 ? s.requests || 1 : 0
      if (s.avg_tps != null && s.avg_tps > 0 && tc > 0) {
        o.tpsSum += s.avg_tps * tc
        o.tpsCnt += tc
      }
      const fc = s.ttft_cnt != null ? s.ttft_cnt : s.avg_ttft_ms > 0 ? s.requests || 1 : 0
      if (s.avg_ttft_ms != null && s.avg_ttft_ms > 0 && fc > 0) {
        o.ttftSum += s.avg_ttft_ms * fc
        o.ttftCnt += fc
      }
      const k = top.includes(s.key) ? s.key : '__other'
      o.by[k] = (o.by[k] || 0) + pr + co
    }
    return out.map((o) => {
      const prompt = o.input + o.cached
      return {
        ...o,
        prompt,
        avgTps: o.tpsCnt > 0 ? o.tpsSum / o.tpsCnt : null,
        avgTtft: o.ttftCnt > 0 ? o.ttftSum / o.ttftCnt : null,
        cachePct: prompt > 0 ? Math.min(100, Math.max(0, (o.cached / prompt) * 100)) : null,
      }
    })
  })

  // SVG dimensions
  const W = 1000
  const PAD_L = 48
  const PAD_R = 12
  const PLOT_W = W - PAD_L - PAD_R

  // Single-panel dimensions (tokens / groups)
  const S_TOP = 12
  const S_H = 210
  const S_BASE = S_TOP + S_H
  const S_TOTAL_H = S_BASE + 24

  // Small-multiples dimensions (speed / cache)
  const M1_TOP = 20
  const M1_H = 100
  const M1_BASE = M1_TOP + M1_H
  const M2_TOP = 152
  const M2_H = 96
  const M2_BASE = M2_TOP + M2_H
  const M_TOTAL_H = M2_BASE + 24

  const bw = $derived(buckets.length ? PLOT_W / buckets.length : PLOT_W)
  const xCenter = (i: number) => PAD_L + i * bw + bw / 2

  const maxTok = $derived(niceMax(Math.max(0, ...buckets.map((b) => b.input + b.cached + b.output))))
  const maxTps = $derived(niceMax(Math.max(0, ...buckets.map((b) => b.avgTps ?? 0))))
  const maxTtft = $derived(niceMax(Math.max(0, ...buckets.map((b) => b.avgTtft ?? 0))))
  const maxReq = $derived(niceMax(Math.max(0, ...buckets.map((b) => b.requests))))

  const fmtT = (ts: number) => {
    const d = new Date(ts * 1000)
    return range.bucket < 86400
      ? d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
      : d.toLocaleDateString([], { day: '2-digit', month: '2-digit' })
  }

  function barSegs(b: any) {
    const sc = (v: number) => (v / maxTok) * S_H
    if (analyticsView.mode === 'tokens') {
      return [
        { v: b.cached, c: 'var(--info)' },
        { v: b.input, c: 'var(--acc)' },
        { v: b.output, c: 'var(--ok)' },
      ].map((x) => ({ ...x, h: sc(x.v) }))
    }
    return [...top, '__other']
      .filter((k) => b.by[k])
      .map((k) => ({ v: b.by[k], c: k === '__other' ? palette[8] : color(k), h: sc(b.by[k]) }))
  }

  // Disjoint SVG path builder: breaks path on null values (visible gaps, never interpolated)
  function buildLinePath(pts: { x: number; y: number | null }[]): string {
    let d = ''
    let open = false
    for (const p of pts) {
      if (p.y == null) {
        open = false
        continue
      }
      d += `${open ? 'L' : 'M'}${p.x.toFixed(1)} ${p.y.toFixed(1)} `
      open = true
    }
    return d.trim()
  }

  function buildAreaPaths(pts: { x: number; y: number | null }[], baseY: number): string[] {
    const out: string[] = []
    let seg: { x: number; y: number }[] = []
    const flush = () => {
      if (seg.length >= 2) {
        const line = seg.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(' ')
        out.push(`${line} L${seg[seg.length - 1].x.toFixed(1)} ${baseY} L${seg[0].x.toFixed(1)} ${baseY} Z`)
      }
      seg = []
    }
    for (const p of pts) {
      if (p.y == null) flush()
      else seg.push({ x: p.x, y: p.y })
    }
    flush()
    return out
  }

  const tpsPts = $derived(
    buckets.map((b, i) => ({
      x: xCenter(i),
      y: b.avgTps != null ? M1_BASE - (b.avgTps / maxTps) * M1_H : null,
    })),
  )
  const ttftPts = $derived(
    buckets.map((b, i) => ({
      x: xCenter(i),
      y: b.avgTtft != null ? M2_BASE - (b.avgTtft / maxTtft) * M2_H : null,
    })),
  )
  const cachePts = $derived(
    buckets.map((b, i) => ({
      x: xCenter(i),
      y: b.cachePct != null ? M1_BASE - (b.cachePct / 100) * M1_H : null,
    })),
  )

  function bucketAriaLabel(b: any): string {
    const tsStr = new Date(b.t * 1000).toLocaleString([], range.bucket < 86400 ? { dateStyle: 'short', timeStyle: 'short' } : { dateStyle: 'medium' })
    return `${tsStr}: ${b.requests} ${t('Запросов')}, ${num(b.prompt + b.output)} tok`
  }

  function toggleFilter(g: any) {
    filter = filter?.key === g.key ? null : { key: g.key, label: label(g) }
  }

  async function clearAll() {
    if (!(await confirmDlg(t('Удалить всю статистику токенов?'), t('Действие необратимо.'), { danger: true }))) return
    try {
      await api.del('/api/analytics')
      load()
    } catch (e) {
      app.err(e)
    }
  }

  const exportCsv = () =>
    download('/api/analytics/export' + q({ from: range.from, to: range.to }), `usage-${analyticsView.period}.csv`).catch((e) => app.err(e))

  const totCache = $derived(cacheHitPct(tot))
  const totErrRate = $derived(errorRatePct(tot))
  const totAvgMs = $derived(avgLatencyMs(tot))
</script>

<!-- Global Scope Bar -->
<div class="page-hd an-hd">
  <h1>{t('Аналитика')}</h1>
  {#if filter}
    <span class="badge info filter-chip">
      {filter.label}
      <button type="button" class="ghost sm clear-btn" onclick={() => (filter = null)} aria-label={t('Сбросить фильтр')}>
        <Icon name="x" size={12} />
      </button>
    </span>
  {/if}
  <span class="sp"></span>
  <div class="seg" role="group" aria-label={t('Период')}>
    {#each periods as p}
      <button type="button" class:on={analyticsView.period === p[0]} onclick={() => (analyticsView.period = p[0])}>{t(p[1])}</button>
    {/each}
  </div>
  <div class="row nw">
    <button type="button" class="sm" onclick={exportCsv}>
      <Icon name="download" size={13} /> CSV
    </button>
    <button type="button" class="sm danger" title={t('Удалить всю статистику токенов?')} onclick={clearAll}>
      <Icon name="trash" size={13} /> {t('Очистить')}
    </button>
  </div>
</div>

<!-- 4 Truthful KPI Cards -->
<div class="kpi-grid">
  <div class="card kpi">
    <span class="kpi-lbl">{t('Всего токенов')}</span>
    <b class="kpi-val tabular">{num(totalTokens(tot))}</b>
    <div class="kpi-sub tabular">
      {t('новых')} {num(newPrompt(tot))} · <span class="info">{t('из кэша')} {num(tot.cached)}</span> · <span class="ok">{t('исходящие')} {num(tot.completion)}</span>
    </div>
  </div>

  <div class="card kpi">
    <span class="kpi-lbl">{t('Попадания в кэш')}</span>
    <b class="kpi-val tabular" style="color:var(--info)">{totCache != null ? `${totCache.toFixed(1)}%` : '—'}</b>
    <div class="kpi-sub tabular">
      {num(tot.cached)} / {num(tot.prompt)} {t('входящих')}
    </div>
  </div>

  <div class="card kpi">
    <span class="kpi-lbl">{t('Запросы и ошибки')}</span>
    <b class="kpi-val tabular">{num(tot.requests)}</b>
    <div class="kpi-sub tabular">
      {#if (tot.errors || 0) > 0}
        <span class="bad">{tot.errors} {t('с ошибкой')} ({totErrRate != null ? `${totErrRate.toFixed(1)}%` : '0%'})</span>
      {:else}
        <span class="dim">0 {t('ошибок')}</span>
      {/if}
    </div>
  </div>

  <div class="card kpi">
    <span class="kpi-lbl">{t('Скорость и задержка')}</span>
    <b class="kpi-val tabular" style="color:var(--ok)">{tot.avg_tps ? `${tot.avg_tps.toFixed(1)} tok/s` : '—'}</b>
    <div class="kpi-sub tabular">
      TTFT {tot.avg_ttft_ms ? `${Math.round(tot.avg_ttft_ms)} ${t('мс')}` : '—'} · {t('ср.')} {totAvgMs != null ? `${Math.round(totAvgMs)} ${t('мс')}` : '—'}
    </div>
  </div>
</div>

<!-- Time-Series Visualization Card -->
<div class="card chart-card" style="margin-top:14px">
  <div class="row chart-hd">
    <div class="seg" role="tablist" aria-label={t('Режим графика')}>
      {#each chartModes as [m, lbl]}
        <button type="button" role="tab" aria-selected={analyticsView.mode === m} class:on={analyticsView.mode === m} onclick={() => setMode(m)}>{t(lbl)}</button>
      {/each}
    </div>
    <span class="sp"></span>
    {#if loading}<span class="spin"></span>{/if}
    {#if analyticsView.mode === 'tokens' || analyticsView.mode === 'groups'}
      <span class="dim tiny tabular">
        {t('макс.')} {num(maxTok)} tok / {range.bucket >= 86400 ? (range.bucket > 86400 ? t('неделя') : t('день')) : t('час')}
      </span>
    {/if}
  </div>

  {#if data && tot.requests === 0}
    <EmptyState
      icon="analytics"
      title={t('Нет данных за выбранный период')}
      description={t('За выбранный период запросов через роутер не было')}
    />
  {:else if buckets.length > 0}
    <div class="svg-wrap" role="presentation" onmouseleave={() => (hover = null)}>
      {#if analyticsView.mode === 'tokens' || analyticsView.mode === 'groups'}
        <svg class="chart-svg" viewBox="0 0 {W} {S_TOTAL_H}" role="img" aria-label={t('График токенов')}>
          {#each [0, 0.5, 1] as f}
            {@const y = S_BASE - S_H * f}
            <line x1={PAD_L} x2={W - PAD_R} y1={y} y2={y} class="grid" />
            <text x={PAD_L - 6} y={y + 4} class="ay">{num(Math.round(maxTok * f))}</text>
          {/each}

          {#each buckets as b, i}
            {@const ss = barSegs(b)}
            <g>
              {#if hover?.i === i}
                <rect x={PAD_L + i * bw} y={S_TOP} width={bw} height={S_H} class="hl" />
              {/if}
              {#each ss as s, k}
                {@const y = S_BASE - ss.slice(0, k + 1).reduce((a, x) => a + x.h, 0)}
                {#if s.h > 0}
                  <rect x={PAD_L + i * bw + bw * 0.16} y={y} width={Math.max(1.5, bw * 0.68)} height={s.h} fill={s.c} rx="1.5" />
                {/if}
              {/each}
              <rect
                x={PAD_L + i * bw}
                y={S_TOP}
                width={bw}
                height={S_H}
                fill="transparent"
                class="hit"
                tabindex="0"
                role="button"
                aria-label={bucketAriaLabel(b)}
                onmouseenter={() => (hover = { ...b, i })}
                onfocus={() => (hover = { ...b, i })}
                onblur={() => { if (hover?.i === i) hover = null }}
                onkeydown={(e) => { if (e.key === 'Escape') hover = null }}
              />
              {#if i % Math.max(1, Math.ceil(buckets.length / 10)) === 0}
                <text x={Math.max(PAD_L + 16, xCenter(i))} y={S_BASE + 16} class="ax">{fmtT(b.t)}</text>
              {/if}
            </g>
          {/each}
        </svg>
      {:else if analyticsView.mode === 'speed'}
        <svg class="chart-svg multi" viewBox="0 0 {W} {M_TOTAL_H}" role="img" aria-label={t('График скорости и TTFT')}>
          <!-- Top panel: Generation Speed (tok/s) -->
          <text x={PAD_L} y={12} class="panel-lbl">{t('Скорость генерации')} (tok/s)</text>
          {#each [0, 0.5, 1] as f}
            {@const y = M1_BASE - M1_H * f}
            <line x1={PAD_L} x2={W - PAD_R} y1={y} y2={y} class="grid" />
            <text x={PAD_L - 6} y={y + 4} class="ay">{(maxTps * f).toFixed(maxTps < 10 ? 1 : 0)}</text>
          {/each}
          {#if buildLinePath(tpsPts)}
            <path d={buildLinePath(tpsPts)} fill="none" stroke="var(--ok)" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" />
          {/if}
          {#each tpsPts as p, i}
            {#if p.y != null}
              <circle cx={p.x} cy={p.y} r={hover?.i === i ? 4.5 : 3} fill="var(--ok)" />
            {/if}
          {/each}

          <!-- Bottom panel: TTFT (ms) -->
          <text x={PAD_L} y={M2_TOP - 8} class="panel-lbl">TTFT ({t('мс')})</text>
          {#each [0, 0.5, 1] as f}
            {@const y = M2_BASE - M2_H * f}
            <line x1={PAD_L} x2={W - PAD_R} y1={y} y2={y} class="grid" />
            <text x={PAD_L - 6} y={y + 4} class="ay">{Math.round(maxTtft * f)}</text>
          {/each}
          {#if buildLinePath(ttftPts)}
            <path d={buildLinePath(ttftPts)} fill="none" stroke="var(--warn)" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" />
          {/if}
          {#each ttftPts as p, i}
            {#if p.y != null}
              <circle cx={p.x} cy={p.y} r={hover?.i === i ? 4.5 : 3} fill="var(--warn)" />
            {/if}
          {/each}

          <!-- Shared interactive hit targets & X axis -->
          {#each buckets as b, i}
            <g>
              {#if hover?.i === i}
                <rect x={PAD_L + i * bw} y={M1_TOP} width={bw} height={M2_BASE - M1_TOP} class="hl" />
              {/if}
              <rect
                x={PAD_L + i * bw}
                y={M1_TOP}
                width={bw}
                height={M2_BASE - M1_TOP}
                fill="transparent"
                class="hit"
                tabindex="0"
                role="button"
                aria-label={bucketAriaLabel(b)}
                onmouseenter={() => (hover = { ...b, i })}
                onfocus={() => (hover = { ...b, i })}
                onblur={() => { if (hover?.i === i) hover = null }}
                onkeydown={(e) => { if (e.key === 'Escape') hover = null }}
              />
              {#if i % Math.max(1, Math.ceil(buckets.length / 10)) === 0}
                <text x={Math.max(PAD_L + 16, xCenter(i))} y={M2_BASE + 16} class="ax">{fmtT(b.t)}</text>
              {/if}
            </g>
          {/each}
        </svg>
      {:else}
        <svg class="chart-svg multi" viewBox="0 0 {W} {M_TOTAL_H}" role="img" aria-label={t('График кэша и объёма запросов')}>
          <!-- Top panel: Cache Hit % (0–100% fixed) -->
          <text x={PAD_L} y={12} class="panel-lbl">{t('Попадания в кэш')} (%)</text>
          {#each [0, 0.5, 1] as f}
            {@const y = M1_BASE - M1_H * f}
            <line x1={PAD_L} x2={W - PAD_R} y1={y} y2={y} class="grid" />
            <text x={PAD_L - 6} y={y + 4} class="ay">{Math.round(100 * f)}%</text>
          {/each}
          {#each buildAreaPaths(cachePts, M1_BASE) as ap}
            <path d={ap} fill="var(--info)" fill-opacity="0.14" />
          {/each}
          {#if buildLinePath(cachePts)}
            <path d={buildLinePath(cachePts)} fill="none" stroke="var(--info)" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" />
          {/if}
          {#each cachePts as p, i}
            {#if p.y != null}
              <circle cx={p.x} cy={p.y} r={hover?.i === i ? 4.5 : 3} fill="var(--info)" />
            {/if}
          {/each}

          <!-- Bottom panel: Request volume + error overlay -->
          <text x={PAD_L} y={M2_TOP - 8} class="panel-lbl">{t('Запросы и ошибки')}</text>
          {#each [0, 0.5, 1] as f}
            {@const y = M2_BASE - M2_H * f}
            <line x1={PAD_L} x2={W - PAD_R} y1={y} y2={y} class="grid" />
            <text x={PAD_L - 6} y={y + 4} class="ay">{num(Math.round(maxReq * f))}</text>
          {/each}
          {#each buckets as b, i}
            {@const reqH = (b.requests / maxReq) * M2_H}
            {@const errH = (b.errors / maxReq) * M2_H}
            <g>
              {#if hover?.i === i}
                <rect x={PAD_L + i * bw} y={M1_TOP} width={bw} height={M2_BASE - M1_TOP} class="hl" />
              {/if}
              {#if reqH > 0}
                <rect x={PAD_L + i * bw + bw * 0.16} y={M2_BASE - reqH} width={Math.max(1.5, bw * 0.68)} height={reqH} fill="var(--acc)" rx="1.5" />
              {/if}
              {#if errH > 0}
                <rect x={PAD_L + i * bw + bw * 0.16} y={M2_BASE - errH} width={Math.max(1.5, bw * 0.68)} height={errH} fill="var(--bad)" rx="1.5" />
              {/if}
              <rect
                x={PAD_L + i * bw}
                y={M1_TOP}
                width={bw}
                height={M2_BASE - M1_TOP}
                fill="transparent"
                class="hit"
                tabindex="0"
                role="button"
                aria-label={bucketAriaLabel(b)}
                onmouseenter={() => (hover = { ...b, i })}
                onfocus={() => (hover = { ...b, i })}
                onblur={() => { if (hover?.i === i) hover = null }}
                onkeydown={(e) => { if (e.key === 'Escape') hover = null }}
              />
              {#if i % Math.max(1, Math.ceil(buckets.length / 10)) === 0}
                <text x={Math.max(PAD_L + 16, xCenter(i))} y={M2_BASE + 16} class="ax">{fmtT(b.t)}</text>
              {/if}
            </g>
          {/each}
        </svg>
      {/if}

      {#if hover}
        <div class="tip small tabular">
          <b>{new Date(hover.t * 1000).toLocaleString([], range.bucket < 86400 ? { dateStyle: 'short', timeStyle: 'short' } : { dateStyle: 'medium' })}</b>
          <div>{t('Запросов')}: {hover.requests}{#if hover.errors > 0} <span class="bad">({hover.errors} {t('с ошибкой')})</span>{/if}</div>
          <div>{t('Входящие')}: {num(hover.prompt)} <span class="dim">({t('из кэша')} {num(hover.cached)})</span></div>
          <div>{t('Исходящие')}: {num(hover.output)}</div>
          <div>{t('Попадания в кэш')}: {hover.cachePct != null ? `${hover.cachePct.toFixed(1)}%` : '—'}</div>
          <div>tok/s: {hover.avgTps != null ? hover.avgTps.toFixed(1) : '—'} · TTFT: {hover.avgTtft != null ? `${Math.round(hover.avgTtft)} ${t('мс')}` : '—'}</div>
        </div>
      {/if}
    </div>

    <div class="row tiny legend">
      {#if analyticsView.mode === 'tokens'}
        <span><i style="background:var(--acc)"></i>{t('входящие (новые)')}</span>
        <span><i style="background:var(--info)"></i>{t('входящие из кэша')}</span>
        <span><i style="background:var(--ok)"></i>{t('исходящие')}</span>
      {:else if analyticsView.mode === 'groups'}
        {#each groups.slice(0, 8) as g}
          <span><i style="background:{color(g.key)}"></i>{label(g)}</span>
        {/each}
        {#if groups.length > 8}
          <span><i style="background:{palette[8]}"></i>{t('прочие')}</span>
        {/if}
      {:else if analyticsView.mode === 'speed'}
        <span><i style="background:var(--ok)"></i>{t('Скорость генерации')} (tok/s)</span>
        <span><i style="background:var(--warn)"></i>TTFT ({t('мс')})</span>
      {:else}
        <span><i style="background:var(--info)"></i>{t('Попадания в кэш')} (%)</span>
        <span><i style="background:var(--acc)"></i>{t('Запросов')}</span>
        <span><i style="background:var(--bad)"></i>{t('Ошибки')}</span>
      {/if}
    </div>
  {/if}
</div>

<!-- Breakdown Table -->
<div class="row grp-bar">
  <div class="seg" role="group" aria-label={t('Группировка')}>
    {#each groupBy as g}
      <button type="button" class:on={analyticsView.group === g[0]} onclick={() => setGroup(g[0])}>{t(g[1])}</button>
    {/each}
  </div>
  <span class="sp"></span>
  <span class="tiny dim">{t('Нажмите на строку, чтобы отфильтровать')}</span>
</div>

<div class="card" style="padding:0">
  {#if data && !groups.length}
    <EmptyState
      icon="analytics"
      title={t('Нет данных для группировки')}
      description={t('За выбранный период запросов через роутер не было')}
    />
  {:else}
    <div class="table-wrapper">
      <table>
        <thead>
          <tr>
            <th>{t(groupBy.find((g) => g[0] === analyticsView.group)?.[1] || '')}</th>
            <th>{t('Доля')}</th>
            <th>{t('Токены')}</th>
            <th>{t('Кэш %')}</th>
            <th>{t('Запросов')}</th>
            <th>tok/s</th>
            <th>TTFT</th>
          </tr>
        </thead>
        <tbody>
          {#each groups as g (g.key)}
            {@const gTot = totalTokens(g)}
            {@const sharePct = (gTot / grandTotalTokens) * 100}
            {@const gCache = cacheHitPct(g)}
            <tr
              class="clk"
              class:sel={filter?.key === g.key}
              tabindex="0"
              onclick={() => toggleFilter(g)}
              onkeydown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault()
                  toggleFilter(g)
                }
              }}
            >
              <td>
                <span class="g-dot" style="background:{color(g.key)}"></span>
                <span>{label(g)}</span>
              </td>
              <td class="share-col">
                <div class="row nw tiny tabular">
                  <span>{sharePct.toFixed(1)}%</span>
                  <span class="sp"></span>
                  <span class="dim">{num(gTot)}</span>
                </div>
                <div class="bar" style="height:6px;margin-top:4px">
                  <div style="width:{(newPrompt(g) / maxGroupTok) * 100}%;background:var(--acc)"></div>
                  <div style="width:{((g.cached || 0) / maxGroupTok) * 100}%;background:var(--info)"></div>
                  <div style="width:{((g.completion || 0) / maxGroupTok) * 100}%;background:var(--ok)"></div>
                </div>
              </td>
              <td class="small tabular">
                {num(g.prompt)} <span class="info tiny">({num(g.cached)})</span> / <span class="ok">{num(g.completion)}</span>
              </td>
              <td class="small tabular">{gCache != null ? `${gCache.toFixed(1)}%` : '—'}</td>
              <td class="small tabular">
                {num(g.requests)}
                {#if (g.errors || 0) > 0}
                  <span class="badge bad" style="margin-left:4px">{g.errors}</span>
                {/if}
              </td>
              <td class="small tabular">{g.avg_tps ? g.avg_tps.toFixed(1) : '—'}</td>
              <td class="small tabular">{g.avg_ttft_ms ? `${Math.round(g.avg_ttft_ms)} ${t('мс')}` : '—'}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>

<div class="tiny dim" style="margin-top:8px">
  {t('Учитываются все запросы через роутер (/v1/…, нативный API инстансов и встроенный чат). Кэш — токены промпта, взятые из KV-кэша llama-server (prompt cache), они не пересчитываются заново.')}
</div>

<style>
  .an-hd { gap: 8px; }
  .filter-chip { gap: 4px; padding: 3px 6px 3px 10px; }
  .clear-btn { padding: 1px 3px; min-height: 0; }

  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
  }
  .kpi {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .kpi-lbl { color: var(--fg3); font-size: 12.5px; }
  .kpi-val { font-size: 24px; font-weight: 600; line-height: 1.2; }
  .kpi-sub { font-size: 12px; color: var(--fg2); }

  .chart-card { position: relative; }
  .chart-hd { margin-bottom: 10px; }
  .svg-wrap { position: relative; width: 100%; }
  .chart-svg { width: 100%; height: auto; display: block; }
  .grid { stroke: var(--line); stroke-width: 1; vector-effect: non-scaling-stroke; }
  .ax { fill: var(--fg3); font-size: 11px; text-anchor: middle; }
  .ay { fill: var(--fg3); font-size: 11px; text-anchor: end; }
  .panel-lbl { fill: var(--fg2); font-size: 11.5px; font-weight: 600; }
  .hl { fill: var(--acc); fill-opacity: 0.08; pointer-events: none; }
  .hit { cursor: pointer; outline: none; }
  .hit:focus-visible { fill: var(--acc); fill-opacity: 0.12; }

  .legend { gap: 14px; margin-top: 8px; }
  .legend i { display: inline-block; width: 10px; height: 10px; border-radius: 3px; margin-right: 5px; vertical-align: -1px; }

  .tip {
    position: absolute;
    top: 8px;
    right: 10px;
    background: var(--bg2);
    border: 1px solid var(--line);
    border-radius: var(--r);
    padding: 8px 10px;
    box-shadow: var(--shadow);
    pointer-events: none;
    z-index: 5;
    max-width: min(260px, 90%);
  }

  .grp-bar { margin: 14px 0 8px; }
  .g-dot { display: inline-block; width: 9px; height: 9px; border-radius: 50%; margin-right: 6px; vertical-align: middle; }
  .share-col { min-width: 120px; width: 20%; }
  tr.clk { cursor: pointer; }
  tr.clk:hover, tr.sel { background: var(--bg3); }

  @media (max-width: 960px) {
    .kpi-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  }
  @media (max-width: 520px) {
    .kpi-grid { grid-template-columns: 1fr; }
  }
</style>
