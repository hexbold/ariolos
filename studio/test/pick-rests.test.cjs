'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { inspect, engrave } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { makeIndex, hitObject } = require('../renderer/notation.js')
const { combineMatches } = require('../renderer/similar.js')
const { checkedRests, togglePick, pickSpan, pickChange } = require('../renderer/pick-list.js')

const source = emptyScore('piano', 'Pausen 🎵')
  .replace('upper.1 = { R1 }', "upper.1 = { << { r4 c'4 r4\\p r4 } \\\\ { r2 <a c'>4 r4 } >> }")
  .replace('lower.1 = { R1 }', [
    'lower.1 = { r4 d4 r4 r4 }', 'upper.2 = { << { r2 r2 } \\\\ { a2 r2 } >> }',
    'lower.2 = { \\grace { c16 } d4 r4 r2 }', 'upper.3 = { R1 }', 'lower.3 = { R1 }',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, '\\$1.1 | \\$1.2 | \\$1.3 |')

async function preview(text = source) {
  const [layout, summary, data] = await Promise.all([engrave(text), inspect(text), listEvents(text)])
  const index = makeIndex({ ...layout, summary }, data)
  const click = event => {
    const [a] = event.heads, page = layout.pages[event.page]
    return hitObject(index, event.page, a.left + a.width / 2, a.top + a.height / 2,
      1200, 1200 * page.height_mm / page.width_mm)
  }
  const at = id => index.byID.get('n:' + id)
  return { index, at, click }
}

const pick = event => ({ event, head: 0 })
const ids = items => items.map(p => p.event.id.slice(2))

test('real rest clicks toggle independently and hide in beat, staff and voice order using logical addresses', async () => {
  const { index, at, click } = await preview()
  const first = at('upper.1:0'), other = at('upper.1:4'), bass = at('lower.1:0')
  const afterGrace = at('lower.2:1'), whole = at('upper.3:0')
  assert.equal(afterGrace.heads[0].a, 'n:lower.2:2')
  assert.equal(whole.fullRest, true)
  let list = []
  for (const rest of [whole, afterGrace, bass, other, first]) list = togglePick(index, Object.freeze(list), click(rest))
  const events = [first, other, bass, afterGrace, whole]
  assert.deepEqual(list, events.map(pick))
  assert.deepEqual(checkedRests(index, [whole, other, bass, other, first, afterGrace]), list)
  assert.deepEqual(pickChange(index, [...list, pick(first)], 'hide'), {
    action: 'batchRestVisibility', visible: false, targets: [
      { stream: 'upper', bar: '1', index: 0, voice: 1 },
      { stream: 'upper', bar: '1', index: 4, voice: 2 },
      { stream: 'lower', bar: '1', index: 0, voice: 1 },
      { stream: 'lower', bar: '2', index: 1, voice: 1 },
      { stream: 'upper', bar: '3', index: 0, voice: 1 },
    ],
  })
  assert.deepEqual(togglePick(index, [...list, pick(other)], click(other)), [first, bass, afterGrace, whole].map(pick))
  assert.deepEqual(togglePick(index, [pick(first)], click(first)), [])
  assert.deepEqual(checkedRests(index, []), [])
  for (const value of ['1', '-.', 'show', '', 'sharps', false, null]) assert.equal(pickChange(index, list, value), null)
})

test('extend in either direction within one voice, skipping notes and marked rests while retaining distant picks', async () => {
  const { index, at } = await preview()
  const first = at('upper.1:0'), last = at('upper.2:1'), elsewhere = at('lower.1:2')
  const expected = ['upper.1:0', 'lower.1:2', 'upper.1:3', 'upper.2:0', 'upper.2:1']
  for (const [a, b] of [[first, last], [last, first]])
    assert.deepEqual(ids(pickSpan(index, [pick(a), pick(elsewhere)], a, b)), expected)
  const voice = at('upper.1:4')
  assert.deepEqual(ids(pickSpan(index, [pick(voice)], voice, at('upper.2:3'))), ['upper.1:4', 'upper.1:6', 'upper.2:3'])
  assert.equal(pickSpan(index, [pick(first)], first, voice), null)
  assert.equal(pickSpan(index, [pick(first)], first, elsewhere), null)
  assert.deepEqual(ids(pickSpan(index, [], first, last)), ['upper.1:1'])
  assert.deepEqual(pickSpan(index, [], voice, at('upper.1:6')).map(p => p.head), [0, 1])
  const hidden = await preview(source.replace('r4 d4 r4 r4', 'r4 s4 r4 r4'))
  const start = hidden.at('lower.1:0')
  assert.equal(pickSpan(hidden.index, [pick(start)], start, hidden.at('lower.1:3')), null)
})

test('combining rest selections never promotes a rest to a notehead or a printed dynamic', async () => {
  const { index, at } = await preview()
  const a = pick(at('upper.1:0')), b = pick(at('upper.1:4')), c = pick(at('lower.1:2'))
  const note = pick(at('upper.1:1')), marked = pick(at('upper.1:2'))
  const dynamic = index.marks.flat().find(m => m.role === 'dynamic')
  assert.equal(dynamic.event, marked.event)
  const list = combineMatches(index, [b, a], [c, pick(a.event)], 'add')
  assert.deepEqual(list, [a, b, c])
  assert.equal(list[0], a)
  assert.deepEqual(combineMatches(index, list, [b], 'subtract'), [a, c])
  assert.deepEqual(combineMatches(index, list, [c, a], 'intersect'), [a, c])
  for (const bad of [note, dynamic, marked, { event: a.event, head: 1 }, { ...a, markIndex: 0 }]) {
    assert.deepEqual(combineMatches(index, list, [bad], 'add'), [])
    assert.equal(togglePick(index, list, bad), null)
    assert.equal(togglePick(index, [bad], a), null)
    assert.equal(pickChange(index, [bad, ...list], 'hide'), null)
  }
  assert.equal(pickChange(index, [note], 'hide'), null)
  assert.equal(pickChange(index, [dynamic], 'hide'), null)
  assert.equal(checkedRests(index, [a.event, marked.event]), null)
  assert.equal(checkedRests(index, [note.event]), null)
})

test('old revisions and ambiguous rest anchors invalidate the whole operation before submission', async () => {
  const { index, at } = await preview()
  const other = await preview(source.replace("c'4", "d'4"))
  const a = at('upper.1:0'), b = at('upper.1:4'), old = other.at('upper.1:0')
  for (const bad of [old, { ...a }, null, pick(b)]) {
    assert.equal(checkedRests(index, [b, bad]), null)
    assert.equal(togglePick(index, [pick(b)], pick(bad)), null)
    assert.equal(pickChange(index, [pick(b), pick(bad)], 'hide'), null)
  }
  assert.equal(pickSpan(index, [pick(a)], a, other.at('upper.1:3')), null)
  assert.equal(checkedRests(index, null), null)
  const items = checkedRests(index, [a, b])
  const [anchor] = a.heads
  for (const heads of [[], [anchor, anchor], [b.heads[0]], [{ ...anchor, col: anchor.col + 1 }],
    [{ ...anchor, role: 'note_head' }]]) {
    a.heads = heads
    assert.equal(pickChange(index, items, 'hide'), null)
    assert.equal(checkedRests(index, [a, b]), null)
  }
  a.heads = [anchor]
  for (const voice of [undefined, 0, 3, 1.5, '2']) {
    a.voice = voice
    assert.equal(pickChange(index, items, 'hide'), null)
  }
})

test('percussion and tuplet rests do not become visibility targets', async () => {
  const { index, at } = await preview(emptyScore('jazz', 'Trio')
    .replace('upper.1 = { R1 }', "upper.1 = { r4 \\tuplet 3/2 { r8 c'8 d'8 } r2 }"))
  const start = at('upper.1:0'), end = at('upper.1:4')
  assert.deepEqual(ids(pickSpan(index, [pick(start)], start, end)), ['upper.1:0', 'upper.1:4'])
  for (const event of [at('upper.1:1'), at('drumPart.1:0')]) {
    assert.equal(event.heads[0].role, 'rest')
    assert.equal(checkedRests(index, [event]), null)
    assert.equal(togglePick(index, [], pick(event)), null)
    assert.equal(pickChange(index, [pick(event)], 'hide'), null)
  }
})

test('512 unique targets fit, a 513th is rejected without truncating the batch', async () => {
  const labels = Array.from({ length: 33 }, (_, i) => String(i + 1))
  const music = emptyScore('empty', 'Limit')
    .replace('melody.1 = { R1 }', labels.map(n =>
      'melody.' + n + ' = { ' + (n === '33' ? 'R1' : 'r16 '.repeat(16).trim()) + ' }').join('\n'))
    .replace('\\melody.1 |', labels.map(n => '\\melody.' + n + ' |').join(' '))
  const { index } = await preview(music)
  const events = index.ordered
  assert.equal(events.length, 513)
  const list = checkedRests(index, [events[0], ...events.slice(0, 512)])
  assert.equal(pickChange(index, list, 'hide').targets.length, 512)
  assert.equal(checkedRests(index, events), null)
  assert.equal(togglePick(index, list, pick(events[512])), null)
  assert.equal(pickChange(index, events.map(pick), 'hide'), null)
})
