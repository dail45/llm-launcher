<script lang="ts">
  import { app } from '../lib/state.svelte'
  import { t } from '../lib/i18n.svelte'
  import Icon, { type IconName } from './Icon.svelte'

  function levelIcon(level: string): IconName {
    if (level === 'success') return 'check'
    if (level === 'error' || level === 'warning' || level === 'warn') return 'warning'
    return 'info'
  }
</script>

<div class="ts" role="region" aria-live="polite" aria-label={t('Уведомления')}>
  {#each app.toasts as x (x.id)}
    <div class="t {x.level}" role="status">
      <span class="t-ic"><Icon name={levelIcon(x.level)} size={15} /></span>
      <div class="t-body">
        <b>{x.title}</b>
        {#if x.message}<div class="small muted">{x.message}</div>{/if}
      </div>
      <button type="button" class="icon ghost sm t-close" aria-label={t('Закрыть')} onclick={() => app.dismiss(x.id)}>
        <Icon name="x" size={14} />
      </button>
    </div>
  {/each}
</div>

<style>
  .ts { position: fixed; right: 16px; bottom: 16px; display: flex; flex-direction: column; gap: 8px; z-index: 100; max-width: 380px; }
  .t { display: flex; align-items: flex-start; gap: 9px; background: var(--bg3); border: 1px solid var(--line); border-left: 4px solid var(--info); border-radius: var(--r); padding: 9px 10px 9px 12px; box-shadow: var(--shadow); word-break: break-word; }
  .t-ic { flex: none; margin-top: 2px; color: var(--info); display: inline-flex; }
  .t-body { flex: 1; min-width: 0; }
  .t-close { flex: none; margin: -2px -2px 0 0; }
  .t.success { border-left-color: var(--ok); }
  .t.success .t-ic { color: var(--ok); }
  .t.error { border-left-color: var(--bad); }
  .t.error .t-ic { color: var(--bad); }
  .t.warning, .t.warn { border-left-color: var(--warn); }
  .t.warning .t-ic, .t.warn .t-ic { color: var(--warn); }
  @media (max-width: 760px) { .ts { left: 10px; right: 10px; max-width: none; bottom: calc(var(--tab-h, 58px) + env(safe-area-inset-bottom) + 8px); } }
</style>
