// Adapter for the pinned browser implementation. Runs only inside an isolated worker.
import assert from 'node:assert/strict'
import { performance } from 'node:perf_hooks'
import { parentPort, workerData } from 'node:worker_threads'
import { IDBFactory } from 'fake-indexeddb'

const RealDate = Date
let wallMs = RealDate.parse(workerData.at)
let monoMs = 0
assert.ok(Number.isFinite(wallMs))
globalThis.Date = class extends RealDate {
  constructor(...args) { super(...(args.length ? args : [wallMs])) }
  static now() { return wallMs }
}
// The engine's async slice deadline is a CPU budget; don't substitute wall time for it.
Object.defineProperty(globalThis, 'performance', { configurable: true, value: { now: () => performance.now() } })
const storage = new Map()
let failWrites = false
globalThis.localStorage = {
  getItem: key => storage.get(key) ?? null,
  setItem(key, value) {
    if (failWrites) throw Error('Fixture storage refused the write')
    storage.set(key, String(value))
  },
  removeItem: key => storage.delete(key),
}
globalThis.indexedDB = new IDBFactory()
globalThis.BroadcastChannel = undefined

const engine = await import('../../src/game/engine.js')
const { G, state, SKILLS } = engine
const { FEATURES } = await import('../../src/game/features.js')
const { XP_TABLE } = await import('../../src/game/data/skills.js')
const { QUESTS } = await import('../../src/game/data/progression.js')
const { readBackup, listBackups } = await import('../../src/game/backup.js')
const { setLocale } = await import('../../src/i18n/index.js')
const { session, startNewGame, continueGame, exitToTitle } = await import('../../src/game/loop.js')
await setLocale('en')
// Install only the event targets the session loop needs, after Vue selects its Node runtime.
globalThis.window = new EventTarget()
globalThis.document = Object.assign(new EventTarget(), { hidden: false })
assert.equal(new Date().getTimezoneOffset(), 0, 'Reference fixtures require UTC')
Object.assign(FEATURES, { weatherEffects: false, festivals: false }, workerData.features)

// Only the session's timers are intercepted; real async yields and fake IndexedDB still work.
// When the loop reads performance.now(), use the controlled monotonic clock. During its async
// settlement use real CPU time so the engine still yields when it normally would.
const intervals = new Map()
let intervalId = 0
const clearTimeoutReal = globalThis.clearTimeout
// simStep also reads performance before the first progress update. Use a real clock specifically
// for the engine's CPU slices, preserving the original method's elapsed-time inputs.
let settling = false
globalThis.performance.now = () => settling ? performance.now() : monoMs
const simulateAsync = G.simulateAsync
G.simulateAsync = async function (...args) {
  settling = true
  try { return await simulateAsync.apply(this, args) } finally { settling = false }
}
globalThis.setInterval = (fn, ms) => {
  const id = ++intervalId
  intervals.set(id, { fn, ms })
  return id
}
globalThis.clearInterval = handle => {
  if (typeof handle === 'number') intervals.delete(handle)
  else clearTimeoutReal(handle)
}

const watchedEvents = new Set(workerData.events || [])
let events = []
function event(id, payload) {
  // Record message/actor/reward identity, not localized names or full authored objects.
  const data = payload == null ? null : Object.fromEntries(
    ['id', 'key', 'params', 'kind', 'msg', 'skill', 'item', 'n', 'who', 'dmg', 'gold', 'loot', 'floor', 'trophy', 'fx']
      .filter(k => Object.hasOwn(payload, k)).map(k => [k, payload[k]]),
  )
  if (payload?.monster) data.monster = payload.monster.id
  if (payload?.boss) data.boss = payload.boss.id
  return { id, data: json(data) }
}
for (const id of watchedEvents) G.on(id, payload => events.push(event(id, payload)))

function json(value) {
  return value === undefined ? null : JSON.parse(JSON.stringify(value))
}

// Timestamps and random outcomes are explicit fixture inputs; the browser's save bytes are opaque.
let seed = workerData.seed ?? 71
function seeded() {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
  return seed / 0x100000000
}
function create({ slot = 0, profile = {}, activate = true }) {
  // Character generation needs distinct draws (for unique NPC names), even when a scenario
  // forces a fixed outcome for every subsequent gameplay draw.
  const random = Math.random
  Math.random = seeded
  try {
    const character = { name: 'Parity Fixture', role: 'warrior', race: 'human', origin: 'wanderer', difficulty: 'normal', ...profile }
    if (activate) startNewGame(slot, character)
    else G.newGame(slot, character)
  } finally { Math.random = random }
}
Math.random = () => workerData.draw ?? 0.99
if (workerData.profile !== false) create({ profile: workerData.profile })

let lastResult = null
let summary = null
// Explicit state operations are fixture setup, not player commands. Reject unsafe path segments
// and typos in ancestors instead of silently creating a disconnected state record.
function pathParts(path) {
  const parts = path.split('.')
  assert.ok(parts.every(p => /^[a-zA-Z0-9_:-]+$/.test(p) && !['__proto__', 'prototype', 'constructor'].includes(p)), `Invalid path: ${path}`)
  return parts
}
function get(obj, path) {
  for (const part of pathParts(path)) {
    if (!obj || !Object.hasOwn(obj, part)) return null
    obj = obj[part]
  }
  return obj
}
function set(path, value) {
  const parts = pathParts(path)
  const key = parts.pop()
  const target = parts.length ? get(state, parts.join('.')) : state
  assert.ok(target && typeof target === 'object', `Fixture path has no parent: ${path}`)
  if (!parts.length) assert.ok(Object.hasOwn(target, key), `Unknown root field: ${path}`)
  target[key] = structuredClone(value)
}

const commands = new Set([
  'startSkill', 'startCombat', 'stop', 'assign', 'sell', 'eat', 'equip', 'toggleLock', 'enqueue',
  'startQuest', 'completeQuest', 'claimTask', 'claimMilestone', 'addRule', 'ascend', 'usePower',
  'setSocket', 'startBeast', 'startBounty', 'claimTrack', 'hatchEgg', 'setCompanion', 'feedPet',
  'checkJournal', 'checkAchievements', 'ensureWeekly', 'ensureTasks', 'ensureBeast', 'festivalState',
  'shardRate', 'shardsForAscension', 'breakPacts',
  'raceLegacy', 'ascPoints', 'speedFactor', 'xpMult',
  'setMemento', 'mementoCarry',
  'ensureLeague', 'leagueNews', 'fallenRumours',
  'tickRealm', 'threatOf', 'getMonster',
])
const actions = {
  create,
  fixture: ({ values }) => { for (const [path, value] of Object.entries(values)) set(path, value) },
  levels: ({ levels }) => {
    for (const [skill, level] of Object.entries(levels)) {
      assert.ok(SKILLS[skill] && XP_TABLE[level] !== undefined, `Invalid level fixture ${skill}:${level}`)
      state.skills[skill].xp = XP_TABLE[level]
    }
  },
  give: ({ items }) => { for (const [id, qty] of Object.entries(items)) G.addItem(id, qty) },
  take: ({ items }) => { for (const [id, qty] of Object.entries(items)) G.removeItem(id, qty) },
  due: async ({ actor, remaining }) => {
    if (actor === 'hero') {
      const act = state.activity
      assert.equal(act?.type, 'skill')
      act.progress = G.actionTime(act.skill, G.getAction(act.skill, act.action)) - remaining
    } else {
      const { SPECIALTIES } = await import('../../src/game/data/tavern.js')
      const w = state.tavern.workers.find(w => w.uid === actor)
      assert.ok(w?.task, `Missing worker assignment ${actor}`)
      w.task.progress = G.getAction(SPECIALTIES[w.spec].skill, w.task.action).time / G.workerEff(w) - remaining
    }
  },
  command: ({ name, args = [] }) => {
    assert.ok(commands.has(name) && typeof G[name] === 'function', `Unknown command ${name}`)
    return G[name](...args)
  },
  clock: ({ wall = 0, monotonic = 0 }) => { wallMs += wall; monoMs += monotonic },
  tick: ({ seconds }) => G.update(seconds),
  heartbeat: async ({ timer = 100, wall = timer, monotonic = timer }) => {
    wallMs += wall; monoMs += monotonic
    const matches = [...intervals.values()].filter(i => i.ms === timer)
    assert.equal(matches.length, 1, `Expected one live ${timer}ms timer`)
    // The real main timer schedules catch-up asynchronously without returning the promise.
    matches[0].fn()
    while (settling || session.catching !== null) await new Promise(r => setTimeout(r, 0))
    await Promise.resolve()
  },
  settle: ({ seconds, sliced = false }) => sliced
    ? G.simulateAsync(seconds).then(result => { summary = result })
    : (summary = G.simulate(seconds), undefined),
  close: ({ save = true }) => exitToTitle(save),
  open: ({ slot = 0 }) => continueGame(slot),
  save: () => G.save(),
  storageWritable: ({ writable }) => { failWrites = !writable },
  backup: () => G.backupNow(),
  keepBefore: ({ slot = 0 }) => G.keepBefore(slot),
  restore: async ({ slot = 0, tier }) => {
    // Same read/guard/save/before-copy/load sequence as the active save-settings restore handler.
    const snapshot = await readBackup(slot, tier)
    if (!snapshot) return false
    G.save()
    await G.keepBefore(slot)
    G.loadSave(snapshot)
    return true
  },
  // Only explicit hooks needed to exercise a fixed combat state; not a public command or save input.
  hook: ({ name, args = [] }) => {
    if (name === 'heroHit') {
      const m = G.getMonster(state.activity)
      const outcome = G.heroHit(state.activity, m, G.playerStats(m), G.monsterRolls(m))
      if (outcome === 'kill') G.killMonster(m)
      return outcome
    }
    if (name === 'combatStep') return G.updateCombat(...args)
    if (name === 'finishEncounter') return G.killMonster(G.getMonster(state.activity))
    throw Error(`Unknown internal hook ${name}`)
  },
  draws: ({ values, fallback }) => {
    let i = 0
    Math.random = () => {
      if (i < values.length) return values[i++]
      assert.ok(fallback !== undefined, `Draw sequence exhausted after ${i} draws`)
      return fallback
    }
  },
}
async function snapshot(select) {
  const roots = {
    state, session, summary, result: lastResult, events,
    clock: { wallMs, monoMs },
  }
  if (Object.values(select).some(path => path.startsWith('recap.'))) {
    roots.recap = { moments: session.offline?.moments.map(({ evt, data }) => event(evt, data)) ?? null }
  }
  if (Object.values(select).some(path => path.startsWith('slots.'))) {
    roots.slots = { last: G.lastSlot(), entries: G.listSlots().map(s => s && { name: s.name, gold: s.gold, lastTick: s.lastTick, activity: s.activity }) }
  }
  if (Object.values(select).some(path => path.startsWith('backups.'))) {
    const copies = await listBackups(0)
    roots.backups = { tiers: Object.fromEntries(copies.map(b => [b.tier, { at: b.at, gold: b.info?.gold, name: b.info?.name }])) }
  }
  if (Object.values(select).some(path => path.startsWith('rules.'))) {
    const q = QUESTS.find(q => q.id === 'first_steps')
    roots.rules = { firstStepsReady: G.questReady(q), questPoints: G.questPoints(), capHours: G.offlineCapHours() }
    if (Object.values(select).some(path => path.startsWith('rules.guildNews'))) {
      roots.rules.guildNews = state.log
        .filter(e => e.key === 'log.leagueBurst' || e.key.startsWith('log.rumour.'))
        .map(({ t: at, key, params }) => ({ at, key, params }))
    }
  }
  return Object.fromEntries(Object.entries(select).map(([alias, path]) => [alias, json(get(roots, path))]))
}

const checkpoints = {}
events = []
try {
  for (const [index, step] of workerData.steps.entries()) {
    try {
      if (step.op === 'observe') {
        const value = await snapshot(step.select)
        for (const [key, expected] of Object.entries(step.expect || {})) assert.deepEqual(value[key], expected, key)
        assert.ok(!Object.hasOwn(checkpoints, step.id), `Duplicate checkpoint ${step.id}`)
        checkpoints[step.id] = value
        events = []
      } else {
        assert.ok(Object.hasOwn(actions, step.op), `Unknown operation ${step.op}`)
        lastResult = await actions[step.op](step)
      }
    } catch (error) {
      throw Error(`Step ${index + 1} (${step.id || step.name || step.op}): ${error.message}`, { cause: error })
    }
  }
  parentPort.postMessage({ checkpoints })
} finally {
  exitToTitle(false)
}
