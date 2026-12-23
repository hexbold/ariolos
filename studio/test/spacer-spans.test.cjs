'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { inspect, engrave } = require('../engine.cjs')
const { makeIndex, hitObject, objectsFor, phraseBetween } = require('../renderer/notation.js')
const { sourcePositions } = require('../renderer/source-positions.js')

const voices = (...rows) => '<< ' + rows.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
async function score(...bars) {
  const source = emptyScore('empty', 'Stimmen 🎵')
    .replace('melody.1 = { R1 }', bars.map((music, i) =>
      'melody.' + (i + 1) + ' = { ' + music + ' } % s4 ( )').join('\n'))
    .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
    .replaceAll('\n', '\r\n')
  const [layout, summary, plain, events] = await Promise.all([
    engrave(source), inspect(source), listEvents(source), listEvents(source, { sourceSpans: true }),
  ])
  assert.deepEqual(events.map(({ sourceSpan, ...event }) => event), plain)
  const index = makeIndex({ ...layout, summary }, events)
  const marks = index.marks.flat().filter(m => ['slur', 'phraseSlur', 'hairpin', 'trillSpan', 'pedal'].includes(m.role))
  const positions = sourcePositions(source, index)
  const token = (event, role, edge) => event.sourceSpan.marks.find(m => m.role === role && m.edge === edge)
  const selected = sign => positions.target(source.slice(0, sign.start).replaceAll('\r\n', '\n').length)?.mark
  const at = (bar, j) => index.byID.get('n:melody.' + bar + ':' + j)
  return { index, marks, at, token, selected }
}

test('a first-voice slur after a spacer stays selectable on the real curve and both source tokens', async () => {
  const { index, marks, at, token, selected } = await score(
    voices("s4 c''4( d''4 e''4", "<g~ b>1"),
    voices("\\tuplet 3/2 { f''8[ g''8 a''8] } b''2.)", "<g c'>1"))
  assert.equal(marks.length, 1)
  const [arc] = marks
  assert.equal(arc.anchor.a, 'n:melody.1:1/m0')
  assert.equal(arc.event, at(1, 1))
  assert.equal(arc.last, at(2, 3))
  assert.equal(arc.editable, true)
  assert.equal(at(1, 0), undefined)
  assert.equal(arc.event.prev, undefined)
  assert.deepEqual(phraseBetween(arc.event, arc.last).map(e => e.index), [1, 2, 3, 0, 1, 2, 3])
  const [x, y] = arc.curve[Math.floor(arc.curve.length / 2)]
  assert.equal(hitObject(index, arc.page, x, y, 1000, 1414).mark, arc)
  assert.ok(objectsFor(index, { event: arc.last, head: 0 }).some(item => item.mark === arc))
  for (const [event, edge] of [[arc.event, 'start'], [arc.last, 'end']])
    assert.equal(selected(token(event, arc.role, edge)), arc)
})

test('two simultaneous slurs keep distinct global addresses across bars of different voice lengths', async () => {
  const { marks, at, token, selected } = await score(
    voices("c''1(", "s4 a4( b4 c'4"), voices("d''2 e''2)", "d'4 e'4) s2"))
  assert.equal(marks.length, 2)
  for (const [voice, first, last] of [[1, 0, 1], [2, 2, 3]]) {
    const arc = marks.find(m => m.event.voice === voice)
    assert.equal(arc.event, at(1, first))
    assert.equal(arc.last, at(2, last))
    assert.equal(arc.last.voice, voice)
    const close = token(arc.last, 'slur', 'end')
    assert.deepEqual(close.from, { bar: '1', index: first, markIndex: 0 })
    assert.equal(selected(close), arc)
  }
  assert.equal(at(2, 3).gapAfter, true)
  assert.equal(at(2, 3).next, undefined)
})

test('printed spans between leading and trailing spacers resolve all segments to one pair of notes', async () => {
  for (const [role, start, end] of [
    ['slur', '(', ')'], ['phraseSlur', '\\(', '\\)'], ['trillSpan', '\\startTrillSpan', '\\stopTrillSpan'],
    ['pedal', '\\sustainOn', '\\sustainOff'], ['hairpin', '\\<', '\\!'],
  ]) {
    const { marks, at, token, selected } = await score(voices("c'2 d'2", 's4 e4' + start + ' f4' + end + ' s4'))
    assert.equal(marks.length, role === 'pedal' ? 2 : 1)
    const line = marks[0].segments[0]
    for (const m of marks) {
      assert.equal(m.role, role)
      assert.equal(m.event, at(1, 3))
      assert.equal(m.last, at(1, 4))
      assert.equal(m.segments[0], line)
    }
    assert.equal(selected(token(line.last, role, 'end')), line)
    assert.equal(line.event.prev, undefined)
    assert.equal(line.last.next, undefined)
  }
})

test('a plain spacer divides visible runs, even across a barline, without suppressing adjacent complete arcs', async () => {
  const { marks, at } = await score("c'8( d'8) s2 e'8( f'8)")
  assert.deepEqual(marks.map(m => [m.event.index, m.last.index]), [[0, 1], [3, 4]])
  assert.deepEqual(phraseBetween(at(1, 1), at(1, 3)), [])
  for (const bars of [
    ["c'4( s4 e'4 f'4)"], ["c'2( s2", "d'2 e'2)"], ["c'1(", "s4 d'4 e'4 f'4)"],
    ["c'1(", 's1', "g'1)"], ["s4\\pp e'4( f'4 g'4)"], ["s1*1/4 e'4( f'4 g'4)"],
    ["c'4\\rest d'4( e'4 f'4)"], ["c'4... d'32 e'4( g'4)"],
  ]) {
    const { index, marks: [arc], token, selected } = await score(...bars)
    assert.equal(arc.editable, false)
    assert.equal(arc.last, null)
    assert.equal(arc.event.slurEnd, undefined)
    const close = token(index.ordered.at(-1), 'slur', 'end')
    assert.equal(close.from, undefined)
    assert.equal(selected(close), undefined)
  }
})

test('a hairpin stays in its own voice and stops at a missing voice', async () => {
  const first = voices("c'2 d'2", 's4 e4\\< f2')
  const next = voices("c'4\\f d'2.", 'g2 a2\\mf')
  const { at, token, marks: [line] } = await score(first, next)
  assert.equal(line.event, at(1, 3))
  assert.equal(line.last, at(2, 3))
  assert.equal(token(at(2, 0), 'hairpin', 'end'), undefined)
  assert.deepEqual(token(line.last, 'hairpin', 'end').from, { bar: '1', index: 3, markIndex: 0 })
  const gap = await score(first, "g'1", next)
  assert.equal(gap.marks[0].last, null)
  assert.equal(gap.marks[0].editable, false)
  assert.equal(gap.token(gap.at(3, 3), 'hairpin', 'end'), undefined)
})
