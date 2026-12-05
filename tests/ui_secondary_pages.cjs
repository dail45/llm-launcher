// Regression test for secondary UI pages: Instances, Aliases, Bench (Speed + Quality), Settings, and Login.
// Start the UI (cd ui && npm run dev -- --host 127.0.0.1), then run:
// NODE_PATH=/path/to/node_modules CHROMIUM=/path/to/chromium node tests/ui_secondary_pages.cjs
// Requires playwright-core; API responses are mocked, no launcher/model needed.
const { chromium } = require('playwright-core')
const assert = require('node:assert/strict')

const UI_URL = process.env.UI_URL || 'http://127.0.0.1:5173'
const nowSec = Math.floor(Date.now() / 1000)

function makeMocks(opts = {}) {
  const { emptyInstances = false, unauthenticated = false } = opts

  const system = {
    ts: nowSec,
    cpu_name: 'AMD Ryzen 9 7950X 16-Core Processor',
    cpu_usage: 24.5,
    cpu_physical: 16,
    cpu_logical: 32,
    ram_used: 20 * 1024 ** 3,
    ram_total: 64 * 1024 ** 3,
    swap_used: 0,
    swap_total: 16 * 1024 ** 3,
    gpus: [
      { index: 0, name: 'NVIDIA GeForce RTX 4090', vendor: 'NVIDIA', source: 'NVML', used_bytes: 12 * 1024 ** 3, total_bytes: 24 * 1024 ** 3, util: 45, temp_c: 55, power_w: 220, clock_mhz: 2520 },
    ],
  }

  const backends = [
    { id: 'bk-cuda', name: 'llama-b5012-cuda', kind: 'cuda', engine: 'llama.cpp', is_default: true, bench_bin: 'llama-bench.exe' },
    { id: 'bk-strata', name: 'RustingStrata v0.4', kind: 'auto', engine: 'rusting_strata', is_default: false, bench_bin: null },
  ]

  const models = [
    { id: 'm1', file_name: 'Qwen3-32B-Q4_K_M.gguf', size: 19 * 1024 ** 3, info: { is_mmproj: false, n_vocab: 151936 } },
    { id: 'm2', file_name: 'Qwen3-32B-Q8_0.gguf', size: 34 * 1024 ** 3, info: { is_mmproj: false, n_vocab: 151936 } },
  ]

  const presets = [
    { id: 'p1', name: 'Qwen3-32B-Coder', icon: '⚡', favorite: true },
    { id: 'p2', name: 'Strata-MoE', icon: '🧠', favorite: false },
  ]

  const aliases = [
    { id: 'a1', name: 'qwen-coder', target_type: 'preset', target_id: 'p1', is_primary: true },
    { id: 'a2', name: 'strata-moe', target_type: 'preset', target_id: 'p2', is_primary: false },
  ]

  const instances = emptyInstances
    ? []
    : [
        {
          id: 'p1', preset_id: 'p1', preset_name: 'Qwen3-32B-Coder', backend_id: 'bk-cuda', engine: 'llama.cpp',
          state: 'ready', port: 51001, pid: 12345, pinned: true, ttl: 600,
          started_at: nowSec - 900, ready_at: nowSec - 880, last_used: nowSec - 15,
          vram_bytes: 18 * 1024 ** 3, ram_bytes: 2 * 1024 ** 3, offloaded: '64/64',
          requests_total: 24, tokens_generated: 12400, active_requests: 0, last_tps: 68.4,
          command: 'llama-server.exe -m Qwen3-32B-Q4_K_M.gguf --port 51001 -ngl 99',
        },
        {
          id: 'p2', preset_id: 'p2', preset_name: 'Strata-MoE', backend_id: 'bk-strata', engine: 'rusting_strata',
          state: 'stopped', port: 51002, pid: null, pinned: false, ttl: 600,
          started_at: nowSec - 1800, last_used: nowSec - 1200,
          vram_bytes: 0, ram_bytes: 0, requests_total: 4, tokens_generated: 900, exit_code: 0,
          command: 'rustingstrata.exe serve --addr 127.0.0.1:51002',
        },
      ]

  const logs = [
    { ts: (nowSec - 10) * 1000, stream: 'stdout', line: 'server is listening on http://127.0.0.1:51001' },
    { ts: (nowSec - 5) * 1000, stream: 'stderr', line: 'slot 0: prompt eval 120 tokens in 140 ms' },
  ]

  const benchRuns = [
    { id: 'b1', model_id: 'm1', backend_id: 'bk-cuda', params: { '-ngl': 99, '-fa': 1 }, pp_ts: 942.5, tg_ts: 67.8, created_at: nowSec - 600 },
  ]

  const pplRuns = [
    { id: 'q1', group: 'g1', model: 'Qwen3-32B-Q8_0.gguf', quant: 'Q8_0', is_base: true, size: 34 * 1024 ** 3, dataset: 'wikitext2', ctx: 512, chunks: 40, ppl: 5.1234, ppl_err: 0.041, kld: null, kld_p99: null, same_top: null, secs: 82, created_at: nowSec - 1000 },
    { id: 'q2', group: 'g1', model: 'Qwen3-32B-Q4_K_M.gguf', quant: 'Q4_K_M', is_base: false, size: 19 * 1024 ** 3, dataset: 'wikitext2', ctx: 512, chunks: 40, ppl: 5.2105, ppl_err: 0.043, kld: 0.0184, kld_p99: 0.142, same_top: 97.4, secs: 61, created_at: nowSec - 940 },
  ]

  const settings = {
    language: 'ru',
    theme: 'dark',
    start_minimized: false,
    check_updates: true,
    ui_bind: '0.0.0.0',
    ui_port: 8090,
    router_bind: '0.0.0.0',
    router_port: 8080,
    internal_port_start: 51000,
    internal_port_end: 51999,
    https_enabled: false,
    https_port: 8443,
    https_cert: '',
    https_key: '',
    local_no_auth: true,
    log_request_bodies: false,
    allowed_subnets: [],
    trusted_proxies: [],
    cors_origins: [],
    access_ttl_secs: 3600,
    refresh_ttl_days: 30,
    default_ttl: 600,
    max_instances: 2,
    load_timeout_secs: 300,
    vram_margin_mib: 512,
    gpu_overhead_mib: 384,
    poll_interval_ms: 2000,
    usage_retention_days: 365,
    swap_mode: false,
    auto_restart: true,
    max_restart_attempts: 3,
    custom_cache_bits: { turbo3: 3.5 },
    download_dir: 'D:\\models',
    backends_dir: 'D:\\backends',
    hf_token: '',
    hf_endpoint: 'https://huggingface.co',
    github_token: '',
    max_parallel_downloads: 2,
    download_speed_limit_kbps: 0,
    game_mode: true,
    game_processes: ['eldenring.exe'],
    game_auto_detect: true,
    game_gpu_util: 60,
    game_vram_mib: 3072,
    game_ignore: ['blender.exe'],
    game_unload_pinned: false,
    game_block_loads: true,
    game_restore: true,
    game_grace_secs: 15,
    app_update_check: true,
    app_update_prerelease: false,
  }

  return async (route) => {
    const url = new URL(route.request().url())
    const p = url.pathname
    const json = (v, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(v) })

    if (p === '/api/events') {
      return route.fulfill({ status: 200, contentType: 'text/event-stream', body: ': ok\n\n' })
    }
    if (p === '/api/auth/status') {
      return json(
        unauthenticated
          ? { authenticated: false, local: false, has_password: true, version: '0.5.0' }
          : { authenticated: true, local: true, has_password: true, version: '0.5.0' },
      )
    }
    if (p === '/api/status') {
      return json({
        version: '0.5.0',
        data_dir: 'C:\\LlamaLauncher\\data',
        ui_bind: '0.0.0.0',
        ui_port: 8090,
        router_bind: '0.0.0.0',
        router_port: 8080,
        lan_ip: '192.168.1.42',
        https_port: null,
        system,
        instances,
        jobs: [],
        downloads: [],
        gamemode: { active: false, reason: '' },
        update: { current: '0.5.0', available: false, kind: 'portable' },
      })
    }
    if (p === '/api/instances') return json(instances)
    if (p === '/api/jobs') return json([])
    if (p === '/api/downloads') return json([])
    if (p === '/api/gamemode') return json({ active: false, reason: '' })
    if (p === '/api/settings') return json(settings)
    if (p === '/api/backends') return json(backends)
    if (p === '/api/models') return json(models)
    if (p === '/api/presets') return json(presets)
    if (p === '/api/aliases') return json(aliases)
    if (p === '/api/alias-groups') return json([])
    if (p === '/api/router/requests') return json([])
    if (p === '/api/bench') return json(benchRuns)
    if (p === '/api/perplexity') return json(pplRuns)
    if (p === '/api/keys') return json([])
    if (p === '/api/auth/sessions') return json([])
    if (p === '/api/security-log') return json([])
    if (p === '/api/system/autostart') return json({ enabled: false })
    if (p === '/api/gamemode/processes') return json({ processes: [] })
    if (p === '/api/mcp/servers') return json([])
    if (p.startsWith('/api/instances/') && p.endsWith('/logs')) return json(logs)
    return json({})
  }
}

async function checkNoOverflow(page, label) {
  const m = await page.evaluate(() => ({
    sw: document.documentElement.scrollWidth,
    cw: document.documentElement.clientWidth,
  }))
  assert(m.sw <= m.cw + 1, `${label}: horizontal overflow scrollWidth=${m.sw} > clientWidth=${m.cw}`)
}

;(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM || undefined,
    headless: true,
    args: ['--no-sandbox', '--disable-gpu'],
  })

  const viewports = [
    { name: 'desktop', width: 1280, height: 844 },
    { name: 'mobile', width: 390, height: 844 },
  ]
  const themes = ['dark', 'light']

  try {
    for (const theme of themes) {
      for (const vp of viewports) {
        const context = await browser.newContext({ viewport: { width: vp.width, height: vp.height } })
        await context.addInitScript((th) => {
          localStorage.setItem('lll_theme', th)
          localStorage.setItem('lll_lang', 'ru')
        }, theme)
        const page = await context.newPage()
        const errors = []
        page.on('pageerror', (e) => errors.push(e.message))
        await page.route('**/api/**', makeMocks())

        // 1. Instances (populated)
        await page.goto(`${UI_URL}/#/instances`, { waitUntil: 'networkidle' })
        await page.waitForSelector('.page-hd h1')
        await page.waitForSelector('.search-inp input')
        await checkNoOverflow(page, `instances/${theme}/${vp.name}`)

        // 2. Aliases (populated aliases + empty groups EmptyState + table-wrapper)
        await page.goto(`${UI_URL}/#/aliases`, { waitUntil: 'networkidle' })
        await page.waitForSelector('.page-hd h1')
        await page.waitForSelector('.table-wrapper')
        await checkNoOverflow(page, `aliases/${theme}/${vp.name}`)
        await page.locator('.tabs button').nth(1).click()
        await page.waitForSelector('.empty-box')
        await checkNoOverflow(page, `aliases-groups-empty/${theme}/${vp.name}`)

        // 3. Bench (Speed + Quality tabs, .bar.thin 4px, .table-wrapper)
        await page.goto(`${UI_URL}/#/bench`, { waitUntil: 'networkidle' })
        await page.waitForSelector('.page-hd h1')
        await page.waitForSelector('.table-wrapper')
        await checkNoOverflow(page, `bench-speed/${theme}/${vp.name}`)
        await page.locator('.tabs button').nth(1).click()
        await page.waitForSelector('.bar.thin')
        const barH = await page.locator('.bar.thin').first().evaluate((el) => getComputedStyle(el).height)
        assert.equal(barH, '4px', `bench-quality/${theme}/${vp.name}: expected .bar.thin height 4px, got ${barH}`)
        await checkNoOverflow(page, `bench-quality/${theme}/${vp.name}`)

        // 4. Settings (General, Network, Security, Models dirty check, Game Mode, MCP)
        await page.goto(`${UI_URL}/#/settings`, { waitUntil: 'networkidle' })
        await page.waitForSelector('.page-hd h1')
        await checkNoOverflow(page, `settings-general/${theme}/${vp.name}`)

        // Network tab
        await page.locator('.tabs button').nth(1).click()
        await page.waitForSelector('h3')
        await checkNoOverflow(page, `settings-network/${theme}/${vp.name}`)

        // Security tab (empty API keys EmptyState)
        await page.locator('.tabs button').nth(2).click()
        await page.waitForSelector('.empty-box')
        await checkNoOverflow(page, `settings-security/${theme}/${vp.name}`)

        // Models tab: verify cacheText edit enables Save button
        await page.locator('.tabs button').nth(3).click()
        const saveBtn = page.locator('.page-hd button.primary')
        assert.equal(await saveBtn.isDisabled(), true, `settings-models/${theme}/${vp.name}: Save should start disabled`)
        const cacheTa = page.locator('textarea[placeholder="turbo3=3.5"]')
        await cacheTa.fill('turbo3=3.5\nturbo4=4.5')
        assert.equal(await saveBtn.isDisabled(), false, `settings-models/${theme}/${vp.name}: Save should enable after editing cacheText`)
        await checkNoOverflow(page, `settings-models/${theme}/${vp.name}`)

        // Game Mode tab
        await page.locator('.tabs button').nth(5).click()
        await checkNoOverflow(page, `settings-game/${theme}/${vp.name}`)

        // MCP tab (empty MCP EmptyState)
        await page.locator('.tabs button').nth(6).click()
        await page.waitForSelector('.empty-box')
        await checkNoOverflow(page, `settings-mcp/${theme}/${vp.name}`)

        assert.equal(errors.length, 0, `pageerrors in ${theme}/${vp.name}: ${errors.join('; ')}`)
        await context.close()
      }
    }

    // 5. Empty Instances state + Login screen (Dark + Light, Desktop + Mobile)
    for (const theme of themes) {
      for (const vp of viewports) {
        // Empty instances
        const ctxEmpty = await browser.newContext({ viewport: { width: vp.width, height: vp.height } })
        await ctxEmpty.addInitScript((th) => { localStorage.setItem('lll_theme', th); localStorage.setItem('lll_lang', 'ru') }, theme)
        const pEmpty = await ctxEmpty.newPage()
        const errEmpty = []
        pEmpty.on('pageerror', (e) => errEmpty.push(e.message))
        await pEmpty.route('**/api/**', makeMocks({ emptyInstances: true }))
        await pEmpty.goto(`${UI_URL}/#/instances`, { waitUntil: 'networkidle' })
        await pEmpty.waitForSelector('.empty-box')
        await checkNoOverflow(pEmpty, `instances-empty/${theme}/${vp.name}`)
        assert.equal(errEmpty.length, 0, `instances-empty pageerrors: ${errEmpty.join('; ')}`)
        await ctxEmpty.close()

        // Login screen
        const ctxLogin = await browser.newContext({ viewport: { width: vp.width, height: vp.height } })
        await ctxLogin.addInitScript((th) => { localStorage.setItem('lll_theme', th); localStorage.setItem('lll_lang', 'ru') }, theme)
        const pLogin = await ctxLogin.newPage()
        const errLogin = []
        pLogin.on('pageerror', (e) => errLogin.push(e.message))
        await pLogin.route('**/api/**', makeMocks({ unauthenticated: true }))
        await pLogin.goto(`${UI_URL}/`, { waitUntil: 'networkidle' })
        await pLogin.waitForSelector('input[type="password"]')
        const toggleBtns = await pLogin.locator('form button[type="button"]').count()
        assert(toggleBtns >= 2, `login/${theme}/${vp.name}: expected theme + lang toggle buttons, found ${toggleBtns}`)
        await checkNoOverflow(pLogin, `login/${theme}/${vp.name}`)
        assert.equal(errLogin.length, 0, `login pageerrors: ${errLogin.join('; ')}`)
        await ctxLogin.close()
      }
    }

    console.log('PASS: secondary pages smoke (Instances, Aliases, Bench/Quality, Settings, Login across Dark/Light & Desktop/Mobile)')
  } finally {
    await browser.close()
  }
})().catch((e) => {
  console.error(e)
  process.exit(1)
})
