<script lang="ts">
  import { onMount } from 'svelte'
  import { api, download, raw } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t, lang, setLang } from '../lib/i18n.svelte'
  import { date, copy, bytes } from '../lib/fmt'
  import { confirmDlg } from '../lib/dialog.svelte'
  import Modal from '../components/Modal.svelte'
  import Qr from '../components/Qr.svelte'
  import UpdateCard from '../components/UpdateCard.svelte'
  import Icon from '../components/Icon.svelte'
  import EmptyState from '../components/EmptyState.svelte'

  let tab = $state(new URLSearchParams(app.route.split('?')[1] || '').get('tab') || 'general')
  $effect(() => {
    const q = new URLSearchParams(app.route.split('?')[1] || '').get('tab')
    if (q) tab = q
  })
  let s = $state<any>(null)
  let orig = ''
  let origCacheText = $state('')
  let pw1 = $state('')
  let pw2 = $state('')
  let keys = $state<any[]>([])
  let sessions = $state<any[]>([])
  let seclog = $state<any[]>([])
  let aliases = $state<any[]>([])
  let keyForm = $state<any>(null)
  let newSecret = $state('')
  let autostart = $state<boolean | null>(null)
  let restoreEl = $state<HTMLInputElement>()
  let cacheText = $state('')
  let gameText = $state('')
  let ignoreText = $state('')
  let gpuProcs = $state<any[]>([])
  let mcp = $state<any[]>([])
  let mcpForm = $state<any>(null)
  let mcpBusy = $state(false)

  async function loadGpuProcs() {
    try { gpuProcs = (await api.get('/api/gamemode/processes')).processes } catch { gpuProcs = [] }
  }
  const lines = (x: string) => x.split('\n').map((l) => l.trim()).filter(Boolean)
  function addTo(kind: 'game' | 'ignore', name: string) {
    if (kind === 'game') gameText = [...new Set([...lines(gameText), name])].join('\n')
    else ignoreText = [...new Set([...lines(ignoreText), name])].join('\n')
  }
  async function gameToggle(on: boolean) {
    try { app.game = await api.post(on ? '/api/gamemode/activate' : '/api/gamemode/deactivate') } catch (e) { app.err(e) }
  }

  async function loadMcp() {
    try { mcp = await api.get('/api/mcp/servers') } catch (e) { app.err(e) }
  }
  function editMcp(x?: any) {
    mcpForm = x
      ? { ...x, argsText: (x.args || []).join('\n'), envText: Object.entries(x.env || {}).map(([k, v]) => `${k}=${v}`).join('\n'), headersText: Object.entries(x.headers || {}).map(([k, v]) => `${k}: ${v}`).join('\n') }
      : { name: '', transport: 'stdio', command: 'npx', argsText: '-y\n@modelcontextprotocol/server-filesystem\nC:\\Users', envText: '', cwd: '', url: '', headersText: '', enabled: true, auto_approve: false }
  }
  function kv(text: string, sep: string) {
    const o: Record<string, string> = {}
    for (const l of lines(text)) { const i = l.indexOf(sep); if (i > 0) o[l.slice(0, i).trim()] = l.slice(i + 1).trim() }
    return o
  }
  async function saveMcp() {
    const f = mcpForm
    const body = { name: f.name, transport: f.transport, command: f.command, args: lines(f.argsText), env: kv(f.envText, '='), cwd: f.cwd, url: f.url, headers: kv(f.headersText, ':'), enabled: f.enabled, auto_approve: f.auto_approve }
    mcpBusy = true
    try {
      const r = f.id ? await api.put('/api/mcp/servers/' + f.id, body) : await api.post('/api/mcp/servers', body)
      if (r.status && !r.status.connected) app.toast('error', t('Не удалось подключиться'), r.status.error || '')
      else if (r.status) app.toast('success', t('Подключено'), `${r.status.tools} ${t('инструментов')}`)
      mcpForm = null
      await loadMcp()
    } catch (e) { app.err(e) } finally { mcpBusy = false }
  }
  async function reconnectMcp(x: any) {
    try { const st = await api.post(`/api/mcp/servers/${x.id}/reconnect`); if (!st.connected) app.toast('error', x.name, st.error || ''); await loadMcp() } catch (e) { app.err(e) }
  }
  async function toggleMcp(x: any) {
    try { await api.put('/api/mcp/servers/' + x.id, { ...x, enabled: !x.enabled }); await loadMcp() } catch (e) { app.err(e) }
  }
  async function delMcp(x: any) {
    if (!(await confirmDlg(t('Удалить MCP-сервер?'), x.name, { danger: true }))) return
    try { await api.del('/api/mcp/servers/' + x.id); await loadMcp() } catch (e) { app.err(e) }
  }

  async function load() {
    try {
      s = await api.get('/api/settings')
      orig = JSON.stringify(s)
      cacheText = Object.entries(s.custom_cache_bits || {}).map(([k, v]) => `${k}=${v}`).join('\n')
      origCacheText = cacheText
      gameText = (s.game_processes || []).join('\n')
      ignoreText = (s.game_ignore || []).join('\n')
      ;[keys, sessions, aliases] = await Promise.all([api.get('/api/keys'), api.get('/api/auth/sessions'), api.get('/api/aliases')])
      api.get('/api/system/autostart').then((r) => (autostart = r.enabled)).catch(() => (autostart = null))
    } catch (e) { app.err(e) }
  }
  onMount(load)
  const dirty = $derived(s && (JSON.stringify(s) !== orig || cacheText !== origCacheText || gameText !== (s.game_processes || []).join('\n') || ignoreText !== (s.game_ignore || []).join('\n')))

  async function save() {
    const bits: Record<string, number> = {}
    for (const l of cacheText.split('\n')) { const [k, v] = l.split('='); if (k?.trim() && v && !isNaN(+v)) bits[k.trim()] = +v }
    s.custom_cache_bits = bits
    try {
    s.game_processes = lines(gameText)
    s.game_ignore = lines(ignoreText)
    const list = (x: any) => (Array.isArray(x) ? x : String(x || '').split(/[\n,]/)).map((v: string) => v.trim()).filter(Boolean)
    s.allowed_subnets = list(s.allowed_subnets)
    s.trusted_proxies = list(s.trusted_proxies)
    s.cors_origins = list(s.cors_origins)
      const r = await api.put('/api/settings', s)
      if (s.language !== lang.v) setLang(s.language)
      app.toast('success', t('Настройки сохранены'), r.restarting ? t('Сетевые параметры изменены — сервер перезапускается. Если поменяли порт UI — откройте новый адрес.') : '')
      await load()
      app.status = await api.get('/api/status')
      if (r.restarting) setTimeout(async () => { try { app.status = await api.get('/api/status') } catch {} }, 2500)
    } catch (e) { app.err(e) }
  }
  async function setPw() {
    if (pw1.length < 8) return app.toast('error', t('Минимум 8 символов'))
    if (pw1 !== pw2) return app.toast('error', t('Пароли не совпадают'))
    try { await api.post('/api/auth/password', { password: pw1 }); pw1 = pw2 = ''; app.toast('success', t('Пароль установлен')); app.auth = await api.get('/api/auth/status') } catch (e) { app.err(e) }
  }
  async function saveKey() {
    const body = { name: keyForm.name, scopes: keyForm.scopes.split(',').map((x: string) => x.trim()).filter(Boolean), can_load: keyForm.can_load, can_manage: keyForm.can_manage, expires_at: keyForm.expires ? Math.floor(new Date(keyForm.expires).getTime() / 1000) : null }
    try {
      if (keyForm.id) await api.put('/api/keys/' + keyForm.id, body)
      else newSecret = (await api.post('/api/keys', body)).secret
      keyForm = null
      keys = await api.get('/api/keys')
    } catch (e) { app.err(e) }
  }
  async function delKey(k: any) {
    if (!(await confirmDlg(t('Отозвать ключ?'), k.name, { danger: true }))) return
    try { await api.del('/api/keys/' + k.id); keys = await api.get('/api/keys') } catch (e) { app.err(e) }
  }
  async function delSession(x: any) {
    try { await api.del('/api/auth/sessions/' + x.id); sessions = await api.get('/api/auth/sessions') } catch (e) { app.err(e) }
  }
  async function loadSec() {
    try { seclog = await api.get('/api/security-log') } catch (e) { app.err(e) }
  }
  async function setAutostart(v: boolean) {
    try { await api.put('/api/system/autostart', { enabled: v }); autostart = v } catch (e) { app.err(e) }
  }
  async function doRestore(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0]
    if (!f) return
    if (!(await confirmDlg(t('Восстановить из бэкапа?'), t('Текущие настройки, пресеты и ключи будут заменены при следующем запуске лаунчера.'), { danger: true }))) return
    try {
      const r = await raw('/api/restore', { method: 'POST', body: f })
      const j = await r.json()
      if (!r.ok) throw new Error(j.error?.message || 'error')
      app.toast('success', t('Бэкап загружен'), j.message)
    } catch (er) { app.err(er) }
    ;(e.target as HTMLInputElement).value = ''
  }
  const asText = (a: any) => (Array.isArray(a) ? a.join('\n') : a)
</script>

<div class="page-hd">
  <h1>{t('Настройки')}</h1>
  <span class="sp"></span>
  {#if dirty}<span class="small warn">{t('Есть несохранённые изменения')}</span>{/if}
  <button class="primary" disabled={!dirty} onclick={save}>{t('Сохранить')}</button>
</div>

{#if !s}
  <div class="empty row" style="justify-content:center"><span class="spin"></span> {t('Загрузка...')}</div>
{:else}
  <div class="tabs">
    <button class:on={tab === 'general'} onclick={() => (tab = 'general')}>{t('Общие')}</button>
    <button class:on={tab === 'network'} onclick={() => (tab = 'network')}>{t('Сеть и доступ')}</button>
    <button class:on={tab === 'security'} onclick={() => { tab = 'security'; loadSec() }}>{t('Безопасность')}</button>
    <button class:on={tab === 'models'} onclick={() => (tab = 'models')}>{t('Память и запуск')}</button>
    <button class:on={tab === 'downloads'} onclick={() => (tab = 'downloads')}>{t('Загрузки')}</button>
    <button class:on={tab === 'game'} onclick={() => { tab = 'game'; loadGpuProcs() }}><Icon name="gamepad" size={14} /> {t('Игровой режим')}</button>
    <button class:on={tab === 'mcp'} onclick={() => { tab = 'mcp'; loadMcp() }}><Icon name="wrench" size={14} /> MCP</button>
    <button class:on={tab === 'update'} onclick={() => (tab = 'update')}><Icon name="upload" size={14} /> {t('Обновление')}{#if app.update?.available}<span class="badge ok">v{app.update.latest}</span>{/if}</button>
    <button class:on={tab === 'backup'} onclick={() => (tab = 'backup')}>{t('Бэкап и о программе')}</button>
  </div>

  {#if tab === 'general'}
    <div class="card grid g2">
      <label class="field"><span>{t('Язык')}</span><select bind:value={s.language}><option value="ru">Русский</option><option value="en">English</option></select></label>
      <label class="field"><span>{t('Тема')}</span><select bind:value={s.theme} onchange={() => { document.documentElement.dataset.theme = s.theme; localStorage.setItem('lll_theme', s.theme) }}><option value="dark">{t('Тёмная')}</option><option value="light">{t('Светлая')}</option></select></label>
      <label class="chk"><input type="checkbox" bind:checked={s.start_minimized} /> {t('Запускать свёрнутым в трей')}</label>
      <label class="chk"><input type="checkbox" bind:checked={s.check_updates} /> {t('Проверять обновления сборок движков')}</label>
      {#if autostart !== null}
        <label class="chk"><input type="checkbox" checked={autostart} onchange={(e) => setAutostart(e.currentTarget.checked)} /> {t('Запускать вместе с Windows')}</label>
      {/if}
    </div>
  {:else if tab === 'network'}
    <div class="card col">
      <div class="alert">{t('По умолчанию всё слушает только 127.0.0.1. Чтобы открыть доступ из локальной сети, укажите 0.0.0.0 (или IP адаптера) и задайте пароль во вкладке «Безопасность».')}</div>
      <div class="grid g2">
        <label class="field"><span>{t('Интерфейс: адрес')}</span><input bind:value={s.ui_bind} /></label>
        <label class="field"><span>{t('Интерфейс: порт')}</span><input type="number" bind:value={s.ui_port} /></label>
        <label class="field"><span>{t('Роутер OpenAI: адрес')}</span><input bind:value={s.router_bind} /></label>
        <label class="field"><span>{t('Роутер OpenAI: порт')}</span><input type="number" bind:value={s.router_port} /></label>
        <label class="field"><span>{t('Внутренние порты инстансов: с')}</span><input type="number" bind:value={s.internal_port_start} /></label>
        <label class="field"><span>{t('по')}</span><input type="number" bind:value={s.internal_port_end} /></label>
      </div>
      {#if app.status.lan_ip}<div class="small muted">{t('IP этого компьютера в сети')}: <code>{app.status.lan_ip}</code></div>{/if}
      <h3 class="row" style="margin:6px 0 0"><Icon name="lock" size={15} /> HTTPS</h3>
      <label class="switch"><input type="checkbox" bind:checked={s.https_enabled} /> {t('Дополнительно слушать HTTPS')}</label>
      {#if s.https_enabled}
        <div class="grid g3">
          <label class="field"><span>{t('Порт HTTPS')}</span><input type="number" bind:value={s.https_port} /></label>
          <label class="field"><span>{t('Сертификат (PEM, полный путь)')}</span><input bind:value={s.https_cert} placeholder="C:\certs\pc.crt" /></label>
          <label class="field"><span>{t('Закрытый ключ (PEM, полный путь)')}</span><input bind:value={s.https_key} placeholder="C:\certs\pc.key" /></label>
        </div>
      {/if}
      <div class="small dim">{t('Нужен, чтобы установить веб-интерфейс на телефон как приложение (PWA): браузеры разрешают это только для HTTPS с доверенным сертификатом. Проще всего — Tailscale (команда «tailscale cert» выдаёт настоящий сертификат и заодно даёт доступ вне дома) или mkcert (корневой сертификат нужно установить на телефон). Обычный HTTP продолжает работать на основном порту.')}</div>
      <label class="chk"><input type="checkbox" bind:checked={s.local_no_auth} /> {t('Не спрашивать пароль на этом компьютере (127.0.0.1)')}</label>
      <div class="small muted">{keys.length ? t('Роутер требует API-ключ (есть ключи во вкладке «Безопасность»).') : t('API-ключей нет — роутер OpenAI доступен без токена. Создайте ключ во вкладке «Безопасность», и роутер начнёт его требовать.')}</div>
      <label class="chk"><input type="checkbox" bind:checked={s.log_request_bodies} /> {t('Логировать тела запросов (для отладки)')}</label>
      <div class="grid g3">
        <label class="field"><span>{t('Разрешённые подсети (CIDR)')}</span><textarea rows="3" value={asText(s.allowed_subnets)} oninput={(e) => (s.allowed_subnets = e.currentTarget.value)} placeholder="192.168.1.0/24"></textarea><span class="hint">{t('Пусто — любые')}</span></label>
        <label class="field"><span>{t('Доверенные прокси')}</span><textarea rows="3" value={asText(s.trusted_proxies)} oninput={(e) => (s.trusted_proxies = e.currentTarget.value)} placeholder="127.0.0.1"></textarea><span class="hint">{t('Их X-Forwarded-For считается адресом клиента')}</span></label>
        <label class="field"><span>{t('Доп. CORS origins')}</span><textarea rows="3" value={asText(s.cors_origins)} oninput={(e) => (s.cors_origins = e.currentTarget.value)} placeholder="http://192.168.1.10:3000"></textarea></label>
      </div>
    </div>
    <div class="card col" style="margin-top:12px">
      <h3 class="row" style="margin:0"><Icon name="smartphone" size={16} /> {t('Телефон')}</h3>
      {#if !app.status.lan_ip || app.status.ui_bind === '127.0.0.1' || app.status.ui_bind === 'localhost'}
        <div class="alert warn small">{t('Сейчас интерфейс доступен только с этого компьютера. Укажите адрес 0.0.0.0 выше, задайте пароль и сохраните.')}</div>
      {:else}
        {@const urls = [
          ...(app.status.https_port ? [`https://${app.status.lan_ip}:${app.status.https_port}/`] : []),
          `http://${app.status.lan_ip}:${app.status.ui_port}/`,
        ]}
        {#if !app.auth.has_password}<div class="alert warn small">{t('Пароль не задан — с телефона войти не получится (вкладка «Безопасность»).')}</div>{/if}
        <div class="row" style="align-items:flex-start;gap:16px">
          <Qr text={urls[0]} />
          <div class="col small" style="flex:1;min-width:220px">
            <div>{t('Отсканируйте код камерой телефона (телефон должен быть в той же Wi-Fi сети) или откройте адрес:')}</div>
            {#each urls as u}
              <div class="row nw">
                <code class="ell">{u}</code>
                <button class="ghost sm icon" title={t('Копировать')} aria-label={t('Копировать')} onclick={() => { copy(u); app.toast('success', t('Скопировано')) }}><Icon name="copy" size={14} /></button>
              </div>
            {/each}
            <div class="muted">{t('Установка как приложения: Android/Chrome — «Установить приложение» в меню «Ещё» или в меню браузера (нужен HTTPS); iPhone/Safari — «Поделиться» → «На экран „Домой“» (работает и по HTTP).')}</div>
            {#if s.https_enabled && !app.status.https_port}<div class="alert warn">{t('HTTPS включён, но не запущен — сохраните настройки или проверьте пути к сертификату.')}</div>{/if}
          </div>
        </div>
      {/if}
    </div>
  {:else if tab === 'security'}
    <div class="grid g2">
      <div class="card col">
        <h3 style="margin:0">{t('Пароль администратора')}</h3>
        <div class="small muted">{app.auth.has_password ? t('Пароль задан. Можно сменить.') : t('Пароль не задан — удалённый вход невозможен.')}</div>
        <input type="password" autocomplete="new-password" placeholder={t('Новый пароль (мин. 8 символов)')} bind:value={pw1} />
        <input type="password" autocomplete="new-password" placeholder={t('Повторите')} bind:value={pw2} />
        <div class="row">
          <label class="field" style="flex:1"><span>{t('Время жизни access-токена, мин')}</span><input type="number" value={s.access_ttl_secs / 60} onchange={(e) => (s.access_ttl_secs = +e.currentTarget.value * 60)} /></label>
          <label class="field" style="flex:1"><span>{t('Сессия, дней')}</span><input type="number" bind:value={s.refresh_ttl_days} /></label>
        </div>
        <button class="primary" disabled={!pw1} onclick={setPw}>{t('Установить пароль')}</button>
      </div>
      <div class="card col">
        <h3 style="margin:0">{t('Активные сессии')}</h3>
        {#each sessions as x}
          <div class="row small">
            <span class="ell" style="flex:1" title={x.device}>{x.device || '—'}</span>
            <span class="dim tabular">{x.ip}</span>
            <span class="dim tabular">{date(x.last_seen)}</span>
            <button class="ghost sm danger icon" title={t('Удалить')} aria-label={t('Удалить')} onclick={() => delSession(x)}><Icon name="x" size={13} /></button>
          </div>
        {/each}
        {#if !sessions.length}<div class="dim small">{t('Нет')}</div>{/if}
      </div>
    </div>
    <div class="card" style="margin-top:12px">
      <div class="row"><h3 style="margin:0">{t('API-ключи')}</h3><span class="sp"></span>
        <button class="primary sm" onclick={() => (keyForm = { name: '', scopes: '*', can_load: true, can_manage: false, expires: '' })}><Icon name="plus" size={13} /> {t('Ключ')}</button></div>
      <div class="small muted" style="margin:6px 0">{t('Для клиентов роутера (Open WebUI, IDE, скрипты): Authorization: Bearer lll_… Можно ограничить алиасы (через запятую, * — все), запретить загрузку моделей.')}</div>
      {#if !keys.length}
        <EmptyState
          icon="lock"
          title={t('Ключей нет')}
          description={t('Создайте API-ключ для доступа к роутеру из внешних клиентов.')}
        />
      {:else}
        <div class="table-wrapper">
          <table>
            <thead><tr><th>{t('Имя')}</th><th>{t('Префикс')}</th><th>{t('Алиасы')}</th><th>{t('Права')}</th><th>{t('Использован')}</th><th>{t('Истекает')}</th><th></th></tr></thead>
            <tbody>
              {#each keys as k}
                <tr>
                  <td>{k.name}</td><td><code>{k.prefix}…</code></td><td class="small">{k.scopes.join(', ')}</td>
                  <td class="small">{k.can_load ? t('загрузка') : ''} {k.can_manage ? t('управление') : ''}</td>
                  <td class="small tabular">{date(k.last_used)}</td><td class="small tabular">{k.expires_at ? date(k.expires_at) : '∞'}</td>
                  <td class="nw" style="text-align:right">
                    <div class="row" style="justify-content:flex-end">
                      <button class="sm ghost icon" title={t('Изменить')} aria-label={t('Изменить')} onclick={() => (keyForm = { ...k, scopes: k.scopes.join(', '), expires: k.expires_at ? new Date(k.expires_at * 1000).toISOString().slice(0, 10) : '' })}><Icon name="edit" size={14} /></button>
                      <button class="sm ghost danger icon" title={t('Удалить')} aria-label={t('Удалить')} onclick={() => delKey(k)}><Icon name="trash" size={14} /></button>
                    </div>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </div>
    <div class="card" style="margin-top:12px">
      <h3 style="margin-top:0">{t('Журнал безопасности')}</h3>
      <div class="table-wrapper" style="max-height:300px;overflow-y:auto">
        <table><tbody>
          {#each seclog as r}<tr><td class="small tabular">{date(r.ts)}</td><td class="small"><span class="badge {r.event.includes('fail') || r.event.includes('denied') ? 'bad' : ''}">{r.event}</span></td><td class="small tabular">{r.ip}</td><td class="small muted">{r.detail}</td></tr>{/each}
        </tbody></table>
        {#if !seclog.length}<div class="dim small">{t('Пусто')}</div>{/if}
      </div>
    </div>
  {:else if tab === 'models'}
    <div class="card grid g2">
      <label class="field"><span>{t('Выгружать при простое (TTL), сек')}</span><input type="number" bind:value={s.default_ttl} /><span class="hint">0 — {t('никогда; у пресета можно переопределить')}</span></label>
      <label class="field"><span>{t('Максимум одновременных моделей')}</span><input type="number" min="1" bind:value={s.max_instances} /></label>
      <label class="field"><span>{t('Таймаут загрузки модели, сек')}</span><input type="number" bind:value={s.load_timeout_secs} /></label>
      <label class="field"><span>{t('Запас VRAM, МиБ')}</span><input type="number" bind:value={s.vram_margin_mib} /></label>
      <label class="field"><span>{t('Накладные CUDA/драйвера на GPU, МиБ')}</span><input type="number" bind:value={s.gpu_overhead_mib} /></label>
      <label class="field"><span>{t('Интервал мониторинга, мс')}</span><input type="number" bind:value={s.poll_interval_ms} /></label>
      <label class="field"><span>{t('Хранить статистику токенов, дней')}</span><input type="number" min="0" bind:value={s.usage_retention_days} /><span class="hint">0 — {t('бессрочно')}</span></label>
      <label class="chk"><input type="checkbox" bind:checked={s.swap_mode} /> {t('Режим «одна модель»: при запуске выгружать остальные')}</label>
      <label class="chk"><input type="checkbox" bind:checked={s.auto_restart} /> {t('Перезапускать упавшие инстансы')}</label>
      <label class="field"><span>{t('Попыток перезапуска')}</span><input type="number" bind:value={s.max_restart_attempts} /></label>
      <label class="field"><span>{t('Биты на элемент для нестандартных типов KV-кэша')}</span><textarea rows="3" bind:value={cacheText} placeholder="turbo3=3.5"></textarea><span class="hint">{t('Для форков с собственными типами (-ctk/-ctv), чтобы калькулятор памяти считал верно')}</span></label>
    </div>
  {:else if tab === 'downloads'}
    <div class="card grid g2">
      <label class="field"><span>{t('Папка для моделей')}</span><input bind:value={s.download_dir} /></label>
      <label class="field"><span>{t('Папка для сборок движков')}</span><input bind:value={s.backends_dir} /></label>
      <label class="field"><span>{t('HF-токен (для gated-моделей)')}</span><input type="password" bind:value={s.hf_token} placeholder="hf_…" /></label>
      <label class="field"><span>{t('HF endpoint (зеркало)')}</span><input bind:value={s.hf_endpoint} /></label>
      <label class="field"><span>{t('GitHub-токен (лимиты API)')}</span><input type="password" bind:value={s.github_token} /></label>
      <label class="field"><span>{t('Параллельных загрузок')}</span><input type="number" min="1" bind:value={s.max_parallel_downloads} /></label>
      <label class="field"><span>{t('Ограничение скорости, КБ/с')}</span><input type="number" bind:value={s.download_speed_limit_kbps} /><span class="hint">0 — {t('без ограничений')}</span></label>
    </div>
  {:else if tab === 'game'}
    <div class="card col">
      <div class="row">
        <label class="switch"><input type="checkbox" bind:checked={s.game_mode} /> <b>{t('Игровой режим')}</b></label>
        <span class="sp"></span>
        {#if app.game.active}
          <span class="badge warn"><Icon name="gamepad" size={13} /> {app.game.reason === 'manual' ? t('включён вручную') : app.game.reason}</span>
          <button onclick={() => gameToggle(false)}>{t('Выключить сейчас')}</button>
        {:else}
          <span class="badge">{s.game_mode ? t('ожидает игру') : t('отключён')}</span>
          <button onclick={() => gameToggle(true)}>{t('Включить сейчас')}</button>
        {/if}
      </div>
      <div class="small muted">{t('Когда запущена игра или другая тяжёлая для видеокарты программа, лаунчер выгружает модели и не загружает их по запросам к роутеру (клиенты получают ошибку 503 с объяснением). Ручной запуск пресета из интерфейса работает всегда.')}</div>
    </div>
    <div class="grid g2" style="margin-top:12px">
      <div class="card col">
        <h3 style="margin:0">{t('Как определять игру')}</h3>
        <label class="field"><span>{t('Игры (имена процессов, по одному в строке)')}</span><textarea rows="4" bind:value={gameText} placeholder={'eldenring.exe\ncs2.exe\nCyberpunk2077.exe'}></textarea><span class="hint">{t('Срабатывает сразу, как только процесс запущен')}</span></label>
        <label class="chk"><input type="checkbox" bind:checked={s.game_auto_detect} /> {t('Автоопределение по нагрузке на GPU от других программ')}</label>
        <div class="row">
          <label class="field" style="flex:1"><span>{t('Загрузка 3D-движка от, %')}</span><input type="number" min="1" max="100" bind:value={s.game_gpu_util} disabled={!s.game_auto_detect} /></label>
          <label class="field" style="flex:1"><span>{t('или VRAM от, МиБ')}</span><input type="number" min="256" bind:value={s.game_vram_mib} disabled={!s.game_auto_detect} /></label>
        </div>
        <label class="field"><span>{t('Не считать играми')}</span><textarea rows="3" bind:value={ignoreText} placeholder="blender.exe"></textarea><span class="hint">{t('Браузеры, Discord, OBS, проигрыватели и системные процессы уже исключены')}</span></label>
      </div>
      <div class="card col">
        <h3 style="margin:0">{t('Что делать')}</h3>
        <label class="chk"><input type="checkbox" bind:checked={s.game_unload_pinned} /> {t('Выгружать и закреплённые модели')}</label>
        <label class="chk"><input type="checkbox" bind:checked={s.game_block_loads} /> {t('Не загружать модели по запросам, пока идёт игра')}</label>
        <label class="chk"><input type="checkbox" bind:checked={s.game_restore} /> {t('После игры снова запустить выгруженные модели')}</label>
        <label class="field"><span>{t('Выключать режим через, сек после выхода из игры')}</span><input type="number" min="0" bind:value={s.game_grace_secs} /></label>
        <h3 class="row" style="margin:8px 0 0">{t('Сейчас используют GPU')} <button class="ghost sm icon" title={t('Обновить')} aria-label={t('Обновить')} onclick={loadGpuProcs}><Icon name="refresh" size={14} /></button></h3>
        {#if gpuProcs.length}
          <div class="table-wrapper">
            <table><tbody>
              {#each gpuProcs as g}
                <tr>
                  <td class="small"><b>{g.name}</b> <span class="dim tabular">pid {g.pid}</span></td>
                  <td class="small tabular">{bytes(g.vram)}</td>
                  <td class="small tabular">{g.util ? Math.round(g.util) + '%' : ''}</td>
                  <td class="nw" style="text-align:right">
                    <div class="row" style="justify-content:flex-end">
                      <button class="sm" onclick={() => addTo('game', g.name)}><Icon name="plus" size={12} /> {t('игра')}</button>
                      <button class="sm ghost" onclick={() => addTo('ignore', g.name)}>{t('игнор')}</button>
                    </div>
                  </td>
                </tr>
              {/each}
            </tbody></table>
          </div>
        {:else}
          <div class="dim small">{t('Нет данных (статистика по процессам доступна в Windows 10/11)')}</div>
        {/if}
      </div>
    </div>
  {:else if tab === 'update'}
    <UpdateCard {s} />
  {:else if tab === 'mcp'}
    <div class="card col">
      <div class="row"><h3 style="margin:0">{t('MCP-серверы')}</h3><span class="sp"></span><button class="primary" onclick={() => editMcp()}><Icon name="plus" size={14} /> {t('Добавить')}</button></div>
      <div class="small muted">{t('Инструменты MCP-серверов (файлы, поиск, базы данных, браузер…) становятся доступны модели во встроенном чате. Нужна модель с поддержкой tool calling и пресет с --jinja.')}</div>
      {#if !mcp.length}
        <EmptyState
          icon="wrench"
          title={t('MCP-серверов нет')}
          description={t('Серверов пока нет. Пример: файловая система — npx -y @modelcontextprotocol/server-filesystem C:\\Users\\me\\Documents')}
        />
      {:else}
        <div class="table-wrapper">
          <table><tbody>
            {#each mcp as x}
              <tr>
                <td><b>{x.name}</b> <span class="badge">{x.transport}</span>{#if x.auto_approve}<span class="badge warn">{t('без подтверждения')}</span>{/if}
                  <div class="tiny dim ell" style="max-width:520px">{x.transport === 'http' ? x.url : [x.command, ...(x.args || [])].join(' ')}</div>
                  {#if x.status?.error}<div class="tiny bad">{x.status.error}</div>{/if}</td>
                <td class="small">{#if x.status?.connected}<span class="badge ok"><Icon name="check" size={11} /> {x.status.tools} {t('инстр.')}</span>{:else if x.enabled}<span class="badge">{t('не подключён')}</span>{:else}<span class="badge">{t('выключен')}</span>{/if}</td>
                <td class="nw" style="text-align:right"><div class="row" style="justify-content:flex-end">
                  <label class="switch"><input type="checkbox" checked={x.enabled} onchange={() => toggleMcp(x)} /></label>
                  <button class="sm icon" title={t('Переподключить')} aria-label={t('Переподключить')} onclick={() => reconnectMcp(x)}><Icon name="refresh" size={14} /></button>
                  <button class="sm ghost icon" title={t('Изменить')} aria-label={t('Изменить')} onclick={() => editMcp(x)}><Icon name="edit" size={14} /></button>
                  <button class="sm ghost danger icon" title={t('Удалить')} aria-label={t('Удалить')} onclick={() => delMcp(x)}><Icon name="trash" size={14} /></button>
                </div></td>
              </tr>
            {/each}
          </tbody></table>
        </div>
      {/if}
    </div>
  {:else}
    <div class="grid g2">
      <div class="card col">
        <h3 style="margin:0">{t('Резервная копия')}</h3>
        <div class="small muted">{t('Сборки, модели (метаданные), пресеты, алиасы, ключи, настройки, история бенчмарков. Файлы моделей не включаются.')}</div>
        <div class="row">
          <button class="primary" onclick={() => download('/api/backup', `llama-launcher-backup-${new Date().toISOString().slice(0, 10)}.zip`).catch((e) => app.err(e))}><Icon name="download" size={14} /> {t('Скачать бэкап')}</button>
          <button onclick={() => restoreEl?.click()}>{t('Восстановить…')}</button>
          <input type="file" accept=".zip" hidden bind:this={restoreEl} onchange={doRestore} />
        </div>
      </div>
      <div class="card">
        <h3 style="margin-top:0">{t('О программе')}</h3>
        <div class="kv small">
          <span>{t('Версия')}</span><span><b>v{app.status.version}</b></span>
          {#if app.status.commit}<span>{t('Коммит')}</span><a href={'https://github.com/dail45/llm-launcher/commit/' + app.status.commit} target="_blank" rel="noreferrer"><code>{app.status.commit}</code></a>{/if}
          {#if app.status.build_date}<span>{t('Дата сборки')}</span><span>{app.status.build_date}</span>{/if}
          <span>{t('Релизы')}</span><a href="https://github.com/dail45/llm-launcher/releases" target="_blank" rel="noreferrer" class="row" style="gap:4px">GitHub Releases <Icon name="external" size={13} /></a>
          <span>{t('Данные')}</span><code style="word-break:break-all">{app.status.data_dir}</code>
          <span>UI</span><span class="tabular">{app.status.ui_bind}:{app.status.ui_port}</span>
          <span>{t('Роутер')}</span><span class="tabular">{app.status.router_bind}:{app.status.router_port}</span>
        </div>
      </div>
    </div>
  {/if}
{/if}

{#if mcpForm}
  <Modal title={mcpForm.id ? mcpForm.name : t('Новый MCP-сервер')} width="560px" onclose={() => (mcpForm = null)}>
    <div class="col">
      <label class="field"><span>{t('Имя')}</span><input bind:value={mcpForm.name} placeholder="files" /></label>
      <div class="row"><label class="chk"><input type="radio" bind:group={mcpForm.transport} value="stdio" /> stdio ({t('локальная программа')})</label><label class="chk"><input type="radio" bind:group={mcpForm.transport} value="http" /> HTTP (Streamable)</label></div>
      {#if mcpForm.transport === 'stdio'}
        <label class="field"><span>{t('Команда')}</span><input bind:value={mcpForm.command} placeholder="npx / uvx / C:\\tools\\server.exe" /></label>
        <label class="field"><span>{t('Аргументы (по одному в строке)')}</span><textarea rows="4" bind:value={mcpForm.argsText}></textarea></label>
        <label class="field"><span>{t('Переменные окружения (KEY=value)')}</span><textarea rows="2" bind:value={mcpForm.envText}></textarea></label>
        <label class="field"><span>{t('Рабочая папка')}</span><input bind:value={mcpForm.cwd} /></label>
      {:else}
        <label class="field"><span>URL</span><input bind:value={mcpForm.url} placeholder="http://127.0.0.1:3000/mcp" /></label>
        <label class="field"><span>{t('Заголовки (Name: value)')}</span><textarea rows="2" bind:value={mcpForm.headersText} placeholder="Authorization: Bearer …"></textarea></label>
      {/if}
      <label class="chk"><input type="checkbox" bind:checked={mcpForm.enabled} /> {t('Включён')}</label>
      <label class="chk"><input type="checkbox" bind:checked={mcpForm.auto_approve} /> {t('Выполнять вызовы без подтверждения')}</label>
    </div>
    {#snippet footer()}
      <button onclick={() => (mcpForm = null)}>{t('Отмена')}</button>
      <button class="primary" disabled={mcpBusy || !mcpForm.name} onclick={saveMcp}>{mcpBusy ? t('Подключение…') : t('Сохранить')}</button>
    {/snippet}
  </Modal>
{/if}

{#if keyForm}
  <Modal title={keyForm.id ? t('Ключ') : t('Новый API-ключ')} width="480px" onclose={() => (keyForm = null)}>
    <div class="col">
      <label class="field"><span>{t('Имя')}</span><input bind:value={keyForm.name} placeholder="Open WebUI" /></label>
      <label class="field"><span>{t('Разрешённые алиасы')}</span><input bind:value={keyForm.scopes} placeholder="*" />
        <span class="hint">{t('Доступные')}: {aliases.map((a) => a.name).join(', ') || '—'}</span></label>
      <label class="chk"><input type="checkbox" bind:checked={keyForm.can_load} /> {t('Может загружать модели (иначе только уже запущенные)')}</label>
      <label class="chk"><input type="checkbox" bind:checked={keyForm.can_manage} /> {t('Может управлять лаунчером через API')}</label>
      <label class="field"><span>{t('Истекает')}</span><input type="date" bind:value={keyForm.expires} /></label>
    </div>
    {#snippet footer()}
      <button onclick={() => (keyForm = null)}>{t('Отмена')}</button>
      <button class="primary" disabled={!keyForm.name} onclick={saveKey}>{t('Сохранить')}</button>
    {/snippet}
  </Modal>
{/if}

{#if newSecret}
  <Modal title={t('Ключ создан')} width="560px" onclose={() => (newSecret = '')}>
    <div class="alert warn">{t('Скопируйте ключ сейчас — повторно он показан не будет.')}</div>
    <div class="row" style="margin-top:10px">
      <pre style="flex:1">{newSecret}</pre>
      <button class="icon" title={t('Копировать')} aria-label={t('Копировать')} onclick={() => { copy(newSecret); app.toast('success', t('Скопировано')) }}><Icon name="copy" size={14} /></button>
    </div>
  </Modal>
{/if}
