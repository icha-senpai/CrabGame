// Check the browser reference without installing dependencies or loading game modules.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs'
import { dirname, isAbsolute, relative, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const walk = dir => readdirSync(dir, { withFileTypes: true }).flatMap(entry => {
  const file = resolve(dir, entry.name)
  return entry.isDirectory() ? walk(file) : [file]
})
const display = file => relative(root, file).split(sep).join('/')
const read = file => readFileSync(file, 'utf8')
const headingSlug = text => text.toLowerCase().replace(/[^\p{L}\p{M}\p{N}_ -]/gu, '').replaceAll(' ', '-')

const gameDir = resolve(root, 'docs/game')
const pages = [gameDir, resolve(root, 'docs/parity')].flatMap(walk).filter(file => file.endsWith('.md'))
const referenced = new Set()
const errors = []
const sources = new Map()
let links = 0
let anchors = 0

for (const page of pages) {
  const text = read(page)
  if (!text.endsWith('\n') || /[ \t]+\r?$/m.test(text)) errors.push(`${display(page)}: check final newline and trailing whitespace`)
  for (const match of text.matchAll(/\[[^\]\r\n]+\]\(([^)\s]+)\)/g)) {
    const link = match[1]
    if (/^[\w+.-]+:/.test(link)) continue
    const at = `${display(page)}:${text.slice(0, match.index).split('\n').length}`
    const [target, anchor] = link.split('#')
    const file = target ? resolve(dirname(page), decodeURIComponent(target)) : page
    const within = relative(root, file)
    links++
    if (isAbsolute(within) || within === '..' || within.startsWith(`..${sep}`) || !existsSync(file)) {
      errors.push(`${at}: missing repository target ${link}`)
      continue
    }
    if (page.startsWith(`${gameDir}${sep}`)) referenced.add(file)
    if (!anchor) continue
    anchors++
    if (!statSync(file).isFile()) {
      errors.push(`${at}: anchor on a directory: ${link}`)
      continue
    }
    if (!sources.has(file)) sources.set(file, read(file))
    const src = sources.get(file)
    const lines = /^L(\d+)(?:-L(\d+))?$/.exec(anchor)
    const valid = lines
      ? Number(lines[1]) >= 1 && Number(lines[2] ?? lines[1]) >= Number(lines[1])
        && Number(lines[2] ?? lines[1]) <= src.trimEnd().split('\n').length
      : [...src.matchAll(/^#{1,6} +([^\r\n]+)$/gm)].some(m => headingSlug(m[1]) === decodeURIComponent(anchor))
    if (!valid) errors.push(`${at}: invalid line range or heading ${link}`)
  }
}

const gameplay = walk(resolve(root, 'src/game')).filter(file => file.endsWith('.js'))
const router = read(resolve(root, 'src/router.js'))
const routeViews = [...new Set([...router.matchAll(/import\(['"]\.\/(views\/[^'"]+\.vue)['"]\)/g)]
  .map(match => resolve(root, 'src', match[1])))]
const suites = walk(resolve(root, 'tests')).filter(file => file.endsWith('.test.js'))
for (const [type, files] of [['Gameplay module', gameplay], ['Routed view', routeViews], ['Test suite', suites]]) {
  if (!files.length) errors.push(`No ${type.toLowerCase()} files found`)
  for (const file of files) if (!referenced.has(file)) errors.push(`${type} not linked from the game reference: ${display(file)}`)
}

if (errors.length) {
  console.error(errors.join('\n'))
  process.exitCode = 1
} else {
  console.log(`Checked ${pages.length} pages, ${links} local links (${anchors} anchors), ${gameplay.length} gameplay modules, ${routeViews.length} routed views and ${suites.length} test suites.`)
}
