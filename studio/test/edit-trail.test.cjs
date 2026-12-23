'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { inspect, engrave } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { editTrail, editedMark } = require('../renderer/edit-trail.js')

async function printed(upper, lower = 'R1') {
  const source = emptyScore('piano', 'Fassung')
    .replace('upper.1 = { R1 }', 'upper.1 = { ' + upper + ' }')
    .replace('lower.1 = { R1 }', 'lower.1 = { ' + lower + ' }')
  const [layout, summary, events] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  return makeIndex({ ...layout, summary }, events)
}

test('recent edits follow a chord head after a rest split and a grace note change source and print indices', async () => {
  const a = await printed("r2 <c' e' g'>2")
  const b = await printed("r4 d'4 \\grace { f'8 } <c' e' g'>2")
  const trail = editTrail()
  const list = (hash, index) => trail.positions(hash, index).map(p => p.id)
  trail.record('origin', 'a', a.byID.get('n:upper.1:1'), 1)
  trail.record('a', 'b', b.byID.get('n:upper.1:1'), 0)
  assert.deepEqual(list('b', b), ['n:upper.1:1/h0', 'n:upper.1:3/h1'])
  assert.deepEqual(list('a', a), ['n:upper.1:1/h1'])
  assert.deepEqual(list('origin', a), [])
  assert.deepEqual(list('unrelated', b), [])
  trail.record('a', 'c', a.byID.get('n:lower.1:0'), 0)
  assert.deepEqual(list('c', a), ['n:lower.1:0', 'n:upper.1:1/h1'])
  trail.record('c', 'd', a.byID.get('n:upper.1:1'), 1)
  assert.deepEqual(list('d', a), ['n:upper.1:1/h1', 'n:lower.1:0'])
  trail.record('d', 'e', a.byID.get('n:upper.1:1'), 0, { reset: true })
  assert.deepEqual(list('e', a), ['n:upper.1:1/h0'])
  trail.clear()
  assert.deepEqual(list('e', a), [])
  assert.deepEqual(list('b', b), [])
})

test('never jump to a different beat, chord member or voice reusing a source address', async () => {
  const a = await printed("r2 <c' e' g'>2")
  const trail = editTrail()
  trail.record('origin', 'a', a.byID.get('n:upper.1:1'), 1)
  for (const music of ["r4 <c' e' g'>2.", "r2 <c' f' g'>2", "<< { c'1 } \\\\ { r2 <c' e' g'>2 } >>"]) {
    const b = await printed(music)
    trail.record('a', 'b', b.byID.get('n:lower.1:0'), 0)
    assert.deepEqual(trail.positions('b', b).map(p => p.id), ['n:lower.1:0'])
  }
  const moved = await printed("r2 <c' d' e' g'>2")
  trail.record('a', 'new', moved.byID.get('n:lower.1:0'), 0)
  assert.deepEqual(trail.positions('new', moved).map(p => p.id), ['n:lower.1:0', 'n:upper.1:1/h2'])
})

test('a written part and its concert score resolve the same spelled chord tone', async () => {
  const written = await printed("<d' fs'>1")
  const concert = await printed("<c' e'>1")
  const trail = editTrail()
  trail.record('initial', 'a', written.byID.get('n:upper.1:0'), 1, { written: 'bb' })
  const find = (index, tuning) => trail.positions('a', index, tuning).map(p => p.id)
  assert.deepEqual(find(written, 'bb'), ['n:upper.1:0/h1'])
  assert.deepEqual(find(concert), ['n:upper.1:0/h1'])
  assert.deepEqual(find(await printed("<c' ff'>1")), [])
  assert.deepEqual(find(written, 'a'), [])
})

test('a dynamic and a text on the same note remain distinct when deletion reuses a mark slot', async () => {
  const first = await printed("c'4\\f^\"dolce\" d'4 e'4 f'4", 'c2 g2-3')
  const second = await printed("c'4\\f^\"con brio\" d'4 e'4 f'4", 'c2 g2-3')
  const third = await printed("c'4\\f^\"con brio\" d'4 e'4 f'4", 'c2 g2-4')
  const last = await printed("c'4^\"con brio\" d'4 e'4 f'4", 'c2 g2-4')
  const trail = editTrail(), find = (index, role) => index.marks.flat().find(m => m.role === role)
  const record = (from, to, index, role) => {
    const mark = find(index, role)
    assert.equal(editedMark(index, mark.event, null, { action: role, value: mark.value }, 0), mark)
    trail.record(from, to, mark.event, 0, { mark })
  }
  const entries = (hash, index) => trail.positions(hash, index).map(p => [p.id, p.mark?.role, p.mark?.value])
  record('start', 'f', first, 'dynamic')
  record('f', 'text', second, 'text')
  record('text', 'finger', third, 'fingering')
  const digit = ['n:lower.1:1/m0', 'fingering', '4']
  const phrase = ['n:upper.1:0/m1', 'text', 'con brio']
  const dynamic = ['n:upper.1:0/m0', 'dynamic', 'f']
  assert.deepEqual(entries('finger', third), [digit, phrase, dynamic])
  trail.record('finger', 'erased', last.byID.get('n:upper.1:0'), 0)
  assert.deepEqual(entries('erased', last), [['n:upper.1:0/h0', undefined, undefined], digit,
    ['n:upper.1:0/m0', 'text', 'con brio']])
  assert.deepEqual(entries('finger', third), [digit, phrase, dynamic])
  assert.deepEqual(entries('text', second), [phrase, dynamic])
  assert.deepEqual(entries('f', first), [dynamic])
  assert.deepEqual(entries('start', first), [])
})

test('a chord fingering follows the pitch, even after reordering or a change to written pitch', async () => {
  const initial = await printed("<c'-1 e'-3 g'-5>1")
  const mark = initial.marks.flat().find(m => m.role === 'fingering' && m.headIndex === 1)
  assert.equal(editedMark(initial, mark.event, null, { action: 'headFingering', value: '3' }, 1), mark)
  const trail = editTrail()
  trail.record('start', 'finger', mark.event, 1, { mark })
  const [hit] = trail.positions('finger', await printed("<fs'-3 a'-5 d'-1>1"), 'bb')
  assert.equal(hit.head, 0)
  assert.equal(hit.mark.value, '3')
  assert.equal(hit.id, 'n:upper.1:0/m0')
  assert.deepEqual(trail.positions('finger', await printed("<c'-3 e'-1 g'-5>1")), [])
})

test('an edited slur keeps the correct endpoint and disappears if only a different slur survives', async () => {
  const initial = await printed("c'4( d'4 e'4) f'4")
  const mark = initial.marks.flat().find(m => m.role === 'slur')
  const trail = editTrail()
  trail.record('start', 'slur', mark.event, 0, { mark })
  const [hit] = trail.positions('slur', await printed("c'4\\p( d'4 e'4) f'4"))
  assert.equal(hit.id, 'n:upper.1:0/m1')
  assert.equal(hit.mark.role, 'slur')
  assert.deepEqual(trail.positions('slur', await printed("c'4( d'4) e'4 f'4")), [])
})
