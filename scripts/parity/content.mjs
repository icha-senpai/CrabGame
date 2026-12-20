import assert from 'node:assert/strict'
import { bosses, progression } from '../report-parity.mjs'
import { ACTIONS } from '../../src/game/data/actions.js'
import { ITEMS } from '../../src/game/data/items.js'
import { SKILLS, XP_TABLE, MAX_LEVEL } from '../../src/game/data/skills.js'
import { AREAS } from '../../src/game/data/combat.js'
import { REGIONS, LANDMARKS, REGION_OF } from '../../src/game/data/world.js'
import { TOOL_TYPES } from '../../src/game/data/character.js'
import '../../src/game/data/omens.js' // Materializes the generated relic item rows.

const localized = new Set(['name', 'desc', 'giver'])
function dataOnly(value, path) {
  if (value === null || ['boolean', 'string'].includes(typeof value)) return value
  if (typeof value === 'number') {
    assert.ok(Number.isFinite(value), `Non-finite value at ${path}`)
    return value
  }
  if (Array.isArray(value)) return value.map((x, i) => dataOnly(x, `${path}/${i}`))
  assert.ok(value && Object.getPrototypeOf(value) === Object.prototype, `Non-data value at ${path}`)
  const entries = []
  for (const key of Object.keys(value)) {
    const descriptor = Object.getOwnPropertyDescriptor(value, key)
    // Presentation is localized independently. Do not discard any unknown function/getter.
    if (descriptor.get && localized.has(key)) continue
    assert.ok(!descriptor.get, `Unexpected getter at ${path}/${key}`)
    if (descriptor.value === undefined || (key === 'nameFn' && typeof descriptor.value === 'function')) continue
    entries.push([key, dataOnly(descriptor.value, `${path}/${key}`)])
  }
  return Object.fromEntries(entries)
}

export async function content() {
  const requireItem = (id, at) => assert.ok(Object.hasOwn(ITEMS, id), `${at}: unknown item ${id}`)
  const actionRows = {}
  for (const [skill, list] of Object.entries(ACTIONS)) {
    assert.ok(Object.hasOwn(SKILLS, skill), `Unknown action skill ${skill}`)
    const rows = {}
    for (const a of list) {
      const path = `actions/${skill}/${a.id}`
      assert.ok(!Object.hasOwn(rows, a.id), `Duplicate ${path}`)
      for (const id of [...Object.keys(a.in), ...Object.keys(a.out), ...Object.keys(a.catch || {}), ...(a.extra || []).map(d => d.item)]) requireItem(id, path)
      if (a.tool) assert.ok(Object.hasOwn(TOOL_TYPES, a.tool.type), `${path}: unknown tool type ${a.tool.type}`)
      rows[a.id] = dataOnly(a, path)
    }
    actionRows[skill] = { order: list.map(a => a.id), records: rows }
  }
  for (const area of AREAS) {
    assert.ok(Object.hasOwn(REGIONS, area.id), `Unknown region ${area.id}`)
    for (const m of area.monsters) for (const drop of m.drops) requireItem(drop.item, m.id)
  }
  const encounter = await bosses()
  for (const m of [...encounter.world, ...encounter.echoes, ...encounter.dungeons.map(d => d.boss)]) {
    for (const drop of m.drops) requireItem(drop.item, m.id)
  }
  for (const d of encounter.dungeons) for (const drop of d.chest) requireItem(drop.item, d.id)
  for (const w of encounter.weekly.bosses) requireItem(w.trophy, w.id)
  const skillData = dataOnly(SKILLS, 'skills')
  const items = dataOnly(ITEMS, 'items')
  for (const [id, item] of Object.entries(items)) if (item.base) requireItem(item.base, id)
  return {
    items,
    actions: actionRows,
    skills: { order: Object.keys(SKILLS), records: skillData, max: MAX_LEVEL, xp: dataOnly(XP_TABLE.slice(1, MAX_LEVEL + 1), 'skill-xp') },
    areas: dataOnly(AREAS, 'areas'),
    world: { regionOrder: Object.keys(REGIONS), regions: REGIONS, landmarks: LANDMARKS, regionOf: REGION_OF },
    encounters: encounter,
    progression: await progression(),
  }
}
