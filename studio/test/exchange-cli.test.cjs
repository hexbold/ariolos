'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { emptyScore } = require('../templates.cjs')
const { createProject, readScore, readSnapshot } = require('../project.cjs')
const { Session, previewEdit } = require('../session.cjs')
const { check, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const cli = path.resolve(__dirname, '../ariolos')
const range = { action: 'range', operation: 'exchange', stream: 'upper', bar: '1', index: 0,
  end: { bar: '1', index: 1 }, to: { stream: 'lower', bar: '1', index: 2 } }
const bars = { action: 'staffRange', operation: 'exchange', streams: ['upper'], bar: '1', endBar: '2',
  to: { bar: '3', streams: ['lower'] } }

function piano(upper, lower) {
  const cells = upper.flatMap((music, i) => [
    'upper.' + (i + 1) + ' = { ' + music + ' } % 🎼 upper.' + (i + 1),
    'lower.' + (i + 1) + ' = { ' + lower[i] + ' } % 🎹 lower.' + (i + 1),
  ])
  return emptyScore('piano', 'Tausch')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', cells.join('\n'))
    .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
    .replaceAll('\n', '\r\n')
}

const upper = ["c'4 d'4 e'2~", "e'2 f'2", "a'1", "b'1"]
const lower = ['c4 d4 <e g>2', 'f1', 'a2( b2', 'g,2) d,2']
const original = piano(upper, lower)

async function fixture(t, source = original) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-exchange-')))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  const doc = await createProject(path.join(root, 'Piano'), source)
  function run(cmd, change, status = 0) {
    const args = change ? [doc.hash, JSON.stringify(change)] : []
    const result = spawnSync(process.execPath, [cli, cmd, doc.directory, ...args, '--json'],
      { cwd: root, encoding: 'utf8', timeout: 30000 })
    assert.ifError(result.error)
    assert.equal(result.status, status, result.stderr || result.stdout)
    assert.equal(result.stderr, '')
    return JSON.parse(result.stdout)
  }
  async function disk() {
    const { ino, mtimeNs } = await fs.stat(doc.path, { bigint: true })
    const files = (await fs.readdir(doc.directory, { recursive: true })).sort()
    return { ino, mtimeNs, files, source: await fs.readFile(doc.path, 'utf8') }
  }
  return { doc, run, disk }
}

// Each piano key has exactly one attack, including the E tied over the bar.
// Check both sides of the exchange and the unselected attacks at 96 bpm.
async function music(source) {
  const { midi, bar_map } = await playback(source)
  const notes = parseMidi(midi, bar_map).notes.sort((a, b) => a.key - b.key)
  return notes.map(n => [n.key, n.time, n.end])
}

async function undoRedo(doc, saved, versions, expected) {
  const ready = Promise.withResolvers()
  const session = new Session((name, data) => {
    if (name === 'ready') ready.resolve()
    if (name === 'error') ready.reject(new Error(data.message))
  })
  try {
    await session.open(doc.directory)
    await ready.promise
    const state = await session.historyState()
    assert.equal(state.current, saved.id)
    assert.equal(state.previous, versions[1].id)
    await session.restore(state.previous, saved.hash)
    const undo = await session.historyState()
    assert.equal(undo.hash, doc.hash)
    assert.equal(undo.previous, null)
    assert.equal(undo.next, saved.id)
    assert.equal((await readScore(doc.directory)).source, original)
    await session.restore(undo.next, undo.hash)
    assert.deepEqual(await session.historyState(), state)
    assert.equal((await readScore(doc.directory)).source, expected)
  } finally {
    session.close()
    await session.historyQueue
  }
}

async function exchange(t, change, expected, focus, selectionEnd, destinationEnd, shifts) {
  const { doc, run, disk } = await fixture(t)
  const before = await disk()
  const draft = run('preview-edit', change)
  assert.equal(draft.path, doc.path)
  assert.equal(draft.hash, doc.hash)
  assert.equal(draft.source, expected)
  const preview = await previewEdit(original, change, { pages: true })
  assert.equal(preview.source, undefined)
  for (const candidate of [draft, preview]) {
    assert.deepEqual(candidate.focus, focus)
    assert.deepEqual(candidate.selectionEnd, selectionEnd)
    assert.equal(candidate.summary.destinationEnd, destinationEnd)
    assert.equal(candidate.clipboard, undefined)
  }
  for (const point of [focus, selectionEnd].filter(Boolean)) {
    const id = 'n:' + point.stream + '.' + point.bar + ':' + point.index + '/h' + point.head
    assert.ok(preview.pages.some(p => p.anchors.some(a => a.role === 'note_head' && a.a === id)), id)
  }
  assert.deepEqual(await disk(), before)
  assert.deepEqual(run('history').versions, [])

  const saved = run('edit', change)
  assert.deepEqual(saved.focus, focus)
  assert.deepEqual(saved.selectionEnd, selectionEnd)
  assert.equal(saved.clipboard, undefined)
  const current = await readScore(doc.directory)
  assert.equal(current.source, draft.source)
  assert.equal(current.hash, saved.hash)
  assert.notEqual(saved.hash, doc.hash)
  const notes = await music(original)
  assert.deepEqual(notes.map(n => n[0]), [38, 43, 48, 50, 52, 53, 55, 57, 59, 60, 62, 64, 65, 69, 71])
  const moved = notes.map(([key, start, end]) => {
    const delta = (shifts[key] || 0) * 60 / 96
    return [key, start + delta, end + delta]
  })
  assert.deepEqual(await music(current.source), moved)

  const versions = run('history').versions
  assert.equal(versions.length, 2)
  assert.equal(await readSnapshot(doc.directory, versions[0].id), expected)
  assert.equal(await readSnapshot(doc.directory, versions[1].id), original)
  await undoRedo(doc, saved, versions, expected)
  assert.deepEqual(run('history').versions, versions)
}

test('CLI range exchange · swap two quarters for a half-note chord across piano staves in one edit', async t => {
  const expected = piano(["<e g>2 e'2~", ...upper.slice(1)], ["c4 d4 c'4 d'4", ...lower.slice(1)])
  await exchange(t, range, expected, { ...range.to, head: 0 }, { ...range.to, index: 3, head: 0 },
    '1', { 60: 2, 62: 2, 52: -2, 55: -2 })
})

test('CLI staffRange exchange · move a complete tie and slur in opposite directions and undo atomically', async t => {
  const expected = piano([...lower.slice(2), ...upper.slice(2)], [...lower.slice(0, 2), ...upper.slice(0, 2)])
  await exchange(t, bars, expected, { stream: 'lower', bar: '3', index: 0, head: 0 }, undefined,
    '4', { 60: 8, 62: 8, 64: 8, 65: 8, 57: -8, 59: -8, 43: -8, 38: -8 })
})

test('range exchange · a shorter event list earlier on the same staff shifts the new selection', async () => {
  const source = piano(["c'4 d'4 e'2"], ['R1'])
  const change = { ...range, to: { ...range.to, stream: 'upper' } }
  const result = await previewEdit(source, change)
  assert.equal(result.source, piano(["e'2 c'4 d'4"], ['R1']))
  assert.deepEqual(result.focus, { ...change.to, index: 1, head: 0 })
  assert.deepEqual(result.selectionEnd, { ...change.to, index: 2, head: 0 })
})

async function refused({ run, disk }, change, pattern) {
  const before = await disk()
  for (const cmd of ['preview-edit', 'edit']) {
    const failure = run(cmd, change, 3)
    assert.match(failure.error, pattern)
    assert.equal(failure.source, undefined)
    assert.deepEqual(await disk(), before)
  }
  assert.deepEqual(run('history').versions, [])
}

test('CLI exchange · a manual score.ly change invalidates both previewed exchanges', async t => {
  const project = await fixture(t)
  for (const change of [range, bars]) assert.notEqual(project.run('preview-edit', change).source, original)
  await fs.writeFile(project.doc.path, original.replace("c'4 d'4", "g'4 d'4"))
  for (const change of [range, bars]) await refused(project, change, /changed/i)
})

test('CLI exchange · never extract an incomplete phrase or silently truncate the destination', async t => {
  for (const [source, change] of [
    [original.replace("c'4 d'4 e'2~", "c'4 d'4~ d'2"), range],
    [original.replace('c4 d4 <e g>2', 'c4 d4~ d2'), range],
    [original.replace("f'2", "a'2~"), bars],
    [original.replace('f1', 'a1~'), bars],
  ]) {
    assert.deepEqual((await check(source)).errors, [])
    await refused(await fixture(t, source), change, /entire|complete|boundary|tie/i)
  }
  const project = await fixture(t)
  await refused(project, { ...range, to: { stream: 'upper', bar: '1', index: 1 } }, /overlap/i)
  await refused(project, { ...range, end: { bar: '2', index: 1 },
    to: { stream: 'upper', bar: '4', index: 0 } }, /fit|bars/i)
  await refused(project, { ...bars, to: { ...bars.to, bar: '4' } }, /fit|bars/i)
  await refused(project, { ...bars, to: { bar: '2' } }, /overlap/i)
})
