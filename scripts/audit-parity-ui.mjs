// Original-browser parity evidence. Requires Node 22+, Chromium/Edge, and a local Vite server.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { mkdir, mkdtemp, readFile, writeFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'

const [browser, outputArg, base = 'http://127.0.0.1:4178/'] = process.argv.slice(2)
assert.ok(browser && outputArg, 'Usage: node scripts/audit-parity-ui.mjs <Chromium executable> <new output directory> [local Vite URL]')
assert.equal(new URL(base).hostname, '127.0.0.1', 'Use a local, disposable instance')
const output = resolve(outputArg)
await mkdir(output)
assert.ok((await fetch(base)).ok, 'Start the original Vite server first')

const profile = await mkdtemp(resolve(output, 'profile-'))
const child = spawn(browser, [
  '--headless=new', '--disable-gpu', '--no-first-run', '--disable-background-networking',
  '--remote-debugging-port=0', `--user-data-dir=${profile}`, 'about:blank',
], { stdio: 'ignore', windowsHide: true })
let launchError
child.on('error', error => { launchError = error })

async function until(read, description) {
  for (let i = 0; i < 100; i++) {
    if (launchError) throw launchError
    const value = await read()
    if (value) return value
    await delay(100)
  }
  throw Error(`Timed out: ${description}`)
}

let ws
let cdp
const observations = {}
const snapshots = []
const exceptions = []
try {
  const port = await until(async () => {
    try { return (await readFile(resolve(profile, 'DevToolsActivePort'), 'utf8')).split(/\r?\n/)[0] } catch { return null }
  }, 'disposable browser endpoint')
  const target = await until(async () => {
    try { return (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find(t => t.type === 'page') } catch { return null }
  }, 'page target')
  ws = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((ok, fail) => { ws.onopen = ok; ws.onerror = fail })
  const pending = new Map()
  let id = 0
  ws.onmessage = ({ data }) => {
    const message = JSON.parse(data)
    if (message.method === 'Runtime.exceptionThrown') exceptions.push(message.params.exceptionDetails.exception?.description || message.params.exceptionDetails.text)
    if (message.method === 'Fetch.requestPaused') {
      const { requestId, request } = message.params
      const local = new URL(request.url).origin === new URL(base).origin
      const operation = local ? cdp('Fetch.continueRequest', { requestId }) : cdp('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' })
      operation.catch(() => {})
    }
    const p = pending.get(message.id)
    if (!p) return
    pending.delete(message.id)
    message.error ? p.fail(Error(JSON.stringify(message.error))) : p.ok(message.result)
  }
  ws.onclose = () => { for (const p of pending.values()) p.fail(Error('Browser closed')) }
  cdp = (method, params = {}) => new Promise((ok, fail) => {
    pending.set(++id, { ok, fail }); ws.send(JSON.stringify({ id, method, params }))
  })
  async function js(expression) {
    const r = await cdp('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })
    if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text)
    return r.result.value
  }
  const wait = (expr, label) => until(() => js(expr), label || expr)
  const viewport = (width = 1440, height = 900) => cdp('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false })
  const pathIs = path => `router.currentRoute.value.fullPath === ${JSON.stringify(path)}`
  async function navigate(path) {
    const failure = await js(`router.push(${JSON.stringify(path)}).then(r => r?.message || null)`)
    try { await wait(`${pathIs(path)} && document.querySelector('#content')?.innerText?.trim()`, path) } catch (error) {
      const seen = await js("({ path: router.currentRoute.value.fullPath, inGame: session.inGame, page: document.body.innerText.slice(0, 450) })")
      throw Error(`${error.message}; observed ${JSON.stringify(seen)}; router: ${failure || 'no failure'}`, { cause: error })
    }
    await delay(220)
  }
  const selector = s => `document.querySelector(${JSON.stringify(s)})`
  async function click(element) {
    await wait(`!!(${element})`, `control: ${element}`)
    await js(`(${element}).scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' })`)
    const { x, y } = await wait(`(() => {
      const el = ${element}; if (!el) return false;
      const r = el.getBoundingClientRect(); const x = r.x + r.width / 2, y = r.y + r.height / 2;
      return el.contains(document.elementFromPoint(x, y)) && { x, y };
    })()`, `unobscured control: ${element}`)
    await cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y })
    await cdp('Input.dispatchMouseEvent', { type: 'mousePressed', button: 'left', clickCount: 1, x, y })
    await cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', button: 'left', clickCount: 1, x, y })
  }
  async function key(k, modifiers = 0) {
    const keys = { Tab: 9, Enter: 13, Escape: 27, ArrowUp: 38, ArrowDown: 40, ArrowLeft: 37, ArrowRight: 39, ' ': 32, '/': 191, '?': 191 }
    const windowsVirtualKeyCode = keys[k] ?? k.toUpperCase().charCodeAt(0)
    const code = k === ' ' ? 'Space' : '/?'.includes(k) ? 'Slash' : k === '=' ? 'Equal' : k.length === 1 ? `Key${k.toUpperCase()}` : k
    const text = !modifiers && (k.length === 1 || k === 'Enter') ? k === 'Enter' ? '\r' : k : undefined
    for (const type of ['keyDown', 'keyUp']) await cdp('Input.dispatchKeyEvent', { type, key: k, code, windowsVirtualKeyCode, modifiers, ...(type === 'keyDown' && { text }) })
  }
  async function shot(id) {
    const state = await js(`({ path: router.currentRoute.value.fullPath, theme: document.documentElement.dataset.theme,
      width: innerWidth, height: innerHeight, heading: document.querySelector('#content')?.getAttribute('aria-label'),
      active: document.activeElement?.getAttribute('aria-label') || document.activeElement?.id || null })`)
    const file = `${id}.jpg`
    const { data } = await cdp('Page.captureScreenshot', { format: 'jpeg', quality: 82, captureBeyondViewport: false })
    await writeFile(resolve(output, file), Buffer.from(data, 'base64'))
    snapshots.push({ id, file, ...state })
  }
  const record = (id, data) => { observations[id] = data; console.log(`${id}: ${JSON.stringify(data)}`) }

  await cdp('Page.enable')
  await cdp('Runtime.enable')
  await cdp('Fetch.enable', { patterns: [{ urlPattern: 'http*' }] })
  await viewport()
  await cdp('Emulation.setTimezoneOverride', { timezoneId: 'UTC' })
  await cdp('Page.addScriptToEvaluateOnNewDocument', { source: `{
    const original = Date; const shift = original.parse('2026-06-24T12:00:00Z') - original.now();
    window.Date = class extends original {
      constructor(...args) { super(...(args.length ? args : [original.now() + shift])); }
      static now() { return original.now() + shift; }
    };
  }` })
  await cdp('Page.navigate', { url: base })
  await wait("document.querySelector('#app')?.innerText.trim()", 'original application mounted')
  assert.equal(await js('new Date().toISOString().slice(0, 10)'), '2026-06-24')
  await js(`(async () => {
    const { G, state } = await import('/src/game/engine.js');
    const { session } = await import('/src/game/loop.js');
    const { default: router } = await import('/src/router.js');
    const { setTheme } = await import('/src/theme.js');
    const { XP_TABLE } = await import('/src/game/data/skills.js');
    const { QUESTS } = await import('/src/game/data/progression.js');
    const { SHARDS } = await import('/src/game/data/crown.js');
    const audio = await import('/src/game/music.js');
    const { setCue } = await import('/src/game/sound.js');
    const { t } = await import('/src/i18n/index.js');
    await router.isReady();
    G.newGame(0, { name: 'Parity Audit', role: 'warrior', difficulty: 'normal', tutorial: false, gradual: false });
    Object.assign(state.settings, { music: false, ambience: false, sound: true, voices: true, toasts: 'all' });
    G.openAllScreens();
    for (const skill of Object.values(state.skills)) skill.xp = XP_TABLE[40];
    state.hp = G.maxHp();
    state.gold = 52250;
    for (const [id, n] of Object.entries({ copper_ore: 12, tin_ore: 10, stardust: 250, gem_chest: 3, shrimp: 24, bronze_sword: 1, bronze_helm: 1 })) G.addItem(id, n);
    G.equip('bronze_sword'); G.equip('bronze_helm');
    for (const q of QUESTS.filter(q => ['sea_terror', 'first_steps', 'void_herald'].includes(q.id))) state.quests[q.id] = { status: 'done' };
    state.killsBy.aether_sovereign = 1;
    for (const shard of SHARDS) state.crown.found[shard.id] = Date.now();
    G.setSocket(0, 'forge'); G.setSocket(1, 'sea'); G.setSocket(2, 'winter');
    state.bestiary.kills.goblin = 25; G.checkJournal(true);
    state.ascension.count = 3; state.ascension.shards = 350;
    state.tower.best = 30; state.tower.tokens = 190;
    G.ensureWeekly(); G.festivalState().points = 850; G.festivalState().tokens = 325;
    state.pets.rock_golem = Date.now(); G.setCompanion('rock_golem'); G.careOf('rock_golem').nick = 'Pebble';
    G.careOf('rock_golem').bond = 44; state.companions.eggs = [{ pet: 'beaver', at: Date.now() - 31 * 60000 }];
    state.achievements.total_50 = Date.now();
    // No background gameplay loop: all visual comparisons start at the same simulated state.
    session.welcome = true; session.inGame = true; await new Promise(r => setTimeout(r, 0)); session.welcome = false;
    setTheme('dark');
    const findButton = (s, text) => [...document.querySelectorAll(s + ' button')].find(b => b.innerText.trim() === text || b.getAttribute('aria-label') === text);
    const peak = () => {
      const a = audio.audioAnalyser(); const samples = new Float32Array(a.fftSize);
      a.getFloatTimeDomainData(samples); return samples.reduce((n, x) => Math.max(n, Math.abs(x)), 0);
    };
    Object.assign(window, { G, state, session, router, setTheme, audio, setCue, t, findButton, peak });
  })()`)

  const routes = await js(`router.getRoutes().filter(r => r.name).map(r => [r.name, r.path.replace(':id', 'mining').replace(':region', 'forest')])`)
  assert.equal(routes.length, 26)
  for (const [name, path] of routes) { await navigate(path); await shot(`desk-dark-${name}`) }
  await navigate('/settings?tab=sound')
  await shot('desk-dark-sound')
  await js("setTheme('light')")
  for (const [name, path] of [['weekly', '/weekly'], ['journal', '/journal'], ['guilds', '/guilds'], ['ascension', '/ascension'], ['pets', '/pets'], ['sound', '/settings?tab=sound']]) {
    await navigate(path); await shot(`desk-light-${name}`)
  }
  await js("setTheme('dark')")
  await viewport(1196, 819)
  await navigate('/shop')
  const beforeShop = await js("({ gold: state.gold, earned: state.stats.goldEarned, seed: G.qty('potato_seed'), food: G.qty('shrimp') })")
  const fill = async (sel, text) => {
    await click(selector(sel))
    await key('a', 2)
    await cdp('Input.insertText', { text })
  }
  await fill('#shop-search', 'POTATO')
  await wait("document.querySelectorAll('.shop-item').length === 1", 'one matching shop offer')
  const seeds = '.shop-item[data-focus="shop:potato_seed"]'
  await click(selector(`${seeds} .shop-qty`))
  await key('ArrowUp')
  await key('Tab')
  await click(`findButton(${JSON.stringify(seeds)}, '10')`)
  await wait(`G.qty('potato_seed') === ${beforeShop.seed + 2}`, 'buy two seeds')
  await shot('shop-buy-filtered')
  await navigate('/shop?sell=potato_seed')
  await fill('#inv-search-sell', 'POTATO')
  await wait("document.querySelectorAll('.sell-layout [data-item].inv-slot').length === 1", 'one visible sell stack')
  const bulk = `findButton('.sell-layout', t('inventory.sellShown', { gold: G.sellPrice('potato_seed') * G.qty('potato_seed') }))`
  const reviewed = await js("G.sellPrice('potato_seed') * G.qty('potato_seed')")
  await click(bulk)
  await click("findButton('.p-confirmdialog', t('common.cancel'))")
  assert.equal(await js("G.qty('potato_seed')"), beforeShop.seed + 2)
  await click(bulk)
  await shot('shop-sell-review')
  await click("findButton('.p-confirmdialog', t('inventory.sell'))")
  await wait("G.qty('potato_seed') === 0 && !document.querySelector('.p-confirmdialog')", 'filtered sale committed and dialog dismissed')
  assert.equal(await js("G.qty('shrimp')"), beforeShop.food)
  assert.equal(await js("state.gold"), beforeShop.gold - 10 + reviewed)
  await shot('shop-after-filtered-sale')
  record('filtered shop transaction', { purchased: 2, sold: beforeShop.seed + 2, hiddenFoodUnchanged: true, cancelledFirstReview: true })
  await js(`state.inventory.potato_seed = ${beforeShop.seed}; state.gold = ${beforeShop.gold}; state.stats.goldEarned = ${beforeShop.earned}`)
  await viewport()

  await navigate('/settings?tab=display')
  const allowed = { all: ['info', 'success', 'warn'], important: ['success', 'warn'], none: ['warn'] }
  for (const [policy, expected] of Object.entries(allowed)) {
    await click(`findButton('#content', t('settings.toastLevels.${policy}.name'))`)
    await wait(`state.settings.toasts === '${policy}'`, `${policy} message policy`)
    const present = `kind => [...document.querySelectorAll('.toast-text')].some(el => el.textContent.includes('Audit ${policy} ' + kind))`
    for (const kind of ['info', 'success', 'warn']) {
      await js(`G.toast('open-book', 'toast.levelUp', { skill: 'Audit ${policy} ${kind}', level: 2 }, '${kind}')`)
    }
    await wait(`(${present})('warn')`, 'warning stays visible')
    const visible = await js(`['info', 'success', 'warn'].filter(${present})`)
    assert.deepEqual(visible, expected, `unexpected ${policy} toast visibility`)
  }
  await click("findButton('#content', t('settings.toastLevels.all.name'))")
  record('message policy', allowed)

  await navigate('/tavern?tab=games')
  assert.equal(await js("document.querySelectorAll('.tables [role=tab]').length"), 10)
  await shot('tavern-tables')
  await js("window.auditGuild = G.guildList()[0].id; state.guilds.member = window.auditGuild; state.guilds.leader = window.auditGuild; state.guilds.rep[window.auditGuild] = 15000")
  await navigate('/guilds')
  await wait(`!!findButton('#content', t('guilds.tabs.seat'))`, 'seat tab available to leader')
  await click(`findButton('#content', t('guilds.tabs.seat'))`)
  await wait("document.querySelectorAll('.rooms .card.room').length === 6", 'guild hall room cards')
  await shot('guild-leader-seat')
  await js("state.guilds.leader = null; state.guilds.member = null; delete state.guilds.rep[window.auditGuild]")
  record('later tab layouts', { tavernTables: 10, leaderHallRooms: 6 })
  await viewport(850)
  for (const [name, path] of [['guilds', '/guilds'], ['weekly', '/weekly'], ['forge', '/forge'], ['sound', '/settings?tab=sound']]) {
    await navigate(path)
    assert.equal(await js("getComputedStyle(document.querySelector('.bottom-nav')).display"), 'grid')
    await shot(`narrow-${name}`)
  }
  await click(selector('[data-tut="nav:menu"]'))
  await wait("document.querySelector('.nav-drawer')?.innerText.includes('Aetheria')", 'More drawer')
  await shot('narrow-more')
  await key('Escape')
  await wait("!document.querySelector('.nav-drawer')", 'drawer closes on Escape')
  await viewport()

  await navigate('/combat')
  await js("document.querySelector('.world .viewport').focus()")
  const mapBefore = await js("document.querySelector('.world .board').style.transform")
  await key('=')
  const mapAfter = await wait(`document.querySelector('.world .board').style.transform !== ${JSON.stringify(mapBefore)} && document.querySelector('.world .board').style.transform`, 'map zoom by keyboard')
  await key('ArrowRight')
  await wait(`document.querySelector('.world .board').style.transform !== ${JSON.stringify(mapAfter)}`, 'map pans by key')
  await click(`findButton('.world', t('world.full'))`)
  await wait("document.body.classList.contains('map-full')", 'map full view')
  await key('Escape')
  const escapedWithControl = await js("!document.body.classList.contains('map-full')")
  if (!escapedWithControl) {
    await js("document.querySelector('.world .viewport').focus()")
    await key('Escape')
  }
  await wait("!document.body.classList.contains('map-full')", 'map leave full view')
  assert.equal(await js(pathIs('/combat')), true)
  record('map keyboard', { zoomAndPanByViewportKeys: true, escapeFromFullControl: escapedWithControl, regionUnchanged: true })

  await navigate('/weekly')
  await click(`findButton('#content', t('weekly.challenge'))`)
  await wait("state.activity?.kind === 'weekly'", 'weekly attempt started')
  await js("state.activity.t = 42; state.weekly.best = 1000; state.weekly.dealt = 1000; state.weekly.hp -= 1000; state.activity.mHp = state.weekly.hp")
  await shot('weekly-active')
  const weeklyBefore = await js("JSON.stringify([state.activity.t, state.weekly.hp, state.weekly.attempts])")
  await key('q')
  await wait(pathIs('/quests'), 'Q opens quests')
  await key('a')
  await wait(pathIs('/weekly'), 'A returns to weekly fight')
  assert.equal(await js("JSON.stringify([state.activity.t, state.weekly.hp, state.weekly.attempts])"), weeklyBefore)
  await delay(240)
  await click(`findButton('#content', t('weekly.retreat'))`)
  assert.equal(await js('state.activity'), null)
  record('activity shortcut', { route: '/weekly', stateUnchangedDuringNavigation: true, retreatStops: true })

  await key('/')
  await wait("document.activeElement?.classList.contains('gs-input')", 'Search autofocus')
  await key('q')
  assert.equal(await js(pathIs('/weekly')), true)
  await key('Escape')
  await wait("!document.querySelector('.gs-dialog')", 'Search Escape')
  const focusAfterSlash = await js("document.activeElement?.id || document.activeElement?.className || document.activeElement?.tagName")
  await key('k', 2)
  await wait("document.activeElement?.classList.contains('gs-input')", 'Control+K Search')
  await cdp('Input.insertText', { text: 'bronze' })
  await wait("document.querySelectorAll('.gs-row').length > 1", 'Search results')
  await key('ArrowDown')
  assert.equal(await js("document.activeElement.getAttribute('aria-activedescendant')"), 'gs-1')
  await key('ArrowUp')
  assert.equal(await js("document.activeElement.getAttribute('aria-activedescendant')"), 'gs-0')
  await key('ArrowUp')
  const search = await js("document.querySelector('.gs-row.on .gs-name').innerText")
  assert.equal(await js("document.querySelector('.gs-row.on') === [...document.querySelectorAll('.gs-row')].at(-1)"), true)
  await shot('search-keyboard')
  await key('Enter')
  await wait("router.currentRoute.value.name === 'inventory' && document.querySelector('.detail-name')?.innerText", 'Search routes to item')
  assert.equal(await js("document.querySelector('.detail-name').innerText"), search)
  record('search keyboard', { focused: true, typingSuppressedJump: true, arrowsWrap: true, selected: search, focusAfterSlash })

  await navigate('/ascension')
  await js(`window.rebirthTiming = { lifeAt: state.ascension.lifeAt, playTime: state.stats.playTime, peak: state.ascension.peak };
    state.ascension.lifeAt = { t: Date.now() - 1_200_000, play: 0 };
    state.stats.playTime = 1200;
    state.ascension.peak = G.shardRate() / 0.8`)
  await wait(`document.querySelector('#content').innerText.includes(t('ascension.adviceNow'))`, 'rebirth advice as the rate falls')
  await click(`findButton('#content', t('ascension.tabs.lives'))`)
  await wait(`document.querySelector('.life.now')?.innerText.includes(t('ascension.lives.current', { n: state.ascension.count + 1 }))`, 'current life summary')
  await shot('life-record-current')
  await click(`findButton('#content', t('ascension.tabs.rebirth'))`)
  await shot('rebirth-shard-advice')
  await click(`findButton('#content', t('ascension.ascendNow'))`)
  await wait("!!document.querySelector('[role=alertdialog]')", 'rebirth confirmation')
  const confirmBefore = await js("state.ascension.count")
  const initialFocus = await wait("document.activeElement?.closest('[role=alertdialog]') && document.activeElement?.textContent?.trim()", 'dialog initial focus')
  await key('Tab')
  const afterTab = await js("document.activeElement?.textContent?.trim() || document.activeElement?.getAttribute('aria-label')")
  assert.equal(await js("!!document.activeElement.closest('[role=alertdialog]')"), true)
  await key('Tab', 8)
  assert.equal(await js("!!document.activeElement.closest('[role=alertdialog]')"), true)
  await wait("!document.querySelector('[role=alertdialog].p-dialog-enter-active')", 'rebirth dialog entrance settles')
  await shot('rebirth-confirm-keyboard')
  await key('Escape')
  await delay(280)
  const escapeCloses = await js("!document.querySelector('[role=alertdialog]')")
  if (!escapeCloses) {
    await click(`findButton('[role=alertdialog]', t('common.cancel'))`)
    await wait("!document.querySelector('[role=alertdialog]')", 'Cancel rebirth')
  }
  assert.equal(await js('state.ascension.count'), confirmBefore)
  await delay(350)
  const restoration = await js("({ tag: document.activeElement?.tagName, onOpener: document.activeElement === findButton('#content', t('ascension.ascendNow')) })")
  record('rebirth dialog', { initialFocus, tabFocus: afterTab, escapeCloses, restoration, ascensionsUnchanged: true })
  await js(`state.ascension.lifeAt = window.rebirthTiming.lifeAt; state.stats.playTime = window.rebirthTiming.playTime; state.ascension.peak = window.rebirthTiming.peak;`)

  await navigate('/pets')
  await click(`findButton('#content', t('pets.rename'))`)
  await wait("document.activeElement?.tagName === 'INPUT' && document.activeElement.value === 'Pebble'", 'Rename autofocus')
  await cdp('Input.insertText', { text: 'x' })
  await key('Escape')
  assert.equal(await js("G.petName('rock_golem')"), 'Pebble')
  await click(`findButton('#content', t('pets.rename'))`)
  await wait("document.activeElement?.tagName === 'INPUT' && document.activeElement.value === 'Pebble'", 'Rename reopened')
  await key('a', 2); await cdp('Input.insertText', { text: 'Flint' }); await key('Enter')
  assert.equal(await js("G.petName('rock_golem')"), 'Flint')
  await click(`findButton('#content', t('pets.hatch'))`)
  await wait("G.hasPet('beaver') && state.companions.eggs.length === 0", 'ready egg hatches through UI')
  assert.equal(await js("state.companions.active"), 'rock_golem')
  await shot('pet-hatched')
  record('pet rename and hatch', { escape: 'Pebble', enter: 'Flint', hatched: 'beaver', activeUnchanged: true })

  await wait("audio.audioUnlocked() && audio.audioContext()?.state === 'running'", 'WebAudio unlocked by real browser input')
  await navigate('/settings?tab=sound')
  await click(selector('.song-play'))
  await wait("audio.nowPlaying.playing && audio.nowPlaying.at > 0.2 && peak() > 0.0001", 'local MP3 time and output signal')
  const song = await js('({ id: audio.nowPlaying.id, playing: audio.nowPlaying.playing, offset: audio.nowPlaying.at })')
  await shot('sound-playing')
  await click(selector('.listen'))
  await wait('!audio.nowPlaying.playing', 'pause after fade')
  await wait('peak() < 0.0002', 'music output becomes quiet')
  record('music', { ...song, signalThenSilence: true })

  await navigate('/settings?tab=alerts')
  await click(`[...document.querySelectorAll('.cue-group .group-btn')].find(b => b.querySelector('b').innerText === t('audio.cats.combat'))`)
  const deathRow = ".cue:has(#cue-death)"
  await click(selector(`${deathRow} .p-toggleswitch`))
  assert.equal(await js('state.settings.cues.death.on'), false)
  await js("G.emit('death')")
  await delay(180)
  assert.equal(await js("peak() < 0.0002 && !document.body.classList.contains('cue-flash')"), true)
  await click(selector(`${deathRow} .mini`))
  await wait('peak() > 0.0002', 'forced cue preview emits signal even with individual cue off')
  await wait('peak() < 0.0002', 'preview tail decays')
  await js("setCue('death', { on: true }); state.settings.sound = false; G.emit('death')")
  await wait("document.body.classList.contains('cue-flash')", 'high-priority flash when effects disabled')
  assert.equal(await js('peak() < 0.0002'), true)
  await wait("!document.body.classList.contains('cue-flash')", 'flash expires')
  await js("state.settings.reduceMotion = true; G.emit('death')")
  assert.equal(await js("!document.body.classList.contains('cue-flash')"), true)
  await js("state.settings.reduceMotion = false")
  record('effects and fallback', { disabledCueQuiet: true, previewSignal: true, silentImportantFlash: true, reducedMotionSuppressesFlash: true })

  await navigate('/journal')
  await click(selector('button.page-head'))
  await wait("document.querySelector('.spoken')?.getAttribute('aria-busy') === 'true' && peak() > 0.0002", 'live narration signal and progressive text')
  assert.equal(await js("!!document.querySelector('.spoken .sr-only')?.textContent.trim() && !!state.journal.read.awakening"), true)
  await shot('journal-narrating')
  await click(selector('.retell'))
  await wait("document.querySelector('.spoken')?.getAttribute('aria-busy') === 'false'", 'Stop completes readable text')
  await wait('peak() < 0.0002', 'narration audio stops')
  await js('state.settings.reduceMotion = true')
  await click(selector('.retell'))
  await delay(220)
  assert.equal(await js("document.querySelector('.spoken')?.getAttribute('aria-busy') === 'false' && peak() < 0.0002"), true)
  record('narration', { readOnOpen: true, fullAccessibleTextDuringSpeech: true, stopRevealsAndSilences: true, reducedMotionSkipsSpeech: true })

  // Force a short sequence of storm events without advancing the hero's simulation.
  await navigate('/settings?tab=access')
  await js("state.settings.reduceMotion = false; state.settings.subtitles = true; state.settings.ambience = true")
  await js("audio.setScene({ weather: 'storm', night: false, area: null }); window.auditRandom = Math.random; Math.random = () => 0.001")
  try {
    await wait("[...document.querySelectorAll('.toast-text')].some(el => el.textContent.trim() === t('audio.captions.thunder'))", 'storm caption')
    await delay(320)
    assert.equal(await js("[...document.querySelectorAll('.toast-text')].filter(el => el.textContent.trim() === t('audio.captions.thunder')).length"), 1)
    await shot('caption-thunder')
  } finally {
    await js("Math.random = window.auditRandom; state.settings.ambience = false; audio.setScene({ weather: 'clear', night: false, area: null })")
  }
  record('ambience captions', { thunder: true, oneCaptionAcrossRepeatedEvents: true })

  const gameErrors = await js("import('/src/game/feedback.js').then(m => m.sessionErrors())")
  assert.deepEqual(gameErrors, [], 'No errors recorded by the original application')
  assert.deepEqual(exceptions, [], 'No uncaught exceptions in the original page')
} finally {
  await writeFile(resolve(output, 'observations.json'), JSON.stringify({ observations, snapshots, exceptions }, null, 2) + '\n')
  if (cdp && ws?.readyState === WebSocket.OPEN) await Promise.race([cdp('Browser.close').catch(() => {}), delay(1000)])
  ws?.close()
  if (child.exitCode === null) child.kill()
}
