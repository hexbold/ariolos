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
const { playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const cli = path.resolve(__dirname, '../ariolos')
const request = { action: 'staffRange', operation: 'place', streams: ['upper'], bar: '1', endBar: '2',
  to: { bar: '3', streams: ['lower'] }, voices: [{ from: 2, to: 1 }] }
const chords = ["s4 <d'-1 f'-3>4 g'2~", "g'4 <c' e'>2 b'4"]
const counter = ['a2 b2', 'g1']
const answer = ['e2( f2', 'c4 d4) r2']
const voices = (...branches) => '<< ' + branches.map(music => '{ ' + music + ' }').join(' \\\\ ') + ' >>'

function piano({ second = chords, third = counter, first = answer, extra } = {}) {
  const cells = []
  for (const [k, top] of ["c''4   d''4 e''2", "f''1"].entries()) {
    cells.push('upper.' + (k + 1) + ' = { ' + voices(top, second[k], third[k]) + ' } % 🎼 s4',
      'lower.' + (k + 1) + ' = { ' + ['c,1', 'd,1'][k] + ' }')
  }
  for (const [k, bass] of ['e,4   f,2.', 'g,1'].entries()) {
    const music = voices(first[k], bass, ...(extra ? [extra[k]] : []))
    cells.push('upper.' + (k + 3) + ' = { ' + ["g''1", "a''1"][k] + ' }',
      'lower.' + (k + 3) + ' = { ' + music + ' } % 🎹 { r1 }')
  }
  return emptyScore('piano', 'Stimmen')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', cells.join('\n'))
    .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => [1, 2, 3, 4].map(n => '\\' + stream + '.' + n + ' |').join(' '))
    .replaceAll('\n', '\r\n')
}
const original = piano()

// Each tuple is a key and its start and release in quarter beats. MIDI
// must preserve both heads and one sustained G across the barline.
const untouched = [[72, 0, 1], [74, 1, 2], [76, 2, 4], [77, 4, 8], [79, 8, 12], [81, 12, 16],
  [36, 0, 4], [38, 4, 8], [40, 8, 9], [41, 9, 12], [43, 12, 16]]
const chordNotes = [[62, 1, 2], [65, 1, 2], [67, 2, 5], [60, 5, 7], [64, 5, 7], [71, 7, 8]]
const counterNotes = [[57, 0, 2], [59, 2, 4], [55, 4, 8]]
const answerNotes = [[52, 8, 10], [53, 10, 12], [48, 12, 13], [50, 13, 14]]
const later = notes => notes.map(([key, start, end]) => [key, start + 8, end + 8])
async function checkPlayback(source, parts) {
  const { midi, bar_map } = await playback(source)
  const actual = parseMidi(midi, bar_map).notes.map(n => [n.key, n.time * 96 / 60, n.end * 96 / 60])
  const order = (a, b) => a[1] - b[1] || a[0] - b[0]
  assert.deepEqual(actual.sort(order), [...untouched, ...parts.flat()].sort(order))
}

async function fixture(t) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-staff-voices-')))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  const doc = await createProject(path.join(root, 'Piano'), original)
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

async function undoRedo(doc, saved, expected) {
  const ready = Promise.withResolvers()
  const session = new Session((name, data) => {
    if (name === 'ready') ready.resolve()
    if (name === 'error') ready.reject(new Error(data.message))
  })
  try {
    await session.open(doc.directory)
    await ready.promise
    const state = await session.historyState()
    assert.equal(state.history.length, 2)
    assert.equal(state.current, saved.id)
    assert.equal(await readSnapshot(doc.directory, state.previous), original)
    assert.equal(await readSnapshot(doc.directory, state.current), expected)
    await session.restore(state.previous, state.hash)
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

async function transfer(t, fields, expected, index, parts) {
  const change = { ...request, ...fields }
  const { doc, run, disk } = await fixture(t)
  const before = await disk()
  const focus = { stream: change.to.streams[0], bar: change.to.bar, index, head: 0 }
  const draft = run('preview-edit', change)
  assert.equal(draft.path, doc.path)
  assert.equal(draft.hash, doc.hash)
  assert.equal(draft.source, expected)
  const preview = await previewEdit(original, change, { pages: true })
  for (const result of [draft, preview]) {
    assert.deepEqual(result.focus, focus)
    assert.equal(result.summary.destinationEnd, focus.bar === '3' ? '4' : '2')
  }
  assert.deepEqual(await disk(), before)
  assert.deepEqual(run('history').versions, [])

  const saved = run('edit', change)
  assert.deepEqual(saved.focus, focus)
  const current = await readScore(doc.directory)
  assert.equal(current.source, draft.source)
  assert.equal(current.hash, saved.hash)
  assert.notEqual(current.hash, doc.hash)
  const result = run('events')
  assert.equal(result.hash, saved.hash)
  const chord = result.events.find(e => e.stream === focus.stream && e.bar === focus.bar && e.index === index)
  assert.equal(chord.voice, change.voices[0].to)
  assert.equal(chord.voiceIndex, 1)
  assert.equal(chord.onset, 128)
  assert.deepEqual(chord.pitches, ["d'", "f'"])
  assert.deepEqual(chord.headMarks.map(h => h.fingering), ['1', '3'])
  for (const head of [0, 1]) {
    const id = 'n:' + focus.stream + '.' + focus.bar + ':' + index + '/h' + head
    assert.ok(preview.pages.some(p => p.anchors.some(a => a.a === id && a.role === 'note_head' && a.line === chord.line)), id)
  }
  await checkPlayback(current.source, parts)
  await undoRedo(doc, saved, expected)
}

test('CLI staffRange · explicitly replace one voice and copy another into the next free slot', async t => {
  await checkPlayback(original, [chordNotes, counterNotes, answerNotes])
  await transfer(t, { voices: [{ from: 2, to: 1 }, { from: 3, to: 3 }], replace: true },
    piano({ first: chords, extra: counter }), 1, [chordNotes, counterNotes, later(chordNotes), later(counterNotes)])
})

test('CLI staffRange · move only the middle voice into a new third voice on both destination bars', async t => {
  await transfer(t, { operation: 'move', voices: [{ from: 2, to: 3 }] },
    piano({ second: ['r1', 'r1'], extra: chords }), 5, [counterNotes, answerNotes, later(chordNotes)])
})

test('CLI staffRange · disjoint voices may exchange in the same bars, with the new global index', async t => {
  await transfer(t, { operation: 'exchange', to: { bar: '1', streams: ['upper'] }, voices: [{ from: 2, to: 3 }] },
    piano({ second: counter, third: chords }), 6, [chordNotes, counterNotes, answerNotes])
})

test('CLI staffRange · no partial save on occupied music, a gap, missing exchange voice or stale preview', async t => {
  const { doc, run, disk } = await fixture(t)
  async function reject(change, reason) {
    const before = await disk()
    for (const cmd of ['preview-edit', 'edit']) {
      const failure = run(cmd, change, 3)
      assert.match(failure.error, reason)
      assert.equal(failure.source, undefined)
      assert.deepEqual(await disk(), before)
    }
    assert.deepEqual(run('history').versions, [])
  }
  await reject(request, /contains music|occupied/i)
  await reject({ ...request, replace: true, voices: [{ from: 2, to: 1 }, { from: 3, to: 1 }] }, /voice/i)
  await reject({ ...request, voices: [{ from: 2, to: 4 }] }, /voice/i)
  await reject({ ...request, operation: 'exchange', voices: [{ from: 2, to: 3 }] }, /voice/i)
  const change = { ...request, replace: true }
  assert.equal(run('preview-edit', change).source, piano({ first: chords }))
  await fs.writeFile(doc.path, original.replace("a''1", "b''1"))
  await reject(change, /changed/i)
})
