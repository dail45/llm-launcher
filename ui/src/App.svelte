<script lang="ts">
  import { onMount } from 'svelte'
  import { app } from './lib/state.svelte'
  import { t, lang, setLang } from './lib/i18n.svelte'
  import { bytes } from './lib/fmt'
  import { api } from './lib/api'
  import { pwa } from './lib/pwa.svelte'
  import Icon, { type IconName } from './components/Icon.svelte'
  import JobsPopover from './components/JobsPopover.svelte'
  import Toasts from './components/Toasts.svelte'
  import Dialogs from './components/Dialogs.svelte'
  import Login from './pages/Login.svelte'
  import Dashboard from './pages/Dashboard.svelte'
  import Presets from './pages/Presets.svelte'
  import PresetEditor from './pages/PresetEditor.svelte'
  import Models from './pages/Models.svelte'
  import Hf from './pages/Hf.svelte'
  import Backends from './pages/Backends.svelte'
  import Aliases from './pages/Aliases.svelte'
  import Instances from './pages/Instances.svelte'
  import Bench from './pages/Bench.svelte'
  import Analytics from './pages/Analytics.svelte'
  import Chat from './pages/Chat.svelte'
  import Settings from './pages/Settings.svelte'

  type NavItem = { path: string; icon: IconName; label: string; short?: string }
  type NavGroup = { label: string; items: NavItem[] }

  const navGroups: NavGroup[] = [
    {
      label: 'Управление',
      items: [
        { path: '/', icon: 'dashboard', label: 'Дашборд' },
        { path: '/instances', icon: 'instances', label: 'Инстансы и логи', short: 'Инстансы' },
        { path: '/chat', icon: 'chat', label: 'Чат' },
      ],
    },
    {
      label: 'Конфигурация',
      items: [
        { path: '/presets', icon: 'presets', label: 'Пресеты' },
        { path: '/aliases', icon: 'aliases', label: 'Алиасы и роутер' },
      ],
    },
    {
      label: 'Библиотека',
      items: [
        { path: '/models', icon: 'models', label: 'Модели' },
        { path: '/hf', icon: 'hf', label: 'Hugging Face' },
        { path: '/backends', icon: 'engines', label: 'Движки' },
      ],
    },
    {
      label: 'Анализ',
      items: [
        { path: '/analytics', icon: 'analytics', label: 'Аналитика' },
        { path: '/bench', icon: 'bench', label: 'Бенчмарки' },
      ],
    },
  ]

  const settingsItem: NavItem = { path: '/settings', icon: 'settings', label: 'Настройки' }
  const allNavItems: NavItem[] = [...navGroups.flatMap((g) => g.items), settingsItem]

  const mobileTabPaths = ['/', '/chat', '/presets', '/instances']
  const mobileTabItems: NavItem[] = mobileTabPaths
    .map((p) => allNavItems.find((i) => i.path === p)!)
    .filter(Boolean)

  const mobileMoreGroups: NavGroup[] = [
    {
      label: 'Библиотека',
      items: navGroups[2].items,
    },
    {
      label: 'Конфигурация',
      items: navGroups[1].items.filter((i) => !mobileTabPaths.includes(i.path)),
    },
    {
      label: 'Анализ',
      items: navGroups[3].items,
    },
    {
      label: 'Система',
      items: [settingsItem],
    },
  ]

  let theme = $state(localStorage.getItem('lll_theme') || 'dark')
  $effect(() => {
    document.documentElement.dataset.theme = theme
    localStorage.setItem('lll_theme', theme)
    const meta = document.querySelector('meta[name="theme-color"]')
    if (meta) meta.setAttribute('content', theme === 'light' ? '#ffffff' : '#161a21')
  })

  const path = $derived(app.route.split('?')[0])
  const seg = $derived(path.split('/').filter(Boolean))
  const alive = $derived(Object.values(app.instances).filter((i: any) => ['ready', 'loading', 'starting'].includes(i.state)))
  const activeJobs = $derived(
    Object.values(app.jobs).filter((j: any) => j.status === 'running').length +
      Object.values(app.downloads).filter((d: any) => d.status === 'running' || d.status === 'queued').length,
  )

  onMount(() => app.boot())

  let more = $state(false)
  const title = $derived(
    allNavItems.find((i) => i.path !== '/' && path.startsWith(i.path))?.label ?? (path === '/' ? 'Дашборд' : ''),
  )

  $effect(() => {
    path
    more = false
  })

  async function install() {
    if (await pwa.install()) app.toast('success', t('Приложение установлено'))
  }
  async function retry() {
    app.ready = false
    await app.boot()
  }

  function isOn(p: string) {
    return p === '/' ? path === '/' : path.startsWith(p)
  }

  function barColor(pct: number, base: string) {
    if (pct >= 95) return 'var(--bad)'
    if (pct >= 85) return 'var(--warn)'
    return base
  }

  function onWinKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      if (more) more = false
      return
    }
    if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const ae = document.activeElement as HTMLElement | null
      if (ae && (ae.tagName === 'INPUT' || ae.tagName === 'TEXTAREA' || ae.tagName === 'SELECT' || ae.isContentEditable)) return
      const candidates = document.querySelectorAll<HTMLInputElement>('main .search-inp input, main input.search-inp')
      for (const inp of candidates) {
        if (inp.offsetParent !== null) {
          e.preventDefault()
          inp.focus()
          return
        }
      }
    }
  }
</script>

<svelte:window onkeydown={onWinKey} />

{#if !app.ready}
  <div class="empty"><span class="spin"></span></div>
{:else if app.offline}
  <div class="offline">
    <div style="font-size:48px">🦙</div>
    <h2>{t('Нет связи с лаунчером')}</h2>
    <div class="muted small">{t('Компьютер выключен, спит или телефон не в той же сети. Проверьте, что лаунчер запущен и доступен по сети.')}</div>
    <button class="primary" onclick={retry}><Icon name="refresh" size={15} /> {t('Повторить')}</button>
  </div>
{:else if app.needLogin}
  <Login />
{:else}
  <div class="shell">
    <aside>
      <div class="logo">
        <span class="brand-ic" aria-hidden="true">🦙</span>
        <b>Llama Launcher</b>
        {#if app.auth.version}<span class="ver tabular" title={t('Версия')}>v{app.auth.version}</span>{/if}
      </div>
      {#if app.update?.available}
        <a class="upd" href="#/settings?tab=update">
          <Icon name="download" size={13} />
          <span>{t('Доступна версия')} v{app.update.latest}</span>
        </a>
      {/if}
      <nav aria-label={t('Навигация')}>
        {#each navGroups as grp}
          <div class="ngrp">
            <div class="ngrp-lbl">{t(grp.label)}</div>
            {#each grp.items as item}
              <a href={'#' + item.path} class:on={isOn(item.path)}>
                <span class="ic"><Icon name={item.icon} size={16} /></span>
                <span class="ell">{t(item.label)}</span>
                {#if item.path === '/instances' && alive.length}
                  <span class="badge ok cnt tabular">{alive.length}</span>
                {/if}
              </a>
            {/each}
          </div>
        {/each}
      </nav>
      <div class="pin-nav">
        <a href={'#' + settingsItem.path} class:on={isOn(settingsItem.path)}>
          <span class="ic"><Icon name={settingsItem.icon} size={16} /></span>
          <span class="ell">{t(settingsItem.label)}</span>
        </a>
      </div>
      <div class="foot">
        <div class="sys small">
          {#each app.system.gpus || [] as g}
            {@const pct = Math.min(100, (g.used_bytes / Math.max(g.total_bytes, 1)) * 100)}
            <div class="srow" title={g.name}>
              <span class="dim">GPU{g.index}{#if g.util != null} <span class="tabular">· {Math.round(g.util)}%</span>{/if}</span>
              <span class="tabular">{bytes(g.used_bytes, 1)} / {bytes(g.total_bytes, 0)}</span>
            </div>
            <div class="bar thin"><div style="width:{pct}%;background:{barColor(pct, 'var(--acc)')}"></div></div>
          {/each}
          {#if app.system.ram_total}
            {@const rpct = Math.min(100, (app.system.ram_used / Math.max(app.system.ram_total, 1)) * 100)}
            <div class="srow">
              <span class="dim">RAM</span>
              <span class="tabular">{bytes(app.system.ram_used)} / {bytes(app.system.ram_total, 0)}</span>
            </div>
            <div class="bar thin"><div style="width:{rpct}%;background:{barColor(rpct, 'var(--ok)')}"></div></div>
          {/if}
        </div>
        {#if pwa.prompt && !pwa.standalone}
          <button class="sm" style="margin-top:8px;width:100%;justify-content:center" onclick={install}>
            <Icon name="smartphone" size={14} /> {t('Установить приложение')}
          </button>
        {/if}
        <div class="row nw foot-bar" style="margin-top:8px">
          <span class="dot" class:ready={app.sseOk} title={app.sseOk ? t('Подключено') : t('Нет связи')}></span>
          <JobsPopover compact />
          <span class="sp"></span>
          <button class="ghost sm" onclick={() => setLang(lang.v === 'ru' ? 'en' : 'ru')} title={t('Язык')}>{lang.v === 'ru' ? 'EN' : 'RU'}</button>
          <button
            class="ghost sm"
            onclick={() => (theme = theme === 'dark' ? 'light' : 'dark')}
            aria-label={theme === 'dark' ? t('Светлая') : t('Тёмная')}
            title={theme === 'dark' ? t('Светлая') : t('Тёмная')}
          >
            <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={15} />
          </button>
          {#if !app.auth.local}
            <button class="ghost sm" title={t('Выйти')} aria-label={t('Выйти')} onclick={() => app.logout()}>
              <Icon name="logout" size={15} />
            </button>
          {/if}
        </div>
      </div>
    </aside>
    <header class="mtop">
      <span class="mlogo" aria-hidden="true">🦙</span>
      <b class="ell">{t(title)}</b>
      <span class="sp"></span>
      {#if activeJobs > 0}<JobsPopover compact />{/if}
      {#if app.game.active}
        <span class="warn mtop-ic" title={t('Игровой режим')}><Icon name="gamepad" size={16} /></span>
      {/if}
      {#if alive.length}<span class="badge ok tabular">{alive.length} ●</span>{/if}
      <span class="dot" class:ready={app.sseOk} title={app.sseOk ? t('Подключено') : t('Нет связи')}></span>
    </header>
    <main>
      {#if app.game.active}
        <div class="gamebar small">
          <span class="row" style="gap:6px">
            <Icon name="gamepad" size={16} class="warn" />
            <span><b>{t('Игровой режим')}</b>: {app.game.reason === 'manual' ? t('включён вручную') : app.game.reason} — {t('модели выгружены, автозагрузка приостановлена')}</span>
          </span>
          <span class="sp"></span>
          <button class="sm" onclick={async () => { try { app.game = await api.post('/api/gamemode/deactivate') } catch (e) { app.err(e) } }}>{t('Выключить')}</button>
        </div>
      {/if}
      {#if path === '/'}<Dashboard />
      {:else if seg[0] === 'presets' && seg[1]}
        {#key seg[1]}<PresetEditor id={seg[1]} />{/key}
      {:else if seg[0] === 'presets'}<Presets />
      {:else if seg[0] === 'models'}<Models />
      {:else if seg[0] === 'hf'}<Hf />
      {:else if seg[0] === 'backends'}<Backends />
      {:else if seg[0] === 'aliases'}<Aliases />
      {:else if seg[0] === 'instances'}<Instances />
      {:else if seg[0] === 'analytics'}<Analytics />
      {:else if seg[0] === 'bench'}<Bench />
      {:else if seg[0] === 'chat'}<Chat />
      {:else if seg[0] === 'settings'}<Settings />
      {:else}<div class="empty">404</div>
      {/if}
    </main>
    <nav class="mtab" aria-label={t('Навигация')}>
      {#each mobileTabItems as item}
        <a href={'#' + item.path} class:on={isOn(item.path) && !more}>
          <span class="tic">
            <Icon name={item.icon} size={20} />
            {#if item.path === '/instances' && alive.length}<i class="pip"></i>{/if}
          </span>
          <span class="tl">{t(item.short ?? item.label)}</span>
        </a>
      {/each}
      <button type="button" class:on={more || !mobileTabPaths.some((p) => isOn(p))} onclick={() => (more = !more)}>
        <span class="tic">
          <Icon name="more" size={20} />
          {#if activeJobs > 0}<i class="pip info"></i>{/if}
        </span>
        <span class="tl">{t('Ещё')}</span>
      </button>
    </nav>
    {#if more}
      <button type="button" class="mscrim" aria-label={t('Закрыть')} onclick={() => (more = false)}></button>
      <div class="sheet">
        <div class="grab"></div>
        <div class="row nw">
          <JobsPopover />
          <span class="sp"></span>
          {#if app.auth.version}<span class="tiny dim tabular">v{app.auth.version}</span>{/if}
        </div>
        {#each mobileMoreGroups as grp}
          <div class="mgrp">
            <div class="mgrp-lbl">{t(grp.label)}</div>
            <div class="mgrid">
              {#each grp.items as item}
                <a href={'#' + item.path} class:on={isOn(item.path)}>
                  <span class="tic"><Icon name={item.icon} size={20} /></span>
                  <span class="small ell">{t(item.label)}</span>
                </a>
              {/each}
            </div>
          </div>
        {/each}
        <div class="sys small">
          {#each app.system.gpus || [] as g}
            {@const pct = Math.min(100, (g.used_bytes / Math.max(g.total_bytes, 1)) * 100)}
            <div class="srow">
              <span class="dim">GPU{g.index}{#if g.util != null} <span class="tabular">· {Math.round(g.util)}%</span>{/if}</span>
              <span class="tabular">{bytes(g.used_bytes, 1)} / {bytes(g.total_bytes, 0)}</span>
            </div>
            <div class="bar thin"><div style="width:{pct}%;background:{barColor(pct, 'var(--acc)')}"></div></div>
          {/each}
          {#if app.system.ram_total}
            {@const rpct = Math.min(100, (app.system.ram_used / Math.max(app.system.ram_total, 1)) * 100)}
            <div class="srow">
              <span class="dim">RAM</span>
              <span class="tabular">{bytes(app.system.ram_used)} / {bytes(app.system.ram_total, 0)}</span>
            </div>
            <div class="bar thin"><div style="width:{rpct}%;background:{barColor(rpct, 'var(--ok)')}"></div></div>
          {/if}
        </div>
        {#if !pwa.standalone && !pwa.tauri}
          {#if pwa.prompt}
            <button class="primary" style="justify-content:center" onclick={install}>
              <Icon name="smartphone" size={16} /> {t('Установить приложение')}
            </button>
          {:else if pwa.ios}
            <div class="alert small">{t('Чтобы установить приложение: «Поделиться» → «На экран „Домой“».')}</div>
          {:else if !pwa.secure}
            <div class="alert small">{t('Полноценная установка приложения требует HTTPS (Настройки → Сеть и доступ). Ярлык можно добавить через меню браузера → «Добавить на главный экран».')}</div>
          {:else}
            <div class="alert small">{t('Установить приложение: меню браузера → «Установить приложение» / «Добавить на главный экран».')}</div>
          {/if}
        {/if}
        <div class="row">
          <button onclick={() => setLang(lang.v === 'ru' ? 'en' : 'ru')}>
            <Icon name="globe" size={15} /> {lang.v === 'ru' ? 'English' : 'Русский'}
          </button>
          <button onclick={() => (theme = theme === 'dark' ? 'light' : 'dark')}>
            <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={15} /> {theme === 'dark' ? t('Светлая') : t('Тёмная')}
          </button>
          <span class="sp"></span>
          {#if !app.auth.local}
            <button class="danger" onclick={() => app.logout()}>
              <Icon name="logout" size={15} /> {t('Выйти')}
            </button>
          {/if}
        </div>
        {#if app.update?.available}
          <a class="btn" style="justify-content:center" href="#/settings?tab=update">
            <Icon name="download" size={15} /> {t('Доступна версия')} v{app.update.latest}
          </a>
        {/if}
      </div>
    {/if}
  </div>
{/if}
<Toasts />
<Dialogs />

<style>
  :global(:root) { --avail-h: calc(100dvh - 62px); }
  .shell { display: flex; height: 100%; }
  .mtop, .mtab { display: none; }
  .offline { height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; padding: 24px; text-align: center; }
  .offline h2 { margin: 6px 0 0; }

  aside { width: 234px; flex: none; background: var(--bg2); border-right: 1px solid var(--line); display: flex; flex-direction: column; }
  .logo { padding: 15px 16px 10px; font-size: 15px; display: flex; align-items: center; gap: 6px; }
  .brand-ic { font-size: 17px; line-height: 1; }
  .logo .ver { margin-left: auto; font-size: 11px; color: var(--fg3); font-weight: 400; }
  .upd {
    margin: 0 12px 8px;
    font-size: 12px;
    padding: 4px 10px;
    border-radius: 99px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    background: var(--ok-bg);
    color: var(--ok);
    font-weight: 500;
  }
  .upd:hover { text-decoration: none; filter: brightness(1.08); }

  aside nav { display: flex; flex-direction: column; padding: 2px 8px 8px; gap: 10px; flex: 1; overflow: auto; }
  .ngrp { display: flex; flex-direction: column; gap: 1px; }
  .ngrp-lbl {
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--fg3);
    padding: 4px 10px 3px;
  }
  aside nav a, .pin-nav a {
    color: var(--fg2);
    padding: 6px 10px;
    border-radius: 7px;
    display: flex;
    align-items: center;
    gap: 9px;
    transition: background-color 0.12s, color 0.12s;
  }
  aside nav a:hover, .pin-nav a:hover { background: var(--bg3); text-decoration: none; color: var(--fg); }
  aside nav a.on, .pin-nav a.on { background: var(--bg4); color: var(--fg); font-weight: 500; }
  .pin-nav { padding: 6px 8px; border-top: 1px solid var(--line); }
  .ic { width: 16px; display: inline-flex; align-items: center; justify-content: center; opacity: 0.85; flex: none; }
  aside nav a.on .ic, .pin-nav a.on .ic { color: var(--acc); opacity: 1; }
  .cnt { margin-left: auto; }

  .foot { padding: 10px 12px 12px; border-top: 1px solid var(--line); }
  .foot-bar { gap: 4px; }
  .sys { display: flex; flex-direction: column; gap: 3px; }
  .srow { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; font-size: 12px; }
  .bar.thin { margin-bottom: 4px; }

  main { flex: 1; overflow: auto; padding: 22px 26px 40px; min-width: 0; }

  @media (max-width: 760px) {
    :global(:root) {
      --tab-h: 58px;
      --top-h: 46px;
      --avail-h: calc(100dvh - var(--top-h) - var(--tab-h) - env(safe-area-inset-top) - env(safe-area-inset-bottom) - 20px);
    }
    .shell { flex-direction: column; height: 100dvh; }
    aside { display: none; }
    .mtop {
      display: flex;
      align-items: center;
      gap: 8px;
      flex: none;
      height: calc(var(--top-h) + env(safe-area-inset-top));
      padding: env(safe-area-inset-top) 14px 0;
      background: var(--bg2);
      border-bottom: 1px solid var(--line);
      font-size: 15px;
    }
    .mlogo { font-size: 18px; }
    .mtop-ic { display: inline-flex; align-items: center; }
    main { padding: 10px 12px calc(var(--tab-h) + env(safe-area-inset-bottom) + 10px); }
    .mtab {
      display: flex;
      position: fixed;
      z-index: 45;
      left: 0;
      right: 0;
      bottom: 0;
      height: calc(var(--tab-h) + env(safe-area-inset-bottom));
      padding: 0 4px env(safe-area-inset-bottom);
      background: var(--bg2);
      border-top: 1px solid var(--line);
    }
    .mtab a, .mtab button {
      flex: 1;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 3px;
      color: var(--fg3);
      background: none;
      border: 0;
      border-radius: 0;
      padding: 4px 0;
      font-size: 11px;
      text-decoration: none;
      min-width: 0;
    }
    .mtab .on { color: var(--acc); }
    .tic { display: inline-flex; align-items: center; justify-content: center; line-height: 1; position: relative; }
    .tl { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .pip { position: absolute; top: -2px; right: -6px; width: 7px; height: 7px; border-radius: 50%; background: var(--ok); }
    .pip.info { background: var(--info); }
    .mscrim { position: fixed; inset: 0; z-index: 43; background: rgba(0, 0, 0, 0.45); border: 0; border-radius: 0; padding: 0; }
    .sheet {
      position: fixed;
      z-index: 44;
      left: 0;
      right: 0;
      bottom: calc(var(--tab-h) + env(safe-area-inset-bottom));
      max-height: 76dvh;
      overflow: auto;
      overscroll-behavior: contain;
      background: var(--bg2);
      border-top: 1px solid var(--line);
      border-radius: 16px 16px 0 0;
      padding: 8px 14px 14px;
      display: flex;
      flex-direction: column;
      gap: 12px;
      animation: up 0.18s ease-out;
    }
    @keyframes up { from { transform: translateY(30px); opacity: 0; } }
    .grab { width: 38px; height: 4px; border-radius: 4px; background: var(--bg4); margin: 0 auto; }
    .mgrp { display: flex; flex-direction: column; gap: 6px; }
    .mgrp-lbl {
      font-size: 11px;
      font-weight: 600;
      letter-spacing: 0.05em;
      text-transform: uppercase;
      color: var(--fg3);
    }
    .mgrid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
    .mgrid a {
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 6px;
      padding: 10px 6px;
      border-radius: 10px;
      background: var(--bg3);
      color: var(--fg2);
      text-align: center;
      position: relative;
      text-decoration: none;
      min-width: 0;
    }
    .mgrid a span.ell { max-width: 100%; }
    .mgrid a.on { background: var(--bg4); color: var(--fg); }
  }
</style>
