import { bytes } from './fmt'
import { t } from './i18n.svelte'

export const STRATA_ARCHS = new Set([
  'qwen3',
  'qwen3moe',
  'qwen3next',
  'qwen35',
  'qwen35moe',
  'qwen4exp',
  'sensenova_loop',
  'flint',
  'gemma4',
  'deepseek41',
  'glm5-next',
  'hy_v4_flash',
  'kolibri1',
  'gigachat4',
  'inkling2_loop',
  'inkling2',
  'raon1',
])

export function isStrataArch(arch?: string | null): boolean {
  if (!arch) return false
  return STRATA_ARCHS.has(arch.toLowerCase())
}

export interface WeightBreakdown {
  core: number
  experts: number
  lookup: number
}

export interface MemSplitResult {
  engine: 'llama_cpp' | 'rusting_strata'
  supported: boolean
  oom: boolean
  vram: number
  ram: number
  ssd: number
  vramCore: number
  vramExperts: number
  moeVramPct: number | null
  ramExperts: number
  ramLookup: number
  ssdExperts: number
  ssdLookup: number
  tooltip: string
}

const GIB = 1024 ** 3

function fmtShortTier(r: MemSplitResult): string {
  if (!r.supported) return t('Не поддерживается Strata')
  if (r.oom) return 'OOM'
  const parts: string[] = []
  if (r.vram > 0.05 * GIB) parts.push(`VRAM ${(r.vram / GIB).toFixed(1)}G`)
  if (r.ram > 0.05 * GIB) parts.push(`RAM ${(r.ram / GIB).toFixed(1)}G`)
  if (r.ssd > 0.05 * GIB) parts.push(`SSD ${(r.ssd / GIB).toFixed(1)}G`)
  if (!parts.length) {
    if (r.vram > 0) parts.push(`VRAM ${(r.vram / GIB).toFixed(1)}G`)
    else if (r.ram > 0) parts.push(`RAM ${(r.ram / GIB).toFixed(1)}G`)
    else if (r.ssd > 0) parts.push(`SSD ${(r.ssd / GIB).toFixed(1)}G`)
  }
  return parts.join(' · ')
}

export function computeWeightSplit(opts: {
  size: number
  arch?: string | null
  breakdown?: WeightBreakdown | null
  system: any
  engine: 'llama_cpp' | 'rusting_strata'
  compareWith?: 'llama_cpp' | 'rusting_strata' | null
}): MemSplitResult | null {
  const { size, arch, breakdown, system, engine, compareWith } = opts
  const vramTotal = (system?.gpus || []).reduce((s: number, g: any) => s + (g.total_bytes || 0), 0)
  const ramTotal = system?.ram_total || 0
  if (!size || (!vramTotal && !ramTotal)) return null

  const vramReserve = vramTotal > 0 ? Math.max(vramTotal * 0.1, GIB) : 0
  const usableVram = Math.max(0, vramTotal - vramReserve)
  const ramAvail =
    system?.ram_available > 0
      ? system.ram_available
      : system?.ram_used != null && ramTotal > 0
        ? Math.max(0, ramTotal - system.ram_used)
        : ramTotal * 0.75
  const usableRam = Math.max(0, ramAvail - (ramAvail > 2 * GIB ? GIB : 0))

  let res: MemSplitResult

  if (engine === 'rusting_strata') {
    if (arch && !isStrataArch(arch)) {
      res = {
        engine,
        supported: false,
        oom: false,
        vram: 0,
        ram: 0,
        ssd: 0,
        vramCore: 0,
        vramExperts: 0,
        moeVramPct: null,
        ramExperts: 0,
        ramLookup: 0,
        ssdExperts: 0,
        ssdLookup: 0,
        tooltip: t('Не поддерживается Strata'),
      }
    } else {
      const hasBd = !!(breakdown && breakdown.core + breakdown.experts + breakdown.lookup > 0)
      const core = hasBd ? breakdown!.core : size
      const experts = hasBd ? breakdown!.experts : 0
      const lookup = hasBd ? breakdown!.lookup : 0

      if (usableVram > 0 && core > usableVram) {
        const lines = [
          `RustingStrata · OOM`,
          `${t('Ядро')}: ${bytes(core)} > VRAM ${bytes(usableVram)}`,
        ]
        res = {
          engine,
          supported: true,
          oom: true,
          vram: 0,
          ram: 0,
          ssd: 0,
          vramCore: core,
          vramExperts: 0,
          moeVramPct: experts > 0 ? 0 : null,
          ramExperts: 0,
          ramLookup: 0,
          ssdExperts: 0,
          ssdLookup: 0,
          tooltip: lines.join('\n'),
        }
      } else {
        const vramCore = usableVram > 0 ? core : 0
        const headroom = Math.max(0, usableVram - vramCore)
        const vramExperts = Math.min(experts, headroom)
        const vram = vramCore + vramExperts
        const overflowExperts = experts - vramExperts
        const hostCore = usableVram > 0 ? 0 : core
        const ramExperts = Math.min(overflowExperts + hostCore, usableRam)
        const remRam = Math.max(0, usableRam - ramExperts)
        const ramLookup = Math.min(lookup, remRam)
        const ram = ramExperts + ramLookup
        const ssdExperts = overflowExperts + hostCore - ramExperts
        const ssdLookup = lookup - ramLookup
        const ssd = ssdExperts + ssdLookup
        const moeVramPct = experts > 0 ? Math.round((vramExperts / experts) * 100) : null

        const lines: string[] = ['RustingStrata']
        if (vram > 0) {
          if (vramExperts > 0 && moeVramPct != null) {
            lines.push(`VRAM: ${bytes(vram)} (${t('Ядро')} ${bytes(vramCore)} + ${moeVramPct}% MoE)`)
          } else {
            lines.push(`VRAM: ${bytes(vram)} (${t('Ядро')})`)
          }
        }
        if (ram > 0) {
          const rp: string[] = []
          if (ramExperts > 0) rp.push(`${t('Эксперты')} ${bytes(ramExperts)}`)
          if (ramLookup > 0) rp.push(`N-gram / PLE ${bytes(ramLookup)}`)
          lines.push(`RAM: ${bytes(ram)}${rp.length ? ` (${rp.join(' + ')})` : ''}`)
        }
        if (ssd > 0) {
          const sp: string[] = []
          if (ssdExperts > 0) sp.push(`${t('Холодные эксперты')} ${bytes(ssdExperts)}`)
          if (ssdLookup > 0) sp.push(`N-gram / PLE ${bytes(ssdLookup)}`)
          lines.push(`SSD: ${bytes(ssd)}${sp.length ? ` (${sp.join(' + ')})` : ''}`)
        }

        res = {
          engine,
          supported: true,
          oom: false,
          vram,
          ram,
          ssd,
          vramCore,
          vramExperts,
          moeVramPct,
          ramExperts,
          ramLookup,
          ssdExperts,
          ssdLookup,
          tooltip: lines.join('\n'),
        }
      }
    }
  } else {
    const total = size
    const vram = Math.min(total, usableVram)
    const rem = total - vram
    const ram = Math.min(rem, usableRam)
    const ssd = 0
    const oom = rem > usableRam

    const lines: string[] = [oom ? 'llama.cpp · OOM' : 'llama.cpp']
    if (oom) {
      lines.push(`${t('Веса')}: ${bytes(total)} > VRAM + RAM (${bytes(usableVram + usableRam)})`)
    } else {
      if (vram > 0) lines.push(`VRAM: ${bytes(vram)}`)
      if (ram > 0) lines.push(`RAM: ${bytes(ram)}`)
    }

    res = {
      engine,
      supported: true,
      oom,
      vram,
      ram,
      ssd,
      vramCore: vram,
      vramExperts: 0,
      moeVramPct: null,
      ramExperts: 0,
      ramLookup: 0,
      ssdExperts: 0,
      ssdLookup: 0,
      tooltip: lines.join('\n'),
    }
  }

  if (compareWith && compareWith !== engine) {
    const other = computeWeightSplit({ size, arch, breakdown, system, engine: compareWith, compareWith: null })
    if (other) {
      const label = compareWith === 'rusting_strata' ? 'Strata' : 'llama.cpp'
      res.tooltip = `${res.tooltip}\n${label}: ${fmtShortTier(other)}`
    }
  }

  return res
}
