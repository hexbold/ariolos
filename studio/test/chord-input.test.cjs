'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const { join } = require('node:path')
const { tmpdir } = require('node:os')
const { emptyScore } = require('../templates.cjs')
const { check, playback, engrave } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { editScore, listEvents } = require('../edit.cjs')
const { applyEdit, previewEdit } = require('../session.cjs')
const project = require('../project.cjs')

const score = (...bars) => emptyScore('empty', 'Akkorde 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' } % R1').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const point = (bar = '1', index = 0) => ({ stream: 'melody', bar, index, head: 0 })
const input = { ...point(), action: 'input', pitches: ["c'", "e'", "g'"], duration: '4' }
const write = (source, extra) => editScore(source, { ...input, ...extra })

async function rendered({ source, focus }) {
  const [status, events, { pages }, { midi, bar_map }] = await Promise.all([
    check(source), listEvents(source), engrave(source), playback(source),
  ])
  assert.deepEqual(status.errors, [])
  const event = events.find(e => e.stream === focus.stream && e.bar === focus.bar && e.index === focus.index)
  const anchors = pages.flatMap(p => p.anchors)
  const id = 'n:' + focus.stream + '.' + focus.bar + ':' + focus.index + '/h' + focus.head
  assert.ok(anchors.some(a => a.a === id && a.role === 'note_head' && a.line === event.line && a.col === event.col))
  const notes = parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
  return { event, anchors, notes }
}

test('one attack occupies the requested offset, preserving the supplied head order and following music', async () => {
  const pitches = ["g'", "c'", "e'"]
  const result = await write(score('r2 r4 b4-.'), { pitches, duration: '2', offset: 128 })
  assert.deepEqual(result, { source: score("r4 <g' c' e'>2 b4-."), focus: point('1', 1) })
  const { event, notes } = await rendered(result)
  assert.deepEqual(event.pitches, pitches)
  assert.equal(event.onset, 128)
  assert.deepEqual(notes.slice(0, 3).sort((a, b) => a[0] - b[0]), [
    [60, .625, 1.875], [64, .625, 1.875], [67, .625, 1.875],
  ])
  assert.equal(notes[3][0], 59)
})

test('every pitch follows all fragments of a double-dotted chord over a barline', async () => {
  const result = await write(score('R1', 'R1'), { duration: '2..', acrossBars: true, offset: 384 })
  assert.deepEqual(result, {
    source: score("r2 r4 <c' e' g'>4~", "<c' e' g'>2~ <c' e' g'>8 r8 r4"),
    focus: point('2', 1),
  })
  const { notes, anchors } = await rendered(result)
  assert.deepEqual(notes, [[60, 1.875, 4.0625], [64, 1.875, 4.0625], [67, 1.875, 4.0625]])
  assert.equal(anchors.filter(a => a.role === 'tie').length, 6)
  const next = await write(result.source, { ...point('2', 2), pitches: ["d'", "f'"], duration: '8' })
  assert.equal(next.source, result.source.replace('r8 r4', "<d' f'>8 r4"))
})

test('a single MIDI key or a tied chord in voice two follows its own rests and global engraving indices', async () => {
  const piece = (a, b) => score(voices("c''1", a), voices("a''2 b''2", b))
  const before = piece('r1', 'r1')
  const note = await write(before, { pitches: ["fs'"], index: 1, offset: 192, duration: '8' })
  assert.deepEqual(note, { source: piece("r4 r8 fs'8 r2", 'r1'), focus: point('1', 3) })
  assert.equal((await rendered(note)).event.voice, 2)
  const chord = await write(before, { duration: '2', index: 1, acrossBars: true, offset: 384 })
  assert.deepEqual(chord, {
    source: piece("r2 r4 <c' e' g'>4~", "<c' e' g'>4 r4 r2"), focus: point('2', 2),
  })
  const { event, notes } = await rendered(chord)
  assert.equal(event.voice, 2)
  assert.equal(event.voiceIndex, 0)
  assert.deepEqual(notes.filter(n => n[0] < 72), [[60, 1.875, 3.125], [64, 1.875, 3.125], [67, 1.875, 3.125]])
  await assert.rejects(write(before, { index: 0 }), /unmarked rest/)
  await assert.rejects(write(score(voices("c''1", 'r1'), 'R1'),
    { duration: '2', index: 1, acrossBars: true, offset: 384 }), /same voice/)
})

test('voice two at the last quarter crosses into a free rest or inserts before displaced music', async () => {
  const piece = (a, b) => score(voices("c''1", a), voices("a''2 b''2", b))
  const change = { index: 4, acrossBars: true, duration: '2' }
  const first = "c4 d4 e4 <c' e' g'>4~"
  const before = piece('c4 d4 e4 r4', 'r4 a2.')
  const crossed = await write(before, change)
  assert.deepEqual(crossed, { source: piece(first, "<c' e' g'>4 a2."), focus: point('2', 2) })
  const { event, notes } = await rendered(crossed)
  assert.equal(event.voice, 2)
  assert.deepEqual(notes.find(n => n[0] === 57), [57, 3.125, 5])
  const occupied = piece('c4 d4 e4 f4', 'a4 b4 r2')
  await assert.rejects(write(occupied, change), /unmarked rest/)
  await assert.rejects(write(piece('c4 d4 e4 r4', 'a4 b4 r2'), change), /unmarked rests/)
  const inserted = await write(occupied, { ...change, mode: 'insert' })
  assert.deepEqual(inserted, { source: piece(first, "<c' e' g'>4 f4 a4 b4"), focus: point('2', 2),
    summary: { destinationEnd: '2' } })
  assert.deepEqual((await rendered(inserted)).notes.find(n => n[0] === 53), [53, 3.125, 3.75])
})

test('insert shifts existing notes intact, keeps the summary and ties only the newly inserted chord', async () => {
  const old = "<d'!-1 f'?-3>4\\p^\"dolce 🎵\""
  const result = await write(score("b2. " + old, "a'4 r2."), {
    mode: 'insert', duration: '2', index: 1, head: 1, acrossBars: true,
  })
  assert.deepEqual(result, {
    source: score("b2. <c' e' g'>4~", "<c' e' g'>4 " + old + " a'4 r4"),
    focus: point('2'), summary: { destinationEnd: '2' },
  })
  const { notes } = await rendered(result)
  assert.deepEqual(notes.map(n => n[0]), [59, 60, 64, 67, 62, 65, 69])
  assert.equal(notes[3][2], notes[4][1])
  const local = await write(score("r2 d'4 r4"), { mode: 'insert', offset: 128 })
  assert.equal(local.source, score("r4 <c' e' g'>4 r4 d'4"))
  assert.deepEqual(local.focus, point('1', 1))
  await assert.rejects(write(score("c'4 d'4 e'4 f'4"), { mode: 'insert' }), /unmarked rests/)
})

test('a plain tuplet rest accepts a chord, while marked rests and sounding notes stay protected', async () => {
  const piece = slot => score("\\tuplet 3/2 { a8 " + slot + " b8 } r2.")
  const result = await write(piece('r8'), { index: 1, duration: '8' })
  assert.equal(result.source, piece("<c' e' g'>8"))
  assert.equal((await rendered(result)).event.tuplet.index, 1)
  for (const before of [piece('r8\\p'), piece("e'8")])
    await assert.rejects(write(before, { index: 1, duration: '8' }), /unmarked rest/)
  for (const music of ["d'4 r2.", "<a c'>4 r2.", "c'4~ c'4 r2", 'r4\\p r2.', 'r4^"Solo" r2.',
    'r4\\breathe r2.', 's4 r2.', "r8 c'8 r2.", "r8 r8\\p r2.", 'r8 \\clef bass r8 r2.'])
    await assert.rejects(write(score(music)), { code: 'unsupported_edit' }, music)
  await assert.rejects(write(score("r4 r2 r4", "d'4 r2."), { index: 2, duration: '2', acrossBars: true }), /unmarked rests/)
  const note = await editScore(score("d'4-. r2."), { ...point(), action: 'input', pitch: "f'", duration: '4' })
  assert.equal(note.source, score("f'4-. r2."))
})

test('reject ambiguous, out-of-range or malformed pitches and mixed input before publishing', async () => {
  const before = score('R1')
  const dozen = "c cs d ds e f fs g gs a as b".split(' ')
  assert.deepEqual((await rendered(await write(before, { pitches: dozen }))).event.pitches, dozen)
  for (const pitches of [null, 1, 'c', [], ['r'], ['c', null], ['c', 'c'], ["cs'", "df'"],
    ['bs', "c'"], ["gs''''''"], ["c'4", "e'"], ["c'", "e'\\f"], [...dozen, "c'"]])
    await assert.rejects(write(before, { pitches }), { code: 'invalid_edit' })
  for (const fields of [{ pitch: "b'" }, { offset: 0 }, { offset: 512 }, { head: 1 }, { index: -1 },
    { index: '0' }, { bar: '2' }, { stream: 'missing' }, { mode: 'append' }, { acrossBars: 'yes' }])
    await assert.rejects(write(before, fields), { code: 'invalid_edit' })
  await assert.rejects(editScore(before, input, { signal: AbortSignal.abort() }), { name: 'AbortError' })
})

test('one guarded project edit records exactly the original score and the finished chord', async t => {
  const root = await fs.mkdtemp(join(tmpdir(), 'ariolos-chord-'))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const dir = join(root, 'Project'), before = score('R1', 'R1')
  const { hash } = await project.createProject(dir, before)
  const change = { ...input, duration: '2', offset: 384, acrossBars: true }
  const expected = score("r2 r4 <c' e' g'>4~", "<c' e' g'>4 r4 r2")
  const preview = await previewEdit(before, change)
  assert.equal(preview.source, expected)
  await assert.rejects(applyEdit(dir, hash, { ...change, pitches: ['c', 'e', 'g', 'fss'] }), /different pitches/)
  assert.equal((await project.readScore(dir)).source, before)
  assert.deepEqual(await project.listHistory(dir), [])
  const saved = await applyEdit(dir, hash, change)
  assert.deepEqual(saved.focus, point('2'))
  const history = await project.listHistory(dir)
  assert.equal(history.length, 2)
  assert.equal(history[0].id, saved.id)
  assert.equal((await project.readScore(dir)).source, expected)
  assert.equal(await project.readSnapshot(dir, saved.id), expected)
  assert.equal(await project.readSnapshot(dir, history[1].id), before)
  await assert.rejects(applyEdit(dir, hash, change), /refresh/i)
  assert.deepEqual(await project.listHistory(dir), history)
})
