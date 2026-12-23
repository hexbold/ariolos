'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { inspect, engrave } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { starter } = require('../operations.cjs')
const { editBarBlock } = require('../append-bar.cjs')
const { listEvents, editScore } = require('../edit.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { barGrid, barPitches } = require('../renderer/bar-selection.js')

async function score(source) {
  const [summary, { pages }, events] = await Promise.all([inspect(source), engrave(source), listEvents(source)])
  const index = makeIndex({ pages, summary }, events)
  return { summary, pages, events, index, grid: barGrid(summary, index) }
}

const point = (k, row = 0) => ({ k, row })
const center = (grid, { page, box, staff }) =>
  grid.at(page, box.left + box.width / 2, staff.y + 2 * staff.space)

test('a backward piano selection preserves the active corner and orders the music by bar, then staff', async () => {
  const { grid, summary, index } = await score(await starter('Klavier 🎹', 'example'))
  assert.deepEqual(grid.rows, [
    { name: 'upper', number: 1, streams: ['upper'] },
    { name: 'lower', number: 2, streams: ['lower'] },
  ])
  assert.equal(grid.complete, true)
  assert.equal(barGrid({ ...summary, streams: undefined }, index).complete, true)
  const base = grid.corner(index.byID.get('n:lower.3:2')), edge = grid.corner(index.byID.get('n:upper.2:1'))
  assert.deepEqual(base, point(2, 1))
  assert.deepEqual(edge, point(1))
  const range = grid.select(base, edge)
  assert.equal(range.base, base)
  assert.equal(range.edge, edge)
  assert.equal(range.partial, false)
  assert.deepEqual([range.top, range.bottom, range.start, range.end], [0, 1, 1, 2])
  assert.deepEqual([range.bar, range.endBar, range.streams], ['2', '3', ['upper', 'lower']])
  assert.deepEqual(range.bands.map(b => [b.event.id, b.edge]), [
    ['n:upper.2:0', true], ['n:lower.2:0', false], ['n:upper.3:0', false], ['n:lower.3:0', false],
  ])
  assert.deepEqual(range.events.map(e => e.id), index.ordered.filter(e => ['2', '3'].includes(e.bar)).map(e => e.id))
  for (const { event } of range.bands) assert.equal(center(grid, event), event)
  const { box, staff, page } = range.events[0]
  assert.equal(grid.at(page, box.left + box.width / 2, staff.y - 2 * staff.space), undefined)
  assert.equal(grid.at(page, 0, staff.y), undefined)
  assert.equal(grid.at(99, box.left, staff.y), undefined)
  assert.equal(grid.select(base, point(-1)), undefined)
  assert.equal(grid.select(base, point(4)), undefined)
  assert.equal(grid.select(base, point(2, 2)), undefined)
})

test('destinations use the full rectangle and reject overflow on either axis', async () => {
  const source = await editBarBlock(emptyScore('quartet', 'Streicher'),
    { action: 'bars', operation: 'append', count: 3 })
  const { grid } = await score(source.source)
  const selected = grid.select(point(1, 0), point(0, 1))
  assert.deepEqual(grid.destination(selected, 2, 2), { bar: '3', streams: ['violaPart', 'celloPart'] })
  assert.deepEqual(grid.destination(selected, 0, 1), { bar: '1', streams: ['violinTwo', 'violaPart'] })
  for (const [k, row] of [[-1, 0], [0, -1], [3, 0], [2, 3], [0.5, 0], [0, undefined]])
    assert.equal(grid.destination(selected, k, row), undefined)
})

test('all sounding chord heads in parallel voices retain their global index, excluding rests', async () => {
  const source = emptyScore('piano', 'Stimmen')
    .replace('upper.1 = { R1 }', "upper.1 = { << { <c' e' g'>2 d'2 } \\\\ { b2 c'2 } >> }")
    .replace('lower.1 = { R1 }', 'lower.1 = { r2 <c e>2 }')
  const { grid, index } = await score(source)
  const range = grid.select(grid.corner(index.byID.get('n:upper.1:3')), point(0, 1))
  assert.equal(range.partial, false)
  assert.equal(range.bands.length, 2)
  assert.deepEqual(range.events.map(e => e.voice || 1), [1, 1, 2, 2, 1, 1])
  const targets = barPitches(range)
  assert.deepEqual(targets.map(p => [p.stream, p.bar, p.index, p.head]), [
    ['upper', '1', 0, 0], ['upper', '1', 0, 1], ['upper', '1', 0, 2], ['upper', '1', 1, 0],
    ['upper', '1', 2, 0], ['upper', '1', 3, 0], ['lower', '1', 1, 0], ['lower', '1', 1, 1],
  ])
  assert.deepEqual(targets.map(p => p.pitch), ["c'", "e'", "g'", "d'", "b", "c'", "c", "e"])
  const transposed = await editScore(source, { action: 'batchPitches', targets, semitones: 12 })
  const changed = await score(transposed.source)
  assert.deepEqual(barPitches(changed.grid.select(range.base, range.edge)),
    targets.map(t => ({ ...t, pitch: t.pitch + "'" })))
})

test('separate voice streams sharing one staff make one band and remain in native stream order', async () => {
  const source = emptyScore('piano', 'Zwei Stimmen')
    .replace('\\clef bass', '\\clef treble')
    .replace('R1', "e'1").replace('R1', "c'1")
    .replace('\\new PianoStaff', '\\new Staff')
    .replace('\\new Staff \\upper', '\\new Voice = "upper" \\upper')
    .replace('\\new Staff \\lower', '\\new Voice = "lower" \\lower')
  const { grid, index } = await score(source)
  assert.equal(grid.complete, true)
  assert.equal(grid.rows.length, 1)
  const range = grid.select(grid.corner(index.byID.get('n:lower.1:0')))
  assert.equal(range.partial, false)
  assert.equal(range.bands.length, 1)
  assert.deepEqual(range.streams, ['upper', 'lower'])
  assert.deepEqual(range.events.map(e => e.id), ['n:upper.1:0', 'n:lower.1:0'])
})

test('orchestral selection spans pages and includes both printed percussion staves without inventing notes', async () => {
  const expanded = await editBarBlock(emptyScore('orchestra', 'Partitur'),
    { action: 'bars', operation: 'append', count: 47 })
  const source = expanded.source.replaceAll('= { R1 }', "= { c'4 d'4 e'4 f'4 }")
    .replaceAll('cymbalPart.1 = \\drummode { R1 }', 'cymbalPart.1 = \\drummode { bd4 sn4 bd4 sn4 }')
  const { pages, summary, grid, index } = await score(source)
  assert.ok(pages.length > 1)
  assert.equal(grid.rows.length, 30)
  assert.equal(grid.complete, true)
  assert.equal(barGrid({ ...summary, streams: undefined }, index).complete, true)
  const all = grid.select(point(0), point(0, 29))
  assert.equal(all.partial, false)
  assert.deepEqual(all.streams, summary.streams)
  assert.equal(all.bands.length, 30)
  assert.equal(all.events.length, 28 * 4 + 5)
  assert.ok(all.events.every(e => index.byID.get(e.id) === e))
  for (const row of [23, 24]) {
    const printed = all.bands[row].event
    assert.equal(printed.staff.id, row)
    assert.equal(printed.stream, row === 23 ? 'cymbalPart' : 'bassDrumPart')
    assert.equal(printed.heads.length, 1)
    assert.deepEqual(printed.drums, row === 23 ? ['bd'] : [])
    assert.equal(center(grid, printed), printed)
    assert.deepEqual(grid.corner(printed), point(0, row))
    const alone = grid.select(point(0, row))
    assert.equal(alone.partial, false)
    assert.equal(alone.events.length, row === 23 ? 4 : 1)
    assert.deepEqual(barPitches(alone), [])
  }
  const split = pages[1].measures[0].k
  const range = grid.select(point(split - 1, 22), point(split, 25))
  assert.equal(range.partial, false)
  assert.deepEqual(range.streams, ['timpaniPart', 'cymbalPart', 'bassDrumPart', 'violinsOne'])
  assert.deepEqual(range.bands.map(b => b.event.page), [0, 0, 0, 0, 1, 1, 1, 1])
  for (const { event } of range.bands) assert.equal(center(grid, event), event)
  assert.equal(grid.select(point(split - 1, 25), point(split, 29)).partial, false)
})

test('jazz keeps both piano staves in sequence before the bass and the drum kit', async () => {
  const { grid } = await score(emptyScore('jazz', 'Band'))
  assert.equal(grid.complete, true)
  const range = grid.select(point(0, 5), point(0, 2))
  assert.deepEqual(range.streams, ['upper', 'lower', 'bassPart', 'drumPart'])
  assert.deepEqual(range.bands.map(b => b.event.staff.id), [2, 3, 4, 5])
  assert.equal(range.partial, false)
  assert.equal(grid.select(point(0, 2), point(0, 4)).partial, false)
})

test('printed spacer measures use the native barline, even with a pickup and no note or rest anchor', async () => {
  const source = emptyScore('empty', 'Auftakt')
    .replace('melody.1 = { R1 }', "melody.0 = { c'4 }\nmelody.1 = { s1 }\nmelody.2 = { d'1 }")
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 | \\melody.2 |')
  const { grid } = await score(source)
  assert.equal(grid.complete, true)
  const range = grid.select(point(2), point(0))
  assert.equal(range.partial, true)
  assert.deepEqual([range.bar, range.endBar], ['0', '2'])
  assert.deepEqual(range.events.map(e => e.id), ['n:melody.0:0', 'n:melody.2:0'])
  const middle = range.bands[1].event
  assert.equal(middle.bar, '1')
  assert.deepEqual(grid.corner(center(grid, middle)), point(1))
  assert.deepEqual(grid.destination(grid.select(point(2)), 0, 0), { bar: '0', streams: ['melody'] })
})

test('when the engine omits an entire spacer stream from its staff mapping, the grid is incomplete', async () => {
  const { grid, summary, index } = await score(emptyScore('piano', 'Nur links').replace('R1', 's1'))
  assert.deepEqual(summary.streams, ['upper', 'lower'])
  assert.equal(grid.complete, false)
  assert.equal(barGrid({ ...summary, streams: undefined }, index).complete, false)
  assert.deepEqual(grid.rows, [{ streams: ['lower'], name: 'Piano', number: 2 }])
  assert.equal(grid.select(point(0)).partial, true)
  assert.equal(grid.select(point(0, 1)), undefined)
})

test('grace anchors belong to the principal note, but missing editable heads make a cell partial', async () => {
  const source = emptyScore('empty', 'Vorschläge').replace('R1', "\\grace { d'8 f'16 } <e' g'>2 a'2")
  const { pages, summary, events, grid } = await score(source)
  const full = grid.select(point(0))
  assert.equal(full.partial, false)
  assert.equal(barPitches(full).length, 3)
  // The engine may print more notation than the manual editor can address.
  for (const subset of [events.slice(0, 1), [events[0], { ...events[1], col: events[1].col + 1 }]]) {
    const limited = barGrid(summary, makeIndex({ pages, summary }, subset)).select(point(0))
    assert.equal(limited.partial, true)
    assert.deepEqual(limited.events.map(e => e.id), ['n:melody.1:0'])
  }
})
