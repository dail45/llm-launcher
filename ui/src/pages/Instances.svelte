<script lang="ts">
  import { onMount, onDestroy, tick } from 'svelte'
  import { api } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { bytes, ago, copy, time, dur } from '../lib/fmt'
  import { confirmDlg } from '../lib/dialog.svelte'
  import { startPreset, stopPreset, stateCls, stateTxt, isAlive } from '../lib/actions'
  import Icon from '../components/Icon.svelte'
  import EmptyState from '../components/EmptyState.svelte'

  const insts = $derived(Object.values(app.instances).sort((a: any, b: any) => b.started_at - a.started_at) as any[])
  let aliases = $state<any[]>([])
  let sel = $state<string>(new URLSearchParams(app.route.split('?')[1] || '').get('id') || '')
  let logs = $state<any[]>([])
  let logsLoading = $state(false)
  let follow = $state(true)
  let filter = $state('')
  let onlyErr = $state(false)
  let box = $state<HTMLDivElement>()
  const cur = $derived(app.instances[sel])
  const curAliases = $derived(aliasesFor(cur))

  function aliasesFor(i: any): string[] {
    if (!i) return []
    const pid = i.preset_id || i.id
    const list = aliases
      .filter((a) => a.target_type === 'preset' && a.target_id === pid)
      .sort((a, b) => (b.is_primary ? 1 : 0) - (a.is_primary ? 1 : 0))
      .map((a) => a.name)
    if (!list.length && i.alias) return [i.alias]
    return list
  }

  async function copyModelName(name: string) {
    await copy(name)
    app.toast('success', t('Скопировано'), name)
  }

  async function copyText(text: string) {
    await copy(text)
    app.toast('success', t('Скопировано'))
  }

  $effect(() => {
    if (!sel && insts.length) sel = insts[0].id
  })
  $effect(() => {
    const id = sel
    if (!id) {
      logs = []
      logsLoading = false
      return
    }
    let cancelled = false
    logs = []
    logsLoading = true
    api.get(`/api/instances/${id}/logs?tail=2000`)
      .then((l) => {
        if (cancelled) return
        logs = l
        scroll()
      })
      .catch((e) => {
        if (!cancelled) app.err(e)
      })
      .finally(() => {
        if (!cancelled) logsLoading = false
      })
    return () => { cancelled = true }
  })
  const onLog = (e: any) => {
    if (e.instance !== sel) return
    logs.push({ ts: e.ts, stream: e.stream, line: e.line })
    if (logs.length > 5000) logs.splice(0, logs.length - 5000)
    scroll()
  }
  onMount(() => {
    app.logListeners.add(onLog)
    api.get('/api/aliases').then((a) => (aliases = a)).catch(() => {})
  })
  onDestroy(() => app.logListeners.delete(onLog))
  async function scroll() {
    if (!follow) return
    await tick()
    if (box) box.scrollTop = box.scrollHeight
  }
  const errRe = /error|failed|fatal|out of memory|exception|abort/i
  const shown = $derived(logs.filter((l) => (!onlyErr || errRe.test(l.line)) && (!filter || l.line.toLowerCase().includes(filter.toLowerCase()))))

  async function stopAll() {
    if (!(await confirmDlg(t('Остановить все инстансы?'), '', { danger: true }))) return
    try { await api.post('/api/instances/stop-all') } catch (e) { app.err(e) }
  }
  async function remove(i: any) {
    try { await api.del('/api/instances/' + i.id); if (sel === i.id) sel = '' } catch (e) { app.err(e) }
  }
  function onScroll() {
    if (!box) return
    follow = box.scrollHeight - box.scrollTop - box.clientHeight < 40
  }
</script>

<div class="page-hd">
  <h1>{t('Инстансы и логи')}</h1>
  {#if insts.length}<span class="badge tabular">{insts.length}</span>{/if}
  <span class="sp"></span>
  {#if insts.some((i) => isAlive(i.state))}
    <button class="danger" onclick={stopAll}><Icon name="stop" size={14} /> {t('Остановить все')}</button>
  {/if}
</div>

{#if !insts.length}
  <EmptyState
    icon="instances"
    title={t('Нет запущенных инстансов')}
    description={t('Инстансов нет. Они появятся после запуска пресета.')}
  >
    {#snippet action()}
      <a class="btn primary" href="#/presets"><Icon name="presets" size={15} /> {t('Перейти к пресетам')}</a>
    {/snippet}
  </EmptyState>
{:else}
  <div class="grid split-aside">
    <div class="col" style="gap:6px">
      {#each insts as i (i.id)}
        <button class="it" class:on={sel === i.id} onclick={() => (sel = i.id)}>
          <span class="dot {i.state}"></span>
          <span class="ell" style="flex:1;text-align:left">{i.preset_name}</span>
          <span class="badge {stateCls(i.state)}">{stateTxt(i.state)}</span>
        </button>
      {/each}
    </div>
    {#if cur}
      <div class="col" style="min-width:0">
        <div class="card">
          <div class="row">
            <b>{cur.preset_name}</b>
            {#if cur.engine === 'rusting_strata'}
              <span class="badge strata">RustingStrata</span>
            {/if}
            <span class="sp"></span>
            {#if isAlive(cur.state)}
              <button class="sm" onclick={() => stopPreset(cur.id)}><Icon name="stop" size={13} /> {t('Стоп')}</button>
              <button class="sm" onclick={async () => { await stopPreset(cur.id); await startPreset(cur.id, cur.preset_name) }}><Icon name="refresh" size={13} /> {t('Перезапуск')}</button>
              {#if cur.engine === 'rusting_strata' && cur.webui_enabled}
                <a class="sm btn" href="http://127.0.0.1:{cur.port}/" target="_blank" rel="noopener noreferrer">
                  Strata WebUI <Icon name="external" size={12} />
                </a>
              {/if}
            {:else}
              <button class="sm primary" onclick={() => startPreset(cur.id, cur.preset_name)}><Icon name="play" size={13} /> {t('Запустить')}</button>
              <button class="sm ghost" onclick={() => remove(cur)}><Icon name="x" size={13} /> {t('Убрать')}</button>
            {/if}
            <a class="sm btn" href="#/presets/{cur.preset_id}">{t('Пресет')}</a>
          </div>
          <div class="row" style="margin-top:8px;gap:6px">
            <span class="dim tiny">{t('Алиасы (model)')}:</span>
            {#if curAliases.length}
              {#each curAliases as a, idx}
                <button type="button" class="sm mono" class:primary={idx === 0} style="padding:2px 8px;font-size:12px" title={t('Нажмите, чтобы скопировать имя для поля model в API')} onclick={() => copyModelName(a)}>{a}</button>
              {/each}
            {:else}
              <button type="button" class="sm mono ghost" style="padding:2px 8px;font-size:12px" title={t('Алиасы не заданы — в API используется имя пресета (нажмите, чтобы скопировать)')} onclick={() => copyModelName(cur.preset_name)}>{cur.preset_name} <span class="dim">({t('по умолчанию')})</span></button>
              <a class="tiny" href="#/aliases">{t('+ Алиас')}</a>
            {/if}
          </div>
          <div class="kv small" style="margin-top:8px">
            <span>{t('Порт / PID')}</span><span class="tabular">{cur.port} / {cur.pid ?? '—'}</span>
            <span>{t('Запущен')}</span><span>{ago(cur.started_at)} {t('назад')}{cur.ready_at ? ` · ${t('загрузка заняла')} ${dur(cur.ready_at - cur.started_at)}` : ''}</span>
            {#if cur.offloaded}<span>{cur.engine === 'rusting_strata' ? t('Эксперты в VRAM') : t('Слои на GPU')}</span><span>{cur.offloaded}</span>{/if}
            {#if cur.expert_hit_pct != null}<span>{t('Кэш экспертов')}</span><span class="tabular">{cur.expert_hit_pct.toFixed(1)}% hit</span>{/if}
            {#if cur.mtp_accept_pct != null}<span>MTP drafts</span><span class="tabular">{cur.mtp_accept_pct.toFixed(1)}%</span>{/if}
            {#if cur.vram_bytes || cur.ram_bytes}<span>{t('Память')}</span><span class="tabular">VRAM {bytes(cur.vram_bytes)} · RAM {bytes(cur.ram_bytes)}</span>{/if}
            {#if Object.keys(cur.mem_estimate || {}).length}<span>{t('Оценка')}</span><span>{Object.entries(cur.mem_estimate).map(([k, v]) => `${k}: ${bytes(v as number)}`).join(' · ')}</span>{/if}
            <span>{t('Запросов / токенов')}</span><span class="tabular">{cur.requests_total} / {cur.tokens_generated}{cur.last_tps ? ` · ${cur.last_tps.toFixed(1)} tok/s` : ''}</span>
            {#if cur.restarts}<span>{t('Перезапусков')}</span><span class="tabular">{cur.restarts}</span>{/if}
            {#if cur.exit_code != null}<span>{t('Код выхода')}</span><span class="tabular">{cur.exit_code}</span>{/if}
          </div>
          {#if cur.error_hint}<div class="alert bad small" style="margin-top:8px"><b>{t('Подсказка')}:</b> {cur.error_hint}</div>{/if}
          {#if cur.error && cur.error !== cur.error_hint}<div class="alert bad small" style="margin-top:6px">{cur.error}</div>{/if}
          <details style="margin-top:8px"><summary class="small">{t('Команда запуска')}</summary>
            <div class="row" style="margin-top:6px">
              <pre style="flex:1">{cur.command}</pre>
              <button class="sm icon" title={t('Копировать')} aria-label={t('Копировать')} onclick={() => copyText(cur.command)}><Icon name="copy" size={14} /></button>
            </div>
          </details>
        </div>
        <div class="card" style="padding:0;display:flex;flex-direction:column;min-height:0">
          <div class="row" style="padding:8px 10px;border-bottom:1px solid var(--line)">
            <div class="search-inp search-wrap">
              <Icon name="search" size={14} class="dim" />
              <input placeholder={t('Фильтр логов…')} bind:value={filter} />
            </div>
            <label class="chk small"><input type="checkbox" bind:checked={onlyErr} /> {t('только ошибки')}</label>
            <span class="sp"></span>
            {#if logsLoading}<span class="spin"></span>{/if}
            <label class="chk small"><input type="checkbox" bind:checked={follow} onchange={() => scroll()} /> {t('автопрокрутка')}</label>
            <button class="sm icon" title={t('Копировать')} aria-label={t('Копировать')} onclick={() => copyText(logs.map((l) => l.line).join('\n'))}><Icon name="copy" size={14} /></button>
          </div>
          <div class="logs mono" bind:this={box} onscroll={onScroll}>
            {#if logsLoading && !logs.length}
              <div class="row dim small" style="padding:12px 4px"><span class="spin"></span> {t('Загрузка логов…')}</div>
            {:else}
              {#each shown as l}
                <div class="ln" class:err={errRe.test(l.line)}><span class="dim">{time(l.ts)}</span> {l.line}</div>
              {/each}
              {#if !shown.length}<div class="dim">{t('пусто')}</div>{/if}
            {/if}
          </div>
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .it { width: 100%; justify-content: flex-start; }
  .it.on { border-color: var(--acc); background: var(--bg3); }
  .search-wrap { position: relative; display: flex; align-items: center; }
  .search-wrap :global(.ico) { position: absolute; left: 9px; pointer-events: none; }
  .search-wrap input { width: 100%; padding-left: 28px; }
  .logs { height: clamp(280px, calc(100dvh - 290px), 680px); overflow: auto; padding: 8px 10px; font-size: 12px; background: var(--bg); border-radius: 0 0 10px 10px; }
  .ln { white-space: pre-wrap; word-break: break-all; }
  .ln.err { color: var(--bad); }
  @media (max-width: 760px) {
    .logs { height: clamp(220px, 48dvh, 420px); }
  }
</style>
