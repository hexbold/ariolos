'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { starter } = require('../operations.cjs')
const { inspect, engrave, playback } = require('../engine.cjs')
const { listEvents, editScore } = require('../edit.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { makeIndex } = require('../renderer/notation.js')
const { barGrid } = require('../renderer/bar-selection.js')
const { restGrid } = require('../renderer/entry-grid.js')
const { staffStep } = require('../renderer/staff-navigation.js')

const quarters = "c'4 d'4 e'4 f'4"
const triplet = "\\tuplet 3/2 { c'8 d'8 e'8 } f'2."
const piano = (upper, lower) => emptyScore('piano', 'Zeilenwechsel')
  .replace('upper.1 = { R1 }', 'upper.1 = { ' + upper + ' }')
  .replace('lower.1 = { R1 }', 'lower.1 = { ' + lower + ' }')

async function open(source) {
  const [summary, { pages }, events] = await Promise.all([inspect(source), engrave(source), listEvents(source)])
  const index = makeIndex({ summary, pages }, events)
  const grid = barGrid(summary, index)
  const at = (stream, i = 0, bar = 1) => index.byID.get('n:' + stream + '.' + bar + ':' + i)
  const step = (...args) => staffStep(grid, index, ...args)
  return { at, step }
}

test('a held piano note remembers the desired beat and a new attack wins at the exact boundary', async () => {
  const { at, step } = await open(piano(quarters, 'c2 <d f>2'))
  for (let i = 0; i < 4; i++) {
    const origin = at('upper', i)
    const result = step(origin, 1)
    assert.equal(result.event, at('lower', Math.floor(i / 2)))
    assert.equal(result.offset, 0)
    assert.equal(result.onset, i * 128)
    assert.equal(step(result.event, -1, result.onset).event, origin)
  }
  assert.equal(step(at('upper'), -1), null)
  assert.equal(step(at('lower'), 1), null)
  assert.equal(step(at('upper'), 1, 512), null)
})

test('the writable offset is relative to the rest and reaches the intended MIDI attack', async () => {
  const source = piano(quarters, 'c4 r2.')
  const { at, step } = await open(source)
  const { event, offset, onset } = step(at('upper', 2), 1)
  assert.equal(event, at('lower', 1))
  assert.equal(offset, 128)
  assert.equal(onset, 256)
  assert.equal(step(event, -1, event.onset + offset).event, at('upper', 2))
  const changed = await editScore(source, { action: 'input', stream: event.stream, bar: event.bar,
    index: event.index, duration: '4', pitch: 'g', offset, acrossBars: true })
  assert.equal(changed.source, source.replace('c4 r2.', 'c4 r4 g4 r4'))
  const next = await open(changed.source)
  assert.equal(next.at('lower', changed.focus.index).onset, onset)
  const { midi, bar_map } = await playback(changed.source)
  const notes = parseMidi(midi, bar_map).notes
  assert.equal(notes.find(n => n.key === 55).time, notes.find(n => n.key === 64).time)
})

test('full rests use their real meter length, marked rests never offer an interior edit', async () => {
  const irregular = piano(quarters + " g'4", 'R1*5/4').replaceAll('\\time 4/4', '\\time 5/4')
  const { at, step } = await open(irregular)
  const last = step(at('upper', 4), 1)
  assert.equal(last.event.durationTicks, 640)
  assert.equal(last.offset, 512)
  assert.equal(last.onset, 512)
  assert.equal(step(last.event, -1, last.onset).event, at('upper', 4))
  const marked = await open(piano(quarters, 'c4 r2.\\fermata'))
  const result = marked.step(marked.at('upper', 3), 1)
  assert.equal(result.event, marked.at('lower', 1))
  assert.equal(result.offset, 0)
  assert.equal(result.onset, 384)
})

test('a writable off-grid eighth remains addressable while entering quarters', async () => {
  const source = piano("c'8 d'8 e'2.", 'R1')
  const { at, step } = await open(source)
  const target = step(at('upper', 1), 1)
  assert.equal(target.offset, 64)
  assert.equal(restGrid(target.event, '4').some(p => p.offset === 64), false)
  const exact = restGrid(target.event, '4', target.offset).find(p => p.offset === target.offset)
  assert.equal(exact.label, '+1/8')
  assert.equal(step(target.event, -1, target.event.onset + exact.offset).event, at('upper', 1))
  const changed = await editScore(source, { action: 'input', stream: target.event.stream, bar: target.event.bar,
    index: target.event.index, offset: exact.offset, duration: '4', pitch: 'g', acrossBars: true })
  const { midi, bar_map } = await playback(changed.source)
  const notes = parseMidi(midi, bar_map).notes
  assert.equal(notes.find(n => n.key === 55).time, notes.find(n => n.key === 62).time)
})

test('triplet onsets keep their fractional performed time across a rest and a round trip', async () => {
  const { at, step } = await open(piano(triplet, 'R1'))
  for (const i of [1, 2]) {
    const result = step(at('upper', i), 1)
    assert.equal(result.event, at('lower'))
    assert.equal(result.onset, i * 128 / 3)
    assert.equal(result.offset, 0)
    assert.equal(step(result.event, -1, result.onset).event, at('upper', i))
  }
  assert.equal(step(at('upper', 3), 1).offset, 128)
  const both = await open(piano(triplet, '\\tuplet 3/2 { c8 d8 e8 } f2.'))
  for (const i of [0, 1, 2, 3]) assert.equal(both.step(both.at('upper', i), 1).event, both.at('lower', i))
  const inside = await open(piano("c'8 d'8 e'2.", '\\tuplet 3/2 { c8 r8 e8 } f2.'))
  const rest = inside.step(inside.at('upper', 1), 1)
  assert.equal(rest.event, inside.at('lower', 1))
  assert.equal(rest.onset, 64)
  assert.equal(rest.offset, 0)
})

test('preserve the preferred voice when possible and recover it after crossing a single-voice staff', async () => {
  const upper = "<< { a'4 b'4 c''4 d''4 } \\\\ { c'4 d'4 e'4 f'4 } >>"
  const lower = '<< { c4 d4 e4 f4 } \\\\ { c2 c2 } >>'
  const { at, step } = await open(piano(upper, lower))
  assert.equal(step(at('upper', 4), 1).event, at('lower', 4))
  // Only voice 1 has an attack on beat two. At beat three both voices do.
  assert.equal(step(at('upper', 5), 1).event, at('lower', 1))
  assert.equal(step(at('upper', 6), 1).event, at('lower', 5))
  const single = await open(piano(upper, 'R1'))
  const origin = single.at('upper', 6), next = single.step(origin, 1)
  assert.equal(next.event, single.at('lower'))
  assert.equal(next.offset, 256)
  assert.equal(single.step(next.event, -1, next.onset, origin.voice).event, origin)
  assert.equal(single.step(next.event, -1, next.onset).event, single.at('upper', 2))
})

test('moving across three staves returns to the original attack after a sustained note and a rest', async () => {
  const source = emptyScore('violin-piano', 'Trio')
    .replace('violinPart.1 = { R1 }', 'violinPart.1 = { ' + quarters + ' }')
    .replace('upper.1 = { R1 }', "upper.1 = { <c' e' g'>1 }")
  const { at, step } = await open(source)
  const origin = at('violinPart', 3)
  const hand = step(origin, 1)
  assert.equal(hand.event, at('upper'))
  const bass = step(hand.event, 1, hand.onset)
  assert.equal(bass.event, at('lower'))
  assert.equal(bass.offset, 384)
  const back = step(bass.event, -1, bass.onset)
  assert.equal(step(back.event, -1, back.onset).event, origin)
})

test('an orchestral step respects the printed adjacent staff and never jumps over percussion', async () => {
  const source = emptyScore('orchestra', 'Orchester').replace('violinsOne.1 = { R1 }', 'violinsOne.1 = { ' + quarters + ' }')
  const { at, step } = await open(source)
  assert.equal(step(at('piccolo'), -1), null)
  assert.equal(step(at('piccolo'), 1).event, at('fluteOne'))
  assert.equal(step(at('timpaniPart'), 1).event, at('cymbalPart'))
  assert.equal(step(at('cymbalPart'), 1).event, at('bassDrumPart'))
  assert.equal(step(at('violinsOne'), -1).event, at('bassDrumPart'))
  const next = step(at('violinsOne', 1), 1)
  assert.equal(next.event, at('violinsTwo'))
  assert.equal(next.offset, 128)
  assert.equal(step(at('basses'), 1), null)
})

test('a spacer, a different revision or an out-of-range time cannot target an unrelated note', async () => {
  const { at, step } = await open(piano(quarters, 'c4 s4 d2'))
  assert.equal(step(at('upper', 1), 1), null)
  assert.equal(step(at('upper', 2), 1).event, at('lower', 2))
  for (const bad of [NaN, Infinity, -1]) assert.equal(step(at('upper'), 1, bad), null)
  assert.equal(step(at('upper'), 2), null)
  assert.equal(step(null, 1), null)
  const other = await open(await starter('Anderer Takt', 'example'))
  assert.equal(step(other.at('upper'), 1), null)
  assert.equal(other.step(other.at('upper', 1, 3), 1).event.bar, '3')
})
