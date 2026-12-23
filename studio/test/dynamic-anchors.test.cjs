'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { inspect, playback, engrave } = require('../engine.cjs')
const { makeIndex, acceptsMark, restoredMark } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')

const score = bar => emptyScore('empty', 'Dynamik 🎹').replace('R1', bar)
const point = index => ({ stream: 'melody', bar: '1', index })
const level = (source, index, value) => editScore(source, { action: 'dynamic', ...point(index), value })
const move = (source, index, to) => editScore(source, { action: 'dynamic', ...point(index), to: point(to) })

async function read(source) {
  const [summary, { pages }, events, { midi, bar_map }] = await Promise.all([
    inspect(source), engrave(source), listEvents(source), playback(source),
  ])
  const layout = makeIndex({ summary, pages }, events)
  const marks = role => layout.marks.flat().filter(m => m.role === role)
  const spans = marks('hairpin').map(m => [m.event.index, m.last?.index, m.operation, m.editable])
  const levels = marks('dynamic')
  const velocity = parseMidi(midi, bar_map).notes.map(n => n.velocity)
  return { layout, spans, levels, velocity }
}

test('dynamic drag and keyboard navigation land on a rest and follow its new printed mark', async () => {
  const initial = score("c'4\\p r4 d'4 e'4")
  const { layout, levels } = await read(initial)
  assert.ok(acceptsMark(levels[0], layout.ordered[1]))
  const change = { ...point(0), action: 'dynamic', markIndex: 0, to: point(1) }
  const { source, focus } = await editScore(initial, change)
  assert.equal(source, score("c'4 r4\\p d'4 e'4"))
  assert.deepEqual(focus, { ...point(1), head: 0 })
  const after = await read(source)
  assert.equal(restoredMark(after.layout, after.layout.ordered[1], levels[0], change), after.levels[0])
  assert.ok(after.velocity[0] > after.velocity[1])
  assert.deepEqual(after.velocity.slice(1), [49, 49])
  assert.equal((await move(source, 1, 0)).source, initial)
})

test('removing or moving an implicit stop preserves the exact end, also on a rest', async () => {
  const initial = score("c'4\\p\\< d'4 r4\\f e'4")
  const clear = await level(initial, 2, '')
  assert.equal(clear.source, score("c'4\\p\\< d'4 r4\\! e'4"))
  const after = await read(clear.source)
  assert.deepEqual(after.spans, [[0, 2, 'crescendo', true]])
  assert.equal((await level(clear.source, 2, 'f')).source, initial)
  const shifted = await move(initial, 2, 3)
  assert.equal(shifted.source, score("c'4\\p\\< d'4 r4\\! e'4\\f"))
  assert.deepEqual((await read(shifted.source)).spans, after.spans)
  assert.equal((await move(shifted.source, 3, 2)).source, initial)
})

test('a shared forte can be removed and reinserted while both shapes keep their own anchors', async () => {
  const original = score("c'4\\p\\< d'4 r4\\f\\> e'4\\p")
  const { source } = await level(original, 2, '')
  assert.equal(source, score("c'4\\p\\< d'4 r4\\!\\> e'4\\p"))
  const { spans, levels } = await read(source)
  assert.deepEqual(spans, [[0, 2, 'crescendo', true], [2, 3, 'decrescendo', true]])
  assert.deepEqual(levels.map(m => m.value), ['p', 'p'])
  assert.equal((await level(source, 2, 'f')).source, original)
})

test('inserting or moving a dynamic into an active hairpin is never a silent shortening', async () => {
  const initial = score("c'4\\< r4 d'4\\! e'4\\f")
  const { levels, layout } = await read(initial)
  assert.equal(acceptsMark(levels[0], layout.ordered[1]), false)
  await assert.rejects(level(initial, 1, 'f'), /hairpin/)
  await assert.rejects(move(initial, 3, 1), /hairpin/)
  assert.equal((await move(initial, 3, 2)).source, score("c'4\\< r4 d'4\\f e'4"))
})
