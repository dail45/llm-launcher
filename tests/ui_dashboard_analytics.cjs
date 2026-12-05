// Regression test for redesigned Dashboard and Analytics pages.
// Start the UI (cd ui && npm run dev -- --host 127.0.0.1), then run:
// NODE_PATH=/path/to/node_modules CHROMIUM=/path/to/chromium node tests/ui_dashboard_analytics.cjs
// Requires playwright-core; API responses are mocked, no launcher/model needed.
const { chromium } = require('playwright-core')
const assert = require('node:assert/strict')

const UI_URL = process.env.UI_URL || 'http://127.0.0.1:5173'
const nowSec = Math.floor(Date.now() / 1000)

function makeDenseMocks() {
  const day = 86400
  const tz = -new Date().getTimezoneOffset() * 60
  const bucketStart = (daysAgo) => Math.floor((nowSec - daysAgo * day + tz) / day) * day - tz

  const system1 = {
    ts: nowSec - 2,
    cpu_name: 'AMD Ryzen 9 7950X 16-Core Processor',
    cpu_usage: 34.2,
    cpu_physical: 16,
    cpu_logical: 32,
    ram_used: 28 * 1024 ** 3,
    ram_total: 64 * 1024 ** 3,
    swap_used: 2 * 1024 ** 3,
    swap_total: 16 * 1024 ** 3,
    gpus: [
      { index: 0, name: 'NVIDIA GeForce RTX 4090', vendor: 'NVIDIA', source: 'NVML', used_bytes: 18 * 1024 ** 3, total_bytes: 24 * 1024 ** 3, util: 72, temp_c: 64, power_w: 310, clock_mhz: 2520 },
      { index: 1, name: 'AMD Radeon RX 7900 XTX', vendor: 'AMD', source: 'DXGI', used_bytes: 10 * 1024 ** 3, total_bytes: 24 * 1024 ** 3, util: 41, temp_c: 58, power_w: 185, clock_mhz: 2300 },
    ],
  }
  const system2 = {
    ...system1,
    ts: nowSec,
    cpu_usage: 42.8,
    ram_used: 31 * 1024 ** 3,
    gpus: [
      { ...system1.gpus[0], used_bytes: 19.5 * 1024 ** 3, util: 84 },
      { ...system1.gpus[1], used_bytes: 11.2 * 1024 ** 3, util: 49 },
    ],
  }

  const backends = [
    { id: 'bk-cuda', name: 'llama-b5012-cuda', kind: 'cuda' },
    { id: 'bk-vk', name: 'llama-b5012-vulkan', kind: 'vulkan' },
  ]
  const presets = [
    { id: 'p1', name: 'Qwen3-32B-Coder', icon: '⚡', favorite: true },
    { id: 'p2', name: 'DeepSeek-R1-Distill-14B', icon: '🧠', favorite: false },
    { id: 'p3', name: 'Llama-3.3-8B-Fast', icon: '🚀', favorite: false },
  ]
  const aliases = [
    { id: 'a1', name: 'qwen-coder', target_type: 'preset', target_id: 'p1', is_primary: true },
    { id: 'a2', name: 'coder-default', target_type: 'preset', target_id: 'p1', is_primary: false },
    { id: 'a3', name: 'deepseek-r1', target_type: 'preset', target_id: 'p2', is_primary: true },
    { id: 'a4', name: 'llama-fast', target_type: 'preset', target_id: 'p3', is_primary: true },
  ]
  const instances = [
    {
      id: 'p1', preset_id: 'p1', preset_name: 'Qwen3-32B-Coder', backend_id: 'bk-cuda', engine: 'llama.cpp',
      state: 'ready', port: 51001, pid: 12345, pinned: true, ttl: 600,
      started_at: nowSec - 1800, last_used: nowSec - 12,
      vram_bytes: 19 * 1024 ** 3, ram_bytes: 2 * 1024 ** 3, offloaded: '64/64',
      requests_total: 42, active_requests: 2, last_tps: 68.4,
    },
    {
      id: 'p2', preset_id: 'p2', preset_name: 'DeepSeek-R1-Distill-14B', backend_id: 'bk-vk', engine: 'llama.cpp',
      state: 'ready', port: 51002, pid: 12399, pinned: false, ttl: 900,
      started_at: nowSec - 600, last_used: nowSec - 120,
      vram_bytes: 10 * 1024 ** 3, ram_bytes: 1 * 1024 ** 3, offloaded: '48/48',
      requests_total: 15, active_requests: 0, last_tps: 52.1,
    },
    {
      id: 'p3', preset_id: 'p3', preset_name: 'Llama-3.3-8B-Fast', backend_id: 'bk-cuda', engine: 'llama.cpp',
      state: 'stopped', port: 51003, pid: null, pinned: false, ttl: 300,
      started_at: nowSec - 3600, last_used: nowSec - 2400,
      vram_bytes: 0, ram_bytes: 0, requests_total: 8, active_requests: 0, last_tps: 112.5,
    },
  ]
  const jobs = [
    { id: 'j1', title: 'Scanning model directory', kind: 'scan', status: 'running', progress: 0.62 },
  ]
  const downloads = [
    { id: 'd1', file_name: 'Qwen3-32B-Q4_K_M.gguf', status: 'downloading', downloaded_bytes: 7 * 1024 ** 3, total_bytes: 18 * 1024 ** 3 },
  ]
  const requests = Array.from({ length: 8 }, (_, idx) => ({
    ts: nowSec - idx * 45,
    alias: idx % 2 === 0 ? 'qwen-coder' : 'deepseek-r1',
    principal: idx === 0 ? 'vscode-key' : 'local',
    ip: '127.0.0.1',
    status: idx === 3 ? 500 : 200,
    prompt_tokens: 1200 + idx * 100,
    cached_tokens: idx % 2 === 0 ? 800 : 0,
    completion_tokens: idx === 3 ? 0 : 240 + idx * 20,
    tps: idx === 3 ? null : 58.2 + idx,
    ms: 1450 + idx * 120,
    ttft_ms: idx === 3 ? 0 : 180 + idx * 15,
    engine: 'llama.cpp',
  }))

  function buildAnalytics(url) {
    const group = url.searchParams.get('group') || 'model'
    const filter = url.searchParams.get('filter') || ''
    const byEngine = group === 'engine'
    const allGroups = byEngine
      ? [
          { key: 'llama.cpp', label: 'llama.cpp', requests: 120, prompt: 180000, cached: 110000, completion: 42000, errors: 2, ms: 210000, avg_tps: 64.5, avg_ttft_ms: 195.0, avg_pp_tps: 920.0 },
          { key: 'RustingStrata', label: 'RustingStrata', requests: 24, prompt: 32000, cached: 12000, completion: 9500, errors: 1, ms: 38000, avg_tps: 78.2, avg_ttft_ms: 140.0, avg_pp_tps: 1150.0 },
        ]
      : [
          { key: 'qwen3-32b.gguf', label: 'Qwen3-32B-Q4_K_M.gguf', requests: 96, prompt: 150000, cached: 95000, completion: 34000, errors: 2, ms: 170000, avg_tps: 63.1, avg_ttft_ms: 205.0, avg_pp_tps: 890.0 },
          { key: 'deepseek-r1-14b.gguf', label: 'DeepSeek-R1-14B.gguf', requests: 48, prompt: 62000, cached: 27000, completion: 17500, errors: 1, ms: 78000, avg_tps: 71.8, avg_ttft_ms: 162.0, avg_pp_tps: 1020.0 },
        ]
    const groups = filter ? allGroups.filter((g) => g.key === filter) : allGroups
    const totals = groups.reduce(
      (acc, g) => ({
        requests: acc.requests + g.requests,
        prompt: acc.prompt + g.prompt,
        cached: acc.cached + g.cached,
        completion: acc.completion + g.completion,
        errors: acc.errors + g.errors,
        ms: acc.ms + g.ms,
        avg_tps: g.avg_tps,
        avg_ttft_ms: g.avg_ttft_ms,
        avg_pp_tps: g.avg_pp_tps,
      }),
      { requests: 0, prompt: 0, cached: 0, completion: 0, errors: 0, ms: 0, avg_tps: null, avg_ttft_ms: null, avg_pp_tps: null },
    )
    const k0 = groups[0]?.key || 'qwen3-32b.gguf'
    const k1 = groups[1]?.key || k0
    // Leave day 3 empty intentionally to exercise visible gaps in speed/cache charts
    const series = [
      { t: bucketStart(5), key: k0, requests: 28, prompt: 42000, cached: 26000, completion: 9000, errors: 0, ms: 46000, avg_tps: 61.5, avg_ttft_ms: 210, tps_cnt: 28, ttft_cnt: 28 },
      { t: bucketStart(4), key: k0, requests: 34, prompt: 54000, cached: 36000, completion: 11500, errors: 1, ms: 58000, avg_tps: 64.2, avg_ttft_ms: 195, tps_cnt: 33, ttft_cnt: 33 },
      { t: bucketStart(2), key: k1, requests: 22, prompt: 31000, cached: 14000, completion: 8200, errors: 1, ms: 36000, avg_tps: 72.0, avg_ttft_ms: 165, tps_cnt: 21, ttft_cnt: 21 },
      { t: bucketStart(1), key: k0, requests: 34, prompt: 54000, cached: 33000, completion: 13500, errors: 1, ms: 66000, avg_tps: 65.8, avg_ttft_ms: 188, tps_cnt: 33, ttft_cnt: 33 },
      { t: bucketStart(0), key: k1, requests: 26, prompt: 31000, cached: 13000, completion: 9300, errors: 0, ms: 42000, avg_tps: 71.5, avg_ttft_ms: 158, tps_cnt: 26, ttft_cnt: 26 },
    ].filter((pt) => !filter || pt.key === filter)

    return { from: bucketStart(6), to: nowSec + 1, group, bucket: day, totals, groups, series }
  }

  return { system1, system2, backends, presets, aliases, instances, jobs, downloads, requests, buildAnalytics }
}

function makeEmptyMocks() {
  const system1 = {
    ts: nowSec,
    cpu_name: 'Generic CPU',
    cpu_usage: 5,
    cpu_physical: 8,
    cpu_logical: 16,
    ram_used: 8 * 1024 ** 3,
    ram_total: 32 * 1024 ** 3,
    swap_used: 0,
    swap_total: 0,
    gpus: [],
  }
  return {
    system1,
    system2: system1,
    backends: [],
    presets: [],
    aliases: [],
    instances: [],
    jobs: [],
    downloads: [],
    requests: [],
    buildAnalytics: (url) => ({
      from: nowSec - 7 * 86400,
      to: nowSec + 1,
      group: url.searchParams.get('group') || 'model',
      bucket: 86400,
      totals: { requests: 0, prompt: 0, cached: 0, completion: 0, errors: 0, ms: 0, avg_tps: null, avg_ttft_ms: null, avg_pp_tps: null },
      groups: [],
      series: [],
    }),
  }
}

async function checkNoOverflow(page, label) {
  const bounds = await page.evaluate(() => {
    const sels = ['html', 'body', 'main']
    return sels.flatMap((sel) =>
      [...document.querySelectorAll(sel)].map((el) => ({
        sel,
        client: el.clientWidth,
        scroll: el.scrollWidth,
      })),
    )
  })
  for (const b of bounds) {
    assert.ok(b.scroll <= b.client + 1, `${label}: ${b.sel} horizontal overflow ${b.scroll} > ${b.client}`)
  }
}

;(async () => {
  const launchOpts = { headless: true, args: ['--no-sandbox'] }
  if (process.env.CHROMIUM) launchOpts.executablePath = process.env.CHROMIUM
  const browser = await chromium.launch(launchOpts)

  const matrix = [
    { mode: 'empty', theme: 'dark', lang: 'ru', width: 1280 },
    { mode: 'empty', theme: 'light', lang: 'en', width: 360 },
    { mode: 'dense', theme: 'dark', lang: 'ru', width: 1280 },
    { mode: 'dense', theme: 'light', lang: 'en', width: 1280 },
    { mode: 'dense', theme: 'dark', lang: 'en', width: 360 },
    { mode: 'dense', theme: 'light', lang: 'ru', width: 360 },
  ]

  try {
    for (const c of matrix) {
      const tag = `${c.mode}/${c.theme}/${c.lang}/${c.width}px`
      const mocks = c.mode === 'dense' ? makeDenseMocks() : makeEmptyMocks()
      const analyticsCalls = []

      const context = await browser.newContext({ viewport: { width: c.width, height: 844 } })
      const page = await context.newPage()
      const errors = []
      page.on('pageerror', (e) => errors.push(e.message))

      await page.route('**/api/**', (route) => {
        const url = new URL(route.request().url())
        const path = url.pathname
        if (path === '/api/events') {
          const sse =
            `data: ${JSON.stringify({ type: 'system', snapshot: mocks.system1 })}\n\n` +
            `data: ${JSON.stringify({ type: 'system', snapshot: mocks.system2 })}\n\n`
          return route.fulfill({ status: 200, contentType: 'text/event-stream', body: sse })
        }
        if (path === '/api/auth/status') return route.fulfill({ json: { authenticated: true, local: true, version: '0.5.0' } })
        if (path === '/api/status') return route.fulfill({ json: { router_bind: '127.0.0.1', router_port: 8080, lan_ip: '192.168.1.50' } })
        if (path === '/api/instances') return route.fulfill({ json: mocks.instances })
        if (path === '/api/jobs') return route.fulfill({ json: mocks.jobs })
        if (path === '/api/downloads') return route.fulfill({ json: mocks.downloads })
        if (path === '/api/gamemode') return route.fulfill({ json: { active: false } })
        if (path === '/api/presets') return route.fulfill({ json: mocks.presets })
        if (path === '/api/aliases') return route.fulfill({ json: mocks.aliases })
        if (path === '/api/backends') return route.fulfill({ json: mocks.backends })
        if (path === '/api/router/requests') return route.fulfill({ json: mocks.requests })
        if (path === '/api/github/updates') return route.fulfill({ json: [] })
        if (path === '/api/analytics') {
          analyticsCalls.push({ group: url.searchParams.get('group'), filter: url.searchParams.get('filter') })
          return route.fulfill({ json: mocks.buildAnalytics(url) })
        }
        return route.fulfill({ json: {} })
      })

      await page.addInitScript(({ theme, lang }) => {
        localStorage.setItem('lll_theme', theme)
        localStorage.setItem('lll_lang', lang)
        localStorage.setItem('lll_an_period', '7d')
        localStorage.setItem('lll_an_group', 'model')
        localStorage.setItem('lll_an_mode', 'tokens')
        Object.defineProperty(navigator, 'clipboard', { value: { writeText: async (text) => { window.__copied = text } } })
      }, { theme: c.theme, lang: c.lang })

      // 1. Dashboard checks
      await page.goto(UI_URL + '/#/')
      await page.locator('.hero-card').waitFor()
      await page.waitForTimeout(150)

      const dashText = await page.locator('main').innerText()
      assert.ok(!dashText.includes('NaN') && !dashText.includes('Infinity') && !dashText.includes('undefined'), `${tag} dashboard invalid text`)
      assert.equal(await page.locator('.ep-pill').count(), 2, `${tag} expected 2 endpoint pills`)
      if (c.mode === 'dense') {
        assert.equal(await page.locator('.inst-card').count(), 3, `${tag} expected 3 instance cards`)
        assert.equal(await page.locator('.hw-card').count(), 3, `${tag} expected 2 GPU + 1 RAM card`)
        assert.ok((await page.locator('.jobs-strip').count()) === 1, `${tag} expected active jobs/downloads strip`)
        assert.ok((await page.locator('table tbody tr').count()) === 8, `${tag} expected 8 recent requests`)
      } else {
        assert.ok((await page.locator('.empty-box').count()) >= 2, `${tag} expected empty states for instances and presets`)
      }
      await checkNoOverflow(page, `${tag} dashboard`)

      // 2. Analytics checks
      await page.goto(UI_URL + '/#/analytics')
      await page.locator('.kpi-grid').waitFor()
      await page.waitForTimeout(150)

      assert.equal(await page.locator('.kpi').count(), 4, `${tag} expected 4 KPI cards`)
      const anText = await page.locator('main').innerText()
      assert.ok(!anText.includes('NaN') && !anText.includes('Infinity') && !anText.includes('undefined'), `${tag} analytics invalid text`)

      if (c.mode === 'empty') {
        const cacheKpi = await page.locator('.kpi').nth(1).locator('.kpi-val').innerText()
        assert.equal(cacheKpi.trim(), '—', `${tag} empty cache hit KPI must show —`)
        assert.ok((await page.locator('.empty-box').count()) >= 1, `${tag} expected analytics empty state`)
      } else {
        // Switch across all 4 chart modes
        const tabs = page.locator('[role="tablist"] [role="tab"]')
        assert.equal(await tabs.count(), 4, `${tag} expected 4 chart tabs`)
        for (let tIdx = 0; tIdx < 4; tIdx++) {
          await tabs.nth(tIdx).click()
          await page.waitForTimeout(80)
          assert.equal(await page.locator('.chart-svg').count(), 1, `${tag} tab ${tIdx} must render SVG`)
          if (tIdx >= 2) {
            assert.ok((await page.locator('.chart-svg path').count()) >= 1, `${tag} tab ${tIdx} must render line/area paths`)
          }
          await checkNoOverflow(page, `${tag} analytics tab ${tIdx}`)
        }

        // Click first breakdown row -> activates filter badge and triggers filtered API request
        const firstRow = page.locator('table tbody tr.clk').first()
        await firstRow.click()
        await page.locator('.filter-chip').waitFor()
        assert.ok(analyticsCalls.some((x) => x.filter === 'qwen3-32b.gguf'), `${tag} expected filtered /api/analytics request`)

        // Clear filter via × button
        await page.locator('.filter-chip .clear-btn').click()
        await page.waitForTimeout(100)
        assert.equal(await page.locator('.filter-chip').count(), 0, `${tag} filter chip should be cleared`)

        // Switch group-by to Engine -> requests group=engine
        const engineBtn = page.locator('.grp-bar .seg button').nth(3)
        await engineBtn.click()
        await page.waitForTimeout(120)
        assert.ok(analyticsCalls.some((x) => x.group === 'engine'), `${tag} expected group=engine request`)
      }

      await checkNoOverflow(page, `${tag} analytics`)
      assert.deepEqual(errors, [], `${tag} pageerrors: ${errors.join('; ')}`)
      console.log(`PASS ${tag}`)
      await context.close()
    }
  } finally {
    await browser.close()
  }
})().catch((e) => {
  console.error(e)
  process.exitCode = 1
})
