// Compare gameplay evidence without a dev server, native client, or real player storage.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { Worker } from 'node:worker_threads'
import { cases } from './parity/cases.mjs'
import { compare, formatDifference, SCHEMA } from './parity/compare.mjs'

const baseline = new URL('../docs/parity/baselines/behavior.json', import.meta.url)
const refModule = new URL('./parity/reference.mjs', import.meta.url)
const read = async file => JSON.parse(await readFile(file, 'utf8'))
const print = value => console.log(JSON.stringify(value, null, 2))
const [mode = 'verify', ...args] = process.argv.slice(2)
const modes = 'list | plan [id-prefix] | capture [id-prefix] | verify [id-prefix] | content | compare <expected.json> <actual.json>'

function select(filter) {
  const found = filter ? cases.filter(c => c.id === filter || c.id.startsWith(`${filter}.`)) : cases
  assert.ok(found.length > 0, `No scenarios match ${filter}`)
  assert.equal(new Set(found.map(c => c.id)).size, found.length, 'Duplicate scenario IDs')
  return found
}

function runCase(data) {
  return new Promise((resolve, reject) => {
    const worker = new Worker(refModule, { workerData: data, env: { ...process.env, TZ: 'UTC' } })
    let report
    // Prevent a fixture with runaway work or a non-draining browser task from hanging the suite.
    const timeout = setTimeout(() => {
      reject(Error(`${data.id}: timed out after 45s`))
      void worker.terminate()
    }, 45000)
    worker.once('message', value => { report = value })
    worker.once('error', error => { reject(Error(`${data.id}: ${error.message}`, { cause: error })) })
    worker.once('exit', code => {
      clearTimeout(timeout)
      if (code || !report) reject(Error(`${data.id}: worker exited ${code} without a complete run`))
      else resolve(report.checkpoints)
    })
  })
}

async function capture(selected) {
  process.env.TZ = 'UTC'
  const results = {}
  const errors = []
  // Bounded concurrency keeps fresh module caches and storage per case without loading the whole
  // engine N times at once. Serialize results in case order, never in worker completion order.
  for (let i = 0; i < selected.length; i += 4) {
    const batch = selected.slice(i, i + 4)
    const completed = await Promise.allSettled(batch.map(runCase))
    completed.forEach((r, j) => {
      if (r.status === 'fulfilled') results[batch[j].id] = r.value
      else errors.push(r.reason)
    })
  }
  if (errors.length) throw new AggregateError(errors, 'Original scenario failure')
  return { schema: SCHEMA, kind: 'behavior', results }
}

function check(expected, actual) {
  const differences = compare(expected, actual)
  if (!differences.length) {
    console.log(`Parity matched: ${Object.keys(expected.results).length} ${expected.kind === 'behavior' ? 'scenarios' : 'content groups'}.`)
    return
  }
  for (const diff of differences) console.error(formatDifference(diff))
  console.error(`${differences.length} parity differences.`)
  process.exitCode = 1
}

try {
  if (['list', 'plan', 'capture', 'verify'].includes(mode)) {
    assert.ok(args.length <= 1, `Usage: node scripts/run-parity.mjs ${modes}`)
    const selected = select(args[0])
    if (mode === 'list') for (const c of selected) console.log(`${c.id}\t${c.title}`)
    if (mode === 'plan') print({ schema: SCHEMA, scenarios: selected })
    if (mode === 'capture') print(await capture(selected))
    if (mode === 'verify') {
      const expected = await read(baseline)
      if (args[0]) expected.results = Object.fromEntries(Object.entries(expected.results).filter(([id]) => selected.some(c => c.id === id)))
      check(expected, await capture(selected))
    }
  } else if (mode === 'content' && !args.length) {
    const { content } = await import('./parity/content.mjs')
    print({ schema: SCHEMA, kind: 'content', results: await content() })
  } else if (mode === 'compare' && args.length === 2) {
    check(...await Promise.all(args.map(read)))
  } else {
    console.error(`Usage: node scripts/run-parity.mjs ${modes}`)
    process.exitCode = 2
  }
} catch (error) {
  console.error(error.message)
  for (const cause of error.errors || []) console.error(`  ${cause.message}`)
  process.exitCode = 1
}
