'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { createProject, readScore, readSnapshot } = require('../project.cjs')
const { Session, previewEdit } = require('../session.cjs')
const { emptyScore } = require('../templates.cjs')

const cli = path.resolve(__dirname, '../ariolos')
const streams = ['violinOne', 'violinTwo', 'violaPart', 'celloPart']
const explode = { action: 'staffRange', operation: 'explode', streams, bar: '2', endBar: '3' }
const implode = { ...explode, operation: 'implode' }

// Keep Violin I first for the tempo. The middle two definitions deliberately
// disagree with the printed staff order in the score block.
const definitions = [0, 2, 1, 3]
function quartet(second, third) {
  const music = [["c''1", "g'1", "e'1", 'c1'], second, third, ["g''1", "b'1", "d'1", 'g,1']]
  const cells = music.flatMap((row, i) => definitions.map(k =>
    streams[k] + '.' + (i + 1) + ' = {  ' + row[k] + '\t} % 🎻 ' + streams[k] + '.2 = { R1 }'))
  return emptyScore('quartet', 'Quartett')
    .replace(streams.map(s => s + '.1 = { R1 }').join('\n'), cells.join('\n'))
    .replace(/\\(\w+)\.1 \|/g, (_, stream) => music.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
    .replaceAll('\n', '\r\n')
}
const original = quartet(["<c g e' c''>2 <d a f' d''>2", 'R1', 'R1', 'R1'],
  ["<e g b' e''>4 r4 <f a c'' f''>2", 'R1', 'R1', 'R1'])
const divided = quartet(["c''2 d''2", "e'2 f'2", 'g2 a2', 'c2 d2'],
  ["e''4 r4 f''2", "b'4 r4 c''2", 'g4 r4 a2', 'e4 r4 f2'])

async function fixture(t, source = original) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-staff-chords-')))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  const doc = await createProject(path.join(root, 'Quartet'), source)
  function run(cmd, hash, change, status = 0) {
    const args = change ? [hash, JSON.stringify(change)] : []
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

async function arrange({ doc, run, disk }, change, expected) {
  const before = await disk()
  const { hash } = run('events')
  const draft = run('preview-edit', hash, change)
  assert.equal(draft.path, doc.path)
  assert.equal(draft.hash, hash)
  assert.equal(draft.source, expected)
  assert.equal(draft.summary.destinationEnd, '3')
  assert.deepEqual(draft.focus, { stream: 'violinOne', bar: '2', index: 0, head: 0 })
  const preview = await previewEdit(before.source, change, { pages: true })
  assert.deepEqual(preview.focus, draft.focus)
  assert.deepEqual(preview.summary, draft.summary)
  assert.deepEqual(await disk(), before)

  const saved = run('edit', hash, change)
  assert.deepEqual(saved.focus, draft.focus)
  assert.notEqual(saved.hash, hash)
  const current = await readScore(doc.directory)
  assert.equal(current.source, draft.source)
  assert.equal(current.hash, saved.hash)
  const { events } = run('events')
  const heads = preview.pages.flatMap(p => p.anchors).filter(a => a.role === 'note_head')
  for (const [k, stream] of streams.entries()) {
    const event = events.find(e => e.stream === stream && e.bar === '2' && e.index === 0)
    const chord = ['c', 'g', "e'", "c''"]
    const pitches = change.operation === 'explode' ? [chord[3 - k]] : k === 0 ? chord : []
    assert.deepEqual(event.pitches, pitches, stream)
    const id = 'n:' + stream + '.2:0/h'
    assert.deepEqual(heads.filter(a => a.a.startsWith(id) && a.line === event.line).map(a => a.a).sort(),
      pitches.map((_, h) => id + h))
  }
  return saved
}

test('CLI · split four-note chords in print order and rejoin without losing either undo step', async t => {
  const project = await fixture(t)
  const { doc, run } = project
  const split = await arrange(project, explode, divided)
  const joined = await arrange(project, implode, original)
  assert.equal(joined.hash, doc.hash)
  const versions = run('history').versions
  assert.equal(versions.length, 3)
  const ids = versions.map(v => v.id)
  assert.deepEqual(ids.slice(0, 2), [joined.id, split.id])
  assert.notEqual(ids[0], ids[2])
  assert.deepEqual(await Promise.all(ids.map(id => readSnapshot(doc.directory, id))), [original, divided, original])

  // Two revisions have byte-identical music. Undo/redo must follow the
  // distinct history positions even after reopening the project.
  const ready = Promise.withResolvers()
  const session = new Session((name, data) => {
    if (name === 'ready') ready.resolve()
    if (name === 'error') ready.reject(new Error(data.message))
  })
  try {
    await session.open(doc.directory)
    await ready.promise
    const steps = [0, 1, 2, 1, 0]
    for (const [j, i] of steps.entries()) {
      const state = await session.historyState()
      assert.equal(state.current, ids[i])
      assert.equal(state.previous, ids[i + 1] ?? null)
      assert.equal(state.next, ids[i - 1] ?? null)
      assert.equal((await readScore(doc.directory)).source, i === 1 ? divided : original)
      if (j + 1 < steps.length) await session.restore(ids[steps[j + 1]], state.hash)
    }
  } finally {
    session.close()
    await session.historyQueue
  }
  assert.deepEqual(run('history').versions, versions)
})

test('CLI · never treat a malformed staff selection as a replacement or a regular paste', async t => {
  const { doc, run, disk } = await fixture(t)
  const before = await disk()
  for (const fields of [
    { streams: definitions.map(i => streams[i]) }, { streams: ['violinOne', 'celloPart'] },
    { streams: ['violinOne'] }, { to: { bar: '1' } }, { replace: true }, { replace: false },
    { voices: [{ from: 1, to: 1 }] },
  ]) {
    const failure = run('preview-edit', doc.hash, { ...explode, ...fields }, 3)
    assert.match(failure.error, /adjacent staves/i)
    assert.equal(failure.source, undefined)
  }
  assert.match(run('edit', doc.hash, { ...implode, replace: false }, 3).error, /adjacent staves/i)
  assert.deepEqual(await disk(), before)
  assert.deepEqual(run('history').versions, [])
})

test('CLI · an outside change to a later cello bar invalidates both previewed operations', async t => {
  for (const [source, change, expected] of [[original, explode, divided], [divided, implode, original]]) {
    const { doc, run, disk } = await fixture(t, source)
    assert.equal(run('preview-edit', doc.hash, change).source, expected)
    const external = source.replace(/celloPart\.3 = \{  [^\t]+/, 'celloPart.3 = {  a,1')
    assert.notEqual(external, source)
    await fs.writeFile(doc.path, external)
    const before = await disk()
    const updated = run('events')
    for (const cmd of ['preview-edit', 'edit']) {
      const failure = run(cmd, doc.hash, change, 3)
      assert.match(failure.error, /changed/i)
      assert.equal(failure.source, undefined)
      // Refreshing cannot authorize an overwrite or a rhythm mismatch in
      // the last selected cell, even though all earlier cells still fit.
      const current = run(cmd, updated.hash, change, 3)
      assert.match(current.error, change === explode ? /contains music/i : /rhythm/i)
      assert.deepEqual(await disk(), before)
    }
    assert.deepEqual(run('history').versions, [])
  }
})
