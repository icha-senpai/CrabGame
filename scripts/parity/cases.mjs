// Independently arrange each partition; state paths are fixture inputs, not a native save schema.
import { SKILLS } from '../../src/game/data/skills.js'

const cases = []
const at = '2026-06-23T12:00:00.000Z'
const add = (id, title, steps, options = {}) => cases.push({ id, title, at, ...options, steps })
const op = (name, params) => ({ op: name, ...params })
const command = (name, ...args) => op('command', { name, args })
const put = values => op('fixture', { values })
const give = items => op('give', { items })
const take = items => op('take', { items })
const tick = seconds => op('tick', { seconds })
const due = (actor = 'hero') => op('due', { actor, remaining: 0.05 })
const wait = wall => op('clock', { wall })
const reopen = ms => [op('close'), wait(ms), op('open')]
const observe = (id, select, expect) => op('observe', { id, select, ...(expect && { expect }) })
const mining = command('startSkill', 'mining', 'copper_ore')
const xp = skill => `state.skills.${skill}.xp`
const bag = id => `state.inventory.${id}`
const first = {
  ore: bag('copper_ore'), selected: 'state.activity.action', work: 'state.activity.progress', xp: xp('mining'),
  actions: 'state.stats.actions', summary: 'session.offline.seconds', away: 'session.offline.away',
}
const smallCombat = { attack: 40, strength: 40, defense: 40, hitpoints: 40 }

add('entry.fresh-slots', 'Missing slot, then creation and initial slot metadata', [
  op('open', { slot: 1 }),
  observe('missing', { ok: 'result', inGame: 'session.inGame', last: 'slots.last' }, { ok: false, inGame: false, last: null }),
  op('create', { slot: 1 }),
  observe('created', { inGame: 'session.inGame', welcome: 'session.welcome', last: 'slots.last', gold: 'slots.entries.1.gold' },
    { inGame: true, welcome: true, last: 1, gold: 50 }),
], { profile: false })
add('entry.profile', 'Original setup applies role, race, origin and independent guide options', [
  observe('created', { name: 'state.name', race: 'state.race', role: 'state.role', origin: 'state.origin', difficulty: 'state.difficulty', gold: 'state.gold', hp: 'state.hp', tools: 'state.tools', equipment: 'state.equipment', bag: 'state.inventory', guideDone: 'state.tutorial.done', last: 'slots.last', welcome: 'session.welcome' }, { race: 'dwarf', role: 'artisan', guideDone: true, last: 0, welcome: true }),
], { profile: { race: 'dwarf', role: 'artisan', difficulty: 'hard', gradual: true, tutorial: false } })

for (const ms of [4999, 5000, 5001, 59999, 60000, 60001]) {
  add(`clock.reopen-${ms}ms`, 'Partial mining survives reopen; resume and recap have different thresholds', [
    mining, tick(1.1), observe('partial', first, { work: 1.1, ore: null }),
    ...reopen(ms), observe('reopened', first, ms > 5000 ? { summary: ms >= 60000 ? ms / 1000 : null } : { ore: null, work: 1.1, summary: null }),
    ...reopen(0), observe('immediate-second-reopen', first, { summary: null }),
  ])
}
add('clock.summary-disabled', 'Summary preference suppresses presentation, not progress', [
  mining, put({ 'settings.offlineSummary': false }), ...reopen(60000),
  observe('returned', first, { summary: null }),
])
add('clock.return-achievement-is-deferred', 'A return-time achievement is credited before showing the recap, without a live duplicate event', [
  put({ 'stats.actions': 99 }), mining, ...reopen(60000),
  observe('returned', { ...first, achievement: 'state.achievements.actions_100', reward: 'session.offline.gold', moments: 'recap.moments', events: 'events' }, { reward: 50, events: [] }),
  ...reopen(0), observe('immediate-return', { achievement: 'state.achievements.actions_100', gold: 'state.gold', recap: 'session.offline', events: 'events' }, { recap: null, events: [] }),
], { events: ['achievement', 'gain'] })
add('clock.live-sleep-resume', 'A delayed live timer uses elapsed monotonic time for catch-up', [
  mining, op('heartbeat', { wall: 300, monotonic: 100 }),
  observe('normal-tick', first, { work: 0.1, ore: null }),
  op('heartbeat', { wall: 120000, monotonic: 60000 }),
  observe('woke-tab', first, { away: 60, summary: 60 }),
])
add('clock.sleepless', 'Sleepless credits zero while retaining the active action', [
  put({ 'ascension.trial': 'sleepless' }), mining, ...reopen(61000),
  observe('returned', { ...first, capped: 'session.offline.capped', cap: 'rules.capHours' }, { ore: null, summary: 0, capped: true, cap: 0, selected: 'copper_ore' }),
])
for (const seconds of [28799.999, 28800, 28800.001]) {
  add(`clock.default-cap-${String(seconds).replace('.', '-')}`, 'Default offline cap runs below, at and above the strict capped flag boundary', [
    op('settle', { seconds, sliced: true }),
    observe('cap', { credited: 'summary.seconds', capped: 'summary.capped', cap: 'summary.cap', simulated: 'state.stats.playTime' },
      { credited: Math.min(28800, seconds), capped: seconds > 28800, cap: 28800 }),
  ])
}
add('clock.routines-return-vs-live', 'Offline return checks do not run the live secondary automation pass', [
  command('addRule', { when: { type: 'idle' }, then: { type: 'skill', skill: 'mining', action: 'copper_ore' } }),
  ...reopen(60000), observe('return', { activity: 'state.activity', recap: 'session.offline', log: 'state.routines.log' }, { activity: null, recap: null, log: [] }),
  op('heartbeat', { timer: 2000 }), observe('live', { action: 'state.activity.action', entries: 'state.routines.log.length' }, { action: 'copper_ore', entries: 1 }),
])
for (const mode of ['live', 'closed']) {
  add(`clock.monday-${mode}`, 'Rollover replaces daily/weekly keys and retires the old weekly attempt', [
    op('levels', { levels: smallCombat }), command('startCombat', 'weekly', 'weekly'),
    put({ 'weekly.claimed': [0] }),
    observe('before', { week: 'state.weekly.week', day: 'state.daily.day', active: 'state.activity.kind', claimed: 'state.weekly.claimed' }, { active: 'weekly', claimed: [0] }),
    ...(mode === 'closed' ? reopen(61000) : [op('heartbeat', { wall: 61000, monotonic: 100 })]),
    observe('after', { week: 'state.weekly.week', day: 'state.daily.day', active: 'state.activity.kind', claimed: 'state.weekly.claimed', recap: 'session.offline.stopReason.key', events: 'events' },
      { active: null, claimed: [], day: '2026-06-29' }),
  ], { at: '2026-06-28T23:59:30.000Z', events: ['activity', 'toast'] })
}
add('clock.monday-sleep', 'A sleeping window retains the expired weekly fight in its recap', [
  op('levels', { levels: smallCombat }), command('startCombat', 'weekly', 'weekly'),
  op('heartbeat', { wall: 61000, monotonic: 61000 }),
  observe('returned', {
    mode: 'session.offline.activity.kind', stop: 'session.offline.stopReason.key',
    away: 'session.offline.away', kills: 'state.stats.kills', events: 'events',
  }, { mode: 'weekly', stop: 'weekly.newWeek', away: 61, kills: 0 }),
], { at: '2026-06-28T23:59:30.000Z', events: ['toast'] })

add('save.failed-write', 'Refused save reports a failure and leaves the last written state intact', [
  give({ copper_ore: 1 }), op('save'), give({ copper_ore: 6 }), op('storageWritable', { writable: false }), op('save'),
  observe('write-refused', { ok: 'result', ore: bag('copper_ore'), last: 'slots.last', events: 'events' }, { ok: false, ore: 7, last: 0 }),
  op('close', { save: false }), op('storageWritable', { writable: true }), op('open'),
  observe('old-save', { ore: bag('copper_ore') }, { ore: 1 }),
], { events: ['saveFailed'] })
add('save.recovery-swap', 'Restoring the before backup displaces the current state into before', [
  give({ copper_ore: 1 }), op('save'), op('keepBefore'),
  give({ copper_ore: 6 }), op('restore', { tier: 'missing' }),
  observe('missing-backup', { ore: bag('copper_ore'), ok: 'result' }, { ore: 7, ok: false }),
  op('restore', { tier: 'before' }),
  observe('restored', { ore: bag('copper_ore'), ok: 'result' }, { ore: 1, ok: true }),
  op('restore', { tier: 'before' }),
  observe('undo', { ore: bag('copper_ore'), ok: 'result' }, { ore: 7, ok: true }),
])
add('save.backup-rotation', 'Distinct snapshots rotate outward; they are not three copies of the latest save', [
  op('create', { activate: false }),
  put({ gold: 101 }), op('backup'),
  wait(3600000), put({ gold: 102 }), op('backup'),
  wait(86400000), put({ gold: 103 }), op('backup'),
  observe('backups', { recent: 'backups.tiers.recent.gold', hour: 'backups.tiers.hour.gold', day: 'backups.tiers.day.gold' }, { recent: 103, hour: 102, day: 101 }),
], { profile: false })

const bronze = command('startSkill', 'smithing', 'bronze_bar')
const worker = (spec, action) => ({
  uid: 'fixture-worker', name: 'Fixture Worker', spec, rarity: 'common', traits: [], xp: 0, made: 0,
  status: 'working', task: { action, progress: 0 },
})
const resources = {
  copper: bag('copper_ore'), tin: bag('tin_ore'), bars: bag('bronze_bar'), hero: 'state.activity.action',
  workerStatus: 'state.tavern.workers.0.status', workerActions: 'state.stats.workerActions',
  heroActions: 'state.stats.actions', xp: xp('smithing'), gold: 'state.gold', events: 'events',
}
for (const n of [0, 1, 2]) {
  add(`economy.contention-${n}`, 'Worker and foreground hero recheck the same bag in update order', [
    give({ copper_ore: 2, tin_ore: 2 }), bronze,
    put({ 'settings.autoChain': false, 'tavern.workers': [worker('smith', 'bronze_bar')] }), due(), due('fixture-worker'),
    take({ copper_ore: 2 - n }), tick(0.1),
    observe('completed', resources, { bars: n || null, hero: n === 2 ? 'bronze_bar' : null, heroActions: n === 2 ? 1 : 0 }),
  ], { events: ['gain', 'activity', 'toast'] })
}
add('economy.producer-before-consumer', 'Worker can produce the last input before hero checks the recipe', [
  give({ copper_ore: 1, tin_ore: 1 }), bronze, take({ copper_ore: 1 }),
  put({ 'settings.autoChain': false, 'tavern.workers': [worker('miner', 'copper_ore')] }), due(), due('fixture-worker'),
  tick(0.1), observe('completed', resources, { copper: null, bars: 1, hero: 'bronze_bar', heroActions: 1 }),
], { events: ['gain', 'activity', 'toast'] })
add('economy.command-denied-vs-toggle', 'A new gated selection does not stop an existing action; an identical valid selection does', [
  mining, command('startSkill', 'mining', 'iron_ore'),
  observe('denied', { selected: 'state.activity.action', events: 'events' }, { selected: 'copper_ore' }),
  mining, observe('toggle', { selected: 'state.activity.action', events: 'events' }, { selected: null }),
], { events: ['activity', 'toast'] })
add('economy.queue-skips-newly-unavailable', 'The queue starts the next eligible task rather than promising later resources', [
  put({ 'settings.autoChain': false }), give({ copper_ore: 1, tin_ore: 1 }),
  command('enqueue', 'smithing', 'bronze_bar', 1), command('enqueue', 'smithing', 'bronze_bar', 1), command('enqueue', 'mining', 'copper_ore', 1),
  due(), tick(0.1),
  observe('handoff', { bars: bag('bronze_bar'), activity: 'state.activity.action', queue: 'state.queue', events: 'events' }, { bars: 1, activity: 'copper_ore', queue: [] }),
  due(), tick(0.1),
  observe('empty', { ore: bag('copper_ore'), activity: 'state.activity.action', events: 'events' }, { ore: 1, activity: null }),
], { events: ['activity', 'toast', 'gain', 'notify'] })
add('economy.locked-vs-last-selected-food', 'Lock blocks sale; selling the last selected food clears the selector', [
  give({ shrimp: 1 }), put({ 'inventory.shrimp': 1, food: 'shrimp', 'locked.shrimp': true }),
  command('sell', 'shrimp', 1),
  observe('locked', { gold: 'state.gold', stock: bag('shrimp'), selected: 'state.food', paid: 'result' }, { stock: 1, selected: 'shrimp', paid: 0 }),
  put({ 'locked.shrimp': false }), command('sell', 'shrimp', 1),
  observe('sold', { gold: 'state.gold', stock: bag('shrimp'), selected: 'state.food', paid: 'result' }, { stock: null, selected: null }),
])
add('economy.stacked-smithing', 'Smithing combines timed and lifetime effects without counting retired or zero completion records', [
  give({ copper_ore: 1, tin_ore: 1 }), op('levels', { levels: { agility: 10 } }),
  put({
    'rooms.library': 3, 'rooms.workshop': 2,
    'blessings.diligence': 60, 'blessings.wisdom': 60, 'buffs.elixir': 30,
    'hero.talents': { diligent: 2, scholar: 2, thrifty: 2 },
    'prestige.smithing': 1, 'prestige.mining': 2, 'ascension.prestigeBest': { smithing: 3 },
    'ascension.count': 25, 'ascension.races': { human: 4, dwarf: 2, elf: 0, retired_race: 1 },
    'ascension.trials': { sleepless: 1, pacifist: 0, retired_trial: 2 },
    'ascension.upgrades': { quickened: 2, echoes: 2, artisan_lore: 1 },
    'ascension.pacts': { sloth: 1, dullness: 1 },
    'ascension.ascendancy': 'artificer', 'ascension.ascNodes': 6,
    'mastery.smithing': { bronze_bar: 15684 },
    'technique.momentum': { skill: 'smithing', n: 6, at: Date.parse(at) },
  }),
  command('raceLegacy'), observe('race-legacy', { xp: 'result' }, { xp: 0.02 }),
  command('ascPoints'), observe('trial-points', { points: 'result' }, { points: 2 }),
  command('speedFactor', 'smithing'), observe('speed', { factor: 'result' }),
  command('xpMult', 'smithing'), observe('xp', { factor: 'result' }),
  bronze, tick(1.45), observe('not-yet', { actions: 'state.stats.actions', bars: bag('bronze_bar') }, { actions: 0, bars: 10 }),
  tick(0.05), observe('completed', {
    actions: 'state.stats.actions', bars: bag('bronze_bar'), copper: bag('copper_ore'), tin: bag('tin_ore'),
    xp: xp('smithing'), mastery: 'state.mastery.smithing.bronze_bar', momentum: 'state.technique.momentum.n',
  }, { actions: 1, bars: 12, copper: 1, tin: 1, momentum: 7 }),
  wait(30000), command('speedFactor', 'smithing'), observe('still-warm', { factor: 'result' }),
  wait(1), command('speedFactor', 'smithing'), observe('cooled', { factor: 'result' }),
], { profile: { race: 'dwarf', role: 'artisan', difficulty: 'hard' }, draw: 0.105 })
for (const [name, draw] of [['burn', 0.001], ['success', 0.99]]) {
  add(`rng.cook-${name}`, 'Same recipe branches using controlled random inputs', [
    give({ raw_shrimp: 2 }), command('startSkill', 'cooking', 'shrimp'), due(), tick(0.1),
    observe('result', { cooked: bag('shrimp'), raw: bag('raw_shrimp'), burnt: bag('burnt_food'), xp: xp('cooking'), actions: 'state.stats.actions', events: 'events' },
      { cooked: name === 'burn' ? 25 : 26, raw: 1, burnt: name === 'burn' ? 1 : null, actions: 1 }),
  ], { draw, events: ['gain', 'petEgg'] })
}

const quest = { ready: 'rules.firstStepsReady', status: 'state.quests.first_steps.status', qp: 'rules.questPoints', gold: 'state.gold', xp: xp('mining'), copper: bag('copper_ore'), tin: bag('tin_ore'), rewardItem: bag('bronze_sword'), paid: 'result', events: 'events' }
add('progress.quest-readiness-and-retry', 'Quest loses readiness from missing stock and pays only once after save/reopen', [
  command('startQuest', 'first_steps'), give({ copper_ore: 10, tin_ore: 10 }),
  observe('ready', quest, { ready: true, status: 'active' }),
  take({ tin_ore: 1 }), command('completeQuest', 'first_steps'),
  observe('blocked', quest, { ready: false, paid: false, copper: 10, tin: 9 }),
  give({ tin_ore: 1 }), command('completeQuest', 'first_steps'),
  observe('paid', quest, { status: 'done', qp: 1, paid: true, copper: null, tin: null }),
  ...reopen(0), command('completeQuest', 'first_steps'),
  observe('retry', quest, { status: 'done', qp: 1, paid: false }),
], { events: ['quest'] })
add('progress.daily-boundary-and-retry', 'A paid daily task cannot be paid again; next day creates a new board', [
  command('ensureTasks'), put({ 'daily.tasks': [{ type: 'actions', base: 0, target: 1, claimed: false }] }),
  command('claimTask', 0),
  observe('not-ready', { paid: 'result', gold: 'state.gold' }, { paid: null }),
  put({ 'stats.actions': 1 }), command('claimTask', 0),
  observe('reward', { paid: 'result', gold: 'state.gold', count: 'state.daily.claimed', tokens: 'state.tavern.tokens', streak: 'state.daily.streak' }, { count: 1, tokens: 1, streak: 1 }),
  command('claimTask', 0),
  observe('retry', { paid: 'result', count: 'state.daily.claimed', tokens: 'state.tavern.tokens' }, { paid: null, count: 1, tokens: 1 }),
  wait(86400000), tick(0.1),
  observe('rotated', { day: 'state.daily.day', board: 'state.daily.tasks', count: 'state.daily.claimed' }, { day: '2026-06-24', count: 1 }),
])
add('progress.rebirth-resets-and-retains', 'Rebirth resets life state but preserves lifetime records', [
  op('levels', { levels: Object.fromEntries(['attack', 'strength', 'defense', 'hitpoints', 'mining', 'woodcutting'].map(sk => [sk, 99])) }),
  give({ copper_ore: 7 }), put({ 'bestiary.kills.goblin': 10, 'killsBy.goblin': 10, 'achievements.kills_10': 1, 'quests.first_steps': { status: 'done' } }), mining,
  command('ascend'), observe('new-life', {
    count: 'state.ascension.count', lifetimeKills: 'state.bestiary.kills.goblin', lifeKills: 'state.killsBy.goblin',
    stamp: 'state.achievements.kills_10', ore: bag('copper_ore'), quest: 'state.quests.first_steps.status', active: 'state.activity', paid: 'result', events: 'events',
  }, { count: 1, lifetimeKills: 10, stamp: 1, lifeKills: null, quest: null, active: null, ore: null }),
], { events: ['ascend', 'activity'] })
add('progress.rebirth-review', 'Pacts, timing and old records contribute to the projected payout and finished life', [
  op('levels', { levels: { ...Object.fromEntries(Object.keys(SKILLS).map(id => [id, 40])), fishing: 90 } }),
  put({
    'ascension.count': 5, 'ascension.lifeAt': { t: Date.parse(at) - 700000, play: 0 },
    'stats.playTime': 600, 'ascension.trial': 'fasting', 'killsBy.goblin_king': 4,
    'ascension.pacts': { poverty: 2 }, 'ascension.pactsNext': { closed_shop: 1 },
    'ascension.records': { fastest: 900, shards: 1 }, 'ascension.mementos': ['iron_bar'],
  }),
  give({ iron_bar: 1500 }),
  command('shardRate'), observe('with-pacts', { rate: 'result' }, { rate: 474 }),
  command('shardsForAscension'), observe('with-pacts-payout', { projected: 'result' }, { projected: 79 }),
  command('breakPacts'),
  command('shardsForAscension'), observe('after-breaking', { projected: 'result' }, { projected: 66 }),
  command('ascend', 'sleepless', 'dwarf'), observe('finished', {
    paid: 'result', retained: bag('iron_bar'), trial: 'state.ascension.trial', race: 'state.race',
    lives: 'state.ascension.lives', records: 'state.ascension.records',
  }, { paid: 66, retained: 1000, race: 'dwarf', trial: 'sleepless' }),
])
add('progress.rebirth-keeps-mementos-and-mythics', 'Each memento contributes independently; Mythics are kept from bag, gear and tool slots', [
  op('levels', { levels: Object.fromEntries(['attack', 'strength', 'defense', 'hitpoints', 'mining', 'woodcutting'].map(id => [id, 99])) }),
  put({ 'ascension.count': 50 }),
  give({ iron_bar: 1500, bronze_helm: 1, worldheart_pickaxe: 2, evergreen_axe: 1 }),
  command('setMemento', 0, 'iron_bar'), command('setMemento', 1, 'iron_bar'),
  command('setMemento', 2, 'worldheart_pickaxe'), command('setMemento', 3, 'bronze_helm'),
  command('equip', 'bronze_helm'), command('equip', 'worldheart_pickaxe'), command('equip', 'evergreen_axe'),
  command('mementoCarry'), observe('planned', { slots: 'state.ascension.mementos', carry: 'result' }, {
    carry: [{ item: 'iron_bar', n: 1000 }, { item: 'iron_bar', n: 1000 }, { item: 'worldheart_pickaxe', n: 1 }, { item: 'bronze_helm', n: 1 }],
  }),
  command('ascend'), observe('returned', {
    count: 'state.ascension.count', iron: bag('iron_bar'), helm: bag('bronze_helm'),
    pickaxe: bag('worldheart_pickaxe'), axe: bag('evergreen_axe'), pickaxeLocked: 'state.locked.worldheart_pickaxe',
    axeLocked: 'state.locked.evergreen_axe', activePickaxe: 'state.tools.pickaxe', activeAxe: 'state.tools.axe',
  }, { count: 51, iron: 2000, helm: 1, pickaxe: 3, axe: 1, pickaxeLocked: true, axeLocked: true, activePickaxe: 'bronze_pickaxe', activeAxe: 'bronze_axe' }),
])
add('town.guild-news', 'Recent league deals and daily former-leader rumours are logged once', [
  put({
    'guilds.leader': 'g0', 'guilds.member': 'g0',
    'guilds.fallen': {
      g5: { name: 'Retired One', fate: 'retire', at: Date.parse(at) - 86400000 },
      g3: { name: 'Defector Two', fate: 'defect', joined: 'g2', at: Date.parse(at) - 3600000 },
      g4: { name: 'Hired Three', fate: 'mercenary', hired: true, at: Date.parse(at) - 3000000 },
      g6: { name: 'Master Four', fate: 'stay', at: Date.parse(at) - 1000 },
    },
  }),
  command('ensureLeague'), command('leagueNews'), command('fallenRumours'),
  observe('first-live', { news: 'rules.guildNews', seen: 'state.guilds.league.seen' }),
  command('leagueNews'), command('fallenRumours'),
  observe('repeated', { count: 'rules.guildNews.length' }),
  ...reopen(0), command('ensureLeague'), command('leagueNews'), command('fallenRumours'),
  observe('reopened', { count: 'rules.guildNews.length' }),
  wait(7 * 86400000), command('ensureLeague'), command('leagueNews'), command('fallenRumours'),
  observe('next-week', { news: 'rules.guildNews' }),
])
add('world.realm-cleansing', 'Wall-time growth, the overrun warning and one cleansing bounty', [
  command('tickRealm'),
  observe('initial', { meadow: 'state.realm.regions.meadow.threat', forest: 'state.realm.regions.forest.threat' }, { meadow: 10, forest: 21.1 }),
  wait(10 * 3600000), command('threatOf', 'forest'),
  observe('projected', { threat: 'result', saved: 'state.realm.regions.forest.threat' }, { threat: 51.1, saved: 21.1 }),
  command('tickRealm'), put({ 'realm.regions.meadow.threat': 74.99 }),
  wait(60000), command('tickRealm'), command('tickRealm'),
  observe('overrun', { threat: 'state.realm.regions.meadow.threat', overrun: 'state.realm.regions.meadow.overrun', events: 'events' }, { overrun: true }),
  command('startCombat', 'area', 'chicken'),
  observe('hot-spawn', { hp: 'state.activity.mHp' }),
  op('hook', { name: 'finishEncounter' }),
  observe('hot-kill', { threat: 'state.realm.regions.meadow.threat', gold: 'state.stats.goldEarned', cleansed: 'state.realm.cleansed' }, { cleansed: 0 }),
  command('stop'), put({ 'realm.regions.meadow.threat': 15.1 }),
  command('startCombat', 'area', 'chicken'), op('hook', { name: 'finishEncounter' }),
  observe('cleansed', { threat: 'state.realm.regions.meadow.threat', gold: 'state.stats.goldEarned', cleansed: 'state.realm.cleansed', events: 'events' }, { cleansed: 1 }),
  command('stop'), command('startCombat', 'area', 'chicken'), op('hook', { name: 'finishEncounter' }),
  observe('next-kill', { threat: 'state.realm.regions.meadow.threat', gold: 'state.stats.goldEarned', cleansed: 'state.realm.cleansed', events: 'events' }, { cleansed: 1, events: [] }),
], { events: ['overrun', 'cleansed'], profile: { difficulty: 'hard' } })
add('combat.realm-elite', 'A threat-only elite spawn rolls against the boosted chance, then eases more than a normal hunt', [
  command('tickRealm'), put({ 'realm.regions.forest.threat': 75 }),
  op('draws', { values: [0.055, 0, 0.99], fallback: 0.99 }),
  command('startCombat', 'area', 'wolf'),
  observe('spawn', { elite: 'state.activity.elite', hp: 'state.activity.mHp' }),
  op('hook', { name: 'finishEncounter' }),
  observe('killed', { threat: 'state.realm.regions.forest.threat', gold: 'state.stats.goldEarned', elites: 'state.stats.elites', dust: bag('stardust') }, { threat: 73.5, elites: 1, dust: 3 }),
])
add('combat.realm-dungeon-and-boss', 'Dungeon creatures scale with their region; only outdoor fights ease threat and earn the regional bonus', [
  command('tickRealm'), put({ 'realm.regions.meadow.threat': 100, 'realm.regions.forest.threat': 100 }),
  command('startCombat', 'dungeon', 'goblin_warren'),
  observe('dungeon-spawn', { hp: 'state.activity.mHp' }),
  op('hook', { name: 'finishEncounter' }),
  observe('dungeon-kill', { threat: 'state.realm.regions.meadow.threat', gold: 'state.stats.goldEarned', room: 'state.activity.room' }, { threat: 100, room: 1 }),
  command('startCombat', 'boss', 'goblin_king'),
  observe('boss-spawn', { hp: 'state.activity.mHp' }, { hp: 160 }),
])
add('world.festival-claim-and-close', 'Festival claim is one-shot and guarded by the matching active window', [
  command('festivalState'), put({ 'festival.points': 50 }), command('claimTrack', 0),
  observe('paid', { paid: 'result', tokens: 'state.festival.tokens', points: 'state.festival.points', claim: 'state.festival.claimed.0' }, { tokens: 50, points: 50, claim: true }),
  command('claimTrack', 0),
  observe('retry', { paid: 'result', tokens: 'state.festival.tokens' }, { paid: null, tokens: 50 }),
  put({ 'festival.points': 120 }),
  wait(25 * 86400000), tick(0.1), command('claimTrack', 0),
  command('claimTrack', 1),
  observe('closed', { paid: 'result', tokens: 'state.festival.tokens', unclaimed: 'state.festival.claimed.1' }, { paid: null, tokens: 50, unclaimed: null }),
], { features: { festivals: true } })

add('combat.weekly-claim-and-retry', 'Weekly attempt damage, milestone claim and cumulative state on restart', [
  op('levels', { levels: smallCombat }), command('startCombat', 'weekly', 'weekly'),
  command('claimMilestone', 0), observe('not-reached', { reward: 'result', claimed: 'state.weekly.claimed' }, { reward: null, claimed: [] }),
  put({ 'weekly.dealt': 1200, 'weekly.hp': 1000, 'activity.mHp': 1000 }),
  command('claimMilestone', 0),
  observe('claimed', { reward: 'result', claimed: 'state.weekly.claimed', dust: bag('stardust'), hp: 'state.weekly.hp' }, { claimed: [0], dust: 20, hp: 1000 }),
  command('stop'), command('startCombat', 'weekly', 'weekly'), command('claimMilestone', 0),
  observe('retry', { reward: 'result', claimed: 'state.weekly.claimed', dust: bag('stardust'), hp: 'state.activity.mHp', attempts: 'state.weekly.attempts' }, { reward: null, claimed: [0], dust: 20, hp: 1000, attempts: 2 }),
])
add('combat.reload-charged-move', 'Partial boss charge and attack timers survive reloading a save', [
  command('startCombat', 'boss', 'goblin_king'),
  put({ 'activity.mech': { timers: { slam: 16 }, charge: { id: 'slam', left: 1.25, total: 3, dealt: 2, reacted: true } }, 'activity.mTimer': 0.4, 'activity.pTimer': 0.2 }),
  ...reopen(1000),
  observe('loaded', { charge: 'state.activity.mech.charge', enemyTimer: 'state.activity.mTimer', swing: 'state.activity.pTimer', target: 'state.activity.target', recap: 'session.offline' },
    { enemyTimer: 0.4, swing: 0.2, target: 'goblin_king', recap: null }),
])
for (const status of [false, true]) {
  add(`combat.mend-${status ? 'due-bleed' : 'no-bleed'}`, 'Due status damage can break Mend before a scheduled turn', [
    command('startCombat', 'boss', 'troll_lord'),
    put({ 'activity.mHp': 125, 'activity.mech': { timers: { mend: 30 }, charge: { id: 'mend', left: 0.05, total: 4, dealt: 0, reacted: true } } }),
    ...(status ? [put({ 'activity.fx.monster.bleed': { t: 3, n: 1, power: 150, tick: 0.99 } })] : []),
    op('hook', { name: 'combatStep', args: [0.1] }),
    observe('resolved', { hp: 'state.activity.mHp', reason: 'state.activity.notes.0.kind', charge: 'state.activity.mech.charge', events: 'events' }, { charge: null, reason: status ? 'mechBroken' : 'mechHealed' }),
  ], { events: ['hit'] })
}
for (const mode of ['direct', 'bleed']) {
  add(`combat.roamer-lethal-${mode}`, 'Direct and status damage cross the final roaming beast tier differently', [
    op('levels', { levels: smallCombat }), command('ensureBeast'),
    put({ 'lodge.beast.tracks': { 0: 1000, 1: 1000, 2: 1000, 3: 1000 }, 'lodge.beast.hp': 1, 'lodge.beast.tiers': 2 }),
    command('startBeast'),
    ...(mode === 'direct'
      ? [op('draws', { values: [], fallback: 0.001 }), op('hook', { name: 'heroHit' })]
      : [put({ 'activity.fx.monster.bleed': { t: 3, power: 12, n: 1, tick: 0.99 } }), op('hook', { name: 'combatStep', args: [0.1] })]),
    observe('settled', { points: 'state.slayer.points', xp: xp('slayer'), tier: 'state.lodge.beast.tiers', slain: 'state.lodge.beast.slain', chests: bag('gem_chest'), shards: bag('starlight_shard'), active: 'state.activity', events: 'events' },
      { points: mode === 'direct' ? 600 : 400, slain: true, active: null }),
  ], { events: ['beastSlain', 'kill', 'activity'] })
}

add('town.pet-ready-and-duplicate', 'An egg must reach readiness and hatching it once never hatches again', [
  put({ 'companions.eggs': [{ pet: 'beaver', at: Date.parse(at) - 1799999 }] }),
  command('hatchEgg', 0), observe('early', { count: 'state.companions.eggs.length', pet: 'state.pets.beaver' }, { count: 1, pet: null }),
  wait(1), command('hatchEgg', 0),
  observe('ready', { count: 'state.companions.eggs.length', pet: 'state.pets.beaver', events: 'events' }, { count: 0 }),
  command('hatchEgg', 0), observe('repeat', { count: 'state.companions.eggs.length', result: 'result', events: 'events' }, { count: 0, result: null, events: [] }),
], { events: ['pet'] })

export { cases }
