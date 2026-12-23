'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, playback, engrave } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { editScore } = require('../edit.cjs')

const score = (...bars) => emptyScore('empty', 'Enharmonik 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + " } % cs'4~").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const modulation = (...bars) => score(...bars).replace('c \\major', 'f \\major')
  .replace('\\melody.2 |', '\\key g \\major \\melody.2 |')
const point = (bar = '1', index = 0, head = 0) => ({ stream: 'melody', bar, index, head })
const edit = (source, spelling, end = point(), from = point()) =>
  editScore(source, { ...from, action: 'range', operation: 'respell', spelling, end })

async function compare(before, after) {
  const [a, b, status, { pages }] = await Promise.all([
    playback(before), playback(after), check(after), engrave(after),
  ])
  assert.deepEqual(status.errors, [])
  assert.deepEqual(b.midi, a.midi)
  const anchors = pages.flatMap(page => page.anchors)
  assert.ok(anchors.some(anchor => anchor.role === 'note_head'))
  return anchors
}

test('C sharp, D sharp, E, F sharp switch to flats and back without changing playback', async () => {
  const original = score("cs'4 ds'4 e'4 fs'4"), end = point('1', 3)
  const { source } = await edit(original, 'flats', end)
  assert.equal(source, score("df'4 ef'4 e'4 gf'4"))
  assert.equal((await edit(source, 'flats', end)).source, source)
  assert.equal((await edit(source, 'sharps', end)).source, original)
  const heads = anchors => anchors.filter(a => a.role === 'note_head')
  const a = heads((await engrave(original)).pages[0].anchors)
  const b = heads(await compare(original, source))
  assert.equal(a.length, 4)
  assert.deepEqual(b.map(h => h.a), a.map(h => h.a))
  assert.deepEqual(b.map((head, i) => Math.sign(head.top - a[i].top)), [-1, -1, 0, -1])
})

test('a single selected chord keeps focus, forced signs, head fingerings and other markings', async () => {
  const original = score("cs'4 <ds'!-1 fs'?-3>4-.\\p r4 fs'4")
  const focus = point('1', 1, 1)
  const result = await edit(original, 'flats', focus, focus)
  assert.deepEqual(result, { source: score("cs'4 <ef'!-1 gf'?-3>4-.\\p r4 fs'4"), focus })
  const anchors = await compare(original, result.source)
  assert.equal(anchors.filter(a => a.a.startsWith('n:melody.1:1/m')).length, 4)
  const chord = '^\\markup { \\bold "C#maj7/E" }'
  assert.equal((await edit(score("cs'!1" + chord), 'flats')).source, score("df'!1" + chord))
})

test('rests are skipped while grace groups and tuplets keep their rhythm', async () => {
  const original = score("r4 \\grace { b16 cs'16 } <ds' fs'>4 \\tuplet 3/2 { gs'4 as'4 b'4 }")
  const after = await edit(original, 'flats', point('1', 4))
  assert.equal(after.source, score("r4 \\grace { b16 df'16 } <ef' gf'>4 \\tuplet 3/2 { af'4 bf'4 b'4 }"))
  const anchors = await compare(original, after.source)
  assert.equal(anchors.filter(a => a.role === 'note_head').length, 7)
  assert.equal(anchors.filter(a => a.role === 'tuplet').length, 1)
})

test('double accidentals simplify and octave crossings do not merge compact chord tokens', async () => {
  const original = score("<cf'f'>4 bs4 css'4 bff'4")
  const { source } = await edit(original, 'sharps', point('1', 3))
  assert.equal(source, score("<b f'>4 c'4 d'4 a'4"))
  assert.equal((await compare(original, source)).filter(a => a.role === 'note_head').length, 5)
})

test('a reordered whole-chord tie and partial ties retain their original endpoints across a modulation', async () => {
  const original = modulation("r2 <fs'~ a'>2", "<ef' fs'~>4 fs'4 fs'2")
  const result = await edit(original, 'key', point('2', 2))
  assert.equal(result.source, modulation("r2 <gf'~ a'>2", "<ds' gf'~>4 gf'4 fs'2"))
  const ties = anchors => anchors.filter(a => a.role === 'tie').map(a => a.a).sort()
  assert.deepEqual(ties(await compare(original, result.source)), ['n:melody.1:1/t0', 'n:melody.2:0/t1'])
  const whole = score("r2 <fs' cs'>2~", "<cs' fs'>2 r2")
  const { source } = await edit(whole, 'flats', point('2'))
  assert.equal(source, score("r2 <gf' df'>2~", "<df' gf'>2 r2"))
  assert.deepEqual(ties(await compare(whole, source)), ['n:melody.1:1/t0', 'n:melody.1:1/t1'])
  await assert.rejects(edit(original, 'flats', point('1', 1)), /entire tie/)
  await assert.rejects(edit(original, 'sharps', point('2', 2), point('2')), /entire tie/)
  await assert.rejects(edit(whole, 'flats', point('2'), point('2')), /entire tie/)
})

test('local signatures include diatonic E sharp, B sharp, F flat and C flat', async () => {
  for (const [key, notes, expected] of [
    ['cs', "c'4 f'4 df'4 ef'4", "bs4 es'4 cs'4 ds'4"],
    ['cf', "b4 e'4 cs'4 ds'4", "cf'4 ff'4 df'4 ef'4"],
    ['c', "cs'4 ef'4 css'4 dff'4", "cs'4 ef'4 d'4 c'4"],
  ]) {
    const piece = music => score(music).replace('c \\major', key + ' \\major')
    const { source } = await edit(piece(notes), 'key', point('1', 3))
    assert.equal(source, piece(expected))
    await compare(piece(notes), source)
  }
})

test('voice two follows the staff key while retaining global indices and the untouched upper voice', async () => {
  const piece = (a, b) => modulation("<< { as'1 } \\\\ { " + a + " } >>", "<< { df''2 ef''2 } \\\\ { " + b + " } >>")
  const original = piece("cs'2 ds'2", "gf'2 af'2")
  const focus = point('1', 1)
  const result = await edit(original, 'key', point('2', 3), focus)
  assert.deepEqual(result, { source: piece("df'2 ef'2", "fs'2 gs'2"), focus })
  assert.ok((await compare(original, result.source)).some(a => a.a === 'n:melody.2:3/h0'))
  await assert.rejects(edit(original, 'key', point('2', 1), focus), /same voice/)
})

test('reject ambiguous keys, chord collisions, invalid ties, unsupported pitches and empty requests', async () => {
  const original = score("cs'1")
  for (const bad of [null, undefined, 'flat', ['flats'], 1])
    await assert.rejects(edit(original, bad), { code: 'invalid_edit' })
  await assert.rejects(edit(score('R1'), 'flats'), /pitched note/)
  for (const chord of ["<cs' df'>1", "<css' d'>1", "<fs' fs'>1"])
    await assert.rejects(edit(score(chord), 'sharps'), /already in the chord/)
  for (const note of ['cf,,,1', "gs''''''1"])
    await assert.rejects(edit(score(note), 'flats'), /out of range/)
  for (const notes of ["cs'2~ df'2", "cs'2~ r2", "cs'2~ \\grace { d'16 } cs'2"])
    await assert.rejects(edit(score(notes), 'flats', point('1', 1)), /matching pitch/)
  const ambiguous = original.replace('\\melody.1 |', '\\melody.1 | \\key g \\major \\melody.1 |')
  await assert.rejects(edit(ambiguous, 'key'), /local key/)
  assert.equal((await edit(ambiguous, 'flats')).source, ambiguous.replace("{ cs'1 }", "{ df'1 }"))
})
