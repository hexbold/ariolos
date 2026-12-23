'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { parse, listEvents } = require('../edit.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { clefMap } = require('../clefs.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { sourcePositions } = require('../renderer/source-positions.js')

const piano = emptyScore('piano', 'Etüde 🎼')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
    'upper.1 = { c4^"\\\\clef bass" \\clef\t"bass" <  d-2 f  >4\\p \\clef alto r4 e4 }',
    '% 🎵 \\clef tenor\nlower.1 = { c8 \\clef tenor d8 a4 \\clef\n  soprano b2 }',
    'upper.2 = { R1 }',
    'lower.2 = { c4 d4 e4 f4 }',
  ].join('\n'))
  .replace('\\upper.1 |', '\\upper.1 | % 🎵 \\clef "treble_8" \\upper.2 |\n  \\clef "treble_8" \\upper.2 |')
  .replace('\\lower.1 |', '\\lower.1 | \\clef treble \\lower.2 |')
  .replaceAll('\n', '\r\n')

test('clef spans are opt-in, exact UTF-16 ranges, independent of the cached assemblies', async () => {
  const snapshot = { source: piano, ...await parse(piano) }
  const spans = clefMap(snapshot, { sourceSpans: true })
  const plain = clefMap(snapshot)
  assert.equal(spans.size, 8)
  for (const [id, { sourceSpan, ...info }] of spans) {
    assert.deepEqual(plain.get(id), info)
    const raw = piano.slice(sourceSpan.start, sourceSpan.end)
    assert.equal(raw.replace(/^\\clef\s+"?|"$/g, ''), info.value)
  }
  assert.ok((await listEvents(piano)).every(event => !event.sourceSpan && !event.clefChange?.sourceSpan))
})

test('interleaved inline and bar clefs in both hands link to their own printed signs, including CRLF and emoji', async () => {
  const [layout, summary, events] = await Promise.all([
    engrave(piano), inspect(piano), listEvents(piano, { sourceSpans: true }),
  ])
  const index = makeIndex({ ...layout, summary }, events)
  const { selection, target } = sourcePositions(piano, index)
  const text = piano.replaceAll('\r\n', '\n')
  const signs = index.marks.flat().filter(mark => mark.role === 'clef')
  // Inline IDs are chronological across staves. A change in the left hand
  // precedes the first one in the right hand, then both change on beat 3.
  const commands = [
    ['m:1/clef@0', 'upper', '1', 0, 'upper = {', '\\clef treble'],
    ['m:1/clef@1', 'lower', '1', 0, 'lower = {', '\\clef bass'],
    ['m:1/clef@1.0', 'lower', '1', 1, 'c8 ', '\\clef tenor'],
    ['m:1/clef@0.1', 'upper', '1', 1, 'bass" ', '\\clef\t"bass"'],
    ['m:1/clef@0.2', 'upper', '1', 2, '4\\p ', '\\clef alto'],
    ['m:1/clef@1.3', 'lower', '1', 3, 'a4 ', '\\clef\r\n  soprano'],
    ['m:2/clef@0', 'upper', '2', 0, '\\upper.2 |\r\n', '\\clef "treble_8"'],
    ['m:2/clef@1', 'lower', '2', 0, '\\lower.1 |', '\\clef treble'],
  ]
  assert.equal(signs.length, commands.length)
  for (const [anchor, stream, bar, i, after, token] of commands) {
    const sign = signs.find(mark => mark.anchor.a === anchor)
    assert.ok(sign, anchor)
    const event = sign.event
    assert.deepEqual([event.stream, event.bar, event.index], [stream, bar, i], anchor)
    const start = piano.indexOf(token, piano.indexOf(after) + after.length)
    assert.ok(start >= 0)
    assert.deepEqual(event.sourceSpan.clef, { start, end: start + token.length })
    assert.equal(event.clefChange.sourceSpan, undefined)
    const range = selection(event, 0, sign)
    assert.equal(text.slice(range.start, range.end), token.replaceAll('\r\n', '\n'), anchor)
    assert.ok(target(range.start, range.end)?.mark === sign, anchor)
    assert.ok(target(range.end - 1)?.mark === sign, anchor)
    assert.equal(target(range.end), undefined)
  }
  assert.equal(target(text.indexOf('\\clef tenor')), undefined)
  assert.equal(target(text.indexOf('\\clef "treble_8"')), undefined)
  assert.equal(target(text.indexOf('\\\\clef bass'))?.mark?.role, 'text')
  assert.equal(target(text.indexOf('d-2'))?.head, 0)
  assert.equal(target(text.indexOf('f  >'))?.head, 1)
  assert.ok(events.filter(event => !event.clefChange).every(event => !event.sourceSpan.clef))
})

test('ambiguous inline commands do not steal the following clef or its source range', async () => {
  const source = emptyScore('empty', 'Etüde').replace('R1', 'c4 \\clef bass \\clef tenor d4 \\clef alto e4 f4')
  const events = await listEvents(source, { sourceSpans: true })
  assert.equal(events.length, 4)
  assert.ok(events[0].sourceSpan.clef)
  assert.ok(events.slice(1).every(event => !event.sourceSpan.clef))
})

test('clefs inside both volta endings point into their original written commands', async () => {
  const source = emptyScore('empty', 'Refrain 🎶')
    .replace('melody.1 = { R1 }', [1, 2, 3].map(i => 'melody.' + i + ' = { c1 }').join('\n'))
    .replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | } \\alternative { { % 🎼 \\clef alto\n' +
      '  \\clef alto \\melody.2 | } { \\clef tenor \\melody.3 | } }')
    .replaceAll('\n', '\r\n')
  const events = await listEvents(source, { sourceSpans: true })
  for (const [bar, token] of [['2', '\\clef alto'], ['3', '\\clef tenor']]) {
    const start = source.lastIndexOf(token)
    assert.deepEqual(events.find(event => event.bar === bar)?.sourceSpan.clef, { start, end: start + token.length })
  }
})
