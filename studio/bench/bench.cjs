'use strict'

// Times the work behind Studio and the ariolos command on large scores.
//   node bench/bench.cjs [piano] [quartet] [orchestra] [score.ly ...] [--repeat 3] [--calls] [--json]
// Every figure is the fastest of the repeats: other programs only ever add time.
// Each repeat uses a text of its own, so nothing kept from the last one helps.
const child = require('node:child_process')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { buildScore, sizes } = require('./scores.cjs')

// The modules below take spawn when they load, so watch it first.
const calls = []
const spawn = child.spawn
child.spawn = (program, args, options) => {
  const started = performance.now(), call = { args: args.slice(0, 3).join(' '), started, received: 0 }
  const process = spawn(program, args, options)
  calls.push(call)
  process.stdout.on('data', data => { call.received += data.length })
  process.once('close', () => { call.ended = performance.now() })
  return process
}
const { listEvents, editScore } = require('../edit.cjs')
const { Session } = require('../session.cjs')
const { createProject, readScore } = require('../project.cjs')

// Engine calls may overlap. Count the time in which at least one of them ran.
function engineTime(list) {
  let total = 0, until = 0
  for (const { started, ended } of [...list].sort((a, b) => a.started - b.started)) {
    if (ended > until) total += ended - Math.max(started, until)
    until = Math.max(until, ended)
  }
  return total
}

async function measure(repeat, action, prepare) {
  let best
  for (let i = 0; i < repeat; i++) {
    await prepare?.(i)
    calls.length = 0
    const started = performance.now(), cpu = process.cpuUsage()
    await action(i)
    const ms = performance.now() - started, { user, system } = process.cpuUsage(cpu)
    const row = { ms, engine: engineTime(calls), node: (user + system) / 1000, calls: calls.length,
      megabytes: calls.reduce((sum, call) => sum + call.received, 0) / 1e6,
      detail: calls.map(c => c.args.replace('score ', '') + ' ' + Math.round(c.ended - c.started)).join(', ') }
    if (!best || ms < best.ms) best = row
  }
  return best
}

const variant = (source, i) => source + '\n'.repeat(i + 1)

// Runs the real command, including the start of Node.
function command(...args) {
  return new Promise((resolve, reject) => {
    child.execFile(process.execPath, [path.join(__dirname, '../ariolos'), ...args], { maxBuffer: 1 << 28 },
      (error, output) => error ? reject(error) : resolve(output))
  })
}

// A session that resolves once the next valid revision is ready to draw.
function watch() {
  let done, fail
  const session = new Session((type, data) => {
    if (type === 'ready') done?.(data)
    if (type === 'error') fail?.(new Error(data.message))
  })
  return { session, next: () => new Promise((resolve, reject) => { done = resolve; fail = reject }) }
}

async function run(name, source, repeat) {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-bench-'))
  const { session, next } = watch()
  const rows = {}
  try {
    const doc = await createProject(path.join(root, 'Bench'), source)
    const note = (await listEvents(source)).findLast(e => e.pitches.length && !e.chord && !e.tuplet && !e.tied && e.freeRest !== true)
    const target = { stream: note.stream, bar: note.bar, index: note.index, head: 0 }
    const pitches = ["c'", "d'"]
    const change = i => ({ action: 'pitch', ...target, pitch: pitches[i % 2] })

    let state
    rows.open = await measure(repeat, async i => {
      const ready = next()
      await session.open(path.join(doc.directory, 'Project.ariolos'))
      await ready
    }, i => fs.writeFile(doc.path, variant(source, i)))
    rows['type a note'] = await measure(repeat, async i => {
      const ready = next()
      await session.edit(session.document.hash, change(i))
      state = await ready
    })
    await session.historyQueue
    rows.undo = await measure(repeat, async () => {
      const history = await session.historyState()
      const ready = next()
      await session.restore(history.previous, history.hash)
      await ready
    })
    let text
    rows['outside save'] = await measure(repeat, async () => {
      const ready = next()
      await fs.writeFile(doc.path, text)
      await session.poll(true)
      await ready
    }, async i => { text = variant((await editScore(source, change(i))).source, i) })
    rows['list events'] = await measure(repeat, i => listEvents(variant(state.source, i + 9), { sourceSpans: true }))
    session.close()
    await session.historyQueue

    const save = i => fs.writeFile(doc.path, variant(source, i))
    rows['ariolos check'] = await measure(repeat, () => command('check', doc.directory), save)
    rows['ariolos events'] = await measure(repeat, () => command('events', doc.directory), save)
    let hash
    rows['ariolos edit'] = await measure(repeat, i => command('edit', doc.directory, hash, JSON.stringify(change(i))), async i => {
      await save(i)
      hash = (await readScore(doc.path)).hash
    })
    for (const format of ['pdf', 'midi'])
      rows['ariolos ' + format] = await measure(repeat, () => command('export', doc.directory, '--' + format), save)
  } finally {
    session.close()
    await session.historyQueue
    await fs.rm(root, { recursive: true, force: true })
  }
  return { name, kilobytes: Math.round(Buffer.byteLength(source) / 1024), rows }
}

async function main(args) {
  const json = args.includes('--json'), at = args.indexOf('--repeat')
  const repeat = at < 0 ? 3 : Number(args[at + 1])
  if (!Number.isSafeInteger(repeat) || repeat < 1) throw new Error('--repeat needs a whole number.')
  const names = args.filter((arg, i) => !arg.startsWith('--') && (at < 0 || i !== at + 1))
  const results = []
  for (const name of names.length ? names : Object.keys(sizes)) {
    const source = Object.hasOwn(sizes, name) ? buildScore(name) : await fs.readFile(name, 'utf8')
    const result = await run(path.basename(name), source, repeat)
    results.push(result)
    if (json) continue
    console.log('\n' + result.name + ' (' + result.kilobytes + ' KB)')
    console.log('  ' + 'operation'.padEnd(16) + ['total ms', 'engine ms', 'node cpu', 'calls', 'MB read'].map(s => s.padStart(11)).join(''))
    for (const [label, row] of Object.entries(result.rows)) {
      console.log('  ' + label.padEnd(16) + [row.ms.toFixed(0), row.engine.toFixed(0), row.node.toFixed(0),
        row.calls, row.megabytes.toFixed(1)].map(s => String(s).padStart(11)).join('') +
        (args.includes('--calls') ? '  ' + row.detail : ''))
    }
  }
  if (json) console.log(JSON.stringify(results))
}

main(process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1 })
