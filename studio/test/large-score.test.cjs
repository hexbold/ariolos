'use strict'

// The work for one edit may grow with the score, but not with its square. These
// tests count work, or compare CPU time between two sizes. None has a time limit.
const child = require('node:child_process')
const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')

// The engine wrapper takes spawn when it loads, so watch it first.
const calls = []
const spawn = child.spawn
child.spawn = (program, args, options) => {
  const call = { name: args[1] + (args[1] === 'parse' ? ' ' + args[2] : ''), bytes: 0 }
  const process = spawn(program, args, options)
  calls.push(call)
  process.stdout.on('data', data => { call.bytes += data.length })
  return process
}
const { buildScore } = require('../bench/scores.cjs')
const { Session } = require('../session.cjs')
const { createProject } = require('../project.cjs')
const { check, engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { executable } = require('../engine-process.cjs')

async function typeNote(t, bars) {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-large-'))
  let next
  const session = new Session((type, data) => {
    if (type === 'ready') next?.resolve(data)
    if (type === 'error') next?.reject(new Error(data.message))
  })
  t.after(async () => {
    session.close()
    await session.historyQueue
    await fs.rm(root, { recursive: true, force: true })
  })
  const { directory } = await createProject(path.join(root, 'Large'), buildScore('quartet', bars))
  const ready = () => (next = Promise.withResolvers()).promise
  let drawn = ready()
  await session.open(path.join(directory, 'Project.ariolos'))
  const before = await drawn
  const events = await session.events(before.source)
  const note = events.find(e => e.stream === 'violinOne' && e.bar === String(bars / 2) && e.pitches.length)
  calls.length = 0
  drawn = ready()
  await session.edit(before.hash, { action: 'transpose', stream: note.stream, bar: note.bar, index: note.index, head: 0, semitones: 12 })
  const after = await drawn
  await session.events(after.source)
  return { before, after, calls: calls.map(call => call.name).sort(), bytes: calls.reduce((sum, call) => sum + call.bytes, 0) }
}

test('a typed note asks the engine for each result once, whatever the size of the score', async t => {
  const { packPages, unpackPages } = await import('../renderer/page-transfer.js')
  const small = await typeNote(t, 32), large = await typeNote(t, 128)
  assert.deepEqual(large.calls, ['check', 'engrave', 'midi', 'parse --full', 'parse --parts'])
  assert.deepEqual(small.calls, large.calls)
  assert.ok(large.bytes < small.bytes * 6, large.bytes + ' bytes for four times ' + small.bytes)

  assert.ok(large.after.pages.length >= 6)
  const sent = packPages(large.before.pages, large.after.pages)
  assert.equal(sent.filter(page => page.svg).length, 1)
  assert.ok(sent.every(page => Object.values(page).every(value => typeof value !== 'object')), 'Objects are slow to copy into the window')
  assert.deepEqual(unpackPages(large.before.pages, structuredClone(sent)), large.after.pages)
})

// Some systems count CPU time in steps of 10 to 16 ms. Each figure therefore repeats its
// work until it has used this much, in ms, and is the time of one run.
const enough = 200
// Smallest of three figures, so that other programs cannot spoil the comparison.
async function least(figure) {
  const figures = []
  for (let i = 0; i < 3; i++) figures.push(await figure())
  return Math.min(...figures)
}
async function cpu(action) {
  const start = process.cpuUsage()
  for (let runs = 1; ; runs++) {
    await action()
    const { user, system } = process.cpuUsage(start), used = (user + system) / 1000
    if (used >= enough) return used / runs
  }
}
// One shell runs the engine several times. The second line of times is their CPU time.
const script = 'file=$1 runs=$2; shift 2; while [ $runs -gt 0 ]; do "$@" <"$file" >/dev/null || exit 1; runs=$((runs - 1)); done; times'
function engineTime(engine, args, file) {
  for (let runs = 1; ;) {
    // The limit only ends a call that hangs. Each run takes about a second at most.
    const { stdout, status, error } = child.spawnSync('/bin/sh', ['-c', script, 'sh', file, String(runs), engine, ...args],
      { encoding: 'utf8', timeout: 120_000, killSignal: 'SIGKILL' })
    assert.equal(status, 0, args.slice(0, 2).join(' ') + ': ' + (error?.message || 'failed'))
    const used = stdout.trim().split('\n')[1].split(/\s+/).reduce((sum, field) => {
      const [, minutes, seconds] = /^(\d+)m([\d.]+)s$/.exec(field)
      return sum + Number(minutes) * 60000 + Number(seconds) * 1000
    }, 0)
    if (used >= enough) return used / runs
    runs = Math.ceil(runs * enough * 1.2 / Math.max(used, 10))
  }
}
// Four times the bars take four times as long, or sixteen with squared growth.
const limit = 9
const compare = (name, small, large) => assert.ok(large < small * limit,
  name + ': ' + small.toFixed(1) + ' ms, then ' + large.toFixed(1) + ' ms')

test('the engine does not slow down with the square of the score', { skip: process.platform === 'win32' }, async t => {
  const engine = await executable('ariolos', 'ARIOLOS_ENGINE', [path.join(__dirname, '../bin')])
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-large-'))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const [small, large] = await Promise.all([200, 800].map(async bars => {
    const file = path.join(root, bars + '.ly')
    await fs.writeFile(file, buildScore('quartet', bars))
    return file
  }))
  const display = JSON.stringify({ paper: 'a4', staff_space_mm: 1.75, fit: true })
  for (const args of [['check', '--ly'], ['parse', '--full'], ['parse', '--parts'], ['midi', '--ly', '--json'],
    ['engrave', '--ly', '--display', display], ['pdf', '--ly', '--display', display]]) {
    const time = file => least(() => engineTime(engine, ['score', ...args], file))
    compare(args.slice(0, 2).join(' '), await time(small), await time(large))
  }
})

test('reading events and indexing pages do not slow down with the square of the score', async () => {
  const { makeIndex } = await import('../renderer/notation.js')
  const work = { events: [], 'page index': [] }
  for (const bars of [100, 400]) {
    const source = buildScore('quartet', bars)
    assert.deepEqual((await check(source)).errors, [])
    const { pages } = await engrave(source, { verified: true }), summary = await inspect(source, { verified: true })
    const events = await listEvents(source, { sourceSpans: true })
    // A text of its own for each run, because the engine's last replies are kept.
    let revision = 0
    work.events.push(() => listEvents(source + '% ' + ++revision + '\n', { sourceSpans: true }))
    work['page index'].push(() => makeIndex({ pages, summary }, events))
  }
  for (const [name, sizes] of Object.entries(work)) {
    // Code gets faster in its first runs. Without these the small score looks too slow.
    for (const action of [...sizes, ...sizes]) await cpu(action)
    const [small, large] = [await least(() => cpu(sizes[0])), await least(() => cpu(sizes[1]))]
    compare(name, small, large)
  }
})
