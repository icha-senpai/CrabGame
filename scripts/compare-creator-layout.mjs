// Compare GPUI client-area geometry with the Edge creator viewport.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'

const [edgePath, nativePath] = process.argv.slice(2)
assert.ok(edgePath && nativePath, 'Usage: node scripts/compare-creator-layout.mjs <observations.json> <creator-layout.json>')
const json = async path => JSON.parse((await readFile(path, 'utf8')).replace(/^\uFEFF/, ''))
const edge = new Map((await json(edgePath)).snapshots.filter(shot => shot.layout).map(shot => [shot.id, shot]))
const native = await json(nativePath)
const deltas = []
for (const id of ['creator-class', 'creator-race', 'creator-appearance', 'creator-difficulty', 'creator-origin',
  'creator-begin', 'creator-narrow', 'creator-class-light', 'creator-appearance-light', 'creator-begin-light']) {
  const reference = edge.get(id), desktop = native[id]
  assert.ok(reference && desktop, `Missing matching captures for ${id}`)
  assert.equal(desktop.width, reference.width, `${id} viewport width`)
  assert.equal(desktop.height, reference.height, `${id} viewport height`)
  for (const panel of ['wizard', 'sheet']) {
    const delta = Object.fromEntries(['x', 'y', 'width', 'height'].map(key => [
      key, Math.round((desktop[panel][key] - reference.layout[panel][key]) * 10) / 10,
    ]))
    assert.ok(Math.abs(delta.x) <= 2, `${id} ${panel} horizontal position: ${delta.x}px`)
    assert.ok(Math.abs(delta.width) <= 2, `${id} ${panel} width: ${delta.width}px`)
    if (id !== 'creator-narrow') assert.ok(Math.abs(delta.y) <= 2, `${id} ${panel} desktop top: ${delta.y}px`)
    deltas.push({ id, panel, ...delta })
  }
}
console.table(deltas)
console.log('Panel widths, horizontal alignment and desktop top edges verified. Height and compact top deltas are reported, not treated as pixel parity.')
