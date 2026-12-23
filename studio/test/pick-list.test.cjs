'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { makeIndex, hitObject } = require('../renderer/notation.js')
const { togglePick, pickSpan, pickChange } = require('../renderer/pick-list.js')

const source = emptyScore('piano', 'Free selection')
  .replace('upper.1 = { R1 }', "upper.1 = { \\grace { d'8 } <c'-1 e'-3 g'-5>2\\p-. c'2\\f-> }")
  .replace('lower.1 = { R1 }', 'lower.1 = { c2\\p-. r2\\mf }')

async function preview(text = source) {
  const [layout, summary, events] = await Promise.all([engrave(text), inspect(text), listEvents(text)])
  const index = makeIndex({ ...layout, summary }, events)
  const chord = index.byID.get('n:upper.1:0')
  const head = n => ({ event: chord, head: n })
  const signs = role => index.marks[0].filter(m => m.role === role)
  const hit = anchor => hitObject(index, 0, anchor.left + anchor.width / 2, anchor.top + anchor.height / 2,
    1800, 1800 * layout.pages[0].height_mm / layout.pages[0].width_mm, false)
  return { index, chord, head, signs, hit }
}

test('extend a second phrase on another staff, preserving the first and all its chord heads', async () => {
  const {index,chord,signs}=await preview()
  const bass=index.byID.get('n:lower.1:0')
  const notes=pickSpan(index,[],chord.next,chord)
  assert.deepEqual(notes.map(p=>p.head),[0,1,2,0])
  const both=pickSpan(index,notes,bass,bass.next)
  assert.equal(both.length,5)
  assert.equal(pickSpan(index,both,chord,bass),null)
  const first=signs('dynamic').find(m=>m.event===chord)
  const other=pickSpan(index,[first],bass,bass.next)
  assert.equal(other.length,3)
  assert.deepEqual(other.filter(m=>m.event.stream==='lower').map(m=>m.value),['p','mf'])
})

test('pick heads independently in either order across staves and transpose only those source pitches', async () => {
  const { index, chord, head, hit } = await preview()
  const bass = { event: index.byID.get('n:lower.1:0'), head: 0 }
  const top = hit(chord.heads[2])
  assert.equal(chord.heads[2].a, 'n:upper.1:1/h2')
  const pair = Object.freeze(togglePick(index, [bass], top))
  assert.deepEqual(pair, [head(2), bass])
  const list = togglePick(index, pair, head(0))
  assert.deepEqual(list, [head(0), head(2), bass])
  assert.deepEqual(togglePick(index, list, head(2)), [head(0), bass])
  assert.deepEqual(togglePick(index, [head(2)], top), [])
  const change = pickChange(index, list, '1')
  assert.deepEqual(change, {
    action: 'batchPitches', semitones: 1, targets: [
      { stream: 'upper', bar: '1', index: 0, head: 0, pitch: "c'" },
      { stream: 'upper', bar: '1', index: 0, head: 2, pitch: "g'" },
      { stream: 'lower', bar: '1', index: 0, head: 0, pitch: 'c' },
    ],
  })
  const edited = await editScore(source, change)
  assert.equal(edited.source, source.replace("<c'-1 e'-3 g'-5>", "<cs'-1 e'-3 gs'-5>").replace('c2\\p', 'cs2\\p'))
  for (const n of ['-1', '12', '-12']) assert.equal(pickChange(index, list, n).semitones, +n)
  for (const spelling of ['sharps', 'flats']) {
    assert.deepEqual(pickChange(index, list, spelling), { action: 'batchPitches', spelling, targets: change.targets })
  }
  for (const invalid of ['', '0', '2', '1e0', 'p', undefined]) assert.equal(pickChange(index, list, invalid), null)
})

test('fingerings use independent mark slots and repeated segments toggle the same sign', async () => {
  const { index, signs, hit } = await preview()
  const [one, three, five] = signs('fingering')
  assert.equal(one.anchor.a, 'n:upper.1:1/m0')
  const list = togglePick(index, [five], hit(one.anchor))
  assert.equal(list[0], one)
  assert.equal(list[1], five)
  const fragment = { ...one, page: 1 }
  assert.deepEqual(togglePick(index, list, fragment), [five])
  assert.deepEqual(togglePick(index, [fragment, one, five], one), [five])
  assert.deepEqual(togglePick(index, list, three), [one, three, five])
  const change = pickChange(index, list, '4')
  assert.deepEqual(change, {
    action: 'batchMarks', role: 'fingering', value: '4', targets: [
      { stream: 'upper', bar: '1', index: 0, markIndex: 0, from: '1' },
      { stream: 'upper', bar: '1', index: 0, markIndex: 2, from: '5' },
    ],
  })
  assert.equal((await editScore(source, change)).source, source.replace("<c'-1 e'-3 g'-5>", "<c'-4 e'-3 g'-4>"))
  assert.equal(pickChange(index, list, '6'), null)
})

test('mixed dynamics include rest positions and homogeneous articulations use a single original value', async () => {
  const { index, signs, hit } = await preview()
  const [p, , , mf] = signs('dynamic')
  assert.deepEqual(mf.event.pitches, [])
  const dynamics = togglePick(index, [mf], p)
  const loud = pickChange(index, dynamics, 'ff')
  assert.deepEqual(loud.targets.map(t => [t.stream, t.index, t.from]), [['upper', 0, 'p'], ['lower', 1, 'mf']])
  assert.equal(Object.hasOwn(loud, 'from'), false)
  assert.equal((await editScore(source, loud)).source, source.replace('\\p-.', '\\ff-.').replace('r2\\mf', 'r2\\ff'))
  assert.equal(pickChange(index, dynamics, '->'), null)
  const [first, , second] = signs('articulation')
  const dots = togglePick(index, [second], hit(first.anchor))
  const remove = pickChange(index, dots, '')
  assert.deepEqual(remove, {
    action: 'batchMarks', role: 'articulation', from: '-.', value: '', targets: [
      { stream: 'upper', bar: '1', index: 0, markIndex: 4 }, { stream: 'lower', bar: '1', index: 0, markIndex: 1 },
    ],
  })
  assert.equal((await editScore(source, remove)).source, source.replaceAll('-.', ''))
  assert.equal(pickChange(index, dots, '-.'), null)
  assert.equal(pickChange(index, dots, '\\fermata').value, '\\fermata')
})

test('mixed families, non-editable hits, wrong slots and old revisions cannot become partial edits', async () => {
  const { index, head, signs, hit } = await preview()
  const other = await preview(source.replace('r2\\mf', 'r2\\ff'))
  const [digit] = signs('fingering'), [dynamic] = signs('dynamic')
  const unsupported = hit(signs('grace')[0].anchor)
  for (const item of [digit, dynamic, unsupported, null, head(7), other.head(0),
    { event: index.byID.get('n:lower.1:1'), head: 0 }]) {
    assert.equal(togglePick(index, [head(0)], item), null)
    assert.equal(pickChange(index, [head(0), item], '1'), null)
  }
  assert.equal(togglePick(index, [], unsupported), null)
  for (const item of [dynamic, head(0), other.signs('fingering')[1], { ...digit, editable: false },
    { ...digit, markIndex: 1 }, { ...digit, headIndex: 1 }, { ...digit, anchor: dynamic.anchor }]) {
    assert.equal(togglePick(index, [digit], item), null)
    assert.equal(pickChange(index, [digit, item], '2'), null)
  }
  assert.equal(togglePick(other.index, [head(0)], other.head(1)), null)
  assert.equal(pickChange(index, [], '1'), null)
  assert.equal(pickChange(index, [hit(digit.anchor)], '1'), null)
})
