'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents, editScore } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { combineMatches, similarMarks, similarPitches, markTargets, pitchTargets } = require('../renderer/similar.js')

const source = emptyScore('piano', 'Selections')
  .replace('upper.1 = { R1 }', "upper.1 = { \\grace { d'8 } <c'-1 e'-3 g'-5>2\\p-. c'2\\f-> }")
  .replace('lower.1 = { R1 }', 'lower.1 = { c2\\p d2\\f }')

async function preview(text = source) {
  const [layout, summary, events] = await Promise.all([engrave(text), inspect(text), listEvents(text)])
  return makeIndex({ ...layout, summary }, events)
}

function selection(index) {
  const point = { event: index.ordered[0], head: 0 }
  const heads = similarPitches(index, point, { pitch: 'all' })
  const marks = role => similarMarks(index, index.marks[0].find(m => m.role === role), { match: 'kind' })
  return { heads, fingers: marks('fingering'), dynamics: marks('dynamic'), signs: marks('articulation') }
}

test('union, subtraction and intersection preserve original heads, score order and immutable inputs', async () => {
  const index = await preview()
  const { heads } = selection(index)
  const [bottom, middle, top, bass, next, last] = heads
  const saved = Object.freeze([next, bass, middle, { ...middle }])
  const overlap = { ...middle }
  const current = Object.freeze([last, overlap, bottom, top, { ...bottom }])
  const all = combineMatches(index, saved, current, 'add')
  assert.equal(all.length, 6)
  heads.forEach((head, i) => assert.equal(all[i], head))
  assert.equal(combineMatches(index, saved, current, 'intersect')[0], middle)
  assert.deepEqual(combineMatches(index, saved, current, 'subtract'), [bass, next])
  assert.deepEqual(combineMatches(index, saved, [], 'subtract'), [middle, bass, next])
  assert.deepEqual(combineMatches(index, [], current, 'add'), [bottom, overlap, top, last])
  assert.deepEqual(combineMatches(index, saved, [], 'intersect'), [])
  assert.deepEqual(combineMatches(index, all, all, 'subtract'), [])
  assert.deepEqual(pitchTargets(all).map(p => [p.stream, p.index, p.head]), [
    ['upper', 0, 0], ['upper', 0, 1], ['upper', 0, 2], ['lower', 0, 0], ['upper', 1, 0], ['lower', 1, 0],
  ])
})

test('mixed fingerings use the parser slots after a grace and keep the first selected segment', async () => {
  const index = await preview()
  const { fingers: [one, three, five], heads } = selection(index)
  assert.equal(one.anchor.a, 'n:upper.1:1/m0')
  assert.equal(heads[0].event.heads[0].a, 'n:upper.1:1/h0')
  const fragment = { ...one, page: 1 }
  const list = combineMatches(index, [five, fragment], [three, one], 'add')
  assert.equal(list[0], fragment)
  assert.equal(combineMatches(index, [fragment], [one], 'intersect')[0], fragment)
  assert.deepEqual(combineMatches(index, list, [one], 'subtract'), [three, five])
  const addr = markIndex => ({ stream: 'upper', bar: '1', index: 0, markIndex })
  assert.deepEqual(markTargets(list), [addr(0), addr(1), addr(2)])
  assert.deepEqual(markTargets([...list, one], true), [
    { ...addr(0), from: '1' }, { ...addr(1), from: '3' }, { ...addr(2), from: '5' },
  ])
  for (const mode of ['add', 'subtract', 'intersect']) {
    assert.deepEqual(combineMatches(index, [heads[0], heads[1]], [one], mode), [])
  }
})

test('noncontiguous dynamics with different starting values address only the selected tokens', async () => {
  const index = await preview()
  const { dynamics } = selection(index)
  const list = combineMatches(index, [dynamics[3]], [dynamics[0]], 'add')
  const targets = markTargets(list, true)
  assert.deepEqual(targets, [
    { stream: 'upper', bar: '1', index: 0, markIndex: 3, from: 'p' },
    { stream: 'lower', bar: '1', index: 1, markIndex: 0, from: 'f' },
  ])
  const change = { action: 'batchMarks', role: 'dynamic', targets, value: 'mf' }
  const result = await editScore(source, change)
  assert.equal(result.source, source.replace('\\p-.', '\\mf-.').replace('d2\\f', 'd2\\mf'))
  await assert.rejects(editScore(result.source, change))
})

test('reject mixed roles, stale slots, bad anchors and matches from disjoint parts of different engravings', async () => {
  const index = await preview()
  const a = selection(index), b = selection(await preview(source.replace('d2\\f', 'd2\\ff')))
  const [one] = a.fingers
  const [head] = a.heads
  const [dynamic] = a.dynamics
  const invalid = [
    { ...one, editable: false }, { ...one, headIndex: 1 }, { ...one, value: '5' },
    { ...one, anchor: head.event.heads[0] }, { ...one, markIndex: 2 },
    { ...head, head: 42 }, { ...head, event: { ...head.event } }, { ...one, head: 0 }, null,
  ]
  for (const mode of ['add', 'subtract', 'intersect']) {
    assert.deepEqual(combineMatches(index, a.heads.slice(0, 2), [b.heads.at(-1)], mode), [])
    assert.deepEqual(combineMatches(index, b.heads, a.heads, mode), [])
    assert.deepEqual(combineMatches(index, a.dynamics, [dynamic, b.dynamics.at(-1)], mode), [])
    assert.deepEqual(combineMatches(index, a.fingers, [one, a.signs[0]], mode), [])
    assert.deepEqual(combineMatches(index, [dynamic, one], a.dynamics, mode), [])
    for (const item of invalid) {
      const saved = item?.head === undefined ? a.fingers : a.heads
      assert.deepEqual(combineMatches(index, saved, [saved[0], item], mode), [])
    }
  }
  assert.deepEqual(markTargets([one, dynamic], true), [])
  assert.deepEqual(markTargets([one, invalid[1]], true), [])
  assert.deepEqual(combineMatches(index, a.fingers, a.fingers, 'replace'), [])
  assert.deepEqual(combineMatches(null, a.fingers, a.fingers, 'add'), [])
  assert.deepEqual(combineMatches(index, [], null, 'add'), [])
  index.byID.delete(head.event.id)
  assert.deepEqual(combineMatches(index, a.heads, [], 'add'), [])
})

test('a system search for markings spans both piano staves but excludes other rows and pages', async () => {
  const bars = Array.from({ length: 90 }, (_, i) => i + 1)
  const defs = bars.map(n => 'upper.' + n + " = { c'8\\p d'8 e'8 f'8 g'8 a'8 b'8 c''8 }\n" + 'lower.' + n + ' = { c1\\p }')
  let text = emptyScore('piano', 'Systems').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs.join('\n'))
  for (const stream of ['upper', 'lower']) {
    text = text.replace('\\' + stream + '.1 |', bars.map(n => '\\' + stream + '.' + n + ' |').join(' '))
  }
  const index = await preview(text)
  assert.ok(index.marks.length > 1)
  const first = index.marks[0].find(m => m.role === 'dynamic')
  const printed = index.marks[0].filter(m => m.role === 'dynamic')
  const row = similarMarks(index, first, { scope: 'system' })
  assert.deepEqual([...new Set(row.map(m => m.event.stream))], ['upper', 'lower'])
  assert.ok(row.length > 2 && row.length < printed.length)
  assert.ok(row.every(m => m.event.page === 0 && m.event.box.top === first.event.box.top))
  assert.equal(row.length, printed.filter(m => m.event.box.top === first.event.box.top).length)
})
