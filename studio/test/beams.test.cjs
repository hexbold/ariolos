'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')

const score = music => emptyScore('empty', 'Étude')
  .replace('melody.1 =', "% 🎵 c'8[ d'8] \\noBeam\nmelody.1 =")
  .replace('R1', music).replaceAll('\n', '\r\n')
const range = (source, operation, index, stop, extra) => editScore(source, {
  action: 'range', operation, stream: 'melody', bar: '1', index, end: { bar: '1', index: stop }, ...extra,
})
const beam = (s, i, j, extra) => range(s, 'beam', i, j, extra)
const auto = (s, i, j, extra) => range(s, 'unbeam', i, j, extra)
const separate = (s, i, j = i, extra) => range(s, 'noBeam', i, j, extra)

async function polygons(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { svg } = (await engrave(source)).pages[0]
  return Array.from(svg.matchAll(/data-role="beam" data-a="([^"]+)"/g), match => match[1])
}

test('a manual pair splits the native automatic group without changing playback, then round trips', async () => {
  const source = score("c'8 d'8 e'8 f'8 r2")
  const result = await beam(source, 0, 1)
  assert.equal(result.source, score("c'8[ d'8] e'8 f'8 r2"))
  assert.deepEqual(result.focus, { stream: 'melody', bar: '1', index: 0, head: 0 })
  assert.deepEqual(await polygons(source), ['n:melody.1:0/beam'])
  assert.deepEqual(await polygons(result.source), ['n:melody.1:0/beam', 'n:melody.1:2/beam'])
  assert.deepEqual((await playback(result.source)).midi, (await playback(source)).midi)
  assert.equal((await beam(result.source, 0, 1)).source, result.source)
  assert.equal((await auto(result.source, 0, 1)).source, source)
  assert.equal((await auto(source, 0, 1)).source, source)
})

test('mixed values, chord heads, slurs, digits, text and ties retain their exact notation', async () => {
  const source = score("<c'!_2 e'?>8.\\p( d'16-. e'8~ e'8)^\"] [\" r2")
  const result = await beam(source, 0, 2, { head: 1 })
  assert.equal(result.focus.head, 1)
  assert.equal(result.source, score("<c'!_2 e'?>8.[\\p( d'16-. e'8]~ e'8)^\"] [\" r2"))
  assert.equal((await polygons(result.source)).length, 2)
  assert.equal((await auto(result.source, 0, 2)).source, source)
  const compact = score("c'8\\p[d'8\\mf]e'8 f'8 r2")
  const restored = await auto(compact, 0, 1)
  assert.equal(restored.source, score("c'8\\p d'8\\mf e'8 f'8 r2"))
  await polygons(restored.source)
})

test('beams use written note values within and across tuplets', async () => {
  const source = score("c'8 \\tuplet 3/2 { d'8 e'8 f'8 } g'8 r2")
  for (const [i, j, expected] of [
    [1, 3, "c'8 \\tuplet 3/2 { d'8[ e'8 f'8] } g'8 r2"],
    [0, 4, "c'8[ \\tuplet 3/2 { d'8 e'8 f'8 } g'8] r2"],
    [2, 4, "c'8 \\tuplet 3/2 { d'8 e'8[ f'8 } g'8] r2"],
  ]) {
    const result = await beam(source, i, j)
    assert.equal(result.source, score(expected))
    await polygons(result.source)
    assert.equal((await auto(result.source, i, j)).source, source)
  }
  await assert.rejects(beam(score("\\tuplet 3/2 { c'4 d'4 e'4 } r2"), 0, 2), /eighth/)
})

test('manual groups stay in their own voice with the global selection restored', async () => {
  const voices = lower => score("<< { c'8[ d'8] e'8 f'8 r2 } \\\\ { " + lower + ' } >>')
  const source = voices('c8 d8 e8 f8 r2')
  const result = await beam(source, 5, 8)
  assert.equal(result.source, voices('c8[ d8 e8 f8] r2'))
  assert.equal(result.focus.index, 5)
  assert.ok((await polygons(result.source)).includes('n:melody.1:5/beam'))
  assert.equal((await auto(result.source, 5, 8)).source, source)
  for (const operation of [beam, auto, separate]) {
    await assert.rejects(operation(result.source, 1, 6), /same voice/)
  }
})

test('four eighths in voice two can be joined, reset, separated and regrouped without moving either voice’s signs', async () => {
  const piece = lower => score("<< { c''8[\\p d''8]-. ef''!8 f''8-> r2 } \\\\ { " + lower + ' r2 } >>')
  const source = piece("cs'!8-. d'8-2 ef'?8-> f'8--")
  async function snapshot(text) {
    const [events, { pages: [{ svg }] }, { midi }] = await Promise.all([listEvents(text), engrave(text), playback(text)])
    const music = events.map(({ index, voice, onset, duration, pitches, headMarks, postMarks }) =>
      ({ index, voice, onset, duration, pitches, headMarks, postMarks }))
    const signs = Array.from(svg.matchAll(/data-role="(accidental|articulation|dynamic)" data-a="([^"]+)"/g),
      ([, role, anchor]) => [role, anchor]).sort()
    return { music, signs, midi }
  }
  const initial = await snapshot(source)
  assert.deepEqual(initial.music.map(e => e.voice), [1, 1, 1, 1, 1, 2, 2, 2, 2, 2])
  assert.ok(initial.signs.some(([role, a]) => role === 'accidental' && a === 'n:melody.1:7/h0'))
  assert.ok(initial.signs.some(([role, a]) => role === 'articulation' && a === 'n:melody.1:8/m0'))
  async function step(result, expected, focus, group) {
    assert.equal(result.source, expected)
    assert.deepEqual(result.focus, { stream: 'melody', bar: '1', index: focus, head: 0 })
    assert.deepEqual(await snapshot(result.source), initial)
    assert.deepEqual(await polygons(result.source), [0, 2, group].map(i => 'n:melody.1:' + i + '/beam'))
    return result.source
  }
  const joined = await step(await beam(source, 5, 8), piece("cs'!8[-. d'8-2 ef'?8-> f'8]--"), 5, 5)
  const reset = await step(await auto(joined, 5, 8), source, 5, 5)
  const split = await step(await separate(reset, 5), piece("cs'!8\\noBeam-. d'8-2 ef'?8-> f'8--"), 5, 6)
  const tail = await step(await beam(split, 7, 8), piece("cs'!8\\noBeam-. d'8-2 ef'?8[-> f'8]--"), 7, 7)
  assert.equal((await auto(tail, 5, 8)).source, source)
})

test('separate a single chord or every selected short note, keeping attached signs and repeated edits stable', async () => {
  const source = score("<c'!_2 e'?>8.\\p( d'16-. e'8~ e'8) r2")
  const result = await separate(source, 0)
  assert.equal(result.source, score("<c'!_2 e'?>8.\\noBeam\\p( d'16-. e'8~ e'8) r2"))
  assert.equal((await auto(result.source, 0, 0)).source, source)
  const all = await separate(result.source, 0, 4)
  assert.equal(all.source, score("<c'!_2 e'?>8.\\noBeam\\p( d'16\\noBeam-. e'8\\noBeam~ e'8\\noBeam) r2"))
  assert.equal((await separate(all.source, 0, 4)).source, all.source)
  assert.deepEqual((await listEvents(all.source)).map(e => e.beam), ['off', 'off', 'off', 'off', ''])
  assert.deepEqual(await polygons(all.source), [])
  assert.equal((await engrave(all.source)).pages[0].svg.match(/data-role="flag"/g).length, 4)
  assert.equal((await auto(all.source, 0, 4)).source, source)
})

test('noBeam respects compact pitches, tuplet timing, existing groups and non-beamable values', async () => {
  const compact = await separate(score('c8d8 e8 f8 r2'), 0)
  assert.equal(compact.source, score('c8\\noBeam d8 e8 f8 r2'))
  await polygons(compact.source)
  const triplet = score('\\tuplet 3/2 { c8 d8 e8 } r4 g4 a8 b8')
  const part = await separate(triplet, 1, 5)
  assert.equal(part.source, score('\\tuplet 3/2 { c8 d8\\noBeam e8\\noBeam } r4 g4 a8\\noBeam b8'))
  await polygons(part.source)
  assert.equal((await auto(part.source, 1, 5)).source, triplet)
  await assert.rejects(separate(triplet, 3, 4), /eighth/)
  const grouped = score('c8[ d8 e8] f8 r2')
  await assert.rejects(separate(grouped, 1), /automatic beaming/)
  await assert.rejects(separate(grouped, 0, 3), /automatic beaming/)
  assert.equal((await separate(grouped, 3)).source, score('c8[ d8 e8] f8\\noBeam r2'))
})

test('restoring automatic beaming clears whole groups and noBeam, preserving neighbours and /mN slots', async () => {
  const source = score("c'8[ d'8] e'8\\noBeam-3\\p f'8 r4 g'8[ a'8]")
  const event = (await listEvents(source))[2]
  assert.deepEqual(event.postMarks, [{ kind: 'fingering', value: '3' }, { kind: 'dynamic', value: 'p' }])
  const layout = (await engrave(source)).pages[0]
  assert.ok(layout.anchors.some(a => a.a === 'n:melody.1:2/m1' && a.role === 'dynamic'))
  const changed = await editScore(source, { ...event, action: 'dynamic', markIndex: 1, value: 'ff' })
  assert.equal(changed.source, source.replace('-3\\p', '-3\\ff'))
  await assert.rejects(beam(source, 2, 3), /automatic beaming/)
  const part = await auto(source, 0, 3)
  assert.equal(part.source, score("c'8 d'8 e'8-3\\p f'8 r4 g'8[ a'8]"))
  const all = await auto(source, 0, 6)
  assert.equal(all.source, score("c'8 d'8 e'8-3\\p f'8 r4 g'8 a'8"))
  await polygons(all.source)
})

test('partial overlaps are refused even with neither bracket in the selected range', async () => {
  const source = score("c'8[ d'8 e'8 f'8] g'8 a'8[ b'8 c''8]")
  for (const [i, j] of [[0, 2], [1, 2], [2, 4], [3, 5], [4, 6], [6, 7]]) {
    await assert.rejects(beam(source, i, j), /entire manual beam/)
    await assert.rejects(auto(source, i, j), /entire manual beam/)
  }
  await assert.rejects(beam(source, 0, 4), /automatic beaming/)
  await assert.rejects(beam(source, 0, 7), /automatic beaming/)
  assert.equal((await auto(source, 0, 7)).source, score("c'8 d'8 e'8 f'8 g'8 a'8 b'8 c''8"))
})

test('clearing notes removes complete beams and flags, never part of a group', async () => {
  const source = score("c8[\\p d8-2 e8 f8]-. g8\\noBeam a8 b8[ c'8]")
  const result = await range(source, 'clear', 0, 4)
  assert.equal(result.source, score("r8\\p r8 r8 r8 r8 a8 b8[ c'8]"))
  assert.deepEqual(await polygons(result.source), ['n:melody.1:6/beam'])
  for (const [i, j] of [[0, 2], [1, 2], [2, 4], [0, 6]]) {
    await assert.rejects(range(source, 'clear', i, j), /entire manual beam/)
  }
})

test('clearing across a bar line checks each bar for complete manual beams', async () => {
  const music = (first, second) => score('r2 r4 ' + first)
    .replace('melody = {', 'melody.2 = { ' + second + ' r2 }\r\nmelody = {')
    .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
  const source = music('c8[ d8]', 'e8[ f8] g8[ a8]')
  const clear = index => range(source, 'clear', 2, index, { end: { bar: '2', index } })
  const result = await clear(1)
  assert.equal(result.source, music('r8 r8', 'r8 r8 g8[ a8]'))
  assert.deepEqual(await polygons(result.source), ['n:melody.2:2/beam'])
  await assert.rejects(clear(2), /entire manual beam/)
})

test('manual grouping never crosses a rest, spacer, long note or measure boundary', async () => {
  await assert.rejects(beam(score('c8 d8 r4 r2'), 0, 0), /at least two/)
  for (const music of ['c8 r8 e8 f8 r2', 'r8 d8 e8 f8 r2', 'c8 d8 r8 f8 r2', 'c8 d4 e8 r2'])
    await assert.rejects(beam(score(music), 0, 2), /eighth/)
  await assert.rejects(beam(score('c8 s8 e8 f8 r2'), 0, 2), { code: 'unsupported_edit' })
  const twoBars = score('r2 r4 c8 d8')
    .replace('melody = {', 'melody.2 = { e8 f8 r4 r2 }\r\nmelody = {')
    .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
  for (const operation of [beam, auto, separate]) {
    await assert.rejects(operation(twoBars, 2, 1, { end: { bar: '2', index: 1 } }), /one bar and voice/)
  }
})

test('malformed instructions are never paired by searching arbitrary source characters', async () => {
  for (const music of [
    'c8[ d8[ e8] f8] r2', 'c8 d8] e8 f8 r2', 'c8[ d8 e8 f8 r2',
    'c8[ d8\\noBeam e8] f8 r2', 'c8[] d8 e8 f8 r2',
  ]) {
    await assert.rejects(auto(score(music), 0, 3), /manual beam instructions/)
  }
})

test('a command before a directed fingering, text or portato never absorbs its prefix', async () => {
  const source = score("c'8_2 d'8-_ e'8_\"dolce\" f'8 r2")
  const result = await separate(source, 0, 2)
  assert.equal(result.source, score("c'8\\noBeam _2 d'8\\noBeam -_ e'8\\noBeam _\"dolce\" f'8 r2"))
  await polygons(result.source)
  assert.deepEqual((await listEvents(result.source)).map(e => e.postMarks), (await listEvents(source)).map(e => e.postMarks))
})
