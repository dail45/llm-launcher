<script lang="ts">
  import { onMount } from 'svelte'
  import { api } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import { copy, bytes } from '../lib/fmt'
  import { confirmDlg } from '../lib/dialog.svelte'
  import { startPreset, stopPreset, stateCls, stateTxt, isAlive } from '../lib/actions'
  import { presetsView } from '../lib/viewState.svelte'
  import Modal from '../components/Modal.svelte'
  import Icon from '../components/Icon.svelte'
  import EmptyState from '../components/EmptyState.svelte'

  let presets = $state<any[]>([])
  let models = $state<Record<string, any>>({})
  let backends = $state<any[]>([])
  let aliases = $state<any[]>([])
  let busy = $state<Record<string, boolean>>({})
  let showImport = $state(false)
  let showIoMenu = $state(false)
  let impCmd = $state('')
  let impBackend = $state('')
  let impBusy = $state(false)
  let fileInput = $state<HTMLInputElement>()
  let menuWrap = $state<HTMLElement>()

  async function load() {
    try {
      const [p, m, b, a] = await Promise.all([api.get('/api/presets'), api.get('/api/models'), api.get('/api/backends'), api.get('/api/aliases')])
      presets = p.sort((x: any, y: any) => x.order - y.order || x.name.localeCompare(y.name))
      models = Object.fromEntries(m.map((x: any) => [x.id, x]))
      backends = b
      aliases = a
      impBackend = impBackend || b.find((x: any) => x.is_default)?.id || b[0]?.id || ''
    } catch (e) { app.err(e) }
  }
  onMount(load)

  function onWinClick(e: MouseEvent) {
    if (showIoMenu && menuWrap && !menuWrap.contains(e.target as Node)) showIoMenu = false
  }
  function onWinKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && showIoMenu) showIoMenu = false
  }

  const backendOf = (id: string) => backends.find((b) => b.id === id)
  const bname = (id: string) => backendOf(id)?.name || '?'
  const impIsStrata = $derived(backendOf(impBackend)?.engine === 'rusting_strata')
  const aliasOf = (id: string) => aliases.filter((a) => a.target_type === 'preset' && a.target_id === id)
  const shown = $derived(
    presets.filter(
      (p) =>
        !presetsView.filter ||
        (p.name + ' ' + (models[p.model_id]?.file_name || '') + ' ' + (p.group || '') + ' ' + aliasOf(p.id).map((a) => a.name).join(' '))
          .toLowerCase()
          .includes(presetsView.filter.toLowerCase()),
    ),
  )
  const groups = $derived([...new Set(shown.map((p) => p.group || ''))].sort())

  async function toggle(p: any) {
    busy[p.id] = true
    const i = app.instances[p.id]
    if (i && isAlive(i.state)) await stopPreset(p.id)
    else await startPreset(p.id, p.name)
    busy[p.id] = false
  }
  async function togglePin(p: any) {
    try {
      const updated = await api.put('/api/presets/' + p.id, { ...p, pinned: !p.pinned })
      p.pinned = updated.pinned
      app.toast('info', updated.pinned ? t('Пресет закреплён') : t('Пресет откреплён'), p.name)
    } catch (e) { app.err(e) }
  }
  async function clone(p: any) {
    try { const c = await api.post(`/api/presets/${p.id}/clone`); app.go('/presets/' + c.id) } catch (e) { app.err(e) }
  }
  async function del(p: any) {
    if (!(await confirmDlg(t('Удалить пресет?'), p.name, { danger: true, ok: t('Удалить') }))) return
    try { await api.del('/api/presets/' + p.id); load() } catch (e) { app.err(e) }
  }
  async function copyCmd(p: any) {
    try { const c = await api.get(`/api/presets/${p.id}/command`); await copy(c.cmd); app.toast('success', t('Команда скопирована')) } catch (e) { app.err(e) }
  }
  async function doImport() {
    impBusy = true
    try {
      const r = await api.post('/api/presets/import-command', { backend_id: impBackend, command: impCmd })
      sessionStorage.setItem('lll_draft', JSON.stringify({ backend_id: impBackend, ...r }))
      showImport = false
      app.go('/presets/new')
    } catch (e) { app.err(e) } finally { impBusy = false }
  }
  async function exportAll() {
    showIoMenu = false
    try {
      const d = await api.get('/api/presets/export')
      const a = document.createElement('a')
      a.href = URL.createObjectURL(new Blob([JSON.stringify(d, null, 2)], { type: 'application/json' }))
      a.download = 'llama-launcher-presets.json'
      a.click()
    } catch (e) { app.err(e) }
  }
  async function importFile(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0]
    if (!f) return
    try {
      const r = await api.post('/api/presets/import', JSON.parse(await f.text()))
      app.toast('success', t('Импортировано пресетов: {n}', { n: r.imported ?? r.count ?? '' }), (r.warnings || []).join('\n'))
      load()
    } catch (e) { app.err(e) }
    ;(e.target as HTMLInputElement).value = ''
  }
</script>

<svelte:window onclick={onWinClick} onkeydown={onWinKey} />

<div class="page-hd">
  <h1>{t('Пресеты')}</h1>
  <span class="badge tabular">{presets.length}</span>
  <span class="sp"></span>
  <input class="search-inp" placeholder={t('Поиск…')} bind:value={presetsView.filter} />
  <div class="menu-wrap" bind:this={menuWrap}>
    <button
      aria-haspopup="menu"
      aria-expanded={showIoMenu}
      onclick={() => (showIoMenu = !showIoMenu)}
    >
      <Icon name="more" size={15} />
      <span>{t('Импорт / Экспорт')}</span>
    </button>
    {#if showIoMenu}
      <div class="menu-pop" role="menu">
        <button role="menuitem" onclick={() => { showIoMenu = false; showImport = true }}>
          <Icon name="sliders" size={14} /> {t('Импорт команды')}
        </button>
        <button role="menuitem" onclick={() => { showIoMenu = false; fileInput?.click() }}>
          <Icon name="upload" size={14} /> {t('Импорт файла')}
        </button>
        <div class="sep"></div>
        <button role="menuitem" onclick={exportAll}>
          <Icon name="download" size={14} /> {t('Экспорт')}
        </button>
      </div>
    {/if}
  </div>
  <input type="file" accept=".json" bind:this={fileInput} onchange={importFile} hidden />
  <button class="primary" onclick={() => app.go('/presets/new')}>
    <Icon name="plus" size={15} />
    {t('Новый пресет')}
  </button>
</div>

{#if presets.length === 0}
  <EmptyState
    icon="presets"
    title={t('Пресетов пока нет')}
    description={t('Пресет — это модель + сборка llama.cpp + параметры запуска. Создайте первый или импортируйте готовую команду llama-server.')}
  >
    {#snippet action()}
      <button class="primary" onclick={() => app.go('/presets/new')}><Icon name="plus" size={15} /> {t('Новый пресет')}</button>
      <button onclick={() => (showImport = true)}><Icon name="sliders" size={15} /> {t('Импорт команды')}</button>
    {/snippet}
  </EmptyState>
{:else if shown.length === 0}
  <EmptyState
    icon="search"
    title={t('Ничего не найдено')}
    description={t('Попробуйте изменить поисковый запрос.')}
  >
    {#snippet action()}
      <button onclick={() => (presetsView.filter = '')}>{t('Сбросить фильтры')}</button>
    {/snippet}
  </EmptyState>
{:else}
  {#each groups as g}
    {#if g}<h2 class="grp-hd">{g}</h2>{/if}
    <div class="cards">
      {#each shown.filter((p) => (p.group || '') === g) as p (p.id)}
        {@const i = app.instances[p.id]}
        {@const m = models[p.model_id]}
        {@const bk = backendOf(p.backend_id)}
        {@const ctxVal = p.args?.['--ctx-size'] ?? p.args?.['--ctx']}
        <div class="card pc" style={p.color ? `border-top:3px solid ${p.color}` : ''}>
          <div class="row nw">
            <span class="dot {i?.state || ''}"></span>
            <a href="#/presets/{p.id}" class="name ell">{p.icon ? p.icon + ' ' : ''}{p.name}</a>
            {#if p.version}<span class="tiny dim tabular">v{p.version}</span>{/if}
            <span class="sp"></span>
            {#if i}<span class="badge {stateCls(i.state)}">{stateTxt(i.state)}</span>{/if}
          </div>
          <div class="small muted ell tabular" title={m?.paths?.[0]}>
            {m ? m.file_name : t('модель не найдена')}{m ? ' · ' + bytes(m.size) : ''}
          </div>
          <div class="row small" style="margin-top:6px;gap:5px">
            {#if bk?.engine === 'rusting_strata'}
              <span class="badge strata">RustingStrata</span>
            {/if}
            <span class="badge">{bname(p.backend_id)}</span>
            {#each aliasOf(p.id) as a}
              <code class="badge acc" title={a.is_primary ? t('основной алиас') : ''}>{a.name}{a.is_primary ? ' ★' : ''}</code>
            {/each}
            {#if ctxVal}<span class="badge tabular">ctx {ctxVal}</span>{/if}
            {#if p.pinned}<span class="badge warn" title={t('Закреплён (не выгружать)')}><Icon name="pin" size={11} /></span>{/if}
            {#if p.autostart}<span class="badge info">{t('автозапуск')}</span>{/if}
          </div>
          <div class="row" style="margin-top:auto;padding-top:10px">
            <button class="sm" class:primary={!i || !isAlive(i.state)} disabled={busy[p.id]} onclick={() => toggle(p)}>
              {#if busy[p.id]}
                <span class="spin"></span>
              {:else if i && isAlive(i.state)}
                <Icon name="stop" size={13} /> {t('Стоп')}
              {:else}
                <Icon name="play" size={13} /> {t('Запустить')}
              {/if}
            </button>
            <button class="sm" onclick={() => app.go('/presets/' + p.id)}>
              <Icon name="edit" size={13} /> {t('Изменить')}
            </button>
            <span class="sp"></span>
            <button class="sm ghost" aria-label={t('Копировать команду')} title={t('Копировать команду')} onclick={() => copyCmd(p)}>
              <Icon name="copy" size={14} />
            </button>
            <button class="sm ghost" aria-label={t('Клонировать')} title={t('Клонировать')} onclick={() => clone(p)}>
              <Icon name="clone" size={14} />
            </button>
            <button
              class="sm ghost pin-btn"
              class:on={p.pinned}
              aria-label={t('Закреплён (не выгружать)')}
              title={t('Закреплён (не выгружать)')}
              onclick={() => togglePin(p)}
            >
              <Icon name="pin" size={14} />
            </button>
            <button class="sm ghost danger" aria-label={t('Удалить')} title={t('Удалить')} onclick={() => del(p)}>
              <Icon name="trash" size={14} />
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/each}
{/if}

{#if showImport}
  <Modal title={impIsStrata ? t('Импорт команды RustingStrata') : t('Импорт команды llama-server')} onclose={() => (showImport = false)} width="720px">
    <div class="col">
      <div class="small muted">{t('Вставьте строку запуска (bat/ps1/sh). Параметры распознаются по --help выбранной сборки, модель ищется среди известных файлов.')}</div>
      <label class="field"><span>{t('Сборка')}</span>
        <select bind:value={impBackend}>{#each backends as b}<option value={b.id}>{b.name}</option>{/each}</select>
      </label>
      <textarea
        rows="8"
        bind:value={impCmd}
        placeholder={impIsStrata ? 'rustingstrata.exe serve -m D:\\models\\qwen.gguf --gpu --ctx 32768 --kv q8' : 'llama-server.exe -m D:\\models\\qwen.gguf -c 32768 -ngl 99 -fa on --jinja'}
      ></textarea>
    </div>
    {#snippet footer()}
      <button onclick={() => (showImport = false)}>{t('Отмена')}</button>
      <button class="primary" disabled={!impCmd.trim() || !impBackend || impBusy} onclick={doImport}>{t('Распознать')}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .pc { display: flex; flex-direction: column; gap: 4px; }
  .name { color: var(--fg); font-weight: 600; font-size: 15px; }
  .grp-hd { margin-top: 16px; margin-bottom: 8px; }
  .pin-btn.on { color: var(--warn); }
</style>
