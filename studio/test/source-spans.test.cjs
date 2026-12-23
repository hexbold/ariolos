'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')

// Duplicate the music in comments on both sides of the actual definition.
const solo = music => emptyScore('empty', 'Etüde 🎹')
  .replace('melody.1 = { R1 }', '% 🎶 ' + music + '\nmelody.1 = { ' + music + ' } % ' + music)
  .replaceAll('\n', '\r\n')

async function desktop(source) {
  const [layout, summary, events, plain] = await Promise.all([
    engrave(source), inspect(source), listEvents(source, { sourceSpans: true }), listEvents(source),
  ])
  assert.ok(plain.every(event => !Object.hasOwn(event, 'sourceSpan')))
  assert.deepEqual(events.map(({ sourceSpan, ...data }) => data), plain)
  const index = makeIndex({ ...layout, summary }, events)
  assert.equal(index.ordered.length, events.length)
  for (const event of index.ordered) {
    const { start, end, heads } = event.sourceSpan
    assert.ok(0 <= start && start < end && end <= source.length)
    assert.equal(heads.length, (event.drums || event.pitches).length)
    for (const [a, b] of heads) assert.ok(start <= a && a < b && b <= end)
    const prefix = source.slice(0, heads[0]?.[0] ?? start).split('\n')
    assert.equal(prefix.length, event.line)
    assert.equal([...prefix.at(-1)].length, event.col)
  }
  return index.ordered
}

function slices(source, events) {
  return events.map(({ sourceSpan: { start, end, heads } }) =>
    [source.slice(start, end), heads.map(([a, b]) => source.slice(a, b))])
}

test('UTF-16 offsets include written duration but exclude post-events and isolate pitch spelling on each head', async () => {
  const chord = "<\tcs'!-1~ e'?-3 g'^5 > 4"
  const music = chord + ":32\\p-.^\"dolce 🎼\"<g' cs'>4 r8. d'16 e'4"
  const source = solo(music)
  const events = await desktop(source)
  const start = source.indexOf('melody.1 = { ') + 'melody.1 = { '.length
  assert.equal(events[0].sourceSpan.start, start)
  assert.equal(events[0].sourceSpan.end, start + chord.length)
  assert.deepEqual(slices(source, events), [
    [chord, ["cs'", "e'", "g'"]], ["<g' cs'>4", ["g'", "cs'"]], ['r8.', []], ["d'16", ["d'"]], ["e'4", ["e'"]],
  ])
})

test('identical compact notes after grace notes and quoted text resolve to the original timed anchors', async () => {
  const source = solo("\\grace { b16 c'16 } c'4^\"🎹 c'4\"c'4d'4e'4")
  const events = await desktop(source)
  assert.deepEqual(events.map(e => e.engravingIndex), [2, 3, 4, 5])
  const first = source.indexOf("c'4^", source.indexOf('melody.1 ='))
  const second = first + "c'4^\"🎹 c'4\"".length
  assert.deepEqual(events.map(e => e.sourceSpan.start), [first, second, second + 3, second + 6])
})

test('keep native branch indices and leave unsupported heads and spacers without guessed locations', async () => {
  const source = solo("<< { s4 b'4 <d'' f''>2 } \\\\ { a'2 r2 } >>")
  const events = await desktop(source)
  assert.deepEqual(events.map(e => [e.voice, e.index]), [[1, 1], [1, 2], [2, 3], [2, 4]])
  assert.deepEqual(slices(source, events), [
    ["b'4", ["b'"]], ["<d'' f''>2", ["d''", "f''"]], ["a'2", ["a'"]], ['r2', []],
  ])
  const gap = solo("<c'-6 d'>4 d'4 <c' d'>2")
  const supported = await desktop(gap)
  assert.deepEqual(supported.map(e => e.index), [1, 2])
  assert.deepEqual(slices(gap, supported), [["d'4", ["d'"]], ["<c' d'>2", ["c'", "d'"]]])
})

test('use literal subdivisions, accidentals and full-rest scales instead of inferred performance durations', async () => {
  const source = solo("\\repeat tremolo 4 { c'16 <e' g'>16 } \\tuplet 3/2 { fs'!8 af'?8 r8 } d'4")
  const events = await desktop(source)
  assert.equal(events[0].duration, '4')
  assert.deepEqual(slices(source, events), [
    ["c'16", ["c'"]], ["<e' g'>16", ["e'", "g'"]], ["fs'!8", ["fs'"]], ["af'?8", ["af'"]], ['r8', []], ["d'4", ["d'"]],
  ])
  for (const rest of ['R1*1', 'R1*1/1', 'R1*3/4']) {
    const text = solo(rest).replace('\\time 4/4', rest.endsWith('3/4') ? '\\time 3/4' : '\\time 4/4')
    assert.deepEqual(slices(text, await desktop(text)), [[rest, []]])
  }
})

test('drum heads retain their original aliases and the exact chord boundaries', async () => {
  const source = emptyScore('jazz', 'Schlagzeug 🎵')
    .replace('\\drummode { R1 }', '\\drummode { <bassdrum snare>4:32\\p hihat4 r2 }')
  const drums = (await desktop(source)).filter(e => e.drums)
  assert.deepEqual(drums.map(e => e.drums), [['bd', 'sn'], ['hh'], []])
  assert.deepEqual(slices(source, drums), [
    ['<bassdrum snare>4', ['bassdrum', 'snare']], ['hihat4', ['hihat']], ['r2', []],
  ])
})
