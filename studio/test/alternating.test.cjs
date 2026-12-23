'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, playback, engrave } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { editScore, listEvents } = require('../edit.cjs')

const score = (...bars) => emptyScore('empty', 'Wechsel 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + " } % \\repeat tremolo 4 { a16 b16 }").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = (index = 0, bar = '1', head = 0) => ({ stream: 'melody', bar, index, head })
const edit = (source, value, index = 0, extra = {}) =>
  editScore(source, { ...point(index), action: 'alternating', value, ...extra })
const notes = async source => {
  const { midi, bar_map } = await playback(source)
  return parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
}
const original = score("b4 c'4 g'4 a4")
const pair = score("b4 \\repeat tremolo 4 { c'16 g'16 } a4")

test('create an alternating tremolo, change it from the second note and restore both quarters', async () => {
  assert.deepEqual(await edit(original, '16', 1, { end: point(2) }), { source: pair, focus: point(1) })
  const rows = await listEvents(pair)
  assert.deepEqual(rows.map(e => [e.index, e.duration, e.onset]), [
    [0, '4', 0], [1, '4', 128], [2, '4', 256], [3, '4', 384],
  ])
  for (const [index, e] of rows.slice(1, 3).entries()) {
    assert.deepEqual(e.alternating, { start: 1, index, count: 4, value: '16', duration: '4' })
    assert.deepEqual(e.postMarks[0], { kind: 'alternating', value: '16' })
  }
  const next = await edit(pair, '32', 2)
  assert.deepEqual(next, { source: score("b4 \\repeat tremolo 8 { c'32 g'32 } a4"), focus: point(2) })
  assert.equal((await edit(next.source, '32', 1)).source, next.source)
  assert.equal((await edit(next.source, '', 1, { markIndex: 0 })).source, original)
  assert.deepEqual(await edit(pair, '', 2), { source: original, focus: point(2) })
  for (const [source, attacks] of [[pair, 8], [next.source, 16]]) {
    const length = 1.25 / attacks
    assert.deepEqual(await notes(source), [
      [59, 0, 0.625], ...Array.from({ length: attacks }, (_, j) =>
        [j % 2 ? 67 : 60, 0.625 + j * length, 0.625 + (j + 1) * length]), [57, 1.875, 2.5],
    ])
  }
})

test('native engraving keeps the beam on the first /m0 and reserves the slot on both chords', async () => {
  const before = score("b4 <c'!-1 e'?-2>4->\\p <f'-3 a'-5>4\\f a4")
  const { source, focus } = await edit(before, '16', 1, { head: 1 })
  assert.deepEqual(focus, point(1, '1', 1))
  assert.equal(source, score("b4 \\repeat tremolo 4 { <c'!-1 e'?-2>16->\\p <f'-3 a'-5>16\\f } a4"))
  assert.deepEqual((await check(source)).errors, [])
  const { pages: [{ anchors, svg }] } = await engrave(source)
  const mark = id => anchors.find(a => a.a === 'n:melody.1:' + id)
  const beam = mark('1/m0')
  assert.equal(beam.role, 'beam')
  assert.ok(source.split('\n')[beam.line - 1].startsWith('\\repeat tremolo', beam.col))
  assert.equal(svg.split('data-role="beam" data-a="n:melody.1:1/m0"').length - 1, 2)
  assert.equal(mark('2/m0'), undefined)
  for (const i of [1, 2]) {
    assert.equal(mark(i + '/h1').role, 'note_head')
    assert.equal(mark(i + '/m1').role, 'articulation')
    assert.equal(mark(i + '/m2').role, 'articulation')
  }
  assert.equal(mark('1/m4').role, 'dynamic')
  assert.equal(mark('2/m3').role, 'dynamic')
  const attacks = Array.from({ length: 4 }, () => [60, 64, 65, 69]).flat()
  assert.deepEqual((await notes(source)).map(n => n[0]), [59, ...attacks, 57])
  const finger = await editScore(source, { ...point(2), action: 'fingering', markIndex: 2, value: '4' })
  const level = await editScore(finger.source, { ...point(1), action: 'dynamic', markIndex: 4, value: 'mp' })
  assert.equal((await edit(level.source, '', 2)).source, before.replace("a'-5", "a'-4").replace('\\p ', '\\mp '))
})

test('dotted values, mixed notes and chords keep their performed length across all exact subdivisions', async () => {
  for (const [duration, rest, unit, count] of [
    ['8', 'r2.', '8', 1], ['4.', 'r4', '8', 3], ['4..', 'r8', '16', 7],
    ['8.', 'r2 r8', '32', 6], ['2', '', '64', 32], ['2', '', '128', 64],
  ]) {
    const music = body => score((body + ' ' + rest).trim())
    const before = music("c'" + duration + " <e' g'>" + duration)
    const { source } = await edit(before, unit)
    assert.equal(source, music("\\repeat tremolo " + count + " { c'" + unit + " <e' g'>" + unit + " }"))
    const played = await notes(source)
    assert.equal(played.length, 3 * count)
    assert.equal(played.at(-1)[2], (await notes(before)).at(-1)[2])
    assert.deepEqual((await listEvents(source)).map(e => e.onset), (await listEvents(before)).map(e => e.onset))
    assert.equal((await edit(source, '', 1)).source, before)
    assert.ok((await engrave(source)).pages[0].anchors.some(a => a.role === 'beam' && a.a === 'n:melody.1:0/m0'))
  }
})

test('preserve quoted text, spacing and the boundary of compact commands through count and duration changes', async () => {
  const before = score("b4 c' 4^\"🎵 } 16\"(  g'4)\\breathe a4")
  const { source } = await edit(before, '16', 1)
  assert.equal(source, score("b4 \\repeat tremolo 4 { c' 16^\"🎵 } 16\"(  g'16) }\\breathe a4"))
  assert.deepEqual((await check(source)).errors, [])
  assert.equal((await edit(source, '', 2)).source, before)
  const compact = score("b4\\p\\repeat  tremolo\t4{c'16g'16\\f}a4")
  const changed = await edit(compact, '32', 2)
  assert.equal(changed.source, score("b4\\p\\repeat  tremolo\t8{c'32g'32\\f}a4"))
  assert.equal((await edit(changed.source, '', 1)).source, score("b4\\p c'4g'4\\f a4"))
})

test('pair indices and timing remain local to the selected voice and other notes stay editable', async () => {
  const piece = text => score("<< { c''1 } \\\\ { b4 " + text + " a4 } >>")
  const before = piece("c'4 g'4")
  const result = await edit(before, '16', 2, { end: point(3) })
  assert.deepEqual(result, { source: piece("\\repeat tremolo 4 { c'16 g'16 }"), focus: point(2) })
  const rows = await listEvents(result.source)
  assert.deepEqual(rows.map(e => [e.voice, e.voiceIndex, e.alternating?.start, e.onset]), [
    [1, 0, undefined, 0], [2, 0, undefined, 0], [2, 1, 2, 128], [2, 2, 2, 256], [2, 3, undefined, 384],
  ])
  assert.ok((await engrave(result.source)).pages[0].anchors.some(a => a.role === 'beam' && a.a === 'n:melody.1:2/m0'))
  assert.deepEqual((await notes(result.source)).find(n => n[0] === 72), [72, 0, 2.5])
  const repitched = await editScore(result.source, { ...point(3), action: 'pitch', pitch: "af'" })
  assert.equal(repitched.source, piece("\\repeat tremolo 4 { c'16 af'16 }"))
  const restored = await edit(repitched.source, '', 3)
  assert.deepEqual(restored, { source: piece("c'4 af'4"), focus: point(3) })
  await assert.rejects(edit(before, '16', 2, { end: point(0) }), /same voice/)
})

test('reject invalid subdivisions, stale anchors, a wrong second event and incomplete pairs', async () => {
  for (const value of ['4', '12', '16.', '256', '16\\f', null, undefined, 16, ''])
    await assert.rejects(edit(original, value, 1), { code: 'invalid_edit' })
  for (const extra of [{ end: point(1) }, { end: point(3) }, { end: point(2, '2') }, { end: point(2, '1', 1) }, { end: null },
    { end: { ...point(2), stream: 'other' } }, { markIndex: 0 }, { to: point(2) }, { direction: 'up' }])
    await assert.rejects(edit(original, '16', 1, extra), { code: 'invalid_edit' })
  await assert.rejects(edit(original, '16', 3), { code: 'invalid_edit' })
  await assert.rejects(edit(pair, '', 1, { markIndex: 1 }), { code: 'invalid_edit' })
  await assert.rejects(edit(pair, '32', 0), { code: 'invalid_edit' })
  for (const music of ["r4 c'4 r2", "c'4 r4 r2", "c'4 g'2 r4", "c'16 g'16 r8 r2.",
    "c'8. g'8. r2 r8", "\\grace { d'16 } c'4 g'4 r2", "c'4 \\grace { d'16 } g'4 r2",
    "\\tuplet 3/2 { c'8 g'8 a'8 } r2."])
    await assert.rejects(edit(score(music), '8'), { code: 'invalid_edit' })
  const long = score("c'1. g'1.").replace('4/4', '12/4')
  await assert.rejects(edit(long, '128'), { code: 'invalid_edit' })
  assert.equal((await notes((await edit(long, '64')).source)).length, 192)
})

test('protect incoming and outgoing ties, manual beams, unrelated commands and existing playing signs', async () => {
  for (const music of ["c'4~ c'4 r2", "<c'~ e'>4 c'4 r2", "c'4 g'4~ g'2", "c'4 <g'~ b'>4 g'2",
    "c'8[ g'8] r2.", "c'8\\noBeam g'8 r2.", "c'4:32 g'4 r2", "c'4 g'4:32 r2",
    "c'4 \\clef bass g'4 r2", "c'4\\breathe g'4 r2", "<c' e'>4\\arpeggio g'4 r2", "c'4 g'4\\laissezVibrer r2"])
    await assert.rejects(edit(score(music), '16'), { code: 'unsupported_edit' })
  await assert.rejects(edit(score("b8[ c'8 g'8 a8] r2"), '16', 1), /entire manual beam/)
  await assert.rejects(edit(score("c'4~ c'4 g'4 r4"), '16', 1), /ties/)
  await assert.rejects(edit(score("r2 <c'~ e'>2", "c'4 g'4 r2"), '16', 0, { bar: '2' }), /ties/)
})

test('structural edits cannot turn half of an existing repeat into a rest, separate beam or orphaned tie', async () => {
  for (const action of ['input', 'rest', 'delete', 'duration', 'tremolo', 'tuplet', 'tie', 'grace'])
    await assert.rejects(editScore(pair, { ...point(2), action, value: '32', duration: '8', pitch: "f'" }), /alternating/)
  for (const operation of ['clear', 'copy', 'beam', 'unbeam', 'move'])
    await assert.rejects(editScore(pair, { ...point(1), action: 'range', operation, end: point(2) }), /alternating/)
  await assert.rejects(editScore(pair.replace("b4 ", "c'4 "), { ...point(0), action: 'tie' }), /alternating/)
  const moved = await editScore(pair, { ...point(1), action: 'range', operation: 'transpose', semitones: 1, end: point(2) })
  assert.equal(moved.source, score("b4 \\repeat tremolo 4 { cs'16 gs'16 } a4"))
  assert.deepEqual((await check(moved.source)).errors, [])
})

test('a matching preceding chord cannot tie into the pair, but its individual tremolo heads stay editable', async () => {
  const piece = (left, right) => score("<c' e' g'>4 \\repeat tremolo 4 { " + left + '16 ' + right + '16 } b4')
  const source = piece("<c' e' g'>", "<f' a'>")
  for (const action of ['tie', 'headTie', 'commonTies']) {
    await assert.rejects(editScore(source, { ...point(0, '1', 1), action }), /alternating/)
    await assert.rejects(editScore(source, { ...point(1), action }), /alternating/)
  }
  await assert.rejects(editScore(source, { ...point(0), action: 'tiedDuration', duration: '2' }), { code: 'unsupported_edit' })
  const less = await editScore(source, { ...point(1, '1', 1), action: 'delete' })
  assert.deepEqual(less, { source: piece("<c' g'>", "<f' a'>"), focus: point(1, '1', 1) })
  const single = await editScore(less.source, { ...point(2, '1', 1), action: 'delete' })
  assert.deepEqual(single, { source: piece("<c' g'>", "f'"), focus: point(2) })
  await assert.rejects(editScore(single.source, { ...point(2), action: 'delete' }), /alternating/)
  const restored = await editScore(single.source, { ...point(2), action: 'add', pitch: "a'" })
  assert.equal(restored.source, less.source)
  assert.deepEqual((await check(single.source)).errors, [])
  assert.equal((await notes(single.source)).length, 16)
})
