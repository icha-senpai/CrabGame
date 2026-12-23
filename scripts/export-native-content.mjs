// Development-only projection of the evaluated parity baseline. Neither Rust target runs JS.
import { readFile, writeFile } from 'node:fs/promises'
import { setLocale, t } from '../src/i18n/index.js'
import { ACTIONS, FISH_INFO, outputsOf } from '../src/game/data/actions.js'
import { ITEMS, CROPS, BREWS, GEMS, POTION_DURATION, SLOTS, STAT_LABELS } from '../src/game/data/items.js'
import { SKILLS, XP_TABLE } from '../src/game/data/skills.js'
import { AREAS, BOSSES, DUNGEONS, COMBAT_STYLES, SPELLS, SLAYER_SHOP, TOWER_SHOP, towerMonster } from '../src/game/data/combat.js'
import { REGIONS, REGION_OF, LANDMARKS, MAP_W, MAP_H, MAP_LAND, MAP_ISLAND, mapRoad, regionPath, storyGoalPath } from '../src/game/data/world.js'
import { AVATARS, TINTS, ROLES, ORIGINS, DIFFICULTIES, TALENTS, ATTRIBUTES, TOOL_TYPES, STARTER_ROLE, ROLE_RATINGS, RATING_AXES, roleCombat } from '../src/game/data/character.js'
import { CREATOR_TOOLS, creatorItemTipContent, difficultyLines, raceLines, talentTipText } from '../src/ui/creation.js'
import { TITLES, EXTRA_AVATARS, EXTRA_TINTS } from '../src/game/data/cosmetics.js'
import { RACES, AETHER_OMENS, LEGACY_XP } from '../src/game/data/races.js'
import { QUESTS, SHOP, ROOMS, BLESSINGS, BLESSING_DURATION, PRESTIGE, ACHIEVEMENTS } from '../src/game/data/progression.js'
import { BEDS_PER_LEVEL, HOME_DRILL, HOME_REST, HOME_STORE_HOURS, TROPHIES } from '../src/game/data/home.js'
import { FAVOUR_LEVELS, OFFERINGS, OFFERING_XP } from '../src/game/data/church.js'
import { PRAYERS, PRAYER_BONES, PRAYER_DRAIN, GRACE_COSTS, GRACE_SPEED, GRACEFUL } from '../src/game/data/extras.js'
import { SETS } from '../src/game/data/sets.js'
import {
  SOIL, BOUNTIFUL_CHANCE, PEST_CHANCE, SCARECROW_GUARD, SHOO_XP, HYBRIDS, HYBRID_CHANCE,
  BUILDINGS, FLOWERS, SEASON_BONUS, FAVOURITE_SEASON,
} from '../src/game/data/farm.js'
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
import { CATEGORY_GROUPS, CATEGORY_ICON, itemCategory } from '../src/game/data/categories.js'
import { sourcesOf } from '../src/game/data/sources.js'
import {
  MONSTER_TRAITS, CREATURE_MOVES, ELITE_MOVES, BOSS_MECHS, MECHS, GUARD_STANCE, GUARD_TAKEN, BREAK_SHARE, FLEE_TIME, CREATURE_BUFFS, weaponProfile, SPELL_FX,
  STATUSES, TRAITS, ELITES, BOSS_PHASES, ABILITIES, BUFFS,
} from '../src/game/data/fighting.js'
import { MYTHIC_DROPS } from '../src/game/data/mythics.js'
import { WEATHERS, SEASON_MODS, NIGHT_MODS } from '../src/game/data/weather.js'
import { THREAT, THREAT_LEVELS, THREAT_EFFECT, CLEANSE } from '../src/game/data/realm.js'
import { RESONANCE, RESONANCE_BONUS, MOMENTUM, MOMENTUM_COOL, BONFIRE, VEIN, FELL, TECH_SKILLS } from '../src/game/data/techniques.js'
import {
  QUALITY, RELICS, RARITIES as RELIC_QUALITIES, OMENS, OMEN_CHANCE_PER_MIN, SIGN_TIME, OFFERING_COST,
  OFFERING_CHANCE_PER_MIN, BOONS, WISHES, WISH_LIMIT, CARAVAN_POOL, RARITY_TINT, omenMonster,
} from '../src/game/data/omens.js'
import { SEAL_ITEM, HEAT_MAX, HEAT_BONUS, FUSE_COUNT, REFORGE_COST, FUSE_COST, RESHAPE_COST } from '../src/game/data/relicforge.js'
import { meta, ENCHANT_SLOTS, ENCHANT_MAX, ENCHANT_PER_LEVEL, PROTECT_ITEM } from '../src/game/meta.js'
import { WEEKLY_BOSSES, WEEKLY_MIN_CL, RESIST_MULT, ENRAGE_EVERY, ENRAGE_STEP, ATTEMPT_TIME, MILESTONES, MECHANICS, milestoneReward } from '../src/game/data/weekly.js'
import { FESTIVALS, FAIRS, TOKENS, shopFor, TRACK, FAIR_REWARDS, MARKET, TOWER_RUSH_MULT, OMEN_NIGHT_MULT } from '../src/game/data/festivals.js'
import { MAX_RULES, QUICK_WAIT, MANUAL_PAUSE, LOG_SIZE } from '../src/game/data/routines.js'
import { BAITS, MASTERY_LUCK, WATERS } from '../src/game/data/fishing.js'
import { ASCEND_MIN_TOTAL } from '../src/game/data/ascension.js'
import { TRIALS, TRIAL_SHARDS, FRAIL_HP } from '../src/game/data/trials.js'
import { LIVES_KEPT } from '../src/game/ascension.js'
import { ECHOES, ECHO, ECHO_BONUS } from '../src/game/data/echoes.js'
import {
  ROLE_IDS, ROLE_ICONS, TIER_SPREAD, ROLE_SKILLS, GROUPS_BY, EMBLEMS, EMBLEMS_BY, MOTTOS, COLORS, PUZZLES, RANKS,
  FEES, guildRequirements, guildPerk, asksOf, TRIAL_SIZE, PUZZLE_COOLDOWN, CONTRACT_SLOTS, CONTRACT_PERIOD,
  CONTRACT_SIZES_LIST, SWAP_COST, LEAVE_COOLDOWN, GUILD_SHOP,
  LEADER_PERK, LEADER_PAY, SEAL_SHARE, SEAL_CAP, CHALLENGE_TASK, DUEL_RETRY, FORGE_MINUTES, FORGE_LIMIT,
  REJOIN_REP, REJOIN_REP_MULT, DUEL_MOVES, NATURES, FATE_ODDS, FALLEN_RETURN, FALLEN_RENOWN, FALLEN_RUMOUR, FALLEN_MERC, FALLEN_STRENGTH,
} from '../src/game/data/guilds.js'
import { AFFAIRS, AFFAIRS_BY, AFFAIR_ITEMS, AFFAIR_PERIOD, AFFAIR_FIRST, AFFAIR_WAIT, AFFAIR_TRIES, LEAD_SIZE, HINT_COST, HINT_CUT, LEVEL_PAY } from '../src/game/data/affairs.js'
import { BALANCE, CIPHER_WORDS, CIPHER_MESSAGES, ECHO as RUNE_RECALL, STARS as RING_SYMBOLS } from '../src/game/data/enigmas.js'
import {
  HALL_MAX, HALL_STORE_HOURS, HALL_ROOMS, ROOM_EFFECT, hallRoomCost, workshopItem, WORKSHOP_RATE,
  MEMBER_MAX_LEVEL, JOB_HOURS, MEMBER_SHARE, GREAT_HAUL, MEMBER_TRAITS, TRAIT_IDS as HALL_TRAITS, jobYield,
  TIER_UP, RENOWN,
  LEAGUE_REWARDS, LEAGUE_REST, LEAGUE_PACE, LEAGUE_STYLES, LEAGUE_BURST, LEAGUE_SHADOWS, LEAGUE_SHADOW,
  RIVAL_EVERY, RIVAL_WINDOW, RIVAL_STRENGTH,
} from '../src/game/data/guildHall.js'
import {
  POSTERS, POSTER_EVERY, POSTER_LASTS, BOUNTY_RETRY, STARS, BEAST_TRAITS, EPITHETS, ROAMERS, ROAM_EVERY,
  ROAM_TRACKS, ROAM_HP, ROAM_TIERS, ROAM_KILL, CRAFT_SKILLS, CRAFT_KINDS, CRAFT_SUPERIOR, CRAFT_XP_BONUS,
  CRAFT_SLAYER_SHARE, HUNT_PERKS,
} from '../src/game/data/hunt.js'
import {
  BRANCHES, UPGRADES, TIER_GATE, OATH_GATE, SOCKET_GATE, CROWNS, CROWN_COST, CROWN_STEP, KEYSTONES, OATHS,
  FREE_RESPEC_MS, RESPEC_KEEP, GEM_RARITIES, GEM_AFFIXES, GEM_POWER, GEM_AFFIX_COUNT, GEM_UNIQUES,
  GEMS_MAX, GEM_SALVAGE, GEM_REROLL, GEM_UPGRADE, PACTS, PACT_SHARDS, MILESTONES as LIFE_MILESTONES,
  MEMENTO_MAX, RECORD_BONUS, ASCENDANCIES, ASC_POINTS_PER_TRIAL, ASC_NODES, ONE_CRAFT,
} from '../src/game/data/aether.js'
import {
  HEAT_MAX as THIEF_HEAT, HEAT_DECAY, HEAT_FAIL, HEAT_ON_FAIL, CAUGHT_FROM, heatGain, jailChance, jailTime, bribeCost,
  informantCost, STOLEN, STOLEN_CHANCE, HEISTS, HEIST_STAGES, GEAR_CHANCE,
} from '../src/game/data/thieving.js'
import {
  BLOOM_CROP, BLOOM_SCORE, FREE_SEEDS, LOG_VALUE, BONFIRE_LEVELS, BONFIRE_TOKENS, SUNFISH, STAND_REQUESTS,
  STAND_REWARD, GIANT, WRAITH, GIFTS, GIFT_POINTS,
} from '../src/game/data/festivalActs.js'

await setLocale('en')
const entries = object => Object.entries(object).map(([id, row]) => ({ id, ...row }))
// Hall products depend on a single skill, or no skill. Save its level breakpoints.
function changingLevels(resolve) {
  let skill = null
  let last = null
  const levels = []
  for (let level = 1; level <= 99; level++) {
    const value = resolve({ level: id => { skill = id; return level } })
    const encoded = JSON.stringify(value)
    if (encoded !== last) levels.push({ level, value })
    last = encoded
  }
  return { skill, levels }
}
// Keep acquisition rules in the browser's catalog; project display text and
// stable native destinations, not a second list of where items drop.
function bagSource(s) {
  const row = (name, route, extra) => ({ name, route, chance: s.chance, ...extra })
  const skill = (id, level) => ({ id, level })
  const farming = (name, c) => row(name, '/skill/farming', c && { skill: skill('farming', c.lvl), crop: c.id })
  const region = id => REGION_OF[id] ? regionPath(REGION_OF[id]) : '/combat'
  const from = (key, args) => t(`inventory.from.${key}`, args)
  const crop = id => t(`crops.${id}`)
  switch (s.kind) {
    case 'action': return row(s.action.name, `/skill/${s.skill}`, { skill: skill(s.skill, s.action.lvl), action: s.action.id })
    case 'anyAction': return row(from('anyAction', { skill: SKILLS[s.skill].name }), `/skill/${s.skill}`, { skill: skill(s.skill, s.lvl) })
    case 'burnt': return row(from('burnt'), '/skill/cooking')
    case 'crop': return farming(from('harvestOf', { crop: crop(s.crop.id) }), s.crop)
    case 'cross': return farming(from('cross', { a: crop(s.parents[0]), b: crop(s.parents[1]) }), s.crop)
    case 'harvest': return farming(from('harvest'))
    case 'building': return farming(t(`farm.buildings.${s.building}.name`))
    case 'guildLeader': return row(from('guildLeader'), '/guilds')
    case 'stolen': return row(from('stolen'), '/skill/thieving', { skill: skill('thieving', s.lvl) })
    case 'heist': return row(t(`thief.heists.${s.heist.id}.name`), '/skill/thieving', { skill: skill('thieving', s.heist.req.thieving) })
    case 'grace': return row(from('grace'), '/skill/agility', { price: from('marks', { n: s.price }), skill: skill('agility', s.lvl) })
    case 'shop': return row(from('shop'), '/shop', { price: from('gold', { n: s.price }) })
    case 'slayerShop': return row(from('slayerShop'), '/slayer', { price: from('points', { n: s.price }) })
    case 'towerShop': return row(from('towerShop'), '/tower', { price: from('tokens', { n: s.price }) })
    case 'monster': return row(s.monster.name, region(s.monster.id), { encounter: s.monster.id })
    case 'boss':
    case 'echo': return row(`${s.monster.name} · ${from(s.kind)}`, region(s.monster.id), { encounter: s.monster.id })
    case 'dungeon': return row(s.monster ? `${s.dungeon.name} · ${s.monster.name}` : from('dungeonChest', { name: s.dungeon.name }), region(s.dungeon.id), { encounter: s.dungeon.id })
    case 'weekly': return row(s.boss.name, '/weekly')
    case 'expedition': return row(s.expedition.name, '/tavern')
    case 'chest': return row(from('chest', { item: ITEMS[s.chest].name }), '/inventory', { item: s.chest })
    case 'mythic': {
      const d = s.drop
      const where = (key, args) => t(`mythic.where.${key}`, args)
      if (d.on === 'skill') return d.skill
        ? row(from('anyAction', { skill: SKILLS[d.skill].name }), `/skill/${d.skill}`)
        : row(where('anySkill'))
      if (d.tower) return row(where('tower'), '/tower')
      if (d.boss) return row(where('bosses'), '/combat')
      if (d.areas) return row(where('areas', { areas: d.areas.map(id => AREAS.find(a => a.id === id).name).join(', ') }), d.areas.length === 1 ? regionPath(d.areas[0]) : '/combat')
      return row(where(d.monsters ? 'dragons' : 'anyKill'), '/combat')
    }
    default: throw new Error(`Unmapped item source: ${s.kind}`)
  }
}

const data = {
  skills: entries(SKILLS), xp: XP_TABLE,
  actions: Object.entries(ACTIONS).flatMap(([skill, rows]) => rows.map(row => ({
    skill, ...row, section: t(row.group || 'groups.actions'), material: row.mat ? t(row.mat) : null,
  }))),
  items: ITEMS, areas: AREAS.map(area => ({ ...area, ...REGIONS[area.id] })),
  world: {
    width: MAP_W, height: MAP_H, land: [MAP_LAND, MAP_ISLAND],
    roads: AREAS.slice(1).map((a, index) => mapRoad(REGIONS[AREAS[index].id], REGIONS[a.id], index)),
    landmarks: LANDMARKS.map(row => ({ ...row, name: EN.world.landmarks[row.id] })),
  },
  bosses: BOSSES, dungeons: DUNGEONS,
  echoes: { bosses: ECHOES, interval: ECHO.mechEvery, bonus: ECHO_BONUS },
  styles: entries(COMBAT_STYLES), spells: SPELLS, fish: FISH_INFO, crops: Object.fromEntries(CROPS.map(c => [c.id, c])),
  roles: entries(ROLES), races: entries(RACES), origins: entries(ORIGINS), difficulties: entries(DIFFICULTIES),
  creator: {
    starterRole: STARTER_ROLE,
    randomName: t('creation.randomName'),
    talentTips: Object.fromEntries(TALENTS.filter(t => t.role || t.race).map(t => [t.id, talentTipText(t)])),
    itemTips: Object.fromEntries([...new Set([
      ...CREATOR_TOOLS,
      ...Object.values(ROLES).flatMap(r => [...r.equip, ...Object.keys(r.items)]),
      ...Object.values(ORIGINS).flatMap(o => Object.keys(o.items || {})),
    ])].map(id => [id, creatorItemTipContent(id)])),
    axes: RATING_AXES.map(axis => t(`creation.axes.${axis}`)),
    // JSON objects become sorted Rust maps; keep the authored display order separately.
    rewardOrder: Object.fromEntries(entries(ROLES).concat(entries(ORIGINS)).map(choice => [choice.id, {
      skills: Object.keys(choice.skills || {}), items: Object.keys(choice.items || {}),
    }])),
    roles: Object.fromEntries(entries(ROLES).map(r => [r.id, {
      style: `${t('creation.styleLabel')} ${t(`creation.styles.${roleCombat(r)}`)}`,
      ratings: RATING_AXES.map(axis => ROLE_RATINGS[r.id][axis]),
      perks: r.perks,
    }])),
    races: Object.fromEntries(entries(RACES).map(r => [r.id, {
      benefits: raceLines(r.id, true), tradeoffs: raceLines(r.id, false),
      traitName: t(`races.${r.id}.trait`), traitText: t(`races.${r.id}.traitText`),
    }])),
    difficulties: Object.fromEntries(entries(DIFFICULTIES).map(d => [d.id, {
      desc: t(`creation.diff.for.${d.id}`), facts: difficultyLines(d.id),
    }])),
    memories: Object.fromEntries(entries(ORIGINS).map(o => [o.id, t(`origins.${o.id}.memory`)])),
  },
  avatars: AVATARS, tints: TINTS,
  talents: TALENTS.map(t => ({ ...t, desc: t.desc(t.per), rankDescriptions: Array.from({ length: t.max }, (_, i) => t.desc(t.per * (i + 1))) })),
  attributes: entries(ATTRIBUTES), quests: QUESTS,
  heroGear: { equipment: entries(SLOTS), tools: entries(TOOL_TYPES), statLabels: STAT_LABELS },
  appearance: {
    titles: TITLES,
    avatars: [...AVATARS.map(id => ({ id })), ...EXTRA_AVATARS],
    tints: [...TINTS.map(id => ({ id })), ...EXTRA_TINTS],
  },
  monsterTraits: MONSTER_TRAITS, creatureMoves: CREATURE_MOVES, eliteMoves: ELITE_MOVES, bossMoves: BOSS_MECHS,
  moves: Object.fromEntries(Object.entries(MECHS).map(([id, rule]) => [id, { ...rule, ...EN.fighting.mechs[id] }])),
  chargeRules: { guardStance: GUARD_STANCE, guardTaken: GUARD_TAKEN, breakShare: BREAK_SHARE, fleeTime: FLEE_TIME, creatureBuffs: CREATURE_BUFFS },
  mythicDrops: MYTHIC_DROPS,
  statuses: Object.fromEntries(Object.entries(STATUSES).map(([id, rule]) => [id, { ...rule, ...EN.fighting.statuses[id] }])),
  traits: TRAITS, elites: ELITES, phases: BOSS_PHASES.map(row => ({ ...row, ...EN.fighting.phases[row.id] })),
  spellFx: SPELL_FX, abilities: Object.fromEntries(Object.entries(ABILITIES).map(([style, rows]) =>
    [style, rows.map(a => ({ ...a, name: t(`abilities.list.${a.id}`) }))])),
  buffs: BUFFS,
  weathers: WEATHERS, seasonMods: SEASON_MODS, nightMods: NIGHT_MODS,
  realm: {
    ...THREAT,
    levels: THREAT_LEVELS.map(level => ({ ...level, ...EN.realm.levels[level.id] })),
    effects: THREAT_EFFECT, overrun: CLEANSE.from, cleanse: CLEANSE.to,
    bounties: Object.fromEntries(AREAS.map(area => [area.id, CLEANSE.gold(area.recLvl)])),
  },
  resonance: RESONANCE, momentum: MOMENTUM, bonfire: BONFIRE,
  techniques: {
    vein: VEIN, fell: FELL, resonanceBonus: RESONANCE_BONUS, momentumCool: MOMENTUM_COOL,
    skills: Object.fromEntries(TECH_SKILLS.map(id => [id, {
      name: t(`techniques.${id}.name`), desc: t(`techniques.${id}.desc`),
    }])),
  },
  routines: { max: MAX_RULES, quickWait: QUICK_WAIT, manualPause: MANUAL_PAUSE, logSize: LOG_SIZE },
  guilds: {
    roles: ROLE_IDS, roleIcons: ROLE_ICONS, tiers: TIER_SPREAD, groups: GROUPS_BY, emblems: entries(Object.fromEntries(Object.entries(EMBLEMS).map(([id, icon]) =>
      [id, { icon, name: t(`guilds.emblems.${id}`) }]))), emblemsByRole: EMBLEMS_BY,
    groupNames: Object.fromEntries([...new Set(Object.values(GROUPS_BY).flat())].map(id => [id, t(`guilds.groups.${id}`)])),
    mottos: MOTTOS.map(id => t(`guilds.mottos.${id}`)), colors: COLORS, legacyPuzzles: PUZZLES,
    ranks: RANKS.map(row => ({ ...row, name: t(`guilds.ranks.${row.id}`) })),
    fees: FEES, roleSkills: ROLE_SKILLS,
    heroReq: FEES.map((_, tier) => guildRequirements({ focus: 'open', tier }).find(r => r.kind === 'hero')?.n || 1),
    totalReq: FEES.map((_, tier) => guildRequirements({ focus: 'open', tier }).find(r => r.kind === 'total')?.n || 0),
    skillReq: FEES.map((_, tier) => guildRequirements({ focus: 'warrior', tier }).find(r => r.kind === 'skill')?.n || 1),
    perks: Object.fromEntries([...ROLE_IDS, 'open'].map(role => [role, FEES.map((_, tier) =>
      guildPerk({ focus: role, roles: role === 'open' ? [] : [role], tier }, RANKS.length - 1))])),
    asks: Object.fromEntries([...ROLE_IDS, 'open'].map(role => [role, asksOf({ focus: role, roles: [role] })])),
    trialSize: TRIAL_SIZE, puzzleWait: PUZZLE_COOLDOWN, contractSlots: CONTRACT_SLOTS, contractPeriod: CONTRACT_PERIOD,
    contractSizes: CONTRACT_SIZES_LIST, swapCost: SWAP_COST, leaveCooldown: LEAVE_COOLDOWN, shop: GUILD_SHOP,
    outputs: Object.fromEntries(Object.keys(ACTIONS).map(skill => [skill, outputsOf(skill)])),
    affairs: entries(AFFAIRS).map(row => ({ ...row, name: EN.affairs.kinds[row.id].name, story: EN.affairs.kinds[row.id].intro })),
    affairsBy: AFFAIRS_BY, affairItems: AFFAIR_ITEMS, affairPeriod: AFFAIR_PERIOD, affairFirst: AFFAIR_FIRST,
    affairWait: AFFAIR_WAIT, affairTries: AFFAIR_TRIES, leadSize: LEAD_SIZE, hintCost: HINT_COST, hintCut: HINT_CUT, levelPay: LEVEL_PAY,
    balance: BALANCE, runeRecall: RUNE_RECALL, ringSymbols: RING_SYMBOLS,
    cipherMessages: CIPHER_MESSAGES.map(id => EN.affairs.messages[id]),
    cipherWords: CIPHER_WORDS.map(id => [EN.affairs.words[id], EN.affairs.wordsWith[id]]),
  },
  lodge: {
    slots: POSTERS, posterEvery: POSTER_EVERY, posterLasts: POSTER_LASTS, retry: BOUNTY_RETRY,
    stars: Object.values(STARS),
    traits: entries(BEAST_TRAITS).map(row => ({ ...row, name: t(`hunt.traits.${row.id}.name`), desc: t(`hunt.traits.${row.id}.desc`) })),
    epithets: entries(EPITHETS).map(row => ({ ...row, name: t(`hunt.epithets.${row.id}`) })),
    roamers: ROAMERS.map(row => ({ ...row, name: t(`hunt.roamers.${row.id}.name`), desc: t(`hunt.roamers.${row.id}.desc`) })),
    roamEvery: ROAM_EVERY, roamTracks: ROAM_TRACKS, roamHp: ROAM_HP, roamTiers: ROAM_TIERS, roamKill: ROAM_KILL,
    craftSkills: CRAFT_SKILLS, craftKinds: entries(CRAFT_KINDS), craftSuperior: CRAFT_SUPERIOR,
    craftXpBonus: CRAFT_XP_BONUS, craftSlayerShare: CRAFT_SLAYER_SHARE,
    perks: HUNT_PERKS.map(row => ({ ...row, name: t(`hunt.perks.${row.id}.name`), desc: t(`hunt.perks.${row.id}.desc`) })),
  },
  guildLeadership: {
    leaderPerk: LEADER_PERK, leaderPay: LEADER_PAY, sealShare: SEAL_SHARE, sealCap: SEAL_CAP,
    challengeMinutes: CHALLENGE_TASK, retry: DUEL_RETRY, forgeMinutes: FORGE_MINUTES, forgeLimit: FORGE_LIMIT,
    rejoinRep: REJOIN_REP, rejoinMult: REJOIN_REP_MULT, moves: DUEL_MOVES, natures: NATURES,
    fateOdds: FATE_ODDS, fallenReturn: FALLEN_RETURN, fallenRenown: FALLEN_RENOWN, fallenRumour: FALLEN_RUMOUR, fallenMerc: FALLEN_MERC,
  },
  league: {
    rewards: LEAGUE_REWARDS, rest: LEAGUE_REST, pace: LEAGUE_PACE, styles: LEAGUE_STYLES, burst: LEAGUE_BURST,
    shadows: LEAGUE_SHADOWS, shadow: LEAGUE_SHADOW, rivalEvery: RIVAL_EVERY, rivalWindow: RIVAL_WINDOW,
    rivalStrength: RIVAL_STRENGTH, fallenStrength: FALLEN_STRENGTH,
  },
  hall: {
    rooms: HALL_ROOMS.map(row => ({ ...row, name: EN.guilds.hall.rooms[row.id].name, desc: EN.guilds.hall.rooms[row.id].desc,
      effects: Array.from({ length: HALL_MAX + 1 }, (_, level) => ROOM_EFFECT[row.id](level, 0)) })),
    costs: Object.fromEntries([...ROLE_IDS, 'open'].map(focus => [focus, Array.from({ length: HALL_MAX }, (_, level) => hallRoomCost({ focus }, level))])),
    storeHours: HALL_STORE_HOURS, workshopRate: WORKSHOP_RATE, memberMax: MEMBER_MAX_LEVEL, hours: JOB_HOURS, share: MEMBER_SHARE,
    haul: GREAT_HAUL, traits: MEMBER_TRAITS, traitIds: HALL_TRAITS, tierUp: TIER_UP, renown: RENOWN,
    workshop: Object.fromEntries([...ROLE_IDS, 'open'].map(role => [role, changingLevels(G => workshopItem(G, role))])),
    jobs: Object.fromEntries([...ROLE_IDS, 'open'].map(role => [role, changingLevels(G => jobYield(G, role))])),
  },
  fishing: { baits: entries(BAITS), masteryLuck: MASTERY_LUCK, scenes: Object.fromEntries(WATERS.map(w => [w.id, w.scene])) },
  aether: {
    minimum: ASCEND_MIN_TOTAL, livesKept: LIVES_KEPT, trialShards: TRIAL_SHARDS, frailHp: FRAIL_HP, legacyXp: LEGACY_XP,
    trials: TRIALS.map(row => ({ ...row, name: t(`trials.list.${row.id}.name`), desc: t(`trials.list.${row.id}.rule`) })),
    branches: BRANCHES, upgrades: UPGRADES, tierGate: TIER_GATE, oathGate: OATH_GATE, socketGate: SOCKET_GATE,
    crowns: CROWNS, crownCost: CROWN_COST, crownStep: CROWN_STEP, keystones: KEYSTONES, oaths: OATHS,
    freeRespec: FREE_RESPEC_MS, respecKeep: RESPEC_KEEP, oneCraft: ONE_CRAFT,
    gemRarities: GEM_RARITIES.map(id => ({ id, power: GEM_POWER[id], count: GEM_AFFIX_COUNT[id], salvage: GEM_SALVAGE[id],
      reroll: GEM_REROLL[id], upgrade: GEM_UPGRADE[id] })), gemAffixes: GEM_AFFIXES, gemUniques: GEM_UNIQUES, gemsMax: GEMS_MAX,
    pacts: PACTS, pactShards: PACT_SHARDS, milestones: LIFE_MILESTONES, mementoMax: MEMENTO_MAX, recordBonus: RECORD_BONUS,
    ascendancies: ASCENDANCIES, ascPointsPerTrial: ASC_POINTS_PER_TRIAL, ascNodes: ASC_NODES,
  },
  thief: {
    maxHeat: THIEF_HEAT, heatDecay: HEAT_DECAY, heatFail: HEAT_FAIL, heatOnFail: HEAT_ON_FAIL,
    jailAt: CAUGHT_FROM, jailSlope: jailChance(CAUGHT_FROM + 1),
    actions: Object.fromEntries(ACTIONS.thieving.map(a => [a.id, heatGain(a)])),
    levels: Array.from({ length: 100 }, (_, n) => ({ jail: jailTime(n), bribe: bribeCost(n), informant: informantCost(n) })),
    stolen: STOLEN, stolenChance: STOLEN_CHANCE, stages: HEIST_STAGES, gearChance: GEAR_CHANCE,
    heists: HEISTS.map(h => ({ ...h, name: t(`thief.heists.${h.id}.name`), desc: t(`thief.heists.${h.id}.desc`) })),
  },
  festivals: {
    seasons: FESTIVALS.map(f => ({ ...f, shop: shopFor(f) })),
    fairs: entries(FAIRS).map(f => ({ ...f, name: t(`festival.fairs.${f.id}.name`), desc: t(`festival.fairs.${f.id}.rule`,
      { x: f.id === 'tower_rush' ? TOWER_RUSH_MULT : OMEN_NIGHT_MULT }) })),
    tokens: TOKENS, track: TRACK, fairTrack: FAIR_REWARDS, market: MARKET,
    towerMult: TOWER_RUSH_MULT, omenMult: OMEN_NIGHT_MULT,
    bloomCrop: BLOOM_CROP, bloomScore: BLOOM_SCORE, freeSeeds: FREE_SEEDS,
    logValue: LOG_VALUE, bonfireLevels: BONFIRE_LEVELS, bonfireTokens: BONFIRE_TOKENS,
    sunfish: SUNFISH, standRequests: STAND_REQUESTS, standReward: STAND_REWARD, giant: GIANT,
    wraith: { ...WRAITH, name: t('festival.wraith') }, gifts: GIFTS, giftPoints: GIFT_POINTS,
  },
  farm: {
    soil: entries(SOIL), bountiful: BOUNTIFUL_CHANCE, pests: PEST_CHANCE, scarecrow: SCARECROW_GUARD,
    shooXp: SHOO_XP, hybrids: HYBRIDS, hybridChance: HYBRID_CHANCE,
    buildings: Object.entries(BUILDINGS).map(([id, { cost, max, ...b }]) => ({
      id, ...b, name: t(`farm.buildings.${id}.name`), costs: Array.from({ length: max }, (_, level) => cost(level)),
    })),
    flowers: FLOWERS, seasonBonus: SEASON_BONUS, seasons: FAVOURITE_SEASON,
  },
  weekly: {
    bosses: WEEKLY_BOSSES, minimumLevel: WEEKLY_MIN_CL, resistance: RESIST_MULT, enrageEvery: ENRAGE_EVERY,
    enrageStep: ENRAGE_STEP, attemptTime: ATTEMPT_TIME, mechanics: MECHANICS,
    milestones: MILESTONES.map((fraction, i) => ({ fraction, ...milestoneReward(i, 1) })),
  },
  omens: {
    signs: OMENS.map(o => ({ ...o, hint: EN.omens.hints[o.id], lore: EN.events[o.id].lore, tint: RARITY_TINT[o.rarity] })),
    chance: OMEN_CHANCE_PER_MIN, signTime: SIGN_TIME, offeringCost: OFFERING_COST, offeringChance: OFFERING_CHANCE_PER_MIN,
    aetherChance: AETHER_OMENS, wishLimit: WISH_LIMIT,
    boons: BOONS.map(b => ({ ...b, name: t(`omens.boons.${b.id}.name`) })), wishes: WISHES,
    caravan: CARAVAN_POOL, creatures: ['gilded_goblin', 'rift_horror'].map(id => {
      const m = omenMonster(id, 1)
      return { ...m, name: m.name, desc: t(`omens.creatures.${id}Desc`) }
    }),
  },
  forge: {
    seal: SEAL_ITEM, heatMax: HEAT_MAX, heatBonus: HEAT_BONUS, fuseCount: FUSE_COUNT,
    qualities: RELIC_QUALITIES.map(id => ({ id, name: t(`omens.rarity.${id}`), weight: QUALITY[id].weight })),
    bases: RELICS.map(r => ({ id: r.id, name: t(`relics.${r.id}`), icon: r.icon })),
    reforge: REFORGE_COST, fuse: FUSE_COST, reshape: RESHAPE_COST,
    slots: ENCHANT_SLOTS, enchantPerLevel: ENCHANT_PER_LEVEL, protectItem: PROTECT_ITEM,
    enchants: Array.from({ length: ENCHANT_MAX }, (_, level) => {
      const costs = { enchantLevel: () => level, mod: () => 0 }
      return { ...meta.enchantCost.call(costs), chance: meta.enchantChance.call(costs), risky: meta.enchantRisky.call(costs) }
    }),
  },
  shop: SHOP, gemIds: GEMS.map(g => g.id), cropsInOrder: CROPS.map(c => c.id), nameSyllables: NAME_SYLLABLES,
  itemCategories: Object.fromEntries(Object.keys(ITEMS).map(id => [id, itemCategory(id)])),
  bagGroups: CATEGORY_GROUPS.map(g => ({
    id: g.id, icon: g.icon, name: t(`inventory.groups.${g.id}`),
    categories: g.cats.map(id => ({ id, name: t(`inventory.cats.${id}`), icon: CATEGORY_ICON[id] })),
  })),
  itemSources: Object.fromEntries(Object.keys(ITEMS).flatMap(id => {
    const rows = sourcesOf(id)
    return rows.length ? [[id, rows.map(bagSource)]] : []
  })),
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
      goalRoute: c.act !== 'festivals' && !c.ending && c.hint !== 'firstOmen' ? storyGoalPath(c.hint) : undefined,
    })),
    people: CHARACTERS.map(p => ({ ...p, ...EN.journal.people[p.id], lines: (TALKS[p.id] || []).map(l => ({
      id: l.id, text: EN.journal.talk[p.id]?.[l.id],
    })) })),
    memories: MEMORIES.map(row => ({ ...row, ...EN.journal.memories[row.id] })),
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
