'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')

async function printed(source) {
  const { makeIndex } = await import('../renderer/notation.js')
  const { positionContext } = await import('../renderer/selection-context.js')
  const summary = await inspect(source)
  const layout = await engrave(source)
  const index = makeIndex({ ...layout, summary }, await listEvents(source))
  const at = event => positionContext(event, summary)
  return { ...index, at, marks: index.marks.flat() }
}

test('a 4/4 note, its printed dynamic and a following rest report the same source positions as the score', async () => {
  const source = emptyScore('piano', 'Étude').replace('upper.1 = { R1 }', "upper.1 = { c'4 d'8 e'8\\f r2 }")
  const { ordered, marks, at } = await printed(source)
  const notes = ordered.filter(e => e.stream === 'upper')
  assert.deepEqual(notes.map(e => at(e).beat), ['1', '2', '2 + 1/2', '3'])
  const point = { part: 'Piano', voice: 1, bar: '1', beat: '2 + 1/2', unit: 4 }
  assert.deepEqual(at(notes[2]), point)
  assert.deepEqual(at(marks.find(m => m.role === 'dynamic')), point)
  assert.deepEqual(at(ordered.find(e => e.stream === 'lower')), { ...point, beat: '1' })
  assert.equal(at(marks.find(m => m.role === 'barline')).beat, '')
})

test('written eighths in 6/8 count from one and a sixteenth falls halfway between them', async () => {
  const source = emptyScore('empty', 'Sechs Achtel')
    .replace('melody.1 = { R1 }', "melody.1 = { R1 }\nmelody.2 = { c'8 d'8 e'8 f'16 g'16 a'8 b'8 }")
    .replace('\\melody.1 |', '\\melody.1 | \\time 6/8 \\melody.2 |')
  const { ordered, at } = await printed(source)
  assert.deepEqual(at(ordered[0]), { part: 'melody', bar: '1', voice: 1, beat: '1', unit: 4 })
  const points = ordered.slice(1).map(at)
  assert.deepEqual(points.map(p => p.beat), ['1', '2', '3', '4', '4 + 1/2', '5', '6'])
  assert.ok(points.every(p => p.unit === 8 && p.bar === '2'))
})

test('triplet positions in the second voice start after its spacer, independently of the first voice', async () => {
  const source = emptyScore('quartet', 'Stimmen').replace('violinTwo.1 = { R1 }',
    "violinTwo.1 = { << { e''2 f''2 } \\\\ { s4 \\tuplet 3/2 { d'8 e'8 f'8 } g'2 } >> }")
  const { ordered, marks, at } = await printed(source)
  const staff = ordered.filter(e => e.stream === 'violinTwo').map(at)
  assert.deepEqual(staff.map(p => [p.voice, p.beat]),
    [[1, '1'], [1, '3'], [2, '2'], [2, '2 + 1/3'], [2, '2 + 2/3'], [2, '3']])
  assert.deepEqual(at(marks.find(m => m.role === 'tuplet')),
    { part: 'Violin II', voice: 2, bar: '1', beat: '2', unit: 4 })
})

test('a pickup retains its own bar label and missing timing never falls back to event order or geometry', async () => {
  const source = emptyScore('empty', 'Auftakt')
    .replace('melody.1 =', 'melody.0 = { r8 }\nmelody.1 =')
    .replace('\\melody.1 |', '\\partial 8 \\melody.0 | \\melody.1 |')
  const { ordered, at } = await printed(source)
  const first = ordered[0]
  assert.deepEqual(at(first), { part: 'melody', voice: 1, bar: '0', beat: '1', unit: 4 })
  for (const onset of [undefined, null, NaN, -1, 0.1, 512]) assert.equal(at({ ...first, onset }).beat, '')
  assert.equal(at({ ...first, onset: 42.6, tuplet: { actual: 3, normal: 2 } }).beat, '')
  assert.deepEqual(at({ ...first, meter: undefined }), { part: 'melody', voice: 1, bar: '0', beat: '', unit: '' })
  assert.deepEqual(at(null), { part: '', voice: '', bar: '', beat: '', unit: '' })
})
