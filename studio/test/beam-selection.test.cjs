'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents, editScore } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const ui = import('../renderer/notation.js')
const beams = import('../renderer/beams.js')
const score = music => emptyScore('empty', 'Beams').replace('R1', music)
const groups = marks => marks.filter(m => m.segments[0] === m)

async function preview(source) {
  const [layout, summary, events, { makeIndex, hitObject }] = await Promise.all([
    engrave(source), inspect(source), listEvents(source), ui,
  ])
  const index = makeIndex({ ...layout, summary }, events)
  const { svg } = layout.pages[0]
  const marks = index.marks[0].filter(m => m.role === 'beam')
  const hit = ([x, y], width = 1200) => hitObject(index, 0, x, y, width, width * 297 / 210)
  return { index, marks, hit, svg }
}

function assertHits({ marks, hit }) {
  for (const mark of marks) {
    const { anchor, curve, event, last } = mark
    assert.equal(mark.role, 'beam')
    assert.equal(mark.operation, 'beam')
    assert.ok(mark.editable)
    assert.ok(last.index > event.index)
    assert.equal(last.voice, event.voice)
    assert.equal(last.bar, event.bar)
    assert.equal(anchor.a, event.id + '/beam')
    assert.ok(anchor.width > 0 && anchor.height > 0)
    for (const [x, y] of curve) {
      assert.ok(x >= 0 && x <= 1 && y >= 0 && y <= 1)
      assert.ok(x >= anchor.left - 1e-8 && x <= anchor.left + anchor.width + 1e-8)
      assert.ok(y >= anchor.top - 1e-8 && y <= anchor.top + anchor.height + 1e-8)
    }
    for (const zoom of [480, 980, 2400]) {
      assert.equal(hit(curve[1], zoom)?.mark, mark)
      for (const head of event.heads) {
        const note = hit([head.left + head.width / 2, head.top + head.height / 2], zoom)
        assert.equal(note?.mark, undefined)
      }
    }
  }
}

test('automatic and explicit groups expose the exact score range, including the final stem', async () => {
  const source = score("c'8 d'8 e'8 f'8 g'8[ a'8] b'8\\noBeam c''8")
  const p = await preview(source)
  assert.deepEqual(p.marks.map(m => [m.event.index, m.last.index, m.manual]), [[0, 3, false], [4, 5, true]])
  assertHits(p)
  const [automatic, manual] = p.marks
  const { movableMark, acceptsMark } = await ui
  assert.equal(movableMark(automatic), false)
  assert.equal(movableMark(manual), false)
  assert.equal(acceptsMark(automatic, manual.event), false)
  const apply = ({ event, last }, operation) => editScore(source, {
    action: 'range', operation, stream: event.stream, bar: event.bar, index: event.index,
    end: { bar: last.bar, index: last.index },
  })
  assert.equal((await apply(manual, 'unbeam')).source, source.replace("g'8[ a'8]", "g'8 a'8"))
  assert.equal((await apply(automatic, 'beam')).source, source.replace("c'8", "c'8[").replace("f'8", "f'8]"))
  const separated = await apply(automatic, 'noBeam')
  assert.deepEqual((await preview(separated.source)).marks.map(m => m.event.index), [4])
})

test('primary beams, secondary beams and short hooks all select the whole group', async () => {
  for (const [music, count, last] of [
    ["c'8[ d'32 e'32 f'16 g'8. a'16] r2", 4, 5],
    ["c'128[ d'128 e'64 f'32 g'16 a'8] r4 r2", 5, 5],
    ["c'''16[ d'''16 e'''16 f'''16] r4 r2", 2, 3],
  ]) {
    const p = await preview(score(music))
    assert.equal(p.marks.length, count)
    assert.equal(groups(p.marks).length, 1)
    assertHits(p)
    for (const mark of p.marks) {
      assert.equal(mark.segments, p.marks[0].segments)
      assert.equal(mark.event.index, 0)
      assert.equal(mark.last.index, last)
      assert.equal(mark.manual, true)
    }
  }
})

test('unison voices stay separate, even when the automatic group opposes two manual pairs', async () => {
  const source = score("<< { c'8[ d'8] e'8[ f'8] r2 } \\\\ { c'8 d'8 e'8 f'8 r2 } >>")
  const p = await preview(source)
  assert.deepEqual(p.marks.map(m => [m.event.voice, m.event.index, m.last.index, m.manual]),
    [[1, 0, 1, true], [1, 2, 3, true], [2, 5, 8, false]])
  assertHits(p)
})

test('separate staves, chord heads and tuplet boundaries use the same event identities as the engraver', async () => {
  const source = emptyScore('piano', 'Duo')
    .replace('R1', "<e' f'>8[ \\tuplet 3/2 { d'8 e'8 f'8 } <g' a'>8] r2")
    .replace('R1', '\\tuplet 3/2 { c8 d8 e8 } f8 g8 r2')
  const p = await preview(source)
  assert.deepEqual(groups(p.marks).map(m => [m.event.stream, m.event.index, m.last.index, m.manual]),
    [['upper', 0, 4, true], ['lower', 0, 2, false], ['lower', 3, 4, false]])
  assertHits(p)
})

test('system offsets are applied to each slanted beam and empty corners do not capture clicks', async () => {
  const names = Array.from({ length: 12 }, (_, i) => 'melody.' + (i + 1))
  const source = score('R1')
    .replace('melody.1 = { R1 }', names.map(name => name + " = { c'8[ d'8 e'8 f'8] g'8 a'8 b'8 c''8 }").join('\n'))
    .replace('\\melody.1 |', names.map(name => '\\' + name + ' |').join(' '))
  const p = await preview(source)
  assert.ok(p.svg.match(/<g class="system"/g).length > 1)
  assert.equal(groups(p.marks).length, names.length * 2)
  assert.ok(p.marks.at(-1).anchor.top > p.marks[0].anchor.top)
  assertHits(p)
  const { left, top } = p.marks[0].anchor
  assert.notEqual(p.hit([left, top], 2400)?.mark?.role, 'beam')
})

test('missing or contradictory geometry and mismatched parser events cannot infer an editable range', async () => {
  const { beamMarks } = await beams
  const { svg, index: { byID } } = await preview(score("c'8 d'8 e'8 f'8 r2"))
  const stem = svg.match(/<path [^>]+data-role="stem" data-a="n:melody\.1:2"\/>/)[0]
  const polygon = svg.match(/<polygon [^>]+data-role="beam"[^>]+>/)[0]
  for (const damaged of [
    svg.replace(stem, ''), svg.replace(stem, stem + stem), svg.replace(polygon, polygon + polygon),
    svg.replace('viewBox=', 'unknown='), svg.replace('points="', 'points="NaN,'),
    svg.replace('n:melody.1:0/beam', 'n:melody.1:1/beam'),
  ]) assert.deepEqual(beamMarks(damaged, byID, 0), [])
  assert.deepEqual(beamMarks(svg, byID, 1), [])
  const middle = byID.get('n:melody.1:2')
  for (const [key, value] of [['voice', 2], ['beam', 'off'], ['beam', ']'], ['pitches', []], ['duration', '4']]) {
    const old = middle[key]
    middle[key] = value
    assert.deepEqual(beamMarks(svg, byID, 0), [])
    middle[key] = old
  }
  byID.delete(middle.id)
  assert.deepEqual(beamMarks(svg, byID, 0), [])
})
