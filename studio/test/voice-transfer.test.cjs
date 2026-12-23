'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { engrave, playback } = require('../engine.cjs')

const voices = (...rows) => '<< ' + rows.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
const score = (...bars) => emptyScore('empty', 'Stimmen 🎼')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % 🎵 << { r1 } \\\\ { r1 } >>').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = (index = 0, bar = '1', head = 0) => ({ stream: 'melody', bar, index, head })
const swap = { action: 'swapVoices' }
const through = (index, bar = '1') => ({ end: { bar, index } })
const edit = (source, change) => editScore(source, { ...point(), action: 'moveToVoice', voice: 2, ...change })

async function transfer(source, change, expected, focus) {
  const result = await edit(source, change)
  assert.equal(result.source, expected)
  assert.deepEqual(result.focus, focus)
  const [{ pages }, before, after, events] = await Promise.all([
    engrave(result.source), playback(source), playback(result.source), listEvents(result.source),
  ])
  assert.deepEqual(after.midi, before.midi)
  const { stream, bar, index, head } = focus
  const selected = events.find(e => e.stream === stream && e.bar === bar && e.index === index)
  assert.equal(selected?.voice, change.voice ?? 2)
  const id = 'n:' + stream + '.' + bar + ':' + index + (selected.pitches.length ? '/h' + head : '')
  const anchors = pages.flatMap(p => p.anchors)
  assert.ok(anchors.some(a => a.a === id && a.line === selected.line), id)
  return { selected, events, anchors, ...result }
}

test('create a second voice on the selected beat, preserving chord signs, text, comments and other staves', async () => {
  const chord = "<e'!-1 g'?-3>4-.\\p^\"dolce 🎵 { } 100%\""
  const original = score("c'4 d'4 " + chord + " f'4")
  const expected = score(voices("c'4 d'4 r4 f'4", 'r2 ' + chord + ' r4'))
  const result = await transfer(original, { index: 2, head: 1 }, expected, point(5, '1', 1))
  assert.equal(result.selected.onset, 256)
  assert.deepEqual(result.selected.pitches, ["e'", "g'"])
  assert.ok(result.anchors.some(a => a.role === 'dynamic' && a.a === 'n:melody.1:5/m3'))
  const piano = emptyScore('piano', 'Duo').replace('R1', "c'4 d'4 e'2").replace('R1', 'c1')
  await transfer(piano, { stream: 'upper', index: 1 },
    piano.replace("c'4 d'4 e'2", voices("c'4 r4 e'2", "r4 d'4 r2")), { ...point(4), stream: 'upper' })
})

test('split rests at both boundaries, preserve earlier spacers, and move back to a preceding voice', async () => {
  const original = score(voices("c'4 d'4 e'4 f'4", 'R1'))
  const moved = score(voices("c'4 r4 r4 f'4", "r4 d'4 e'4 r4"))
  await transfer(original, { index: 1, ...through(2) }, moved, point(5))
  await transfer(moved, { index: 5, voice: 1, ...through(6) }, score(voices("c'4 d'4 e'4 f'4", 'r4 r4 r4 r4')), point(1))
  await transfer(score(voices("c'4 d'4 e'4 f'4", 's2 r2')), { index: 2 },
    score(voices("c'4 d'4 r4 f'4", "s2 e'4 r4")), point(5))
})

test('dotted 128ths keep exact onsets and aligned beats when moving into a new or existing voice', async () => {
  const tail = ' r128 r32 r16 r8 r4 r2'
  const music = "c'128. d'128." + tail
  const target = score(voices("r128. d'128." + tail, "c'128. r128." + tail))
  await transfer(score(music), {}, target, point(8))
  const next = await transfer(score(voices(music, 'r1')), { index: 1 },
    score(voices("c'128. r128." + tail, "r128. d'128." + tail)), point(9))
  assert.equal(next.selected.onset, 6)

  const end = ' r128 r64 r16 r8 r4 r2'
  const double = score("c'128.. d'128.. e'128." + end)
  await transfer(double, {}, score(voices("r128.. d'128.. e'128." + end, "c'128.. r128.. r128." + end)), point(9))
  const middle = await transfer(double, { index: 1 },
    score(voices("c'128.. r128.. e'128." + end, "r128.. d'128.. r128." + end)), point(10))
  assert.equal(middle.selected.onset, 7)
})

test('a two-tick remainder can use a neighbouring plain rest on either side, never a note or marking', async () => {
  const tail = ' r32 r16 r8 r4 r2'
  const music = "c'128. d'128. r128" + tail
  const upper = "r128. d'128. r128" + tail, lower = "c'128. r128. r128" + tail
  const piece = start => score(voices(music, start + tail))
  await transfer(piece('r64 r64'), {}, score(voices(upper, lower)), point(8))
  await transfer(piece('r128 r128 r64'), { index: 1 }, score(voices(lower, upper)), point(9))
  for (const other of ['r64 g64', 'r64 r64\\p', 'r64 s64'])
    await assert.rejects(edit(piece(other)), { code: 'unsupported_edit' })
  await assert.rejects(edit(piece('r128\\p r128 r64'), { index: 1 }), { code: 'unsupported_edit' })
})

test('whole-voice swaps follow the selected head across unequal event counts and preserve literal branches', async () => {
  const first = "c'4  <e' g'>4-2\\p  f'2", second = 's2 r2', third = 'g1', fourth = 'c2 d2'
  const source = score(voices(first, second, third, fourth))
  const target = score(voices(third, second, first, fourth))
  const result = await transfer(source, { ...swap, index: 1, head: 1, voice: 3 }, target, point(4, '1', 1))
  await transfer(target, { ...swap, ...result.focus, voice: 1 }, source, point(1, '1', 1))
  await transfer(source, { ...swap, voice: 2 }, score(voices(second, first, third, fourth)), point(2))
})

test('swapping into the next unused voice leaves a full rest and preserves the entire selected bar', async () => {
  const music = "  c'4 d'4 <e'-1 g'-3>4\\p f'4 "
  const result = await transfer(score(music), { ...swap, index: 2, head: 1 },
    score(voices('r1', music)), point(3, '1', 1))
  assert.deepEqual(result.events.map(e => [e.voice, e.duration]), [[1, '1'], [2, '4'], [2, '4'], [2, '4'], [2, '4']])
  assert.ok(result.anchors.some(a => a.role === 'rest' && a.a === 'n:melody.1:0'))
  const second = voices("c'2 d'2", 'g2 a2')
  await transfer(score(second), { ...swap, voice: 3, index: 3 },
    score(voices("c'2 d'2", 'r1', 'g2 a2')), point(4))
  await transfer(score(voices("c'2 d'2", 'g2 a2', 'd1')), { ...swap, voice: 4, index: 1 },
    score(voices('r1', 'g2 a2', 'd1', "c'2 d'2")), point(5))
})

test('a range may alternate new and existing destinations, but cannot skip a missing voice', async () => {
  const one = "c'4 d'4 e'4 f'4", two = "d'4 e'4 f'2", three = "e'4 f'4 g'2"
  const mixed = score(one, voices(two, 'g2 a2'), three)
  await transfer(mixed, { ...swap, index: 2, ...through(0, '3') },
    score(voices('r1', one), voices('g2 a2', two), voices('r1', three)), point(3))
  const first = voices(one, 'g1')
  await assert.rejects(edit(score(first, two), { ...swap, voice: 3, ...through(1, '2') }),
    { code: 'unsupported_edit' })
  const tied = score("c'2 d'2~", "d'4 e'4 f'2")
  await transfer(tied, { ...swap, index: 1, ...through(0, '2') },
    score(voices('r1', "c'2 d'2~"), voices('r1', "d'4 e'4 f'2")), point(2))
  await assert.rejects(edit(tied, swap), { code: 'unsupported_edit' })
})

test('a complete cross-bar tie moves or swaps with its own voice, even across changing offsets', async () => {
  const one = "c'2 d'2~", two = "d'4 e'4 f'2"
  const original = score(voices(one, 'g2 r2'), voices(two, 'r2 g2'))
  const where = { index: 1, ...through(1, '2') }
  const result = await transfer(original, where, score(
    voices("c'2 r2", "g2 d'2~"), voices("r2 f'2", "d'4 e'4 g2")), point(3))
  assert.ok(result.anchors.some(a => a.role === 'tie' && a.a === 'n:melody.1:3/t0'))
  await transfer(original, { ...where, ...swap },
    score(voices('g2 r2', one), voices('r2 g2', two)), point(3))
  await transfer(score(one, two), where, score(
    voices("c'2 r2", "r2 d'2~"), voices("r2 f'2", "d'4 e'4 r2")), point(3))
  const second = score(voices('r2 r2', one), voices('r1', two))
  const lower = { voice: 1, index: 3, ...through(2, '2') }
  await transfer(second, lower, score(
    voices("r2 d'2~", "c'2 r2"), voices("d'4 e'4 r2", "r2 f'2")), point(1))
  await transfer(second, { ...swap, ...lower },
    score(voices(one, 'r2 r2'), voices(two, 'r1')), point(1))
  await assert.rejects(edit(second, swap), { code: 'unsupported_edit' })
  for (const action of ['moveToVoice', 'swapVoices']) {
    await assert.rejects(edit(original, { action, index: 1 }), { code: 'unsupported_edit' })
    await assert.rejects(edit(original, { action, bar: '2' }), { code: 'unsupported_edit' })
  }
  // Wrapping a single-voice bar in << >> would also break the unselected
  // outgoing tie from its last note to the unwrapped next bar.
  await assert.rejects(edit(score(one, two)), { code: 'unsupported_edit' })
})

test('a newly created branch follows a pickup and changes of meter without rewriting the assembly', async () => {
  const source = score("c'2 d'4", "d'2 e'8", "f'2 g'2 a'4")
    .replace('melody.1 =', "melody.0 = { e'8 }\r\nmelody.1 =")
    .replace('\\time 4/4', '\\time 3/4').replace('\\melody.1 |', '\\partial 8 \\melody.0 | \\melody.1 |')
    .replace('\\melody.2 |', '\\time 5/8 \\melody.2 |').replace('\\melody.3 |', '\\time 5/4 \\melody.3 |')
  for (const [bar, index, original, first, second, focus] of [
    ['0', 0, "e'8", 'r8', "e'8", 1],
    ['1', 1, "c'2 d'4", "c'2 r4", "r2 d'4", 3],
    ['2', 1, "d'2 e'8", "d'2 r8", "r2 e'8", 3],
    ['3', 2, "f'2 g'2 a'4", "f'2 g'2 r4", "r1 a'4", 4],
  ]) await transfer(source, { bar, index }, source.replace(original, voices(first, second)), point(focus, bar))
  const expected = source.replace("{ e'8 }", '{ ' + voices('r8', "e'8") + ' }')
    .replace("c'2 d'4", voices('r2.', "c'2 d'4"))
    .replace("d'2 e'8", voices('r2 r8', "d'2 e'8"))
    .replace("f'2 g'2 a'4", voices('r1 r4', "f'2 g'2 a'4"))
  await transfer(source, { ...swap, bar: '0', ...through(1, '3') }, expected, point(1, '0'))
})

test('a new third or fourth voice accounts for rests replacing multiple old events', async () => {
  const original = score(voices("c'4 d'4 e'4 f'4", 'g1'))
  const third = score(voices("r2 e'4 f'4", 'g1', "c'4 d'4 r2"))
  await transfer(original, { voice: 3, ...through(1) }, third, point(4))
  await transfer(third, { voice: 4, index: 5 },
    score(voices("r2 e'4 f'4", 'g1', "c'4 r4 r2", "r4 d'4 r2")), point(8))
})

test('whole tuplets, hand beams, slurs and breaths travel intact and retain their native positions', async () => {
  for (const [music, last] of [
    ["\\tuplet 3/2 { d'8  e'8 f'8 }", 3],
    ["d'8[ e'8]", 2],
    ["d'8\\p(\\< e'8)\\f", 2],
    ["d'4 \\breathe", 1],
  ]) {
    const original = score(voices("c'4 " + music + " g'2", 'r1'))
    const expected = score(voices("c'4 r4 g'2", 'r4 ' + music + ' r2'))
    const result = await transfer(original, { index: 1, ...through(last) }, expected, point(4))
    assert.equal(result.selected.onset, 128)
    if (last > 1) await assert.rejects(edit(original, { index: 1 }), { code: 'unsupported_edit' })
  }
})

test('compact edits retain token boundaries and do not consume neighbours holding commands', async () => {
  const original = score(voices("c'4\\p<d' f'>4 e'4 g'4", 'r2g2'))
  await transfer(original, { index: 1 }, score(voices("c'4\\p r4 e'4 g'4", "r4 <d' f'>4g2")), point(5))
  const dynamic = score(voices("c'2\\p d'2", 'r2g2'))
  await transfer(dynamic, {}, score(voices("r2 d'2", "c'2\\p g2")), point(2))
})

test('protect incomplete source lines and destination rests inside an existing span', async () => {
  for (const [left, right] of [
    ['(', ')'], ['\\(', '\\)'], ['\\<', '\\!'], ['\\>', '\\f'],
    ['\\startTrillSpan', '\\stopTrillSpan'], ['\\sustainOn', '\\sustainOff'],
  ]) {
    const phrase = "c'4" + left + " d'4 e'4" + right + " f'4"
    await assert.rejects(edit(score(voices(phrase, 'r1')), { index: 1 }), { code: 'unsupported_edit' })
    const occupied = 'a4' + left + ' r2 b4' + right
    await assert.rejects(edit(score(voices("c'4 d'4 e'2", occupied)), { index: 1 }), { code: 'unsupported_edit' })
  }
  for (const music of ["<c'~ e'>4 c'4 d'2", "c'4\\glissando e'4 f'2"])
    for (const index of [0, 1]) await assert.rejects(edit(score(music), { index }), { code: 'unsupported_edit' })
})

test('occupied or marked time, hidden commands, conflicting dynamics and sung syllables are protected', async () => {
  for (const second of ['g2 r2', 'r4 g4 r2', 's2 r2', 'r1\\p', 'r1^"hold"', 'r2'])
    await assert.rejects(edit(score(voices("c'4 d'4 e'2", second)), { index: 1 }), { code: 'unsupported_edit' })
  const blocked = score(voices("c'2 d'2", 'r1'), voices("d'2 c'2", 'g1'))
  await assert.rejects(edit(blocked, { index: 1, ...through(0, '2') }), { code: 'unsupported_edit' })
  for (const music of ["c'2 \\clef bass d2", "\\grace { d'8 } e'1"])
    await assert.rejects(edit(score(music)), { code: 'unsupported_edit' })
  const conflict = score(voices("c'2\\p d'2", 'g2\\f a2'))
  await assert.rejects(edit(conflict, swap), /alter playback/)
  const verse = await editScore(score("c'2 d'2"), { ...point(), action: 'lyrics', verse: 1, text: 'Wie-der' })
  await assert.rejects(edit(verse.source), /lyrics/)
})

test('validate addresses and never jump to a different source branch in another bar', async () => {
  const original = score(voices("c'2 d'2", 'r1'), voices("g'1", 'r1'))
  for (const change of [{ voice: 0 }, { voice: 5 }, { voice: 2.5 }, { voice: '2' }, { voice: 1 },
    { index: 3 }, { head: 1 }, { end: null }, { end: { stream: 'other', bar: '1', index: 1 } },
    { index: 1, ...through(0) }, through(1, '2'), through(0, '3'), through(-1), through(0.5)])
    await assert.rejects(edit(original, change), { code: 'invalid_edit' })
  await assert.rejects(edit(original, { voice: 4 }), { code: 'unsupported_edit' })
  await assert.rejects(edit(original, { ...swap, voice: 4 }), { code: 'unsupported_edit' })
  await assert.rejects(edit(original, { index: 2, voice: 1 }), { code: 'invalid_edit' })
  await assert.rejects(edit(score(voices('r1', "c'1"), "d'1"),
    { index: 1, voice: 1, ...through(0, '2') }), { code: 'unsupported_edit' })
})
