'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { engrave, playback } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')

const symbol = value => '^\\markup { \\bold "' + value + '" }'
const score = (...bars) => emptyScore('empty', 'Harmonie')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % 🎼 ' + symbol('Cmaj7/E')).join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const modulation = (...bars) => score(...bars).replace('\\melody.2 |', '\\key g \\major \\melody.2 |')
const point = (bar = '1', index = 0) => ({ stream: 'melody', bar, index, head: 0 })
const edit = (source, change, end = point(), from = point()) =>
  editScore(source, { ...from, action: 'range', operation: 'interval', end, ...change })

test('a diatonic second transposes G5 and Cmaj7/E to A5 and Dmaj7/F only when opted in', async () => {
  const piece = (pitch, label) => score(pitch + '4' + symbol(label) + " a''4" + symbol('Em7') + ' r2')
  const source = piece("g''", 'Cmaj7/E')
  const notesOnly = await edit(source, { steps: 1 })
  assert.equal(notesOnly.source, piece("a''", 'Cmaj7/E'))
  assert.deepEqual(await edit(source, { steps: 1, includeHarmony: false }), notesOnly)
  const result = await edit(source, { steps: 1, includeHarmony: true })
  assert.deepEqual(result, { source: piece("a''", 'Dmaj7/F'), focus: point() })
  assert.deepEqual((await playback(result.source)).midi, (await playback(notesOnly.source)).midi)
  const chromatic = await edit(source, { steps: 1, semitones: 2, includeHarmony: true })
  assert.equal(chromatic.source, piece("a''", 'Dmaj7/F#'))
  assert.equal((await edit(chromatic.source, { steps: -1, semitones: -2, includeHarmony: true })).source, source)
})

test('only the canonical chord moves among fingerings, dynamics, plain text, foreign markup and N.C.', async () => {
  const other = '-.\\p^"Cmaj7/E"^\\markup { \\italic "C" }_\\markup { \\bold "G7" }^\\markup { \\bold "dolce" }'
  const piece = (heads, label) => score(heads + '2' + other + symbol(label) + ' r2' + symbol('N.C.'))
  const original = piece("<c'-1 g'-5>", 'C7(b9)/E')
  const result = await edit(original, { includeHarmony: true, steps: 1 }, point('1', 1))
  assert.equal(result.source, piece("<d'-1 a'-5>", 'D7(b9)/F'))
  const [chord, rest] = await listEvents(result.source)
  assert.equal(chord.postMarks[8].value, 'D7(b9)/F')
  assert.equal(rest.postMarks[0].value, 'N.C.')
  const { pages: [page], warnings } = await engrave(result.source)
  assert.ok(page.anchors.some(a => a.a === 'n:melody.1:0/m8' && a.role === 'text' && a.width > 0))
  assert.deepEqual(warnings.filter(w => w.code === 'text.missing'), [])
})

test('symbols on rests use each local key for diatonic motion and one interval for a target key', async () => {
  const piece = (a, b) => modulation('R1' + symbol(a), 'r2' + symbol(b) + ' r2' + symbol('N.C.'))
  const source = piece('D7/A', 'D7/A')
  const end = point('2', 1)
  const result = await edit(source, { steps: 2, includeHarmony: true }, end)
  assert.equal(result.source, piece('F7/C', 'F#7/C'))
  const target = await edit(source, { targetKey: 'e', direction: 'up', includeHarmony: true }, end)
  assert.equal(target.source, piece('F#7/C#', 'F#7/C#'))
  await engrave(target.source)
  await assert.rejects(edit(source, { steps: 2 }, end), /pitched note/)
})

test('enharmonic keys change both names while preserving playback, and carry tied heads across modulations', async () => {
  const piece = (pitch, name) => score(pitch + '1' + symbol(name)).replace('c \\major', 'fs \\major')
  const original = piece("fs'", 'F#maj7/A#')
  const result = await edit(original, { targetKey: 'gf', includeHarmony: true })
  assert.equal(result.source, piece("gf'", 'Gbmaj7/Bb'))
  assert.deepEqual((await playback(result.source)).midi, (await playback(original)).midi)
  const tied = modulation("d'1~" + symbol('D/A'), "d'1" + symbol('D/A'))
  const moved = await edit(tied, { steps: 2, includeHarmony: true }, point('2'))
  assert.equal(moved.source, modulation("f'1~" + symbol('F/C'), "f'1" + symbol('F#/C')))
  await engrave(moved.source)
  await assert.rejects(edit(tied, { steps: 2, includeHarmony: true }), /entire tie/)
})

test('only the selected voice changes, including its rest and tuplet across unequal global indices', async () => {
  const piece = (label, music) => score(
    "<< { g''1" + symbol('C') + ' } \\\\ { r1' + symbol(label) + ' } >>',
    "<< { g''2" + symbol('E') + " a''2 } \\\\ { \\tuplet 3/2 { " + music + " } e'2 } >>")
  const source = piece('C', "c'4" + symbol('C6/9/E') + " d'4 e'4")
  const from = point('1', 1)
  const result = await edit(source, { steps: 1, includeHarmony: true }, point('2', 3), from)
  assert.deepEqual(result.focus, from)
  assert.equal(result.source, piece('D', "d'4" + symbol('D6/9/F') + " e'4 e'4"))
  await engrave(result.source)
})

test('an unwriteable root, bass, stale markup or duplicate symbol blocks the whole selected range', async () => {
  const piece = tail => score("c'2" + symbol('C') + ' r2' + tail)
  const end = point('1', 1)
  for (const name of ['C#', 'D7/G#']) {
    const source = piece(symbol(name))
    const options = { steps: 0, semitones: 1 }
    await assert.rejects(edit(source, { ...options, includeHarmony: true }, end), /double accidental in a chord symbol/)
    assert.equal((await edit(source, options, end)).source, source.replace("c'2", "cs'2"))
  }
  for (const tail of [symbol('C') + symbol('F'), symbol('G').replace('{ ', '{  ')]) {
    const source = piece(tail)
    await assert.rejects(edit(source, { steps: 2, includeHarmony: true }, end), { code: 'unsupported_edit' })
    assert.equal((await edit(source, { steps: 2, includeHarmony: false }, end)).source, source.replace("c'2", "e'2"))
  }
  for (const includeHarmony of [null, 'false', 0, 1])
    await assert.rejects(edit(piece(symbol('C')), { steps: 1, includeHarmony }), { code: 'invalid_edit' })
})
