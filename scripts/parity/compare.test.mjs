import assert from 'node:assert/strict'
import test from 'node:test'
import { compare, formatDifference } from './compare.mjs'

const report = checkpoints => ({ schema: 1, kind: 'behavior', results: { 'quest.turn-in': { paid: checkpoints } } })

test('ignores object insertion order but not ordered events', () => {
  const expected = report({ gold: 150, events: [{ id: 'quest' }, { id: 'journal' }] })
  assert.deepEqual(compare(expected, report({ events: [{ id: 'quest' }, { id: 'journal' }], gold: 150 })), [])
  assert.deepEqual(compare(expected, report({ gold: 150, events: [{ id: 'journal' }, { id: 'quest' }] })).map(d => d.path), [
    '/quest.turn-in/paid/events/0/id', '/quest.turn-in/paid/events/1/id',
  ])
})

test('names the missing fields, unexpected fields and exact payout mismatch', () => {
  const diffs = compare(report({ gold: 150, ore: null }), report({ gold: 151, gift: 1 }))
  assert.deepEqual(diffs.map(formatDifference), [
    '/quest.turn-in/paid/gold: expected 150, got 151',
    '/quest.turn-in/paid/ore: missing (expected null)',
    '/quest.turn-in/paid/gift: unexpected 1',
  ])
})

test('refuses schema or kind mismatch and vacuous evidence', () => {
  const a = report({ gold: 150 })
  assert.throws(() => compare(a, { ...a, schema: 2 }), /schema/)
  assert.throws(() => compare(a, { ...a, kind: 'content' }), /different report kinds/)
  assert.throws(() => compare({ ...a, results: {} }, { ...a, results: {} }), /no evidence/)
  assert.throws(() => compare(a, report({})), /no observed fields/)
})
