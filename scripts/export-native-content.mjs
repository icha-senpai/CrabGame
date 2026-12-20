// Development-only projection of the evaluated parity baseline. Neither Rust target runs JS.
import { readFile, writeFile } from 'node:fs/promises'
import { setLocale, t } from '../src/i18n/index.js'
import { ACTIONS, FISH_INFO, outputsOf } from '../src/game/data/actions.js'
import { ITEMS, CROPS, BREWS, GEMS, POTION_DURATION } from '../src/game/data/items.js'
import { SKILLS, XP_TABLE } from '../src/game/data/skills.js'
import { AREAS, BOSSES, DUNGEONS, COMBAT_STYLES, SPELLS, SLAYER_SHOP, TOWER_SHOP, towerMonster } from '../src/game/data/combat.js'
import { REGIONS } from '../src/game/data/world.js'
import { AVATARS, TINTS, ROLES, ORIGINS, DIFFICULTIES, TALENTS, ATTRIBUTES } from '../src/game/data/character.js'
import { RACES } from '../src/game/data/races.js'
import { QUESTS, SHOP, ROOMS, BLESSINGS, BLESSING_DURATION, PRESTIGE, ACHIEVEMENTS } from '../src/game/data/progression.js'
import { BEDS_PER_LEVEL, HOME_DRILL, HOME_REST, HOME_STORE_HOURS, TROPHIES } from '../src/game/data/home.js'
import { FAVOUR_LEVELS, OFFERINGS, OFFERING_XP } from '../src/game/data/church.js'
import { PRAYERS, PRAYER_BONES, PRAYER_DRAIN, GRACE_COSTS, GRACE_SPEED, GRACEFUL } from '../src/game/data/extras.js'
import { SETS } from '../src/game/data/sets.js'
import {
  SPECIALTIES, RARITIES, TRAITS as STAFF_TRAITS, WORKER_NAMES, WAGE_BASE, HIRE_FEE_HOURS,
  BOARD_REFRESH, TAVERN_LEVELS, VETERAN_LEVELS, PROMOTIONS, PROMOTE_HOURS,
  EXPEDITIONS, EXPEDITION_DURATIONS, CREW_LEVEL_EACH, CREW_HAUL_EACH, TRIP_ROLES, TRIP_EVENTS,
  INJURY_TIME, REPORTS_KEPT, ORDER_SKILLS, ORDERS_PER_DAY, DRINKS, DRINK_DURATION, MYSTERY_CHEST,
  CARD_RANKS, CARD_SUITS, SUIT_LOOK, BLACKJACK, KEEPER_STANDS, NATURAL_PAYS, DART_RINGS, DART_THROWS, DART_PAYS,
  TABA_FACES, ARM_RIVALS, ARM_FORM, ARM_TIME, ARM_PRESS, RECENT_KEPT, BEER_ROUNDS, beerRivalFails,
  MORRIS_LINES, MORRIS_LINKS, MORRIS_MAX_MOVES, MORRIS_PAYS, RUNE_SWAPS, RUNE_PAYS,
  SHOE_THROWS, SHOE_RINGS, SHOE_PAYS, BARD_VERSES, BARD_ROUNDS, BARD_TIME, BARD_SCORES, BARD_ROAR, BARD_RIVAL, BARD_PAYS,
} from '../src/game/data/tavern.js'
import { GUESTS, PATRON_EVERY, PATRON_STAY, PAY_MULT, GUEST_CHANCE } from '../src/game/data/bar.js'
import { NAME_SYLLABLES, NAMED, ACTS, CHAPTERS, CHARACTERS, TALKS, MEMORIES } from '../src/game/data/journal.js'
import { SHARDS, SOCKETS, CHOICE_BOSS, ENDINGS, DEEP_KILLS } from '../src/game/data/crown.js'
import EN from '../src/i18n/locales/en.js'
import { TASK_KINDS, SUPERIOR_CHANCE, SIGILS, REROLL_COST, BLOCK_COST, BLOCK_MAX, STREAK_CHEST_EVERY, SLAYER_PERKS, TASK_HELMS } from '../src/game/data/slayer.js'
import { TOWER_AFFIXES, AFFIX_TOKENS, GUARDIANS } from '../src/game/data/tower.js'
import { BESTIARY, HUNT_BONUS, KNOWLEDGE, killsFor } from '../src/game/data/bestiary.js'
import { PAGE_IDS, PAGES, PAGE_REWARDS, pageGold, CRAFTED, MASTER_MILESTONES, milestoneNeed } from '../src/game/data/codex.js'
import { MERC_ROLES, PARTY_SLOTS, MERC_SPEED, HURT_TIME, UNIQUE_MERCS } from '../src/game/data/company.js'
import { PETS } from '../src/game/data/pets.js'
import {
  DIETS, MAX_LEVEL as PET_MAX, xpToNext as petXp, FULL_MAX, START_FULL, HUNGER_MS, SKILL_SHARE, HATCH_MS,
  PAT_COOLDOWN, PAT_BOND, BOND_MAX, BOND_TIME, BASKET_MAX, NICK_MAX, BOND_TIERS, CURIOUS_AT, GIFTS_AT, LOYAL_AT, DEVOTED_AT,
} from '../src/game/data/companions.js'
import { itemCategory } from '../src/game/data/categories.js'
import {
  MONSTER_TRAITS, CREATURE_MOVES, BOSS_MECHS, MECHS, weaponProfile, SPELL_FX,
  STATUSES, TRAITS, ELITES, BOSS_PHASES, ABILITIES, BUFFS,
} from '../src/game/data/fighting.js'
import { MYTHIC_DROPS } from '../src/game/data/mythics.js'
import { WEATHERS, SEASON_MODS, NIGHT_MODS } from '../src/game/data/weather.js'
import { RESONANCE, MOMENTUM, BONFIRE } from '../src/game/data/techniques.js'
import '../src/game/data/omens.js'

await setLocale('en')
const entries = object => Object.entries(object).map(([id, row]) => ({ id, ...row }))
const data = {
  skills: entries(SKILLS), xp: XP_TABLE,
  actions: Object.entries(ACTIONS).flatMap(([skill, rows]) => rows.map(row => ({ skill, ...row }))),
  items: ITEMS, areas: AREAS.map(area => ({ ...area, ...REGIONS[area.id] })),
  bosses: BOSSES, dungeons: DUNGEONS,
  styles: entries(COMBAT_STYLES), spells: SPELLS, fish: FISH_INFO, crops: Object.fromEntries(CROPS.map(c => [c.id, c])),
  roles: entries(ROLES), races: entries(RACES), origins: entries(ORIGINS), difficulties: entries(DIFFICULTIES),
  avatars: AVATARS, tints: TINTS, talents: TALENTS.map(t => ({ ...t, desc: t.desc(t.per) })), attributes: entries(ATTRIBUTES), quests: QUESTS,
  monsterTraits: MONSTER_TRAITS, creatureMoves: CREATURE_MOVES, bossMoves: BOSS_MECHS, moves: MECHS,
  mythicDrops: MYTHIC_DROPS, statuses: STATUSES, traits: TRAITS, elites: ELITES, phases: BOSS_PHASES,
  spellFx: SPELL_FX, abilities: Object.fromEntries(Object.entries(ABILITIES).map(([style, rows]) =>
    [style, rows.map(a => ({ ...a, name: t(`abilities.list.${a.id}`) }))])),
  buffs: BUFFS,
  weathers: WEATHERS, seasonMods: SEASON_MODS, nightMods: NIGHT_MODS,
  resonance: RESONANCE, momentum: MOMENTUM, bonfire: BONFIRE,
  shop: SHOP, gemIds: GEMS.map(g => g.id), cropsInOrder: CROPS.map(c => c.id), nameSyllables: NAME_SYLLABLES,
  itemCategories: Object.fromEntries(Object.keys(ITEMS).map(id => [id, itemCategory(id)])),
  home: {
    rooms: ROOMS.map(r => ({ id: r.id, icon: r.icon, name: r.name, desc: Array.from({ length: r.max + 1 }, (_, i) => r.desc(i)),
      costs: Array.from({ length: r.max }, (_, i) => { const { gold, items } = r.cost(i); return { gold, ...items } }) })),
    trophies: TROPHIES, bedsPerLevel: BEDS_PER_LEVEL, drill: HOME_DRILL, rest: HOME_REST, storeHours: HOME_STORE_HOURS,
  },
  church: {
    favour: FAVOUR_LEVELS, offerings: OFFERINGS, offeringXp: OFFERING_XP, blessings: BLESSINGS, duration: BLESSING_DURATION,
    prayers: PRAYERS, bones: PRAYER_BONES, drain: PRAYER_DRAIN, grace: GRACE_COSTS, graceSpeed: GRACE_SPEED, graceful: GRACEFUL,
  },
  prestige: PRESTIGE, sets: SETS,
  buffsTiming: { potion: POTION_DURATION, elixir: 1800 },
  story: {
    names: NAMED, acts: ACTS.map(a => ({ ...a, title: EN.journal.acts[a.id] })),
    chapters: CHAPTERS.map(({ check: _check, ...c }) => ({ ...c,
      title: EN.journal.chapters[c.id].title, text: EN.journal.chapters[c.id].text.split('\n\n'), hint: c.hint ? EN.journal.hints[c.hint] : '',
    })),
    people: CHARACTERS.map(p => ({ ...p, ...EN.journal.people[p.id], lines: (TALKS[p.id] || []).map(l => ({
      id: l.id, text: EN.journal.talk[p.id]?.[l.id],
    })) })),
    memories: MEMORIES,
    originMemory: Object.fromEntries(Object.keys(ORIGINS).map(id => [id, EN.origins[id].memory])),
    raceMemory: Object.fromEntries(Object.keys(RACES).map(id => [id, EN.races[id].memory])),
  },
  crown: {
    sockets: SOCKETS, choiceBoss: CHOICE_BOSS, deepKills: DEEP_KILLS,
    shards: SHARDS.map(({ check: _check, ...s }) => ({
      ...s, ...EN.crown.shards[s.id], hint: EN.crown.hints[s.hint], power: { ...s.power, ...EN.crown.powers[s.power.id] },
    })),
    endings: ENDINGS.map(e => ({ ...e, ...EN.crown.endings[e.id] })),
  },
  achievements: ACHIEVEMENTS.map(({ id, name, desc, icon, gold }) => ({ id, name, desc, icon, gold })),
  compendium: {
    groups: BESTIARY.map(g => ({ id: g.id, name: g.name, icon: g.icon, monsters: g.monsters.map(m => m.id), ...g.reward })),
    huntBonus: HUNT_BONUS,
    killTiers: [false, true].map(boss => KNOWLEDGE.map(tier => killsFor({ boss }, tier))),
    pages: PAGE_IDS.map(id => ({ id, items: PAGES[id], gold: pageGold(id), mods: PAGE_REWARDS[id] })),
    crafted: CRAFTED,
    masterworks: MASTER_MILESTONES.map(m => ({ ...m, n: milestoneNeed(m) })),
  },
  slayer: {
    kinds: entries(TASK_KINDS), shop: SLAYER_SHOP,
    perks: SLAYER_PERKS.map(p => ({ ...p, ...EN.slayerPerks?.[p.id] })), superior: SUPERIOR_CHANCE, sigils: SIGILS,
    reroll: REROLL_COST, block: BLOCK_COST, blockMax: BLOCK_MAX, streakChest: STREAK_CHEST_EVERY, helms: TASK_HELMS,
  },
  tower: {
    icons: Array.from({ length: 13 }, (_, i) => towerMonster(5 * i + 1).icon), titles: Object.values(EN.tower.titles),
    monster: EN.tower.monster, affixes: entries(TOWER_AFFIXES).map(a => ({ ...a, ...EN.tower.affixes[a.id] })),
    affixTokens: AFFIX_TOKENS, guardians: GUARDIANS.map(id => EN.tower.guardians[id]), shop: TOWER_SHOP,
  },
  pets: {
    species: PETS.map(p => ({ ...p, diet: DIETS[p.id] })),
    xp: Array.from({ length: PET_MAX }, (_, i) => petXp(i + 1)),
    fullMax: FULL_MAX, startFull: START_FULL, hunger: HUNGER_MS, skillShare: SKILL_SHARE, hatch: HATCH_MS,
    patCooldown: PAT_COOLDOWN, patBond: PAT_BOND, bondMax: BOND_MAX, bondTime: BOND_TIME, basketMax: BASKET_MAX,
    nickMax: NICK_MAX, tiers: BOND_TIERS.map(b => ({ ...b, name: t(`pets.bond.${b.id}`) })),
    curious: CURIOUS_AT, givesAt: GIFTS_AT, loyal: LOYAL_AT, devoted: DEVOTED_AT,
    giftPools: Object.fromEntries([...new Set(Object.values(DIETS))].map(cat => [cat, Object.values(ITEMS)
      .filter(it => !it.rare && !it.quality && itemCategory(it.id) === cat).sort((a, b) => (a.value || 0) - (b.value || 0)).map(it => it.id)])),
  },
  company: {
    roles: entries(MERC_ROLES).map(r => ({ ...r, name: t(`company.roles.${r.id}.name`), desc: t(`company.roles.${r.id}.desc`) })),
    partySlots: PARTY_SLOTS, swing: MERC_SPEED, hurtTime: HURT_TIME,
    uniques: Object.fromEntries(Object.entries(UNIQUE_MERCS).map(([id, u]) => [id, { ...u, ...EN.company.uniques[id] }])),
  },
  games: {
    ranks: CARD_RANKS, suits: CARD_SUITS, suitLook: SUIT_LOOK, blackjack: BLACKJACK, keeperStands: KEEPER_STANDS, naturalPays: NATURAL_PAYS,
    dartRings: DART_RINGS, dartThrows: DART_THROWS, dartPays: DART_PAYS, boneFaces: TABA_FACES,
    rivals: ARM_RIVALS.map(r => ({ ...r, name: t(`tavern.arm.rivals.${r.id}`) })), armForm: ARM_FORM, armTime: ARM_TIME, armPress: ARM_PRESS,
    recent: RECENT_KEPT, beerRounds: BEER_ROUNDS, beerFails: Array.from({ length: BEER_ROUNDS + 1 }, (_, round) => beerRivalFails(round)),
    morrisLines: MORRIS_LINES, morrisLinks: MORRIS_LINKS, morrisMaxMoves: MORRIS_MAX_MOVES, morrisPays: MORRIS_PAYS,
    runeSwaps: RUNE_SWAPS, runePays: RUNE_PAYS, shoeThrows: SHOE_THROWS, shoeRings: SHOE_RINGS, shoePays: SHOE_PAYS,
    verses: BARD_VERSES.map(id => Object.fromEntries(['rival','good','flat','off'].map(key => [key, t(`tavern.bards.verses.${id}.${key}`)]))),
    bardRounds: BARD_ROUNDS, bardTime: BARD_TIME, bardScores: BARD_SCORES, bardRoar: BARD_ROAR, bardRival: BARD_RIVAL, bardPays: BARD_PAYS,
  },
  tavern: {
    specialties: entries(SPECIALTIES), rarities: entries(RARITIES), traits: entries(STAFF_TRAITS),
    workerNames: WORKER_NAMES, wageBase: WAGE_BASE, hireHours: HIRE_FEE_HOURS, refresh: BOARD_REFRESH,
    levels: TAVERN_LEVELS, veterans: VETERAN_LEVELS, promotions: PROMOTIONS, promoteHours: PROMOTE_HOURS,
    destinations: EXPEDITIONS, durations: EXPEDITION_DURATIONS, crewLevel: CREW_LEVEL_EACH,
    crewHaul: CREW_HAUL_EACH, roles: TRIP_ROLES, events: entries(TRIP_EVENTS), injury: INJURY_TIME, reports: REPORTS_KEPT,
    orderOutputs: ORDER_SKILLS.flatMap(skill => outputsOf(skill).map(({ item, per, lvl, time, xp }) => ({ skill, item, per, lvl, time, xp }))),
    orderCount: ORDERS_PER_DAY,
    drinks: DRINKS, drinkDuration: DRINK_DURATION, mystery: MYSTERY_CHEST,
    brews: Object.fromEntries(BREWS.map(b => [b.drink, b.id])),
    guests: GUESTS.map(g => ({ ...g, name: t(`tavern.guests.${g.id}`) })),
    patronEvery: PATRON_EVERY, patronStay: PATRON_STAY, patronPay: PAY_MULT, guestChance: GUEST_CHANCE,
  },
  weapons: Object.fromEntries([['unarmed', weaponProfile()], ...Object.values(ITEMS)
    .filter(i => i.slot === 'weapon' && !i.base).map(i => [i.id, weaponProfile(i.id)])]),
}
const json = input => JSON.stringify(input, function (key, value) {
  if (typeof value !== 'function') return value
  if (key === 'nameFn') return undefined // `name` has already been evaluated in English.
  throw Error(`Unhandled rule function in native content: ${this.id ?? this.skill ?? '?'}:${key}`)
})
// One authored entry per line so changing an item or adding an action is reviewable.
const collections = Object.entries(data).map(([name, value]) => {
  const header = `  ${json(name)}: `
  const lines = Array.isArray(value)
    ? value.map(row => `    ${json(row)}`)
    : Object.entries(value).map(([id, row]) => `    ${json(id)}: ${json(row)}`)
  const [open, close] = Array.isArray(value) ? ['[', ']'] : ['{', '}']
  return `${header}${open}\n${lines.join(',\n')}\n  ${close}`
})
const output = `{\n${collections.join(',\n')}\n}\n`
const path = new URL('../remake/engine/src/content.json', import.meta.url)
if (process.argv.includes('--check')) {
  if ((await readFile(path, 'utf8')).replace(/\r\n/g, '\n') !== output) {
    throw Error('Native content is stale. Run node scripts/export-native-content.mjs.')
  }
} else {
  await writeFile(path, output)
}
