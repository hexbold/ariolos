'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents, parse } = require('../edit.cjs')
const { guardStaffDynamics } = require('../dynamic-voices.cjs')
const { engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const voices = (...rows) => '<< ' + rows.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
const score = (...bars) => emptyScore('empty', 'Dynamik 🎶')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' } % \\p').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = (index, bar = '1', head = 0) => ({ stream: 'melody', bar, index, head })
const level = (source, at, fields = { value: 'p' }) => editScore(source, { action: 'dynamic', ...at, ...fields })
const span = (source, start, end, extra) =>
  editScore(source, { action: 'range', operation: 'crescendo', ...start, end, ...extra })
const dynamics = /Another voice has a dynamic/
const hairpin = /Another voice has a hairpin/

async function rendered(source, role = 'dynamic') {
  const [layout, { midi, bar_map }] = await Promise.all([engrave(source), playback(source)])
  const anchors = layout.pages.flatMap(p => p.anchors.filter(a => a.role === role).map(a => a.a))
  const notes = parseMidi(midi, bar_map).notes.map(({ key, velocity }) => [key, velocity])
  return { anchors, notes }
}

test('one dynamic on a chord changes the simultaneous staff attack and can move onto a rest', async () => {
  const from = score(voices("c'2 d'2", '<g b>4 r4 a2'))
  const attack = await level(from, point(2, '1', 1))
  assert.equal(attack.source, score(voices("c'2 d'2", '<g b>4\\p r4 a2')))
  assert.deepEqual(attack.focus, point(2, '1', 1))
  assert.deepEqual(await rendered(attack.source), {
    anchors: ['n:melody.1:2/m0'], notes: [[55, 49], [59, 49], [60, 49], [57, 49], [62, 49]],
  })
  const moved = await level(attack.source, attack.focus, { markIndex: 0, to: point(3) })
  assert.deepEqual(moved.focus, point(3))
  assert.equal(moved.source, score(voices("c'2 d'2", '<g b>4 r4\\p a2')))
  assert.deepEqual(await rendered(moved.source), {
    anchors: ['n:melody.1:3/m0'], notes: [[55, 80], [59, 80], [60, 80], [57, 49], [62, 49]],
  })
  assert.equal((await level(moved.source, moved.focus, { markIndex: 0, value: '' })).source, from)
})

test('a single printed dynamic cannot conceal a competing second sign, even on a rest or spacer', async () => {
  const shared = score(voices("c'2 d'2\\p", 'g4 a4 b2\\p'))
  assert.deepEqual((await rendered(shared)).anchors, ['n:melody.1:1/m0'])
  for (const index of [1, 4]) {
    for (const value of ['mf', '']) await assert.rejects(level(shared, point(index), { markIndex: 0, value }), dynamics)
    await assert.rejects(level(shared, point(index), { markIndex: 0, to: point(index - 1) }), dynamics)
  }
  for (const last of ['a2\\p', 'r2\\f', 's2\\p', '<a c\'>2\\mp']) {
    const source = score(voices("c'4\\mf d'4 r2", 'g2 ' + last))
    await assert.rejects(level(source, point(2)), dynamics)
    await assert.rejects(level(source, point(0), { to: point(2) }), dynamics)
    const result = await level(source, point(1), { value: 'mp' })
    assert.equal(result.source, source.replace("d'4", "d'4\\mp"))
  }
})

test('two separately printed levels can be resolved by erasing the explicitly chosen mark', async () => {
  const source = score(voices("c'2\\p~ c'2", "c'2\\f~ c'2"))
  assert.deepEqual((await rendered(source)).anchors.sort(), ['n:melody.1:0/m0', 'n:melody.1:2/m0'])
  const chosen = await level(source, point(2), { markIndex: 0, value: '' })
  assert.equal(chosen.source, source.replace('\\f~', '~'))
  assert.deepEqual((await rendered(chosen.source)).anchors, ['n:melody.1:0/m0'])
  await assert.rejects(level(source, point(2), { markIndex: 0, value: 'p' }), dynamics)
  await assert.rejects(level(source, point(2), { value: '' }), dynamics)
})

test('compare performed tuplet time across four voices, including a leading spacer', async () => {
  const source = score(voices("\\tuplet 3/2 { c'4 d'4 e'4 } f'2", 's2 a2\\f', 'r1',
    '\\tuplet 3/2 { g4 a4\\p b4 } c2'))
  const events = await listEvents(source)
  assert.equal(events.find(e => e.index === 1).onset, events.find(e => e.index === 8).onset)
  for (const index of [1, 3]) await assert.rejects(level(source, point(index)), dynamics)
  const changed = await level(source, point(2), { value: 'mf' })
  assert.equal(changed.source, source.replace("e'4", "e'4\\mf"))
  assert.deepEqual((await rendered(changed.source)).anchors.sort(),
    ['n:melody.1:2/m0', 'n:melody.1:5/m0', 'n:melody.1:8/m0'])
})

test('a different tuplet start cannot hide coincident attacks behind a rounding difference', async () => {
  const from = score(voices("\\tuplet 3/2 { c'8 d'8 e'8 f'8 g'8 a'8 } b'2",
    "g4 \\tuplet 3/2 { g8 a8 b8\\p } c'2"))
  assert.deepEqual((await rendered(from)).anchors, ['n:melody.1:10/m0'])
  await assert.rejects(level(from, point(5)), dynamics)
  await assert.rejects(span(from, point(5), point(6)), dynamics)
  const earlier = await level(from, point(4))
  assert.deepEqual((await rendered(earlier.source)).anchors.sort(), ['n:melody.1:10/m0', 'n:melody.1:4/m0'])
})

test('a dynamic cannot cut a parallel hairpin even when neither endpoint is on the selected beat', async () => {
  const source = score(voices("r4 r4 d'4 e'4", 'a4\\< b4 c4 d4\\!'))
  await assert.rejects(level(source, point(1)), hairpin)
  await assert.rejects(level(source, point(3)), hairpin)
  await assert.rejects(level(source.replace('r4 r4', 'r4 r4\\p'), point(1), { value: '' }), hairpin)
  const crossing = score(voices("c'1", 'c2 d2\\>'), voices("d'4 e'4 f'4 a'4", 'g2 a4\\! b4'))
  await assert.rejects(level(crossing, point(1, '2')), hairpin)
  await assert.rejects(span(crossing, point(0, '2'), point(1, '2')), hairpin)
  const safe = await level(crossing, point(3, '2'))
  assert.equal(safe.source, crossing.replace("a'4", "a'4\\p"))
  assert.equal((await rendered(safe.source, 'hairpin')).anchors.length, 1)
})

test('range safety includes both rest endpoints, interior signs and either moved grip', async () => {
  const from = score(voices("r4 c'4 d'4 r4", 'g2 a2'))
  const drawn = await span(from, point(0), point(3))
  assert.equal(drawn.source, score(voices("r4\\< c'4 d'4 r4\\!", 'g2 a2')))
  assert.deepEqual((await rendered(drawn.source, 'hairpin')).anchors, ['n:melody.1:0/m0'])
  assert.equal((await span(drawn.source, point(0), point(3))).source, from)
  for (const line of ['g2\\p a2', 'g2 a2\\p', 'g2 a4 r4\\mf']) {
    const source = score(voices("r4 c'4 d'4 r4", line))
    for (const operation of ['crescendo', 'decrescendo'])
      await assert.rejects(span(source, point(0), point(3), { operation }), dynamics)
  }
  const limited = score(voices("r4 c'4\\< d'4\\! r4", 'g4\\p a2 b4\\f'))
  await assert.rejects(span(limited, point(1), point(2), { moveStart: point(0) }), dynamics)
  await assert.rejects(span(limited, point(1), point(2), { moveEnd: point(3) }), dynamics)
  const extended = await span(limited.replace('b4\\f', 'b4'), point(1), point(2), { moveEnd: point(3) })
  assert.ok(extended.source.includes("c'4\\< d'4 r4\\!"))
})

test('a voice may change its global index between bars but cannot move across a missing branch', async () => {
  const opening = voices("c'2 d'2", 'g2\\mf a2')
  const next = voices("c'4 d'4 e'4 f'4", 'g2 r2')
  const result = await level(score(opening, next), point(2), { to: point(5, '2') })
  assert.deepEqual(result.focus, point(5, '2'))
  assert.equal(result.source, score(opening.replace('\\mf', ''), next.replace('r2', 'r2\\mf')))
  await assert.rejects(level(score(opening, next.replace("e'4", "e'4\\p")), point(2), { to: point(5, '2') }), dynamics)
  const gap = score(opening, "c'1", next)
  await assert.rejects(level(gap, point(2), { to: point(5, '3') }), /same voice/)
  await assert.rejects(span(gap, point(2), point(5, '3')), /same voice/)
  await assert.rejects(level(score(opening), point(2), { to: point(1) }), /same voice/)
})

test('unmapped or shared staff timelines fail closed without blocking unrelated actions or other staves', async () => {
  const unclear = score(voices("c'1", 'g2'))
  await assert.rejects(level(unclear, point(0)), { code: 'unsupported_edit' })
  const { model } = await parse(unclear)
  for (const fields of [{ action: 'pitch' }, { action: 'range', operation: 'slur' }, { action: 'staffMarks' }])
    assert.doesNotThrow(() => guardStaffDynamics(model, { ...point(0), ...fields }))
  const piano = emptyScore('piano', 'Duo').replace('upper.1 = { R1 }', "upper.1 = { c'1 }")
    .replace('lower.1 = { R1 }', 'lower.1 = { g1\\p }').replace('clef bass', 'clef treble')
  const shared = piano.replace(/\\new PianoStaff[\s\S]+?>>/,
    '\\new Staff \\with { midiInstrument = "acoustic grand" } << \\new Voice \\upper \\new Voice \\lower >>')
  assert.equal((await rendered(shared)).anchors.length, 1)
  const upper = { ...point(0), stream: 'upper' }
  await assert.rejects(level(shared, upper), { code: 'unsupported_edit' })
  assert.equal((await level(piano, upper)).source, piano.replace("c'1", "c'1\\p"))
})
