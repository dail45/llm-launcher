<script lang="ts">
  let {
    values = [],
    color = 'var(--acc)',
    max,
    height = 28,
    label = '',
  }: {
    values: number[]
    color?: string
    max?: number
    height?: number
    label?: string
  } = $props()

  const W = 120
  const H = 32
  const PAD_Y = 2

  const safeVals = $derived(values.map((v) => (Number.isFinite(v) ? Math.max(0, v) : 0)))
  const topVal = $derived(Math.max(max ?? 0, ...safeVals, 1))

  const coords = $derived.by(() => {
    if (safeVals.length < 2) return []
    const spanY = H - PAD_Y * 2
    return safeVals.map((v, i) => {
      const x = (i / (safeVals.length - 1)) * W
      const y = H - PAD_Y - (Math.min(v, topVal) / topVal) * spanY
      return [x, y] as [number, number]
    })
  })

  const linePoints = $derived(coords.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' '))
  const areaPoints = $derived(
    coords.length >= 2
      ? `0,${H} ${linePoints} ${W},${H}`
      : '',
  )
</script>

<svg
  class="spark"
  viewBox="0 0 {W} {H}"
  preserveAspectRatio="none"
  style="height:{height}px"
  role={label ? 'img' : undefined}
  aria-label={label || undefined}
  aria-hidden={label ? undefined : 'true'}
>
  {#if coords.length >= 2}
    <polygon points={areaPoints} fill={color} fill-opacity="0.14" />
    <polyline
      points={linePoints}
      fill="none"
      stroke={color}
      stroke-width="1.6"
      stroke-linecap="round"
      stroke-linejoin="round"
      vector-effect="non-scaling-stroke"
    />
  {:else}
    <line
      x1="0"
      y1={H - PAD_Y}
      x2={W}
      y2={H - PAD_Y}
      stroke={color}
      stroke-opacity="0.3"
      stroke-width="1.2"
      stroke-dasharray="3 3"
      vector-effect="non-scaling-stroke"
    />
  {/if}
</svg>

<style>
  .spark {
    width: 100%;
    display: block;
    overflow: visible;
  }
</style>
