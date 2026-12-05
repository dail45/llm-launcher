<script lang="ts">
  import { onMount } from 'svelte'
  import { api } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { copy, date } from '../lib/fmt'
  import { confirmDlg } from '../lib/dialog.svelte'
  import Modal from '../components/Modal.svelte'
  import Icon from '../components/Icon.svelte'
  import EmptyState from '../components/EmptyState.svelte'

  let tab = $state('aliases')
  let aliases = $state<any[]>([])
  let groups = $state<any[]>([])
  let presets = $state<any[]>([])
  let reqs = $state<any[]>([])
  let newA = $state<any>(null)
  let grp = $state<any>(null)
  let rfilter = $state('')
  let addPid = $state('')

  async function load() {
    try {
      ;[aliases, groups, presets] = await Promise.all([api.get('/api/aliases'), api.get('/api/alias-groups'), api.get('/api/presets')])
    } catch (e) { app.err(e) }
  }
  async function loadReqs() {
    try { reqs = await api.get('/api/router/requests?limit=500') } catch (e) { app.err(e) }
  }
  onMount(() => { load(); loadReqs() })

  const pname = (id: string) => presets.find((p) => p.id === id)?.name || '?'
  const gname = (id: string) => groups.find((g) => g.id === id)?.name || '?'
  const host = $derived(app.status.router_bind === '127.0.0.1' ? '127.0.0.1' : app.status.lan_ip || location.hostname)
  const base = $derived(`http://${host}:${app.status.router_port}`)
  const sortedAliases = $derived([...aliases].sort((a, b) => a.name.localeCompare(b.name)))
  const shownReqs = $derived(reqs.filter((r) => !rfilter || JSON.stringify(r).toLowerCase().includes(rfilter.toLowerCase())))
  const example = $derived(`curl ${base}/v1/chat/completions -H "Authorization: Bearer lll_..." -H "Content-Type: application/json" -d "{\\"model\\":\\"${aliases[0]?.name || 'my-model'}\\",\\"stream\\":true,\\"messages\\":[{\\"role\\":\\"user\\",\\"content\\":\\"${t('Привет')}\\"}]}"`)

  async function copyText(text: string, detail?: string) {
    await copy(text)
    app.toast('success', t('Скопировано'), detail)
  }

  async function saveAlias() {
    try {
      await api.post('/api/aliases', { name: newA.name.trim(), target_type: newA.target_type, target_id: newA.target_id, is_primary: newA.is_primary })
      newA = null
      load()
    } catch (e) { app.err(e) }
  }
  async function delAlias(a: any) {
    if (!(await confirmDlg(t('Удалить алиас?'), a.name, { danger: true }))) return
    try { await api.del('/api/aliases?name=' + encodeURIComponent(a.name)); load() } catch (e) { app.err(e) }
  }
  async function saveGroup() {
    try {
      const body = { id: grp.id || '', name: grp.name, preset_ids: grp.preset_ids }
      const g = grp.id ? await api.put('/api/alias-groups/' + grp.id, body) : await api.post('/api/alias-groups', body)
      if (!grp.id && grp.alias) await api.post('/api/aliases', { name: grp.alias, target_type: 'group', target_id: g.id, is_primary: true })
      grp = null
      load()
    } catch (e) { app.err(e) }
  }
  async function delGroup(g: any) {
    if (!(await confirmDlg(t('Удалить группу?'), g.name + '\n' + t('Алиасы группы тоже будут удалены.'), { danger: true }))) return
    try { await api.del('/api/alias-groups/' + g.id); load() } catch (e) { app.err(e) }
  }
  function move(i: number, d: number) {
    const a = grp.preset_ids
    const j = i + d
    if (j < 0 || j >= a.length) return
    ;[a[i], a[j]] = [a[j], a[i]]
  }
</script>

<div class="page-hd">
  <h1>{t('Алиасы и роутер')}</h1>
</div>

<div class="card" style="margin-bottom:14px">
  <div class="row">
    <b>{t('Единая точка входа OpenAI API')}</b>
    <span class="sp"></span>
    <code>{base}/v1</code>
    <button class="sm icon" title={t('Копировать')} aria-label={t('Копировать')} onclick={() => copyText(base + '/v1')}><Icon name="copy" size={14} /></button>
  </div>
  <div class="small muted" style="margin-top:6px">
    {t('Клиент указывает алиас в поле model. Если пресет не запущен — лаунчер запустит его (и при нехватке памяти выгрузит давно неиспользуемые). Ответ передаётся потоком, включая reasoning_content — размышления видны в реальном времени.')}
    {t('Нативный API конкретного инстанса')}: <code>{base}/instance/&lt;{t('алиас')}&gt;/…</code>
  </div>
  <details style="margin-top:8px">
    <summary class="small">{t('Пример запроса')}</summary>
    <div class="row" style="margin-top:6px">
      <pre style="flex:1">{example}</pre>
      <button class="sm icon" title={t('Копировать')} aria-label={t('Копировать')} onclick={() => copyText(example)}><Icon name="copy" size={14} /></button>
    </div>
  </details>
</div>

<div class="tabs">
  <button class:on={tab === 'aliases'} onclick={() => (tab = 'aliases')}>{t('Алиасы')} ({aliases.length})</button>
  <button class:on={tab === 'groups'} onclick={() => (tab = 'groups')}>{t('Группы')} ({groups.length})</button>
  <button class:on={tab === 'log'} onclick={() => { tab = 'log'; loadReqs() }}>{t('Журнал запросов')}</button>
</div>

{#if tab === 'aliases'}
  <div class="row" style="margin-bottom:10px">
    <span class="small muted">{t('У пресета может быть несколько алиасов; ★ — основной, передаётся в --alias.')}</span>
    <span class="sp"></span>
    <button class="primary" onclick={() => (newA = { name: '', target_type: 'preset', target_id: presets[0]?.id || '', is_primary: false })}><Icon name="plus" size={14} /> {t('Алиас')}</button>
  </div>
  {#if !sortedAliases.length}
    <EmptyState
      icon="aliases"
      title={t('Алиасов нет')}
      description={t('Алиасов нет — пресеты доступны по названию.')}
    >
      {#snippet action()}
        <a class="btn primary" href="#/presets"><Icon name="presets" size={15} /> {t('Перейти к пресетам')}</a>
      {/snippet}
    </EmptyState>
  {:else}
    <div class="card" style="padding:0">
      <div class="table-wrapper">
        <table>
          <thead><tr><th>{t('Алиас')}</th><th>{t('Цель')}</th><th></th><th></th></tr></thead>
          <tbody>
            {#each sortedAliases as a (a.name)}
              {@const inst = a.target_type === 'preset' ? app.instances[a.target_id] : null}
              <tr>
                <td>
                  <span class="row nw" style="gap:6px">
                    <code>{a.name}</code>
                    {#if a.is_primary}<span class="warn" title={t('основной')}><Icon name="star-fill" size={13} /></span>{/if}
                  </span>
                </td>
                <td>
                  {#if a.target_type === 'preset'}<a href="#/presets/{a.target_id}">{pname(a.target_id)}</a>{:else}<span class="badge info">{t('группа')}</span> {gname(a.target_id)}{/if}
                  {#if inst}<span class="dot {inst.state}" style="margin-left:6px"></span>{/if}
                </td>
                <td><button class="sm ghost icon" title={t('Копировать')} aria-label={t('Копировать')} onclick={() => copyText(a.name, a.name)}><Icon name="copy" size={14} /></button></td>
                <td style="text-align:right"><button class="sm ghost danger icon" title={t('Удалить')} aria-label={t('Удалить')} onclick={() => delAlias(a)}><Icon name="trash" size={14} /></button></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  {/if}
{:else if tab === 'groups'}
  <div class="row" style="margin-bottom:10px">
    <span class="small muted">{t('Группа — один алиас на несколько пресетов: используется уже запущенный, иначе первый, который влезает в память (например, 2×GPU → 1×GPU → CPU).')}</span>
    <span class="sp"></span>
    <button class="primary" onclick={() => (grp = { name: '', alias: '', preset_ids: [] })}><Icon name="plus" size={14} /> {t('Группа')}</button>
  </div>
  {#if !groups.length}
    <EmptyState
      icon="aliases"
      title={t('Групп алиасов нет')}
      description={t('Создайте группу, чтобы один алиас автоматически выбирал подходящий пресет по приоритету и доступной памяти.')}
    >
      {#snippet action()}
        <button class="primary" onclick={() => (grp = { name: '', alias: '', preset_ids: [] })}><Icon name="plus" size={14} /> {t('Новая группа')}</button>
      {/snippet}
    </EmptyState>
  {:else}
    <div class="cards">
      {#each groups as g (g.id)}
        <div class="card">
          <div class="row"><b>{g.name}</b><span class="sp"></span>
            {#each aliases.filter((a) => a.target_type === 'group' && a.target_id === g.id) as a}<code class="badge acc">{a.name}</code>{/each}</div>
          <ol class="small" style="margin:8px 0;padding-left:20px">{#each g.preset_ids as pid}<li>{pname(pid)}</li>{/each}</ol>
          <div class="row">
            <button class="sm" onclick={() => (grp = { ...g, preset_ids: [...g.preset_ids] })}><Icon name="edit" size={13} /> {t('Изменить')}</button>
            <span class="sp"></span>
            <button class="sm ghost danger icon" title={t('Удалить')} aria-label={t('Удалить')} onclick={() => delGroup(g)}><Icon name="trash" size={14} /></button>
          </div>
        </div>
      {/each}
    </div>
  {/if}
{:else}
  <div class="row" style="margin-bottom:10px">
    <div class="search-inp search-wrap">
      <Icon name="search" size={14} class="dim" />
      <input placeholder={t('Фильтр…')} bind:value={rfilter} />
    </div>
    <span class="dim small tabular">{shownReqs.length}</span>
    <span class="sp"></span>
    <button onclick={loadReqs}><Icon name="refresh" size={14} /> {t('Обновить')}</button>
  </div>
  {#if !shownReqs.length}
    <EmptyState
      icon="history"
      title={t('Запросов пока не было')}
      description={t('Здесь появятся запросы, прошедшие через OpenAI/Anthropic роутер.')}
    />
  {:else}
    <div class="card" style="padding:0">
      <div class="table-wrapper">
        <table>
          <thead><tr><th>{t('Время')}</th><th>{t('Алиас')}</th><th>{t('Путь')}</th><th>{t('Клиент')}</th><th>{t('Статус')}</th><th>{t('Вход/выход')}</th><th>pp t/s</th><th>tg t/s</th><th>{t('мс')}</th></tr></thead>
          <tbody>
            {#each shownReqs as r}
              <tr>
                <td class="small tabular">{date(r.ts)}</td>
                <td><code class="small">{r.alias}</code></td>
                <td class="small muted">
                  <span class="row nw" style="gap:4px">
                    {r.path}
                    {#if r.stream}<span title="stream"><Icon name="aliases" size={12} /></span>{/if}
                  </span>
                </td>
                <td class="small">{r.principal} <span class="dim">{r.ip}</span></td>
                <td><span class="badge tabular {r.status < 400 ? 'ok' : 'bad'}">{r.status}</span></td>
                <td class="small tabular">{r.prompt_tokens ?? '—'} / {r.completion_tokens ?? '—'}</td>
                <td class="small tabular">{r.pp_tps ? r.pp_tps.toFixed(0) : '—'}</td>
                <td class="small tabular">{r.tps ? r.tps.toFixed(1) : '—'}</td>
                <td class="small tabular">{r.ms}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  {/if}
{/if}

{#if newA}
  <Modal title={t('Новый алиас')} width="480px" onclose={() => (newA = null)}>
    <div class="col">
      <label class="field"><span>{t('Имя (латиница, цифры, - _ . : /)')}</span><input bind:value={newA.name} placeholder="gpt-4o" /></label>
      <label class="field"><span>{t('Тип')}</span><select bind:value={newA.target_type} onchange={() => (newA.target_id = (newA.target_type === 'preset' ? presets[0]?.id : groups[0]?.id) || '')}><option value="preset">{t('пресет')}</option><option value="group">{t('группа')}</option></select></label>
      <label class="field"><span>{t('Цель')}</span>
        <select bind:value={newA.target_id}>
          {#each newA.target_type === 'preset' ? presets : groups as x}<option value={x.id}>{x.name}</option>{/each}
        </select></label>
      {#if newA.target_type === 'preset'}<label class="chk"><input type="checkbox" bind:checked={newA.is_primary} /> {t('Основной (передавать в --alias)')}</label>{/if}
      <div class="small muted">{t('Если алиас уже существует — он будет перенаправлен на новую цель. Так можно незаметно для клиентов менять модель.')}</div>
    </div>
    {#snippet footer()}
      <button onclick={() => (newA = null)}>{t('Отмена')}</button>
      <button class="primary" disabled={!newA.name.trim() || !newA.target_id} onclick={saveAlias}>{t('Сохранить')}</button>
    {/snippet}
  </Modal>
{/if}

{#if grp}
  <Modal title={grp.id ? t('Группа') : t('Новая группа')} width="520px" onclose={() => (grp = null)}>
    <div class="col">
      <label class="field"><span>{t('Название')}</span><input bind:value={grp.name} /></label>
      {#if !grp.id}<label class="field"><span>{t('Алиас группы')}</span><input bind:value={grp.alias} placeholder="chat" /></label>{/if}
      <div class="field"><span>{t('Пресеты по приоритету')}</span>
        {#each grp.preset_ids as pid, i}
          <div class="row nw small"><span class="dim tabular">{i + 1}.</span><span class="sp ell">{pname(pid)}</span>
            <button class="ghost sm icon" title={t('Выше')} aria-label={t('Выше')} onclick={() => move(i, -1)}><Icon name="arrow-up" size={13} /></button>
            <button class="ghost sm icon" title={t('Ниже')} aria-label={t('Ниже')} onclick={() => move(i, 1)}><Icon name="arrow-down" size={13} /></button>
            <button class="ghost sm icon" title={t('Удалить')} aria-label={t('Удалить')} onclick={() => (grp.preset_ids = grp.preset_ids.filter((x: string) => x !== pid))}><Icon name="x" size={13} /></button></div>
        {/each}
        <div class="row nw">
          <select bind:value={addPid} style="flex:1"><option value="">—</option>{#each presets.filter((p) => !grp.preset_ids.includes(p.id)) as p}<option value={p.id}>{p.name}</option>{/each}</select>
          <button class="sm icon" disabled={!addPid} title={t('Добавить')} aria-label={t('Добавить')} onclick={() => { grp.preset_ids = [...grp.preset_ids, addPid]; addPid = '' }}><Icon name="plus" size={14} /></button>
        </div>
      </div>
    </div>
    {#snippet footer()}
      <button onclick={() => (grp = null)}>{t('Отмена')}</button>
      <button class="primary" disabled={!grp.name || !grp.preset_ids.length} onclick={saveGroup}>{t('Сохранить')}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .search-wrap { position: relative; display: flex; align-items: center; }
  .search-wrap :global(.ico) { position: absolute; left: 9px; pointer-events: none; }
  .search-wrap input { width: 100%; padding-left: 28px; }
</style>
