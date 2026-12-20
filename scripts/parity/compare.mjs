import assert from 'node:assert/strict'

export const SCHEMA = 1
const plain = value => value !== null && typeof value === 'object' && !Array.isArray(value)
const owns = (obj, key) => Object.hasOwn(obj, key)
const pathPart = key => String(key).replaceAll('~', '~0').replaceAll('/', '~1')

export function compare(expected, actual) {
  assert.equal(expected?.schema, SCHEMA, 'Unsupported expected report schema')
  assert.equal(actual?.schema, SCHEMA, 'Unsupported actual report schema')
  assert.ok(['behavior', 'content'].includes(expected.kind), 'Unknown report kind')
  assert.equal(actual.kind, expected.kind, 'Cannot compare different report kinds')
  assert.ok(plain(expected.results) && plain(actual.results), 'Both reports must have a results object')
  assert.ok(Object.keys(expected.results).length > 0, 'Expected report has no evidence')
  if (expected.kind === 'behavior') {
    for (const report of [expected, actual]) for (const [id, checkpoints] of Object.entries(report.results)) {
      assert.ok(plain(checkpoints) && Object.keys(checkpoints).length, `${id} has no checkpoints`)
      for (const [point, fields] of Object.entries(checkpoints)) assert.ok(plain(fields) && Object.keys(fields).length, `${id}/${point} has no observed fields`)
    }
  }

  const diffs = []
  function visit(left, right, path) {
    if (left === right) return
    if ((plain(left) && plain(right)) || (Array.isArray(left) && Array.isArray(right))) {
      const keys = new Set([...Object.keys(left), ...Object.keys(right)])
      for (const key of keys) {
        const at = `${path}/${pathPart(key)}`
        if (!owns(right, key)) diffs.push({ path: at, type: 'missing', expected: left[key] })
        else if (!owns(left, key)) diffs.push({ path: at, type: 'unexpected', actual: right[key] })
        else visit(left[key], right[key], at)
      }
    } else diffs.push({ path, type: 'changed', expected: left, actual: right })
  }
  visit(expected.results, actual.results, '')
  return diffs
}

export function formatDifference(diff) {
  const show = value => {
    const text = JSON.stringify(value)
    return text.length > 180 ? text.slice(0, 180) + '…' : text
  }
  if (diff.type === 'missing') return `${diff.path}: missing (expected ${show(diff.expected)})`
  if (diff.type === 'unexpected') return `${diff.path}: unexpected ${show(diff.actual)}`
  return `${diff.path}: expected ${show(diff.expected)}, got ${show(diff.actual)}`
}
