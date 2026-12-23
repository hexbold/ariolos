'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')

const score = (...bars) => emptyScore('empty', 'Liegetöne 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + " } % c'4~").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = (bar = '1', index = 0, head = 0) => ({ stream: 'melody', bar, index, head })
const edit = (source, duration, where = point()) =>
  editScore(source, { ...where, action: 'tiedDuration', duration })
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'

async function sounds(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { parseMidi } = await import('../renderer/player-midi.js')
  const [{ midi, bar_map }, { pages }] = await Promise.all([playback(source), engrave(source)])
  const ties = pages.flatMap(p => p.anchors.filter(a => a.role === 'tie').map(a => a.a))
  const notes = parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
  return { ties, notes }
}

test('the first, middle and last fragment address one attack without changing the next note', async () => {
  const old = score("r2. f'4~", "f'4~ f'8 r8 g'2")
  const expected = score("r2. f'4~", "f'2 g'2")
  for (const where of [point('1', 1), point('2'), point('2', 1)]) {
    const result = await edit(old, '2.', where)
    assert.deepEqual(result, { source: expected, focus: point('1', 1) })
  }
  const longer = await sounds(expected)
  assert.deepEqual(longer.notes, [[65, 1.875, 3.75], [67, 3.75, 5]])
  assert.deepEqual(longer.ties, ['n:melody.1:1/t0'])
  const shorter = await edit(expected, '8', point('2'))
  assert.equal(shorter.source, score("r2. f'8 r8", "r2 g'2"))
  assert.deepEqual(await sounds(shorter.source), { notes: [[65, 1.875, 2.1875], [67, 3.75, 5]], ties: [] })
  await assert.rejects(edit(expected, '1', point('2')), { code: 'unsupported_edit' })
})

test('whole chords follow reordered heads and recover a measure rest when the continuation disappears', async () => {
  const source = score("r2. <c' e'>4~", "<e' c'>4 r2.")
  const where = point('2')
  const result = await edit(source, '2.', where)
  assert.deepEqual(result.focus, point('1', 1, 1))
  assert.equal(result.source, score("r2. <c' e'>4~", "<e' c'>2 r2"))
  assert.deepEqual((await sounds(result.source)).notes, [[60, 1.875, 3.75], [64, 1.875, 3.75]])
  const back = await edit(result.source, '4', where)
  assert.deepEqual(back, { source: score("r2. <c' e'>4", 'R1'), focus: result.focus })
  assert.equal((await sounds(back.source)).ties.length, 0)
})

test('a new tie copies only pitches, keeping fingerings, print accidentals, text and dynamics on the attack', async () => {
  const head = "r2. <cs'!-1 e'?-3>4"
  const marks = '\\p^"~ 🎻"'
  const original = score(head + marks, 'R1')
  const extended = await edit(original, '2..', point('1', 1, 1))
  assert.equal(extended.source, score(head + '~' + marks, "<cs' e'>2~ <cs' e'>8 r8 r4"))
  const result = await sounds(extended.source)
  assert.deepEqual(result.notes, [[61, 1.875, 4.0625], [64, 1.875, 4.0625]])
  assert.equal(result.ties.length, 4)
  assert.equal((await edit(extended.source, '4', point('2', 1))).source, original)
})

test('unchanged timing keeps the exact engraving, and an existing directed tie stays in place', async () => {
  const original = score("r2. c'4\\p^~", "c'8~  c'8 r2.")
  assert.equal((await edit(original, '2', point('2', 1))).source, original)
  const resized = await edit(original, '2.', point('1', 1))
  assert.equal(resized.source, score("r2. c'4\\p^~", "c'2 r2"))
  await sounds(resized.source)
  const oneBar = await edit(score("c'4\\p~ c'4 r2"), '2.', point('1', 1))
  assert.equal(oneBar.source, score("c'2.\\p r4"))
  assert.deepEqual((await sounds(oneBar.source)).notes, [[60, 0, 1.875]])
  const compact = await edit(score("c'4\\p~c'8r8d'2"), '2', point('1', 1))
  assert.equal(compact.source, score("c'2\\p d'2"))
  await sounds(compact.source)
})

test('a pickup, three quarters and a scaled five-quarter rest use the actual written bar lengths', async () => {
  const source = score('R2.', 'R1*5/4')
    .replace('melody.1 =', "melody.0 = { c'8 }\r\nmelody.1 =")
    .replace('\\time 4/4', '\\time 3/4')
    .replace('\\melody.1 |', '\\partial 8 \\melody.0 | \\melody.1 | \\time 5/4 \\mark \\default')
  const result = await edit(source, '1', point('0'))
  assert.equal(result.source, source.replace("c'8 }", "c'8~ }").replace('R2.', "c'2.~")
    .replace('R1*5/4', "c'8 r8 r4 r2 r4"))
  assert.deepEqual((await sounds(result.source)).notes, [[60, 0, 2.5]])
  for (const bar of ['0', '1', '2'])
    assert.deepEqual(await edit(result.source, '8', point(bar)), { source, focus: point('0') })
})

test('projected voices restore the correct global index and never absorb a different voice', async () => {
  const first = "c''4 d''4 e''4 f''4", next = "g''1"
  const original = score(voices(first, "r2. c'4~"), voices(next, "c'4 r2."))
  const result = await edit(original, '1', point('2', 1))
  assert.deepEqual(result.focus, point('1', 5))
  assert.equal(result.source, score(voices(first, "r2. c'4~"), voices(next, "c'2. r4")))
  assert.deepEqual((await sounds(result.source)).notes.filter(n => n[0] === 60), [[60, 1.875, 4.375]])
  const shorter = await edit(result.source, '8', point('2', 1))
  assert.equal(shorter.source, score(voices(first, "r2. c'8 r8"), voices(next, 'r1')))
  await sounds(shorter.source)
  await assert.rejects(edit(score(voices(first, "r2. c'4"), 'R1'), '2', point('1', 5)),
    { code: 'unsupported_edit' })
  await assert.rejects(edit(score("r2. c'4", voices('r1', next)), '2', point('1', 1)),
    { code: 'unsupported_edit' })
})

test('protect partial ties, hidden slots, tuplets, annotations and repeated attacks', async () => {
  for (const music of ["<c'~ e'>2 <c' e'>2", "c'2~ <c' e'>2", "<c' c'>2~ <c' c'>2",
    "c'2~~ c'2", "c'2~ d'2", "c'2~ c'!2", "c'2~ c'2-2", "c'2~ c'2\\p",
    "c'2~ \\clef bass c'2", "c'2~ \\tuplet 3/2 { c'4 d'4 e'4 }"]) {
    for (const index of [0, 1])
      await assert.rejects(edit(score(music), '4', point('1', index)), { code: 'unsupported_edit' }, music)
  }
  for (const tail of ["c'1", "r8 c'8 r2.", 'r4\\p r2.', 'r4 \\breathe r2.', 's4 r2.',
    'r4^"Solo" r2.', '\\tuplet 3/2 { r8 r8 r8 } r2.', 'r8 \\clef bass r8 r2.', 'r8 % 🎵\n r8 r2.'])
    await assert.rejects(edit(score("r2. c'4", tail), '2', point('1', 1)), { code: 'unsupported_edit' }, tail)
  for (const left of ["c'4:32", "c'4\\laissezVibrer", "c'4\\breathe", "c'4-."])
    await assert.rejects(edit(score('r2. ' + left, 'R1'), '2', point('1', 1)), { code: 'unsupported_edit' })
  await assert.rejects(edit(score("r2. c'4"), '2', point('1', 1)), /Add a bar/)
  await assert.rejects(edit(score('R1'), '4'), { code: 'invalid_edit' })
  for (const value of ['3', '4...', '4~ c4', undefined, 2])
    await assert.rejects(edit(score("c'1"), value), { code: 'invalid_edit' })
})

test('a one-tick remainder can borrow a free rest but never the following attack', async () => {
  const tail = ' r128. r128 r64 r16 r8 r4 r2'
  const result = await edit(score("c'128.. r128.." + tail), '128.')
  assert.equal(result.source, score("c'128. r64" + tail))
  await sounds(result.source)
  await assert.rejects(edit(score("c'128.. d'128.." + tail), '128.'), { code: 'unsupported_edit' })
})

test('the shared editor protects repeat jumps and keeps sung syllables on their attacks', async () => {
  const original = score("r2. c'4", "r2 d'2")
  const repeat = await editScore(original, { ...point(), action: 'repeat', end: '1' })
  await assert.rejects(edit(repeat.source, '2', point('1', 1)), { code: 'unsupported_edit' })
  const verse = await editScore(original, { ...point('1', 1), action: 'lyrics', verse: 1, text: 'Gu-ten' })
  const result = await edit(verse.source, '2.', point('1', 1))
  await sounds(result.source)
  const sung = (await listEvents(result.source)).filter(e => e.lyricIndex != null)
  assert.deepEqual(sung.map(e => [e.pitches[0], e.lyricIndex]), [["c'", 0], ["d'", 1]])
})
