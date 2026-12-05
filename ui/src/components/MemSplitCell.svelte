<script lang="ts">
  import type { MemSplitResult } from '../lib/memorySplit'

  let {
    split,
    compact = false,
  }: {
    split: MemSplitResult | null
    compact?: boolean
  } = $props()

  const GIB = 1024 ** 3
  const MIN_SHOW = 0.05 * GIB

  const fmtG = (b: number) => {
    const v = (b / GIB).toFixed(1)
    return compact ? `${v}G` : v
  }

  const tiers = $derived.by(() => {
    if (!split || !split.supported || split.oom) return []
    const items: Array<{ cls: string; val: number }> = []
    if (split.vram > MIN_SHOW) items.push({ cls: 't-vram', val: split.vram })
    if (split.ram > MIN_SHOW) items.push({ cls: 't-ram', val: split.ram })
    if (split.ssd > MIN_SHOW) items.push({ cls: 't-ssd', val: split.ssd })
    if (items.length === 0) {
      const all = [
        { cls: 't-vram', val: split.vram },
        { cls: 't-ram', val: split.ram },
        { cls: 't-ssd', val: split.ssd },
      ].filter((x) => x.val > 0)
      if (all.length) {
        all.sort((a, b) => b.val - a.val)
        items.push(all[0])
      }
    }
    return items
  })
</script>

{#if !split}
  <span class="dim small">—</span>
{:else if !split.supported}
  <span class="dim small" title={split.tooltip}>—</span>
{:else if split.oom}
  <span class="badge bad" title={split.tooltip}>OOM</span>
{:else if tiers.length}
  <span class="msplit tabular" class:compact title={split.tooltip}>
    {#each tiers as item, idx}
      {#if idx > 0}<span class="sep">·</span>{/if}
      <span class={item.cls}>{fmtG(item.val)}</span>
    {/each}
  </span>
{:else}
  <span class="dim small" title={split.tooltip}>—</span>
{/if}

<style>
  .msplit {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 12.5px;
    font-weight: 500;
    white-space: nowrap;
  }
  .msplit.compact {
    font-size: 11.5px;
    padding: 2px 7px;
    border-radius: 99px;
    background: var(--bg3);
    border: 1px solid var(--line);
  }
  .t-vram { color: var(--ok); }
  .t-ram { color: var(--info); }
  .t-ssd { color: var(--strata); }
  .sep { color: var(--fg3); font-weight: 400; }
</style>
