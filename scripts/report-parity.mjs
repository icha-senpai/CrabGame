// Read-only evidence from the reviewed browser checkout. Not a runtime importer.
import { readFileSync } from 'node:fs'
import { dirname, relative, resolve, sep } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const display = file => relative(root, file).split(sep).join('/')
const read = file => readFileSync(file, 'utf8')
const unique = (label, rows) => {
  if (!rows.length || new Set(rows.map(r => r.id)).size !== rows.length) throw new Error(`Empty or duplicate ${label} IDs`)
  return rows
}
const fields = (row, keys) => Object.fromEntries(keys.filter(k => k in row).map(k => [k, row[k]]))
const board = row => fields(row, ['id', 'icon', 'tint', 'hp', 'att', 'def', 'maxHit', 'speed', 'gold', 'drops', 'boss', 'weak', 'reqQuest', 'respawn', 'recLvl', 'dungeon', 'echoOf'])

async function progression() {
  const { QUESTS, ACHIEVEMENTS, QUEST_STATS } = await import('../src/game/data/progression.js')
  const { CHAPTERS, ACTS, CHARACTERS, MEMORIES, RUMORS, TALKS } = await import('../src/game/data/journal.js')
  const { ITEMS } = await import('../src/game/data/items.js')
  const { SKILLS } = await import('../src/game/data/skills.js')
  const { MONSTERS } = await import('../src/game/data/combat.js')
  await import('../src/game/data/actions.js')
  const quests = unique('quest', QUESTS).map(q => fields(q, ['id', 'icon', 'req', 'obj', 'reward']))
  const keys = new Set(quests.map(q => q.id))
  const skillIds = new Set(Object.keys(SKILLS))
  const monsterIds = new Set(Object.values(MONSTERS).map(m => m.id))
  for (const { id, req, obj, reward } of quests) {
    const requireKey = (ok, ref) => { if (!ok) throw new Error(`Quest ${id}: unresolved ${ref}`) }
    for (const k of req.quests || []) requireKey(keys.has(k), k)
    for (const k of [...Object.keys(req.levels || {}), ...Object.keys(reward.xp || {})]) requireKey(skillIds.has(k), k)
    for (const k of Object.keys(reward.items || {})) requireKey(ITEMS[k], k)
    for (const o of obj) {
      if (o.type === 'item') requireKey(ITEMS[o.item], o.item)
      else if (o.type === 'kill') requireKey(monsterIds.has(o.monster), o.monster)
      else if (o.type === 'level') requireKey(skillIds.has(o.skill), o.skill)
      else if (o.type === 'stat' || o.type === 'reach') requireKey(QUEST_STATS[o.key], o.key)
      else requireKey(o.type === 'tower' || o.type === 'slayer', o.type)
    }
  }
  return {
    quests,
    achievements: unique('achievement', ACHIEVEMENTS).map(a => fields(a, ['id', 'icon', 'gold'])),
    chapters: unique('chapter', CHAPTERS).map(c => fields(c, ['id', 'act', 'hint', 'icon', 'ending'])),
    acts: ACTS, people: CHARACTERS, memories: MEMORIES,
    rumorIds: RUMORS.map(r => r.id), talkIds: Object.fromEntries(Object.entries(TALKS).map(([id, talks]) => [id, talks.map(t => t.id)])),
  }
}

async function bosses() {
  const { BOSSES, DUNGEONS } = await import('../src/game/data/combat.js')
  const { BOSS_MECHS, MECHS, BOSS_PHASES, TRAITS, MONSTER_TRAITS, CREATURE_MOVES, ELITE_MOVES, CREATURE_BUFFS, GUARD_TAKEN, BREAK_SHARE } = await import('../src/game/data/fighting.js')
  const { ECHO, ECHOES, ECHO_BONUS } = await import('../src/game/data/echoes.js')
  const { MECHANICS, WEEKLY_BOSSES, MILESTONES, WEEKLY_MIN_CL, ATTEMPT_TIME, RESIST_MULT, ENRAGE_EVERY, ENRAGE_STEP } = await import('../src/game/data/weekly.js')
  const { GUARDIANS, TOWER_AFFIXES } = await import('../src/game/data/tower.js')
  const { DUEL_MOVES } = await import('../src/game/data/guilds.js')
  const boss = b => ({ ...board(b), moves: BOSS_MECHS[b.echoOf || b.id], traits: MONSTER_TRAITS[b.id] || [] })
  unique('normal boss', [...BOSSES, ...DUNGEONS.map(d => d.boss)])
  for (const b of [...BOSSES, ...DUNGEONS.map(d => d.boss), ...ECHOES]) {
    if (!boss(b).moves?.every(m => MECHS[m])) throw new Error(`Unknown move list for ${b.id}`)
  }
  for (const b of unique('weekly boss', WEEKLY_BOSSES)) {
    if (!MECHANICS[b.mechanic]) throw new Error(`Unknown weekly mechanic for ${b.id}`)
  }
  return {
    world: BOSSES.map(boss), dungeons: DUNGEONS.map(d => ({ ...fields(d, ['id', 'icon', 'recLvl', 'reqQuest', 'rooms', 'chest']), boss: boss(d.boss) })),
    echoes: ECHOES.map(boss), echoScale: ECHO, echoBonus: ECHO_BONUS,
    phases: BOSS_PHASES, moves: MECHS, traits: TRAITS, ordinaryMoves: CREATURE_MOVES, eliteMoves: ELITE_MOVES, creatureBuffs: CREATURE_BUFFS,
    guardTaken: GUARD_TAKEN, breakShare: BREAK_SHARE, guildDuelMoves: DUEL_MOVES, guardians: GUARDIANS, towerAffixes: TOWER_AFFIXES,
    weekly: {
      bosses: WEEKLY_BOSSES.map(b => ({ ...fields(b, ['id', 'icon', 'tint', 'weak', 'resist', 'mechanic', 'trophy']), traits: MONSTER_TRAITS[b.id] || [] })),
      mechanics: MECHANICS, milestones: MILESTONES, minCombatLevel: WEEKLY_MIN_CL, attemptTime: ATTEMPT_TIME,
      resistMult: RESIST_MULT, enrageInterval: ENRAGE_EVERY, enrageMultiplier: ENRAGE_STEP,
    },
  }
}

async function ui(pathFilter) {
  const { parse } = await import('vue/compiler-sfc')
  const router = read(resolve(root, 'src/router.js'))
  const routes = [...router.matchAll(/path: '([^']+)', name: '([^']+)', component: \(\) => import\('\.\/([^']+\.vue)'\)/g)]
    .map(([, path, name, file]) => ({ id: name, path, file: `src/${file}` }))
  if (routes.length !== [...router.matchAll(/import\('\.\/views\//g)].length) throw new Error('Unmapped lazy route')
  unique('route', routes)
  const screens = [
    { id: 'shell', file: 'src/App.vue' },
    { id: 'title', file: 'src/components/TitleScreen.vue' },
    { id: 'creator', file: 'src/components/CharacterCreation.vue' },
    ...routes,
  ].filter(r => !pathFilter || r.id === pathFilter)
  if (!screens.length) throw new Error(`Unknown screen: ${pathFilter}`)

  const sources = {}
  function scan(file) {
    const id = display(file)
    if (sources[id]) return
    const text = read(file)
    const { descriptor, errors } = parse(text, { filename: id })
    if (errors.length) throw new Error(`${id}: ${errors.map(e => e.message || e).join('; ')}`)
    const template = descriptor.template
    if (!template?.ast) throw new Error(`Missing Vue template AST: ${id}`)
    const script = descriptor.scriptSetup || descriptor.script
    const children = [...(script?.content || '').matchAll(/(?:from\s*|import\(\s*)['"](\.[^'"]+\.vue)['"]/g)]
      .map(([, child]) => resolve(dirname(file), child))
    const nodes = []
    const row = { script: script && [script.loc.start.line, script.loc.end.line], children: [...new Set(children.map(display))], nodes }
    sources[id] = row

    function visit(node, parent = null) {
      if (node.tag) {
        const line = node.loc.start.line
        const attributes = node.props.map(p => p.loc.source)
        // Record nesting, sibling conditional arms and slot scopes, not just the click string.
        // Absolute source lines come from compiler-sfc's padded full-file template AST.
        const index = nodes.length
        nodes.push({ tag: node.tag, line, parent, attributes })
        for (const child of node.children || []) visit(child, index)
      } else {
        for (const child of node.children || []) visit(child, parent)
      }
    }
    visit(template.ast)
    for (const child of children) scan(child)
  }
  for (const screen of screens) scan(resolve(root, screen.file))
  return { screens, sources }
}

export { progression, bosses }

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const [kind, screen] = process.argv.slice(2)
  const report = kind === 'progression' ? await progression()
    : kind === 'bosses' ? await bosses()
      : kind === 'ui' ? await ui(screen) : null
  if (!report) {
    console.error('Usage: node scripts/report-parity.mjs progression | bosses | ui [screen-id]')
    process.exitCode = 1
  } else {
    console.log(JSON.stringify(report, null, 2))
  }
}
