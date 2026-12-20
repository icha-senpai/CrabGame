import { AREAS, monsterLevel } from './combat.js'
import { outputsOf } from './actions.js'
import { ITEMS } from './items.js'
import { XP_TABLE } from './skills.js'
import { rollName } from './journal.js'

/*
  Guilds: a dozen of them are founded with every new game, each with its own name, crest, motto,
  leader, members, standing (tier 1–5) and focus (one role, a few roles, or open to all).
  Joining takes the guild's requirements, a fee and an entry trial (a task and a puzzle); members take
  contracts for marks and reputation, climb its ranks, earn its perk and spend marks in its shop.
  Names are stored as ids and read from `guilds.*` in the locales.
*/

export const ROLE_IDS = ['warrior', 'ranger', 'mage', 'artisan', 'rogue', 'paladin']
// Tiers of the twenty guilds, weakest first; a tier 1 guild only asks for its fee
export const TIER_SPREAD = [1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5]
export const GUILD_COUNT = TIER_SPREAD.length
// Saves founded with fewer guilds get the rest at these tiers
const EXTRA_TIERS = [1, 2, 2, 3, 3, 4, 4, 5]
export const MAX_TIER = 5

// The skills a guild of each role cares about
export const ROLE_SKILLS = {
  warrior: ['attack', 'strength'],
  ranger: ['ranged', 'fletching'],
  mage: ['magic', 'runecrafting'],
  artisan: ['smithing', 'crafting'],
  rogue: ['thieving', 'agility'],
  paladin: ['defense', 'prayer'],
}
export const ROLE_ICONS = { warrior: 'crossed-swords', ranger: 'bow-arrow', mage: 'wizard-staff', artisan: 'anvil-impact', rogue: 'robber', paladin: 'holy-symbol' }

// Words for the name: "<group> of <emblem>"; each focus prefers some of them
export const GROUPS = ['order', 'brotherhood', 'circle', 'company', 'lodge', 'pact', 'guild', 'house', 'hand', 'watch', 'conclave', 'legion', 'league', 'temple']
export const GROUPS_BY = {
  warrior: ['legion', 'company', 'order', 'watch'],
  ranger: ['lodge', 'watch', 'company', 'circle'],
  mage: ['circle', 'conclave', 'order'],
  artisan: ['guild', 'house', 'league'],
  rogue: ['hand', 'brotherhood', 'pact'],
  paladin: ['order', 'temple', 'watch'],
  multi: ['company', 'brotherhood', 'league', 'pact', 'house'],
  open: ['league', 'house', 'company', 'guild'],
}
export const EMBLEMS = {
  silver_wolf: 'wolf-head', ashen_crown: 'crown', hidden_blade: 'hooded-assassin', golden_anvil: 'anvil-impact',
  fallen_star: 'falling-star', iron_oak: 'oak', black_raven: 'raven', crimson_sun: 'sun', seven_flames: 'flame',
  endless_eclipse: 'eclipse', open_eye: 'all-seeing-eye', grey_storm: 'tornado', twin_serpents: 'snake', white_owl: 'owl',
  red_fox: 'fox-head', great_bear: 'bear-head', pale_spectre: 'spectre', last_dragon: 'dragon-head', open_book: 'open-book',
  shining_sword: 'shining-sword', dawn_sigil: 'holy-symbol', deep_crystal: 'crystal-cluster', golden_coin: 'two-coins', laurel: 'laurel-crown',
}
export const EMBLEMS_BY = {
  warrior: ['silver_wolf', 'great_bear', 'shining_sword', 'crimson_sun', 'last_dragon'],
  ranger: ['red_fox', 'white_owl', 'iron_oak', 'grey_storm', 'black_raven'],
  mage: ['open_eye', 'endless_eclipse', 'fallen_star', 'open_book', 'deep_crystal', 'seven_flames'],
  artisan: ['golden_anvil', 'deep_crystal', 'iron_oak', 'seven_flames', 'golden_coin'],
  rogue: ['hidden_blade', 'black_raven', 'pale_spectre', 'twin_serpents', 'golden_coin'],
  paladin: ['dawn_sigil', 'shining_sword', 'crimson_sun', 'laurel', 'white_owl'],
}
export const MOTTOS = ['steel', 'together', 'patience', 'shadows', 'stars', 'forge', 'oath', 'hunt', 'coin', 'dawn', 'roots', 'storm', 'silence', 'glory', 'craft', 'road']
export const COLORS = ['#c0392b', '#2e8b57', '#2f6fdf', '#c9a04a', '#9d3fbf', '#3fb6c6', '#d35400', '#7a8a9a', '#e84393', '#16a085', '#8e44ad', '#b8862e', '#5b7fd6', '#a0522d', '#4caf50', '#d4a017', '#6a5acd', '#c2185b', '#00897b', '#795548']
export const PUZZLES = ['riddle', 'sequence', 'lock']

// Ranks inside a guild, by reputation
export const RANKS = [
  { id: 'initiate', rep: 0 },
  { id: 'member', rep: 120 },
  { id: 'adept', rep: 350 },
  { id: 'veteran', rep: 800 },
  { id: 'officer', rep: 1600 },
  { id: 'master', rep: 3000 },
]
export const rankIndex = rep => { let i = 0; RANKS.forEach((r, j) => { if (rep >= r.rep) i = j }); return i }

/* ---------------- requirements ---------------- */
const HERO_REQ = [0, 1, 12, 30, 55, 75]
const SKILL_REQ = [0, 1, 20, 40, 60, 80]
const TOTAL_REQ = [0, 0, 200, 450, 800, 1150]
export const FEES = [0, 100, 2500, 20000, 120000, 500000]

export function guildRequirements(g) {
  const out = [{ kind: 'hero', n: HERO_REQ[g.tier] }]
  if (g.focus === 'open') out.push({ kind: 'total', n: TOTAL_REQ[g.tier] })
  else if (g.focus === 'multi') g.roles.forEach(r => out.push({ kind: 'skill', skill: ROLE_SKILLS[r][0], n: Math.round(SKILL_REQ[g.tier] * 0.8) }))
  else ROLE_SKILLS[g.focus].forEach(skill => out.push({ kind: 'skill', skill, n: SKILL_REQ[g.tier] }))
  return out.filter(r => r.n > 1)
}
// Whose heroes a guild takes: open guilds take everyone
export const acceptsRole = (g, role) => g.focus === 'open' || g.roles.includes(role)

/* ---------------- perks ---------------- */
// The perk at the top rank of a tier 3 guild; lower ranks and tiers get a share of it
const ROLE_PERKS = {
  warrior: { meleeDmg: 0.1, meleeAcc: 0.06 },
  ranger: { rangedDmg: 0.1, rangedAcc: 0.06 },
  mage: { magicDmg: 0.12, runeSave: 0.1 },
  artisan: { 'speed.artisan': 0.08, preserve: 0.05 },
  rogue: { gold: 0.1, thieving: 0.08, loot: 0.04 },
  paladin: { defense: 0.1, heal: 0.15 },
}
const OPEN_PERK = { xp: 0.05, gold: 0.06 }
const TIER_PERK = [0, 0.6, 0.8, 1, 1.2, 1.4]
export const isMaster = rank => rank === RANKS.length - 1

/* ---------------- the master's path ----------------
   A master stands at a crossroads: challenge the guild's leader for the guild, or retire with
   honours and go on to master another. Leading makes the perk half as strong again and pays more
   for contracts; retiring keeps a share of the guild's master perk for good, in a seal. */
export const LEADER_PERK = 1.5
export const LEADER_PAY = 1.25
export const SEAL_SHARE = 0.25
// No stat gathered from seals goes past the full master perk of the best guild that can give it
export const SEAL_CAP = (() => {
  const cap = {}
  for (const mods of [...Object.values(ROLE_PERKS), OPEN_PERK]) for (const [k, v] of Object.entries(mods)) cap[k] = Math.max(cap[k] || 0, v * TIER_PERK[5])
  return cap
})()
// The challenge: a big task in the guild's line, the guild's enigma at its hardest, then a duel
// (a forge duel against the clock for a guild of artisans)
export const CHALLENGE_TASK = [0, 30, 45, 60, 80, 100] // minutes of work, by tier
export const DUEL_RETRY = 24 * 3600e3
export const FORGE_MINUTES = 20 // the work the master does in a forge duel…
export const FORGE_LIMIT = 25 * 60e3 // …and the time the hero has to match it
// A guild that comes back to a retired master: it starts them as a veteran and reputation comes twice as fast
export const REJOIN_REP = 800
export const REJOIN_REP_MULT = 2
// How the leader fights: their moves follow the guild's line
export const DUEL_MOVES = { warrior: ['slam'], ranger: ['breath'], mage: ['nova', 'mend'], rogue: ['spray'], paladin: ['mend', 'slam'], open: ['slam', 'mend'] }
export const duelStats = (cl, tier) => ({
  hp: Math.round((8 + cl * 1.6) * (2.4 + tier * 0.4)),
  att: Math.round((2 + cl * 0.7) * (1 + tier * 0.04)),
  def: Math.round((2 + cl * 0.7) * (1 + tier * 0.04)),
  maxHit: Math.max(2, Math.round((1 + cl * 0.12) * (1.1 + tier * 0.06))),
  speed: 2.4,
})
export function guildPerk(g, rank) {
  const base = {}
  if (g.focus === 'open') Object.assign(base, OPEN_PERK)
  else {
    const share = g.focus === 'multi' ? 0.55 : 1
    for (const r of g.roles) for (const [k, v] of Object.entries(ROLE_PERKS[r])) base[k] = (base[k] || 0) + v * share
  }
  const f = ((rank + 1) / RANKS.length) * TIER_PERK[g.tier]
  return Object.fromEntries(Object.entries(base).map(([k, v]) => [k, Math.round(v * f * 1000) / 1000]))
}

/* ---------------- founding the guilds ---------------- */
export function seeded(seed) {
  let s = (Math.abs(Math.floor(seed)) % 2147483646) + 1
  return () => (s = (s * 16807) % 2147483647) / 2147483647
}
export function hashStr(str) {
  let h = 2166136261
  for (let i = 0; i < str.length; i++) { h ^= str.charCodeAt(i); h = Math.imul(h, 16777619) }
  return h >>> 0
}
const pick = (rng, a) => a[Math.floor(rng() * a.length)]

// The focus of every guild: each role gets one guild of its own, the rest are shared or open.
// The hero's own role always has a tier 1 guild, so there is somewhere to start
// Two guilds for every role, four of a few roles, three open to all, and one more of the hero's role
function focuses(rng, heroRole) {
  const list = [...ROLE_IDS, ...ROLE_IDS].sort(() => rng() - 0.5).map(r => ({ focus: r, roles: [r] }))
  for (let i = 0; i < 4; i++) {
    const a = [...ROLE_IDS].sort(() => rng() - 0.5).slice(0, 2 + (rng() < 0.3 ? 1 : 0))
    list.push({ focus: 'multi', roles: a })
  }
  list.push({ focus: 'open', roles: [] }, { focus: 'open', roles: [] }, { focus: 'open', roles: [] }, { focus: heroRole, roles: [heroRole] })
  return list
}
// The shapes of the guilds a save founded with fewer is missing: one of each role and two of a few
function extraShapes(rng) {
  const list = [...ROLE_IDS].sort(() => rng() - 0.5).map(r => ({ focus: r, roles: [r] }))
  for (let i = 0; i < 2; i++) list.push({ focus: 'multi', roles: [...ROLE_IDS].sort(() => rng() - 0.5).slice(0, 2) })
  return list
}

export function foundGuilds(seed, heroRole = 'warrior') {
  const rng = seeded(seed)
  const shapes = focuses(rng, heroRole).sort(() => rng() - 0.5)
  // The hero's role needs a guild in tier 1: swap one of theirs into the first slot
  const own = shapes.findIndex(s => s.focus === heroRole)
  ;[shapes[0], shapes[own]] = [shapes[own], shapes[0]]
  const taken = { used: new Set(), emblems: new Set(), names: new Set() }
  return shapes.map((shape, i) => makeGuild(rng, shape, i, TIER_SPREAD[i], taken)).sort((a, b) => a.tier - b.tier)
}
// More guilds for a save founded with fewer, alongside the ones it has
export function extendGuilds(list, seed) {
  if (list.length >= GUILD_COUNT) return []
  const rng = seeded(seed + 7919)
  const taken = { used: new Set(list.map(g => g.group + g.emblem)), emblems: new Set(list.map(g => g.emblem)), names: new Set(list.map(g => g.leader)) }
  const shapes = extraShapes(rng).slice(0, GUILD_COUNT - list.length)
  return shapes.map((shape, k) => makeGuild(rng, shape, list.length + k, EXTRA_TIERS[k] || 3, taken))
}
function makeGuild(rng, shape, i, tier, taken) {
  const { used, emblems: usedEmblems, names: usedNames } = taken
  {
    const flavour = shape.focus === 'multi' || shape.focus === 'open' ? pick(rng, ROLE_IDS) : shape.focus
    let group, emblem
    for (let tries = 0; tries < 40; tries++) {
      group = pick(rng, GROUPS_BY[shape.focus])
      emblem = pick(rng, tries < 20 ? EMBLEMS_BY[flavour] : Object.keys(EMBLEMS))
      if (!used.has(group + emblem) && !usedEmblems.has(emblem)) break
    }
    // Luck can miss the last few free emblems: then one of those is taken on purpose, so no two guilds share one
    if (usedEmblems.has(emblem)) {
      const free = Object.keys(EMBLEMS).filter(e => !usedEmblems.has(e))
      if (free.length) emblem = pick(rng, free)
    }
    used.add(group + emblem); usedEmblems.add(emblem)
    let leader
    do leader = rollName(rng, rng() < 0.5 ? 'he' : 'she')
    while (usedNames.has(leader))
    usedNames.add(leader)
    return {
      id: 'g' + i, tier, focus: shape.focus, roles: shape.roles, group, emblem,
      color: COLORS[i % COLORS.length], motto: pick(rng, MOTTOS), puzzle: pick(rng, PUZZLES),
      leader, leaderRole: shape.roles.length ? pick(rng, shape.roles) : pick(rng, ROLE_IDS),
      // renown at founding and how much it grows a day; members at founding
      renown: Math.round(tier * 900 + rng() * 700), growth: Math.round(tier * 30 + rng() * 60),
      members: Math.round(6 + tier * 5 + rng() * 14), seed: Math.floor(rng() * 1e9),
    }
  }
}

// The guild's renown on a given day, with a little noise so the table moves
export function renownOn(g, day, founded) {
  const days = Math.max(0, day - founded)
  const wobble = seeded(g.seed + day)() * g.growth
  return Math.round(g.renown + g.growth * days + wobble)
}

// Members of a guild (the leader first); rolled from the guild's seed so they stay the same
const SHE = ['she', 'he']
export function guildRoster(g, day, founded) {
  const rng = seeded(g.seed)
  const days = Math.max(0, day - founded)
  const n = g.members + Math.floor(days / 3)
  const out = [{ name: g.leader, role: g.leaderRole, rank: RANKS.length - 1, level: Math.min(99, 20 + g.tier * 15 + Math.floor(rng() * 10)), contrib: Math.round(g.renown * 0.4), leader: true }]
  const names = new Set([g.leader])
  for (let i = 1; i < n; i++) {
    let name
    do name = rollName(rng, pick(rng, SHE))
    while (names.has(name))
    names.add(name)
    const rank = Math.min(RANKS.length - 2, Math.floor(rng() * rng() * (RANKS.length - 1) + (g.tier > 3 ? 1 : 0)))
    out.push({
      name, role: g.roles.length ? pick(rng, g.roles) : pick(rng, ROLE_IDS), rank,
      level: Math.max(1, Math.min(99, Math.round(g.tier * 12 + rank * 6 + rng() * 20 - 8))),
      contrib: Math.round(RANKS[rank].rep * (0.8 + rng() * 0.6) + days * rng() * 4),
    })
  }
  return out
}

/* ---------------- tasks: trials and contracts ---------------- */
// type -> how to read its counter; `deliver` hands in items instead
export const TASK_TYPES = {
  kill: { read: (G, t) => G.s.bestiary.kills[t.monster] || 0, icon: 'crossed-swords' },
  kills: { read: G => G.s.stats.kills, icon: 'crossed-swords' },
  elite: { read: G => G.s.stats.elites || 0, icon: 'crowned-skull' },
  xp: { read: (G, t) => G.s.skills[t.skill].xp + (G.s.skills[t.skill].over || 0), icon: 'upgrade' },
  dungeon: { read: G => G.s.stats.dungeons || 0, icon: 'castle-ruins' },
  slayer: { read: G => G.s.slayer.completed || 0, icon: 'death-skull' },
  deliver: { read: (G, t) => G.qty(t.item), icon: 'knapsack', deliver: true },
  gold: { read: G => G.s.gold, icon: 'two-coins', deliver: true },
  // During a big festival: festival points earned
  fest: { read: G => G.s.festival?.points || 0, icon: 'laurel-crown' },
  // An affair's lead: a word with someone from the journal
  talk: { read: (G, t) => G.s.guilds.talked?.[t.who] || 0, icon: 'hooded-figure' },
}

const levelGap = lvl => XP_TABLE[Math.min(99, lvl + 1)] - XP_TABLE[Math.min(98, lvl)]

// What each focus asks for; an entry per possible task, picked at random
const ASKS = {
  warrior: ['kill', 'kill', 'kills', 'elite', 'dungeon', 'xp:attack', 'xp:strength', 'xp:defense'],
  ranger: ['kill', 'kill', 'xp:ranged', 'xp:fletching', 'deliver:woodcutting', 'deliver:fishing'],
  mage: ['kill', 'xp:magic', 'xp:magic', 'xp:runecrafting', 'deliver:runecrafting'],
  artisan: ['xp:smithing', 'xp:crafting', 'xp:cooking', 'xp:herblore', 'deliver:mining', 'deliver:smithing', 'deliver:woodcutting'],
  rogue: ['xp:thieving', 'xp:thieving', 'xp:agility', 'gold', 'elite', 'kill'],
  paladin: ['kill', 'kills', 'xp:prayer', 'xp:defense', 'slayer', 'dungeon'],
}
const openAsks = () => Object.values(ASKS).flat()
export const asksOf = g => (g.focus === 'open' ? openAsks() : g.roles.flatMap(r => ASKS[r]))

// The toughest creature the hero can sensibly hunt
function huntTarget(G, rng) {
  const cl = G.combatLevel()
  const ok = AREAS.filter(a => G.areaUnlocked(a)).flatMap(a => a.monsters).filter(m => !m.slayer && monsterLevel(m) <= cl + 4)
  if (!ok.length) return 'chicken'
  ok.sort((a, b) => monsterLevel(b) - monsterLevel(a))
  return pick(rng, ok.slice(0, 3)).id
}
// Something the hero can already gather or make in a skill
function deliverTarget(G, skill, rng) {
  const lvl = G.level(skill)
  const outs = outputsOf(skill).filter(o => o.lvl <= lvl && ITEMS[o.item] && (!ITEMS[o.item].type || ITEMS[o.item].type === 'rune'))
  if (!outs.length) return null
  outs.sort((a, b) => b.lvl - a.lvl)
  const o = pick(rng, outs.slice(0, 3))
  return { item: o.item, time: o.time / o.per }
}

// One task; `size` is about how many minutes of play it should take, `minXp` the least experience it can ask for
export function makeTask(G, ask, size, rng, minXp = 200) {
  const [type, arg] = ask.split(':')
  const t = { type }
  if (type === 'kill') { t.monster = huntTarget(G, rng); t.target = Math.max(5, Math.round(size * 2.2)) }
  else if (type === 'kills') t.target = Math.max(8, Math.round(size * 3))
  else if (type === 'elite') t.target = Math.max(1, Math.round(size / 25))
  else if (type === 'dungeon') t.target = Math.max(1, Math.round(size / 20))
  else if (type === 'slayer') t.target = Math.max(1, Math.round(size / 25))
  else if (type === 'xp') { t.skill = arg; t.target = Math.max(minXp, Math.round(levelGap(G.level(arg)) * size / 60)) }
  else if (type === 'gold') t.target = Math.max(200, Math.round((300 + G.heroLevel() * 120) * size / 15))
  else if (type === 'fest') t.target = Math.max(30, Math.round(size * 6))
  else if (type === 'deliver') {
    const d = deliverTarget(G, arg, rng)
    if (!d) return makeTask(G, 'kills', size, rng)
    t.item = d.item
    t.target = Math.max(5, Math.round((size * 60) / d.time))
  }
  t.base = TASK_TYPES[t.type].deliver ? 0 : TASK_TYPES[t.type].read(G, t)
  return t
}

/* ---------------- contracts ---------------- */
export const CONTRACT_SLOTS = 3
export const CONTRACT_PERIOD = 4 * 3600e3 // new contracts every four hours
export const SWAP_COST = 3 // marks to swap one contract for another
export const CONTRACT_SIZES_LIST = [10, 18, 30] // minutes of play: quick, normal, long

export function contractReward(G, g, size) {
  const f = size / 15
  const pay = (G.s?.guilds?.leader === g.id ? LEADER_PAY : 1) * (1 + (G.hallContractPay?.(g.id) || 0))
  return {
    marks: Math.round((3 + g.tier * 2) * f * pay),
    rep: Math.round((15 + g.tier * 4) * f),
    gold: Math.round((150 + G.heroLevel() * 60) * g.tier * f * pay),
  }
}

/* ---------------- the trial ---------------- */
export const TRIAL_SIZE = [0, 6, 10, 15, 20, 25] // minutes of the entry task by tier
export const PUZZLE_COOLDOWN = 5 * 60e3 // after a wrong answer

// Riddles: question ids with their answer; the wrong options come from other answers
export const RIDDLES = [
  { id: 'shadow', a: 'shadow' }, { id: 'echo', a: 'echo' }, { id: 'map', a: 'map' }, { id: 'candle', a: 'candle' },
  { id: 'key', a: 'key' }, { id: 'silence', a: 'silence' }, { id: 'time', a: 'time' }, { id: 'footsteps', a: 'footsteps' },
  { id: 'river', a: 'river' }, { id: 'anvil', a: 'anvil' }, { id: 'egg', a: 'egg' }, { id: 'secret', a: 'secret' },
  { id: 'moon', a: 'moon' }, { id: 'fire', a: 'fire' }, { id: 'name', a: 'name' }, { id: 'arrow', a: 'arrow' },
]
const ANSWERS = RIDDLES.map(r => r.a)

const shuffle = (rng, a) => { const b = [...a]; for (let i = b.length - 1; i > 0; i--) { const j = Math.floor(rng() * (i + 1)); [b[i], b[j]] = [b[j], b[i]] } return b }

// Number sequences; higher tiers get the trickier rules
const SEQUENCES = [
  rng => { const a = 2 + Math.floor(rng() * 9), d = 2 + Math.floor(rng() * 8); return [0, 1, 2, 3, 4, 5].map(i => a + d * i) },
  rng => { const a = 1 + Math.floor(rng() * 4), r = 2 + Math.floor(rng() * 2); return [0, 1, 2, 3, 4, 5].map(i => a * r ** i) },
  rng => { const a = 1 + Math.floor(rng() * 5); return [0, 1, 2, 3, 4, 5].map(i => (a + i) ** 2) },
  rng => { const s = [1 + Math.floor(rng() * 3), 2 + Math.floor(rng() * 3)]; while (s.length < 6) s.push(s[s.length - 1] + s[s.length - 2]); return s },
  rng => { const a = 3 + Math.floor(rng() * 6), p = 2 + Math.floor(rng() * 5), q = 1 + Math.floor(rng() * 3); const s = [a]; for (let i = 1; i < 6; i++) s.push(s[i - 1] + (i % 2 ? p : -q)); return s },
  rng => { const a = 1 + Math.floor(rng() * 4); const s = [a]; for (let i = 1; i < 6; i++) s.push(s[i - 1] + i * (1 + Math.floor(a / 2))); return s },
]

export const LOCK_DIGITS = 3 // digits in the lock's code
export const LOCK_FACES = 6 // each digit is 1–6
export const LOCK_TRIES = [0, 8, 8, 7, 6, 6]

export function makePuzzle(kind, tier, rng) {
  if (kind === 'riddle') {
    const r = pick(rng, RIDDLES)
    const wrong = shuffle(rng, ANSWERS.filter(a => a !== r.a)).slice(0, 3)
    return { kind, riddle: r.id, options: shuffle(rng, [r.a, ...wrong]), answer: r.a }
  }
  if (kind === 'sequence') {
    const rules = SEQUENCES.slice(0, Math.min(SEQUENCES.length, 2 + tier))
    const s = pick(rng, rules)(rng)
    const answer = s[5]
    const options = new Set([answer])
    while (options.size < 4) options.add(answer + (Math.floor(rng() * 9) - 4 || 5) * (1 + Math.floor(answer / 30)))
    return { kind, shown: s.slice(0, 5), options: shuffle(rng, [...options]), answer }
  }
  const code = Array.from({ length: LOCK_DIGITS }, () => 1 + Math.floor(rng() * LOCK_FACES))
  return { kind: 'lock', code, guesses: [], tries: LOCK_TRIES[tier] }
}
// Feedback for a lock guess: digits in the right place, and right digits in the wrong place
export function lockFeedback(code, guess) {
  let exact = 0
  const restC = {}, restG = {}
  code.forEach((c, i) => { if (guess[i] === c) exact++; else { restC[c] = (restC[c] || 0) + 1; restG[guess[i]] = (restG[guess[i]] || 0) + 1 } })
  let near = 0
  for (const d in restG) near += Math.min(restG[d], restC[d] || 0)
  return { exact, near }
}

/* ---------------- guild shop ---------------- */
// `tier`: the guild's tier needed to stock it · `rank`: rank needed to buy it
export const GUILD_SHOP = [
  { id: 'pouches', items: { coin_pouch: 3 }, cost: 8, tier: 1, rank: 0 },
  { id: 'potions', items: { strength_potion: 3, attack_potion: 3 }, cost: 10, tier: 1, rank: 0 },
  { id: 'runes', items: { nature_rune: 40 }, cost: 14, tier: 2, rank: 1 },
  { id: 'stardust', items: { stardust: 60 }, cost: 16, tier: 1, rank: 1 },
  { id: 'chest', items: { gem_chest: 1 }, cost: 28, tier: 2, rank: 2 },
  { id: 'supers', items: { super_attack: 2, super_strength: 2, super_defense: 2 }, cost: 32, tier: 3, rank: 2 },
  { id: 'shard', items: { starlight_shard: 1 }, cost: 70, tier: 3, rank: 3 },
  { id: 'overload', items: { overload: 2 }, cost: 90, tier: 4, rank: 4 },
]

export const LEAVE_COOLDOWN = 3600e3 // before joining another guild

/* ---------------- the leader who falls ---------------- */
// Every leader has a nature, rolled from the guild's seed; it weighs on what they do once beaten
export const NATURES = ['honorable', 'proud', 'spiteful', 'ambitious', 'wanderer']
export const natureOf = g => NATURES[hashStr(`${g.seed}|nature`) % NATURES.length]
// stay: a master of the guild, who can be taken on in the hall · retire: leaves the guild for good
// rival: comes back to win the seat back · defect: leads the way in another guild
// mercenary: sells their sword, and waits in the tavern for the hero to hire them
export const FATES = ['stay', 'retire', 'rival', 'defect', 'mercenary']
export const FATE_ODDS = {
  honorable: { stay: 0.6, retire: 0.2, mercenary: 0.1, rival: 0.05, defect: 0.05 },
  proud: { retire: 0.5, defect: 0.2, mercenary: 0.15, stay: 0.1, rival: 0.05 },
  spiteful: { rival: 0.55, retire: 0.15, defect: 0.15, mercenary: 0.1, stay: 0.05 },
  ambitious: { defect: 0.55, rival: 0.15, retire: 0.1, stay: 0.1, mercenary: 0.1 },
  wanderer: { mercenary: 0.6, retire: 0.2, stay: 0.1, defect: 0.05, rival: 0.05 },
}
export const FALLEN_RETURN = [3, 6] // days before a spiteful leader comes back for the seat
export const FALLEN_STRENGTH = 1.35 // how much stronger than a usual rival they come back
export const FALLEN_RENOWN = 800 // renown a guild gains when a fallen leader joins it
export const FALLEN_RUMOUR = 0.25 // chance each day of word about where a fallen leader went
// The trade a fallen leader takes up as a mercenary, by their role
export const FALLEN_MERC = { warrior: 'squire', paladin: 'cleric', ranger: 'archer', rogue: 'archer', mage: 'mage', artisan: 'squire' }
