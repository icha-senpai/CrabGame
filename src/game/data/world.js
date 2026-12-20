/* =========================================================
   WORLD — the realm as places. Every region on the map holds its creatures (each one in a place of
   its own), its dungeon and its world bosses, and fights happen on the page of their region.
   Coordinates use the shared map's intrinsic dimensions.
   ========================================================= */
import { AREAS, BOSSES, DUNGEONS } from './combat.js'
import { ECHOES } from './echoes.js'

export const MAP_W = 2000
export const MAP_H = 1200
export const MAP_LAND = 'M90,1010 C40,860 120,700 150,560 C180,400 230,300 330,250 C450,190 560,230 660,200 C780,160 900,210 1000,170 C1100,120 1240,150 1330,230 C1420,300 1520,330 1620,360 C1760,400 1900,430 1930,560 C1960,700 1880,800 1830,900 C1770,1020 1640,1080 1500,1060 C1380,1045 1290,1090 1170,1080 C1040,1070 940,1110 820,1100 C640,1090 500,1140 360,1120 C240,1105 130,1110 90,1010 Z'
export const MAP_ISLAND = 'M1560,230 C1560,150 1640,95 1730,100 C1820,105 1880,160 1870,230 C1860,290 1790,320 1720,315 C1630,310 1560,290 1560,230 Z'
export function mapRoad(from, to, index) {
  const bend = index % 2 ? 70 : -70
  return `M${from.x},${from.y} Q${(from.x + to.x) / 2 + bend},${(from.y + to.y) / 2 - bend * 0.7} ${to.x},${to.y}`
}

// x, y: where the region sits on the board · dungeon: the one in this region · bosses: the world bosses that live here
export const REGIONS = {
  meadow: { x: 330, y: 930, dungeon: 'goblin_warren', bosses: [] },
  forest: { x: 610, y: 790, bosses: ['goblin_king'] },
  caves: { x: 420, y: 520, dungeon: 'crypt', bosses: ['troll_lord'] },
  swamp: { x: 800, y: 470, dungeon: 'serpent_temple', bosses: ['kraken'] },
  ruins: { x: 1040, y: 760, bosses: ['necromancer'] },
  peaks: { x: 1130, y: 330, dungeon: 'frost_keep', bosses: [] },
  lair: { x: 1400, y: 560, dungeon: 'dragon_vault', bosses: ['ancient_dragon'] },
  abyss: { x: 1560, y: 900, bosses: [] },
  void: { x: 1760, y: 560, dungeon: 'void_sanctum', bosses: ['void_emperor'] },
  celestial: { x: 1720, y: 200, bosses: ['aether_sovereign'] },
}
// Places of the realm that are not regions: each one has a screen of its own
export const LANDMARKS = [
  { id: 'town', icon: 'family-house', x: 175, y: 1045, to: '/tavern' },
  { id: 'tower', icon: 'stone-tower', x: 230, y: 700, to: '/tower' },
  { id: 'weekly', icon: 'crowned-skull', x: 860, y: 1030, to: '/weekly' },
]
export const REGION_IDS = AREAS.map(a => a.id)
export const AREA_MAP = Object.fromEntries(AREAS.map(a => [a.id, a]))

// Which region anything that can be fought belongs to: creatures, dungeons, their bosses, world bosses and echoes
export const REGION_OF = {}
for (const a of AREAS) for (const m of a.monsters) REGION_OF[m.id] = a.id
for (const [id, r] of Object.entries(REGIONS)) {
  if (r.dungeon) {
    REGION_OF[r.dungeon] = id
    REGION_OF[DUNGEONS.find(d => d.id === r.dungeon).boss.id] = id
  }
  for (const b of r.bosses) REGION_OF[b] = id
}
for (const e of ECHOES) REGION_OF[e.id] = REGION_OF[e.echoOf]

export const regionDungeon = id => DUNGEONS.find(d => d.id === REGIONS[id]?.dungeon) || null
export const regionBosses = id => (REGIONS[id]?.bosses || []).map(b => BOSSES.find(x => x.id === b))
export const regionEchoes = id => ECHOES.filter(e => REGIONS[id]?.bosses.includes(e.echoOf))
export const regionPath = id => '/combat/' + id

// The region a fight is taking place in, or null for fights that have their own screen (tower, omens…)
export function regionOfActivity(act) {
  if (act?.type !== 'combat' || !['area', 'boss', 'dungeon'].includes(act.kind)) return null
  return REGION_OF[act.target] || null
}

// Where each step of the story is followed up, for the journal's hints that point at the map
export const STORY_REGION = {
  forest: 'forest', warrenChief: 'meadow', caves: 'caves', swamp: 'swamp', naga: 'swamp', ruins: 'ruins', crypt: 'caves',
  necromancer: 'ruins', queen: 'ruins', peaks: 'peaks', stillVillage: 'peaks', winterQueen: 'peaks', lair: 'lair', wyrm: 'lair',
  iceFire: 'lair', abyss: 'abyss', maze: 'abyss', demon: 'abyss', ancient: 'lair', bottom: 'abyss', twoCrowns: 'abyss',
  void: 'void', warden: 'void', emperor: 'void', spire: 'celestial', sovereign: 'celestial',
}

const STORY_GOAL_ROUTE = { firstQuest: '/quests', abyssGates: '/quests', smithing: '/skill/smithing', coldIron: '/skill/smithing', guild: '/guilds', crownWhole: '/crown' }
export const storyGoalPath = hint => STORY_GOAL_ROUTE[hint] || (STORY_REGION[hint] ? regionPath(STORY_REGION[hint]) : '/combat')
