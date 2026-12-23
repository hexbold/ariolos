'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { relatedMarks, similarMarks } = require('../renderer/similar.js')

const solo = music => emptyScore('empty', 'Navigation').replace('melody.1 = { R1 }', 'melody.1 = { ' + music + ' }')
const piano = (upper, lower) => emptyScore('piano', 'Navigation')
  .replace('upper.1 = { R1 }', 'upper.1 = { ' + upper + ' }')
  .replace('lower.1 = { R1 }', 'lower.1 = { ' + lower + ' }')

async function preview(source) {
  const [layout, summary, events] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  const index = makeIndex({ ...layout, summary }, events)
  const marks = index.marks.flat()
  return { index, signs: role => marks.filter(m => m.role === role), related: mark => relatedMarks(index, mark) }
}

test('visit the live engraving by beat, staff, voice and source slot, regardless of value', async () => {
  const source = piano("<< { c''2-.-> d''2-. } \\\\ { e'4-. f'4-> g'4-. a'4-. } >>", 'c2-. d2->')
  const { index, signs, related } = await preview(source)
  const dot = signs('articulation').find(m => m.event.index === 0)
  const matches = related(dot)
  assert.deepEqual(matches.map(m => m.anchor.a), [
    'n:upper.1:0/m0', 'n:upper.1:0/m1', 'n:upper.1:2/m0', 'n:lower.1:0/m0', 'n:upper.1:3/m0',
    'n:upper.1:1/m0', 'n:upper.1:4/m0', 'n:lower.1:1/m0', 'n:upper.1:5/m0',
  ])
  assert.deepEqual(matches, similarMarks(index, dot, { match: 'kind' }))
  const filtered = (scope, exact) => relatedMarks(index, dot, { scope, exact }).map(m => m.anchor.a)
  assert.deepEqual(filtered('voice', true), ['n:upper.1:0/m0', 'n:upper.1:1/m0'])
  assert.deepEqual(filtered('staff', true), ['n:upper.1:0/m0', 'n:upper.1:2/m0',
    'n:upper.1:1/m0', 'n:upper.1:4/m0', 'n:upper.1:5/m0'])
  assert.deepEqual(filtered('system', false), matches.map(m => m.anchor.a))
  assert.deepEqual(filtered('score', true), similarMarks(index, dot).map(m => m.anchor.a))
  assert.deepEqual(filtered('unknown', true), [])
  assert.deepEqual(related({ ...dot }), [])
  assert.deepEqual(related(null), [])
  const fresh = await preview(source)
  assert.deepEqual(fresh.related(dot), [])
  assert.deepEqual(relatedMarks({ ...index, byID: fresh.index.byID }, dot), [])
})

test('separate chord ties by source head and distinguish slurs from phrasing slurs', async () => {
  const { signs, related } = await preview(solo(
    "<g' c'~ e'~>4(\\( <e' g' c'>4~) <c' e' g'>4( d'4)\\)"))
  assert.deepEqual(related(signs('tie')[0]).map(m => [m.event.index, m.headIndex]),
    [[0, 1], [0, 2], [1, 0], [1, 1], [1, 2]])
  assert.deepEqual(related(signs('slur')[1]).map(m => m.event.index), [0, 2])
  assert.equal(related(signs('phraseSlur')[0]).length, 1)
})

test('include a read-only hairpin and keep one stop per pedal even when a release shares the next attack', async () => {
  const lines = await preview(solo("c'4\\< d'4\\! e'4\\> f'4"))
  const hairpins = lines.signs('hairpin')
  assert.deepEqual(hairpins.map(m => m.editable), [true, false])
  for (const sign of hairpins) assert.deepEqual(lines.related(sign), hairpins)
  const { signs, related } = await preview(solo("c'4\\sustainOn d'4\\sustainOff\\sustainOn e'4 f'4\\sustainOff"))
  const pedals = signs('pedal')
  assert.equal(pedals.length, 4)
  const release = pedals.find(m => m.anchor.a === 'n:melody.1:1/m0')
  const matches = related(release)
  assert.equal(matches[0], release)
  assert.deepEqual(matches.map(m => m.anchor.a), ['n:melody.1:1/m0', 'n:melody.1:1/m1'])
})

test('syllables stay in their verse and a selected hyphen keeps its identity', async () => {
  let source = solo("c'4 d'4 e'4 f'4")
  for (const [verse, text] of [[1, 'Gu-ten Mor-gen'], [2, 'Schö-ne Tö-ne']])
    source = (await editScore(source, { action: 'lyrics', stream: 'melody', bar: '1', index: 0, verse, text })).source
  const { signs, related } = await preview(source)
  for (const verse of [1, 2]) {
    const hyphen = signs('lyric').find(m => m.verse === verse && m.anchor.a.endsWith(':2/hyphen'))
    const matches = related(hyphen)
    assert.equal(matches[2], hyphen)
    assert.deepEqual(matches.map(m => m.value), verse === 1 ? ['Gu', 'ten', 'Mor', 'gen'] : ['Schö', 'ne', 'Tö', 'ne'])
    assert.ok(matches.every(m => m.verse === verse))
  }
})

test('signatures and barlines on separate staves remain distinct even with shared anchor IDs', async () => {
  const { index, signs, related } = await preview(piano("c'1", 'R1'))
  for (const role of ['meterChange', 'clef', 'barline']) {
    assert.deepEqual(related(signs(role)[0]).map(m => m.event.stream), ['upper', 'lower'])
    assert.deepEqual(relatedMarks(index, signs(role)[1], { scope: 'staff' }), [signs(role)[1]])
  }
  assert.deepEqual(relatedMarks(index, signs('clef')[1], { exact: true }), [signs('clef')[1]])
  assert.equal(relatedMarks(index, signs('meterChange')[0], { exact: true }).length, 2)
})

test('filter hairpins by opening direction and ties by source pitch, independently of chord order', async () => {
  const first = await preview(solo("c'4\\p\\< d'4\\f\\> e'4\\p\\< f'4\\f"))
  const cresc = first.signs('hairpin').find(m => m.operation === 'crescendo')
  assert.deepEqual(relatedMarks(first.index, cresc, { exact: true }).map(m => m.event.index), [0, 2])
  const second = await preview(solo("<c' e'>4~ <e' c'>4~ <c' e'>4 d'4"))
  const e = second.signs('tie').find(m => m.headIndex === 1 && m.event.index === 0)
  assert.deepEqual(relatedMarks(second.index, e, { exact: true }).map(m => m.headIndex), [1, 0])
})

test('compare barline and inline tempo by unit, speed and text, ignoring different SVG anchor IDs', async () => {
  const { index, signs } = await preview(solo("c'4 \\tempo 4=96 d'4 \\tempo 4=60 e'4 \\tempo \"Andante\" 4=96 f'4"))
  const start = signs('tempo').find(m => !m.atBeat)
  assert.equal(relatedMarks(index, start).length, 4)
  assert.deepEqual(relatedMarks(index, start, { exact: true }).map(m => m.anchor.a), ['m:1/tempo', 'm:1/tempo.0'])
})

test('a volta across pages is one stop and its closing strokes belong to repeat signs', async () => {
  const bars = Array.from({ length: 100 }, (_, i) => i + 1)
  const source = emptyScore('piano', 'Navigation')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', bars.map(n =>
      'upper.' + n + " = { c'4 d'4 e'4 f'4 }\nlower." + n + ' = { c4 d4 e4 f4 }').join('\n'))
    .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => {
      const ref = n => '\\' + stream + '.' + n + ' |'
      return ref(1) + ' \\repeat volta 2 { ' + ref(2) + ' } \\alternative { { ' +
        bars.slice(2, 98).map(ref).join(' ') + ' } { ' + ref(99) + ' } } ' + ref(100)
    })
  const { signs, related } = await preview(source)
  const repeats = signs('repeat')
  const continuation = repeats.find(m => m.anchor.a === 'r:0/e0' && m.page > 0)
  assert.ok(continuation)
  const endings = related(continuation)
  assert.equal(endings[0], continuation)
  assert.deepEqual(endings.map(m => m.anchor.a), ['r:0/e0', 'r:0/e1'])
  const strokes = related(repeats.find(m => m.anchor.a === 'r:0/e0/end'))
  assert.deepEqual(strokes.map(m => [m.event.stream, m.anchor.a]), [
    ['upper', 'r:0/start'], ['lower', 'r:0/start'], ['upper', 'r:0/e0/end'], ['lower', 'r:0/e0/end'],
  ])
})
