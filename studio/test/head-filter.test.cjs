'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { barGrid } = require('../renderer/bar-selection.js')
const { filteredHeads, pickChange } = require('../renderer/pick-list.js')

const piano = emptyScore('piano', 'Stimmen')
  .replace('upper.1 = { R1 }', "upper.1 = { << { <g' c' e' a'>2 d'2 } \\\\ { <f' b>2 r2 } >> }")
  .replace('lower.1 = { R1 }', "lower.1 = { <g c g e>2 <cf' bs>2 }")

async function range(source = piano) {
  const [layout, summary, data] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  const index = makeIndex({ ...layout, summary }, data)
  const grid = barGrid(summary, index)
  const { events } = grid.select({ k: 0, row: grid.rows.length - 1 }, { k: 0, row: 0 })
  return { index, events, filter: options => filteredHeads(index, events, options) }
}

const ids = points => points.map(({ event, head }) => event.stream + event.index + '/' + head)

test('rank real chords by pitch with stable unisons and order results by onset, staff, voice and source head', async () => {
  const { index, events, filter } = await range()
  const at = position => ids(filter({ position, includeSingles: false }))
  assert.deepEqual(at('top'), ['upper0/3', 'upper2/0', 'lower0/0', 'lower1/1'])
  assert.deepEqual(at('second'), ['upper0/0', 'upper2/1', 'lower0/2', 'lower1/0'])
  assert.deepEqual(at('bottom'), ['upper0/1', 'upper2/1', 'lower0/1', 'lower1/0'])
  assert.deepEqual(at('inner'), ['upper0/0', 'upper0/2', 'lower0/2', 'lower0/3'])
  assert.deepEqual(ids(filter()), ['upper0/0', 'upper0/1', 'upper0/2', 'upper0/3', 'upper2/0', 'upper2/1',
    'lower0/0', 'lower0/1', 'lower0/2', 'lower0/3', 'upper1/0', 'lower1/0', 'lower1/1'])
  assert.deepEqual(ids(filteredHeads(index, [...events, ...events].reverse())), ids(filter()))
  const selected = filter({ position: 'second', voices: [2] })
  assert.deepEqual(pickChange(index, selected, '-.'), { action: 'batchArticulation', value: '-.',
    targets: [{ stream: 'upper', bar: '1', index: 2, head: 1, pitch: 'b' }] })
})

test('filter streams and voices jointly, keeping single notes independent of the chord position', async () => {
  const { filter } = await range()
  for (const position of ['all', 'top', 'second', 'inner', 'bottom']) {
    const options = { streams: ['upper'], voices: [1], position }
    assert.deepEqual(ids(filter(options)), [...ids(filter({ ...options, includeSingles: false })), 'upper1/0'])
  }
  assert.deepEqual(ids(filter({ voices: [1], position: 'top' })), ['upper0/3', 'lower0/0', 'upper1/0', 'lower1/1'])
  assert.deepEqual(filter({ streams: ['lower'], voices: [2] }), [])
  assert.deepEqual(filter({ streams: [] }), [])
  assert.deepEqual(filter({ voices: [] }), [])
})

test('ignore percussion, rests and grace glyphs while preserving the address of the principal tone', async () => {
  const source = emptyScore('jazz', 'Ensemble')
    .replace('upper.1 = { R1 }', "upper.1 = { \\grace { g'8 } e'4 r2. }")
    .replace('\\drummode { R1 }', '\\drummode { <bd hh>4 sn4 r2 }')
  const { events, filter } = await range(source)
  assert.ok(events.some(e => e.drums?.length === 2))
  assert.equal(filter()[0].event.heads[0].a, 'n:upper.1:1/h0')
  assert.deepEqual(ids(filter()), ['upper0/0'])
  assert.deepEqual(filter({ includeSingles: false }), [])
})

test('a stale event or invalid request refuses the whole selection, even outside the requested voice', async () => {
  const { index, events, filter } = await range()
  const other = await range()
  const rest = other.events.find(e => !e.pitches.length)
  assert.deepEqual(filteredHeads(index, []), [])
  assert.equal(filteredHeads(index, [...events, rest], { voices: [1] }), null)
  assert.equal(filteredHeads(index, [events[0], { ...events[1] }]), null)
  assert.equal(filteredHeads(index, [events[0], null]), null)
  assert.equal(filteredHeads(index, null), null)
  for (const invalid of [null, [], { position: 'third' }, { includeSingles: 1 }, { streams: 'upper' },
    { streams: [null] }, { voices: [0] }, { voices: ['1'] }, { voices: [2.5] }]) assert.equal(filter(invalid), null)
  const event = events[0]
  event.heads[3] = event.heads[2]
  assert.equal(filter({ position: 'top' }), null)
})
