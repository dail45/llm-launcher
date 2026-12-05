<script lang="ts">
  import { api, tokens } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import { t, lang, setLang } from '../lib/i18n.svelte'
  import Icon from '../components/Icon.svelte'

  let password = $state('')
  let err = $state('')
  let busy = $state(false)
  let theme = $state(document.documentElement.dataset.theme || localStorage.getItem('lll_theme') || 'dark')

  function toggleTheme() {
    theme = theme === 'dark' ? 'light' : 'dark'
    document.documentElement.dataset.theme = theme
    localStorage.setItem('lll_theme', theme)
    const meta = document.querySelector('meta[name="theme-color"]')
    if (meta) meta.setAttribute('content', theme === 'light' ? '#ffffff' : '#161a21')
  }

  async function submit(e: Event) {
    e.preventDefault()
    busy = true
    err = ''
    try {
      const r = await api.post('/api/auth/login', { password })
      tokens.set(r.access_token, r.refresh_token)
      await app.boot()
    } catch (e: any) {
      err = e.message
    } finally {
      busy = false
    }
  }
</script>

<div class="wrap">
  <form class="card" onsubmit={submit}>
    <div class="row nw">
      <h1 style="margin:0">🦙 Llama Launcher</h1>
      <span class="sp"></span>
      <button type="button" class="ghost sm icon" title={t('Тема')} aria-label={t('Тема')} onclick={toggleTheme}>
        <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={15} />
      </button>
      <button type="button" class="ghost sm" title={t('Язык')} onclick={() => setLang(lang.v === 'ru' ? 'en' : 'ru')}>
        <Icon name="globe" size={14} /> {lang.v.toUpperCase()}
      </button>
    </div>
    {#if app.auth.version}<div class="muted small tabular" style="margin:-6px 0 4px">v{app.auth.version}</div>{/if}
    {#if !app.auth.has_password}
      <div class="alert warn">{t('Пароль не задан. Задайте его на компьютере с лаунчером (Настройки → Безопасность) или командой launcherd --set-password.')}</div>
    {:else}
      <p class="muted" style="margin:0">{t('Удалённый доступ. Введите пароль администратора.')}</p>
      <!-- svelte-ignore a11y_autofocus -->
      <input type="password" autocomplete="current-password" placeholder={t('Пароль')} bind:value={password} autofocus />
      {#if err}<div class="alert bad small">{err}</div>{/if}
      <button class="primary" disabled={busy || !password}>
        {#if busy}<span class="spin"></span>{/if}
        {t('Войти')}
      </button>
    {/if}
  </form>
</div>

<style>
  .wrap { min-height: 100%; display: flex; align-items: center; justify-content: center; padding: 20px; }
  form { width: min(360px, 100%); display: flex; flex-direction: column; gap: 12px; }
  button.primary { justify-content: center; }
</style>
