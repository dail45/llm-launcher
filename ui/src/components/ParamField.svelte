<script lang="ts" module>
  let uidSeq = 0

  const FRIENDLY_LABELS: Record<string, string> = {
    '--ctx-size': 'Размер контекста',
    '--n-gpu-layers': 'Слои на GPU',
    '--flash-attn': 'Flash Attention',
    '--cache-type-k': 'Квантование KV-кэша (K)',
    '--cache-type-v': 'Квантование KV-кэша (V)',
    '--parallel': 'Параллельные слоты',
    '--batch-size': 'Размер батча (логический)',
    '--ubatch-size': 'Микро-батч (физический)',
    '--threads': 'Потоки CPU (генерация)',
    '--threads-batch': 'Потоки CPU (промпт)',
    '--mlock': 'Фиксация в RAM (mlock)',
    '--no-mmap': 'Отключить mmap',
    '--mmap': 'Загрузка через mmap',
    '--jinja': 'Шаблоны Jinja',
    '--reasoning-format': 'Формат рассуждений',
    '--n-cpu-moe': 'Слои MoE на CPU',
    '--tensor-split': 'Разделение между GPU',
    '--split-mode': 'Режим мульти-GPU',
    '--rope-scaling': 'Масштабирование RoPE',
    '--temp': 'Температура',
    '--top-p': 'Top-P сэмплинг',
    '--top-k': 'Top-K сэмплинг',
    '--min-p': 'Min-P порог',
    '--repeat-penalty': 'Штраф за повторы',
    '--seed': 'Зерно (seed)',
    '--ctx-checkpoints': 'Чекпоинты контекста',
    '--fit': 'Автоподбор под память',
    '--kv-unified': 'Единый KV-кэш',
  }

  function fallbackLabel(id: string): string {
    const clean = id.replace(/^--?/, '').replace(/[-_]+/g, ' ').trim()
    if (!clean) return id
    return clean.charAt(0).toUpperCase() + clean.slice(1)
  }
</script>

<script lang="ts">
  import { t } from '../lib/i18n.svelte'
  import Icon from './Icon.svelte'

  export type ParamHint = { level: 'ok' | 'warn' | 'bad'; text: string }

  let {
    def,
    value,
    onchange,
    hint = null,
  }: {
    def: any
    value: any
    onchange: (v: any) => void
    hint?: ParamHint | null
  } = $props()

  const uid = `pf-${++uidSeq}`
  let expanded = $state(false)

  const set = $derived(value !== undefined && value !== null)
  const primaryFlag = $derived(def.flags.find((f: string) => f.startsWith('--')) || def.id)
  const humanLabel = $derived(FRIENDLY_LABELS[def.id] ? t(FRIENDLY_LABELS[def.id]) : fallbackLabel(def.id))
  const isLongDesc = $derived((def.description || '').length > 90)

  function parseNum(s: string) {
    s = s.trim()
    if (s === '') return undefined
    const n = Number(s)
    return isNaN(n) ? s : n
  }
  function onRepeat(s: string) {
    const lines = s.split('\n').map((x) => x.trim()).filter(Boolean)
    onchange(lines.length ? lines : undefined)
  }
</script>

<div class="pf" class:set>
  <div class="top">
    <label class="fl-lbl" for={uid}>
      <span class="hname">{humanLabel}</span>
      <code class="flag-pill" title={def.flags.join(', ')}>{primaryFlag}</code>
    </label>
    {#if hint}
      <span class="badge {hint.level} phint" title={hint.text}>{hint.text}</span>
    {/if}
    {#if set}
      <button
        type="button"
        class="ghost sm reset"
        aria-label={t('Сбросить к значению по умолчанию')}
        title={t('Сбросить к значению по умолчанию')}
        onclick={() => onchange(undefined)}
      >↺</button>
    {/if}
  </div>
  <div class="inp">
    {#if def.kind === 'flag'}
      <label class="chk">
        <input id={uid} type="checkbox" checked={value === true} onchange={(e) => onchange(e.currentTarget.checked ? true : undefined)} />
        {t('включить')}
      </label>
    {:else if def.kind === 'toggle'}
      <select id={uid} value={value === true ? 'on' : value === false ? 'off' : ''} onchange={(e) => { const v = e.currentTarget.value; onchange(v === 'on' ? true : v === 'off' ? false : undefined) }}>
        <option value="">{t('по умолчанию')}{def.default ? ` (${def.default})` : ''}</option>
        <option value="on">{t('вкл')} ({def.id})</option>
        {#if def.neg_flag}<option value="off">{t('выкл')} ({def.neg_flag})</option>{/if}
      </select>
    {:else if def.kind === 'choice'}
      <select id={uid} value={set ? String(value) : ''} onchange={(e) => onchange(e.currentTarget.value === '' ? undefined : e.currentTarget.value)}>
        <option value="">{t('по умолчанию')}{def.default ? ` (${def.default})` : ''}</option>
        {#each def.choices as c}<option value={c}>{c}</option>{/each}
        {#if set && !def.choices.includes(String(value))}<option value={String(value)}>{value}</option>{/if}
      </select>
    {:else if def.repeatable}
      <textarea id={uid} rows="2" placeholder={t('по одному значению в строке')} value={Array.isArray(value) ? value.join('\n') : set ? String(value) : ''} onchange={(e) => onRepeat(e.currentTarget.value)}></textarea>
    {:else if def.kind === 'int' || def.kind === 'float'}
      <input id={uid} inputmode="decimal" placeholder={def.default ?? def.value_hint ?? ''} value={set ? String(value) : ''} onchange={(e) => onchange(parseNum(e.currentTarget.value))} />
    {:else}
      <input id={uid} placeholder={def.default ?? def.value_hint ?? ''} value={set ? String(value) : ''} onchange={(e) => onchange(e.currentTarget.value.trim() === '' ? undefined : e.currentTarget.value)} />
    {/if}
  </div>
  {#if def.description}
    <div class="d-wrap">
      <div class="d" class:clamped={!expanded}>{def.description}</div>
      {#if isLongDesc}
        <button
          type="button"
          class="ghost sm more-btn"
          aria-expanded={expanded}
          title={expanded ? t('Свернуть описание') : t('Показать описание полностью')}
          onclick={() => (expanded = !expanded)}
        >
          <Icon name="info" size={12} />
          <span>{expanded ? t('Свернуть') : t('Подробнее')}</span>
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .pf {
    padding: 9px 10px;
    border-radius: var(--r);
    border: 1px solid transparent;
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 0;
  }
  .pf:hover { background: var(--bg3); }
  .pf.set {
    border-color: color-mix(in srgb, var(--acc) 45%, transparent);
    background: color-mix(in srgb, var(--acc) 6%, transparent);
  }
  .top {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
    min-height: 22px;
  }
  .fl-lbl {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
    cursor: pointer;
    min-width: 0;
  }
  .hname {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--fg);
  }
  .flag-pill {
    font-size: 11px;
    color: var(--fg2);
    background: var(--bg4);
    padding: 1px 5px;
    border-radius: 4px;
  }
  .phint { font-size: 11px; }
  .reset { margin-left: auto; padding: 0 6px; }
  .inp :global(input:not([type='checkbox'])), .inp select, .inp textarea { width: 100%; }
  .d-wrap { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; }
  .d {
    font-size: 11.5px;
    color: var(--fg3);
    white-space: pre-wrap;
    line-height: 1.4;
    overflow-wrap: anywhere;
  }
  .d.clamped {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .more-btn {
    padding: 1px 5px;
    font-size: 11px;
    color: var(--fg3);
    min-height: 20px;
  }
  .more-btn:hover { color: var(--fg); }
</style>
