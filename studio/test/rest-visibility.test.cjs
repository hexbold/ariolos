'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, inspect, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents, parse } = require('../edit.cjs')
const { editRestVisibility, hiddenRests } = require('../rest-visibility.cjs')
const { makeIndex } = require('../renderer/notation.js')

const point = (index = 0, bar = '1', stream = 'melody') => ({ stream, bar, index, head: 0 })
const edit = (source, visible, at = point()) =>
  editScore(source, { action: 'restVisibility', visible, ...at })
const score = (...bars) => emptyScore('empty', 'Oper')
  .replace('melody.1 = { R1 }', '% s4 🎵 r4\n' + bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % s4').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'

async function rendered(source) {
  const [summary, { pages }, events, { midi, bar_map }, status] = await Promise.all([
    inspect(source), engrave(source), listEvents(source), playback(source), check(source),
  ])
  assert.deepEqual(status.errors, [])
  const index = makeIndex({ summary, pages }, events)
  return { index, events, midi, bar_map, hidden: events[0]?.hiddenRests || [], anchors: pages[0].anchors }
}

async function roundtrip(visible, hidden, at, neighbor, anchor) {
  const off = await edit(visible, false, at)
  assert.deepEqual(off, { source: hidden, focus: neighbor })
  const on = await edit(hidden, true, at)
  const { stream, bar, index } = at
  assert.deepEqual(on, { source: visible, focus: point(index, bar, stream) })
  const [a, b] = await Promise.all([rendered(on.source), rendered(off.source)])
  assert.deepEqual(b.midi, a.midi)
  assert.deepEqual(b.bar_map.bars, a.bar_map.bars)
  const id = 'n:' + stream + '.' + bar + ':' + index
  const printed = a.index.byID.get(id)
  assert.equal(printed?.heads[0].role, 'rest')
  assert.equal(printed.heads[0].a, anchor ?? id)
  assert.ok(!b.anchors.some(a => a.a === (anchor ?? id)))
  assert.ok(!b.index.byID.has(id))
  assert.ok(b.index.byID.has('n:' + neighbor.stream + '.' + neighbor.bar + ':' + neighbor.index))
  const slot = b.hidden.find(e => e.stream === stream && e.bar === bar && e.index === index)
  assert.ok(slot)
  assert.equal(slot.duration, printed.duration)
  assert.equal(slot.onset, printed.onset)
  assert.equal(slot.voice, printed.voice ?? 1)
  assert.equal(slot.voiceIndex, printed.voiceIndex ?? index)
  assert.equal(Array.from(off.source.split('\n')[slot.line - 1])[slot.col], 's')
  return { slot, a, b }
}

test('hiding a rest keeps a real gap, its exact onset, the following note and all unrelated source', async () => {
  const music = token => score("c'4^\"s4 r4\" " + token + " d'4\\p r4")
  const { slot, b } = await roundtrip(music('r4'), music('s4'), point(1), point(2))
  assert.equal(slot.onset, 128)
  assert.deepEqual(slot.meter, { meter: '4/4', explicit: true })
  assert.deepEqual(b.events.map(e => e.index), [0, 2, 3])
  assert.equal(b.events[0].gapAfter, true)
  assert.equal(b.index.byID.get('n:melody.1:0').next, undefined)
  assert.equal(b.index.byID.get('n:melody.1:2').prev, undefined)
  assert.equal((await edit(music('r4'), true, point(1))).source, music('r4'))
  assert.equal((await edit(music('s4'), false, point(1))).source, music('s4'))
  const changed = await editScore(music('s4'), { ...point(2), action: 'pitch', pitch: "f'" })
  assert.equal(changed.source, music('s4').replace("d'4", "f'4"))
  await assert.rejects(editScore(music('s4'), { ...point(1), action: 'input', pitch: "f'", duration: '4' }),
    { code: 'unsupported_edit' })
})

test('a spacer opening voice two has the global address of its native rest even with duplicate labels in comments', async () => {
  const piece = symbol => score(voices("c''2 d''2", symbol + "4 g4 a2"))
  const { slot, a } = await roundtrip(piece('r'), piece('s'), { ...point(2), voice: 2 }, point(3))
  assert.deepEqual([slot.index, slot.voiceIndex, slot.voice, slot.onset], [2, 0, 2, 0])
  assert.ok(a.anchors.some(a => a.a === 'n:melody.1:2' && a.role === 'rest' && a.col === slot.col))
  await assert.rejects(edit(piece('s'), true, { ...point(2), voice: 1 }), { code: 'invalid_edit' })
  const mixed = score(voices("s4 r4 c'2", 's4 r4 f2'))
  const events = await listEvents(mixed)
  assert.deepEqual(events[0].hiddenRests.map(e => [e.voice, e.index]), [[1, 0], [2, 3]])
  assert.equal(events.filter(e => e.hiddenRests).length, 1)
  const second = await edit(mixed, true, { ...point(3), voice: 2 })
  assert.equal(second.source, score(voices("s4 r4 c'2", 'r4 r4 f2')))
  await roundtrip(score(voices("c''2 d''2", 'r1')), score(voices("c''2 d''2", 's1')),
    { ...point(2), voice: 2 }, point())
})

test('the first or last rest can be dotted, spaced, compact or immediately after a grace group or tuplet', async () => {
  for (const [prefix, tail, index, next, engraved] of [
    ['', " \t4.. c'16 d'2", 0, 1],
    ["c'4 ", "4.r8d'4", 1, 2],
    ["c'4 d'4 ", '2', 2, 1],
    ["\\grace { d'16 } e'4 ", '4 r2', 1, 2, 'n:melody.1:2'],
    ["\\tuplet 3/2 { c'8 d'8 e'8 } ", "4 d'2", 3, 4],
  ]) await roundtrip(score(prefix + 'r' + tail), score(prefix + 's' + tail), point(index), point(next), engraved)
})

test('a full hidden bar remains recoverable from a different bar, including scales and breves', async () => {
  for (const [meter, duration, music, amount] of [
    ['4/4', '1', "d'1"], ['6/8', '2.', "d'2."], ['5/4', '1*5/4', "d'1 d'4", 640],
    ['5/4', '4*5', "d'1 d'4", 640], ['8/4', '\\breve', "d'1 d'1", 1024],
  ]) {
    const piece = token => score(token + duration, music).replace('\\time 4/4', '\\time ' + meter)
    const { slot, b } = await roundtrip(piece('R'), piece('s'), point(), point(0, '2'))
    assert.ok(slot.fullRest)
    assert.equal(slot.durationTicks, amount)
    assert.equal(b.events[0].bar, '2')
    assert.ok(b.index.barCells.get('melody.1')?.staff)
  }
  await roundtrip(score("c'1", 's1', 'R1'), score("c'1", 's1', 's1'), point(0, '3'), point())
})

test('a pickup remains an ordinary rest and a written volta does not expand the list of hidden rests', async () => {
  const pickup = letter => score("c'1").replace('melody.1 =', 'melody.0 = { ' + letter + '4 }\r\nmelody.1 =')
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 |')
  const { slot } = await roundtrip(pickup('r'), pickup('s'), point(0, '0'), point())
  assert.equal(slot.fullRest, false)
  const piece = letter => score("\\repeat tremolo 2 { c'8 e'8 } " + letter + "4 d'4", "g'1")
    .replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | }')
  const { b } = await roundtrip(piece('r'), piece('s'), point(2), point(3))
  assert.deepEqual(b.hidden.map(s => [s.index, s.onset, s.duration]), [[2, 256, '4']])
  assert.deepEqual(b.bar_map.bars.map(b => b.n), [1, 1, 2])
})

test('an entirely silent stream retains its last printed anchor, even on piano or with another voice', async () => {
  const last = /Keep at least one visible note or rest/
  await assert.rejects(edit(score('R1'), false), last)
  await assert.rejects(edit(score('s2 r2', 's1'), false, point(1)), last)
  await assert.rejects(edit(score(voices('s1', 'r1')), false, point(1)), last)
  const piano = emptyScore('piano', 'Duo').replace('lower.1 = { R1 }', 'lower.1 = { c1 }')
  await assert.rejects(edit(piano, false, point(0, '1', 'upper')), last)
  const recovered = await edit(piano.replace('R1', 's1'), true, point(0, '1', 'upper'))
  assert.equal(recovered.source, piano)
  assert.ok((await rendered(piano)).index.byID.has('n:upper.1:0'))
})

test('marks, commands, positioned rests, tuplet members and partial scales cannot be lost or relocated', async () => {
  for (const [music, show] of [
    ["s4\\p c'4 r2", true], ["s4^\"s4\" c'4 r2", true], ["r4^\"dolce\" c'4 r2", false],
    ["r4\\fermata c'4 r2", false], ["r4 \\breathe c'4 r2", false], ["c'4\\rest d'4 r2", false],
    ["\\tuplet 3/2 { s8 r8 c'8 } d'2.", true], ["\\tuplet 3/2 { r8 r8 c'8 } d'2.", false],
    ["s1*1/2 c'2", true], ["c'4 d'4 r2", false], ["<c' e'>1", true],
  ]) {
    const source = score(music)
    assert.deepEqual((await listEvents(source))[0]?.hiddenRests ?? [], [])
    await assert.rejects(edit(source, show), { code: 'unsupported_edit' })
  }
})

test('invalid addresses, booleans and stale source locators are rejected', async () => {
  const source = score("s4 c'4 r2")
  for (const visible of [undefined, null, 0, 1, 'false'])
    await assert.rejects(edit(source, visible), { code: 'invalid_edit' })
  for (const bad of [{ head: 1 }, { voice: 0 }, { voice: 2 }, { voice: '1' }, { index: '0' }, { bar: '2' }])
    await assert.rejects(edit(source, true, { ...point(), ...bad }), { code: 'invalid_edit' })
  const snapshot = await parse(source)
  const change = { ...point(), action: 'restVisibility', visible: true }
  for (const bad of ["s8 c'4", "s4. c'4", "s4*2 c'4", "c4 c'4"]) {
    const context = { ...snapshot, source: source.replace("s4 c'4", bad) }
    assert.deepEqual(hiddenRests(context), [])
    assert.throws(() => editRestVisibility({ ...context, change }), { code: 'unsupported_edit' })
  }
})
