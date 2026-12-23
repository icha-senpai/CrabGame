import { DIFFICULTIES } from '../game/data/character.js'
import { RACES } from '../game/data/races.js'
import { t } from '../i18n/index.js'
import { modText } from '../i18n/mods.js'
import { G, newState } from '../game/engine.js'
import { itemTipContent } from './tips.js'

export const CREATOR_TOOLS = ['bronze_pickaxe', 'bronze_axe', 'rod']

export function creatorItemTipContent(id) {
  // A draft isn't a saved hero. Don't pull equipment, quantities, calendar
  // effects or a rotating market from the last hero who was played.
  const preview = Object.assign(Object.create(G), {
    s: newState(), tickCache: null, weatherMods: () => 0, festivalMods: () => 0, marketMult: () => 1,
  })
  return itemTipContent(id, null, preview)
}

export function talentTipText(talent) {
  return t('talents.perRank', { effect: modText(talent.mod, talent.per) })
}

// Shared with the native content exporter: these facts are derived from the
// same rules, not a second description of how each choice works.
export function raceLines(id, positive) {
  const race = RACES[id]
  const hp = race.hpPct
  return [
    ...Object.entries(race.bonus).filter(([key, v]) => (v > 0) === positive && key !== race.traitKey).map(([key, v]) => modText(key, v)),
    ...(hp && (hp > 0) === positive ? [t(hp > 0 ? 'races.hpUp' : 'races.hpDown', { n: Math.round(Math.abs(hp) * 100) })] : []),
  ]
}

export function difficultyLines(id) {
  const df = DIFFICULTIES[id]
  const cmp = (v, key) => t(`creation.diff.${key}.${v > 1 ? 'more' : v < 1 ? 'less' : 'same'}`, { n: Math.round(Math.abs(v - 1) * 100) })
  return [
    t(`creation.diff.pace.${id}`),
    cmp(df.monster, 'monsters'),
    cmp(df.gold, 'gold'),
    df.offline >= 1 ? t('creation.diff.offline.full') : t('creation.diff.offline.part', { n: Math.round(df.offline * 100) }),
    df.death ? t('creation.diff.death.some', { n: Math.round(df.death * 100) }) : t('creation.diff.death.none'),
  ]
}
