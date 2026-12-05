<script lang="ts">
  import { bytes } from '../lib/fmt'
  import { t } from '../lib/i18n.svelte'
  import VramBadge from './VramBadge.svelte'

  let { est }: { est: any } = $props()

  const parts = [
    ['weights', 'Веса', 'var(--seg-weights)'],
    ['kv', 'KV-кэш', 'var(--seg-kv)'],
    ['compute', 'Буферы', 'var(--seg-compute)'],
    ['overhead', 'Накладные', 'var(--seg-overhead)'],
    ['extra', 'mmproj/draft', 'var(--seg-extra)'],
  ] as const

  const fitCls = (f: string) => (f === 'good' ? 'ok' : f === 'tight' ? 'warn' : 'bad')
  const fitTxt = (f: string) => (f === 'good' ? t('влезает') : f === 'tight' ? t('впритык') : t('не влезает'))

  // Instant tooltip supporting hover, keyboard focus, and click/touch pinning
  let tipText = $state('')
  let tipX = $state(0)
  let tipY = $state(0)
  let pinnedNode: HTMLElement | null = $state(null)

  function positionTip(node: HTMLElement, text: string) {
    const r = node.getBoundingClientRect()
    tipText = text
    tipX = Math.min(Math.max(r.left + r.width / 2, 130), window.innerWidth - 130)
    tipY = r.top
  }

  function dismissTip() {
    pinnedNode = null
    tipText = ''
  }

  function onWinClick(e: MouseEvent) {
    if (pinnedNode && e.target instanceof Node && !pinnedNode.contains(e.target)) {
      dismissTip()
    }
  }

  function onWinKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && tipText) dismissTip()
  }

  function tip(node: HTMLElement, text: string) {
    let cur = text
    const show = () => positionTip(node, cur)
    const onEnter = () => {
      if (!pinnedNode) show()
    }
    const onLeave = () => {
      if (!pinnedNode) tipText = ''
    }
    const onFocus = () => show()
    const onBlur = () => {
      if (pinnedNode !== node) tipText = ''
    }
    const onClick = (e: MouseEvent) => {
      e.stopPropagation()
      if (pinnedNode === node) {
        dismissTip()
      } else {
        pinnedNode = node
        show()
      }
    }
    node.addEventListener('mouseenter', onEnter)
    node.addEventListener('mouseleave', onLeave)
    node.addEventListener('focus', onFocus)
    node.addEventListener('blur', onBlur)
    node.addEventListener('click', onClick)
    return {
      update(next: string) {
        cur = next
        if (pinnedNode === node) show()
      },
      destroy() {
        node.removeEventListener('mouseenter', onEnter)
        node.removeEventListener('mouseleave', onLeave)
        node.removeEventListener('focus', onFocus)
        node.removeEventListener('blur', onBlur)
        node.removeEventListener('click', onClick)
        if (pinnedNode === node) dismissTip()
      },
    }
  }

  const sum = (u: any) => (u ? u.weights + u.kv + u.compute + u.overhead + u.extra : 0)
</script>

<svelte:window onclick={onWinClick} onkeydown={onWinKey} />

{#if est}
  <div class="col" style="gap:10px">
    {#each est.devices as d}
      {@const total = Math.max(d.total, 1)}
      {@const used = d.total - d.free}
      <div>
        <div class="row small">
          <b>{d.id}</b><span class="dim ell">{d.name}</span>
          <span class="sp"></span>
          <span class="tabular">{bytes(sum(d.usage))} / {t('свободно')} {bytes(d.free)}</span>
          <span class="badge {fitCls(d.fit)}">{fitTxt(d.fit)}</span>
        </div>
        <div class="bar big">
          {#if used > 0}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <div
              class="mseg"
              tabindex="0"
              role="button"
              aria-label={`${t('Уже занято (другие программы и запущенные модели)')}: ${bytes(used)}`}
              use:tip={`${t('Уже занято (другие программы и запущенные модели)')}: ${bytes(used)}`}
              style="width:{(used / total) * 100}%;background:var(--fg3);opacity:.45"
            ></div>
          {/if}
          {#each parts as [k, l, c]}
            {#if d.usage[k] > 0}
              <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
              <div
                class="mseg"
                tabindex="0"
                role="button"
                aria-label={`${t(l)}: ${bytes(d.usage[k])}`}
                use:tip={`${t(l)}: ${bytes(d.usage[k])}`}
                style="width:{(d.usage[k] / total) * 100}%;background:{c}"
              ></div>
            {/if}
          {/each}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <div
            class="mseg rest"
            tabindex="0"
            role="button"
            aria-label={`${t('Останется свободно')}: ${bytes(Math.max(d.free - sum(d.usage), 0))}`}
            use:tip={`${t('Останется свободно')}: ${bytes(Math.max(d.free - sum(d.usage), 0))}`}
          ></div>
        </div>
        <div class="tiny dim tabular">{t('Слоёв')}: {d.layers} · {t('всего')} {bytes(d.total)}</div>
      </div>
    {/each}
    <div>
      <div class="row small">
        <b>CPU / RAM</b>
        <span class="sp"></span>
        <span class="tabular">{bytes(sum(est.cpu))} / {t('свободно')} {bytes(est.ram_free)}</span>
        <span class="badge {fitCls(est.cpu_fit)}">{fitTxt(est.cpu_fit)}</span>
      </div>
      <div class="bar big">
        {#each parts as [k, l, c]}
          {#if est.cpu[k] > 0}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <div
              class="mseg"
              tabindex="0"
              role="button"
              aria-label={`${t(l)}: ${bytes(est.cpu[k])}`}
              use:tip={`${t(l)}: ${bytes(est.cpu[k])}`}
              style="width:{(est.cpu[k] / Math.max(est.cpu_total || est.ram_free, 1)) * 100}%;background:{c}"
            ></div>
          {/if}
        {/each}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          class="mseg rest"
          tabindex="0"
          role="button"
          aria-label={`${t('Останется свободно')}: ${bytes(Math.max(est.ram_free - sum(est.cpu), 0))}`}
          use:tip={`${t('Останется свободно')}: ${bytes(Math.max(est.ram_free - sum(est.cpu), 0))}`}
        ></div>
      </div>
    </div>
    <div class="row tiny">
      {#each parts as [k, l, c]}
        {@const tot = est.devices.reduce((a: number, d: any) => a + (d.usage[k] || 0), 0) + (est.cpu[k] || 0)}
        <span class="row tabular" style="gap:4px" title="{t(l)}: {bytes(tot)}"><span class="dot" style="background:{c}"></span>{t(l)}</span>
      {/each}
    </div>
    <div class="row small muted tabular">
      <span>{t('Слоёв на GPU')}: <b>{est.gpu_layers}/{est.n_layers}</b></span>
      <span>KV/{t('токен')}: {bytes(est.kv_per_token_bytes)}</span>
      {#if est.moe_vram_pct != null}
        {@const mp = Math.round(est.moe_vram_pct)}
        <span class="badge {mp >= 70 ? 'ok' : mp >= 30 ? 'warn' : 'bad'}">{t('MoE в VRAM')}: <b>{mp}%</b></span>
      {/if}
      <span class="sp"></span>
      <VramBadge fit={est.fit} />
    </div>
    {#each est.warnings as w}<div class="alert warn small">{w}</div>{/each}
  </div>
  {#if tipText}<div class="mtip tabular" role="tooltip" style="left:{tipX}px;top:{tipY}px">{tipText}</div>{/if}
{/if}

<style>
  .bar.big { height: 12px; margin: 4px 0 2px; }
  .mseg { cursor: pointer; transition: filter 0.1s; height: 100%; }
  .mseg:hover, .mseg:focus-visible { filter: brightness(1.3); outline: none; }
  .mseg.rest { flex: 1; }
  .mtip {
    position: fixed;
    transform: translate(-50%, calc(-100% - 6px));
    background: var(--bg4);
    color: var(--fg);
    border: 1px solid var(--line);
    border-radius: var(--r-sm);
    padding: 4px 9px;
    font-size: 12px;
    white-space: nowrap;
    pointer-events: none;
    z-index: 200;
    box-shadow: var(--shadow);
  }
</style>
