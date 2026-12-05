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
  const ramDenom = $derived(Math.max(est?.ram_free || 0, sum(est?.cpu), 1))

  function gpuWeightTip(d: any): string {
    if (est?.is_strata && est.vram_experts > 0) {
      let vCore = est.vram_core || 0
      let vExp = est.vram_experts || 0
      if ((est.devices?.length || 0) > 1) {
        const totGpuW = est.devices.reduce((a: number, x: any) => a + (x.usage?.weights || 0), 0) || 1
        const share = (d.usage?.weights || 0) / totGpuW
        vCore = Math.round((est.vram_core || 0) * share)
        vExp = Math.max(0, (d.usage?.weights || 0) - vCore)
      }
      return `${t('Веса')}: ${bytes(d.usage.weights)} (${t('Ядро')}: ${bytes(vCore)} + ${t('Эксперты')}: ${bytes(vExp)}, ${Math.round(est.moe_vram_pct ?? 0)}%)`
    }
    return `${t('Веса')}: ${bytes(d.usage.weights)}`
  }

  function ramWeightTip(): string {
    if (est?.is_strata && ((est.ram_experts || 0) > 0 || (est.ram_lookup || 0) > 0)) {
      const rp: string[] = []
      if (est.ram_experts > 0) rp.push(`${t('Эксперты')}: ${bytes(est.ram_experts)}`)
      if (est.ram_lookup > 0) rp.push(`N-gram / PLE: ${bytes(est.ram_lookup)}`)
      return `${t('Веса')}: ${bytes(est.cpu.weights)} (${rp.join(' + ')})`
    }
    return `${t('Веса')}: ${bytes(est.cpu.weights)}`
  }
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
              {@const segTip = k === 'weights' ? gpuWeightTip(d) : `${t(l)}: ${bytes(d.usage[k])}`}
              <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
              <div
                class="mseg"
                tabindex="0"
                role="button"
                aria-label={segTip}
                use:tip={segTip}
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
        {#if est.disk_bytes > 0}
          <span class="badge info">page cache</span>
        {:else}
          <span class="badge {fitCls(est.cpu_fit)}">{fitTxt(est.cpu_fit)}</span>
        {/if}
      </div>
      <div class="bar big">
        {#each parts as [k, l, c]}
          {#if est.cpu[k] > 0}
            {@const segTip = k === 'weights' ? ramWeightTip() : `${t(l)}: ${bytes(est.cpu[k])}`}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <div
              class="mseg"
              tabindex="0"
              role="button"
              aria-label={segTip}
              use:tip={segTip}
              style="width:{(est.cpu[k] / ramDenom) * 100}%;background:{c}"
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
    {#if est.disk_bytes > 0}
      <div>
        <div class="row small">
          <b>SSD / NVMe</b>
          <span class="sp"></span>
          <span class="tabular">{bytes(est.disk_bytes)} {t('с диска')}</span>
          <span class="badge strata">NVMe stream</span>
        </div>
        <div class="bar big">
          {#if est.disk_experts > 0}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <div
              class="mseg"
              tabindex="0"
              role="button"
              aria-label={`${t('Холодные эксперты')}: ${bytes(est.disk_experts)}`}
              use:tip={`${t('Холодные эксперты')}: ${bytes(est.disk_experts)}`}
              style="width:{(est.disk_experts / est.disk_bytes) * 100}%;background:var(--strata)"
            ></div>
          {/if}
          {#if est.disk_lookup > 0}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <div
              class="mseg"
              tabindex="0"
              role="button"
              aria-label={`N-gram / PLE: ${bytes(est.disk_lookup)}`}
              use:tip={`N-gram / PLE: ${bytes(est.disk_lookup)}`}
              style="width:{(est.disk_lookup / est.disk_bytes) * 100}%;background:var(--seg-lookup)"
            ></div>
          {/if}
        </div>
      </div>
    {/if}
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
      {#if est.is_strata}
        {#if est.fit === 'no'}
          <span class="badge bad vram-badge"><span class="vdot"></span>{t('Не хватает VRAM')}</span>
        {:else if est.disk_bytes > 0}
          <span class="badge strata vram-badge"><span class="vdot"></span>{t('Стриминг с SSD')}</span>
        {:else if est.cpu?.weights > 0}
          <span class="badge info vram-badge"><span class="vdot"></span>GPU + RAM</span>
        {:else}
          <span class="badge ok vram-badge"><span class="vdot"></span>{t('Полностью в GPU')}</span>
        {/if}
      {:else}
        <VramBadge fit={est.fit} />
      {/if}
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
  .vram-badge { gap: 5px; }
  .vdot { width: 6px; height: 6px; border-radius: 50%; background: currentColor; flex: none; }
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
