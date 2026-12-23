'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { engrave, playback } = require('../engine.cjs')

const score = (...bars) => emptyScore('empty', 'Teilung 🎶')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + " } % \\tuplet 3/2 { c'8 d'8 e'8 }").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const group = (music, ratio = '3/2') => '\\tuplet ' + ratio + ' { ' + music + ' }'
const span = (index = 0, end = 2) => ({ index, end: { bar: '1', index: end } })
const plain = { actual: 1, normal: 1 }
async function edit(source, fields = {}) {
  const change = { stream: 'melody', bar: '1', ...span(), head: 0, action: 'range', operation: 'regroup',
    actual: 3, normal: 2, ...fields }
  const result = await editScore(source, change)
  const { stream, bar, index, head } = change
  assert.deepEqual(result.focus, { stream, bar, index, head })
  return result.source
}

async function render(source, tuplets) {
  const { parseMidi } = await import('../renderer/player-midi.js')
  const [{ pages }, { midi, bar_map }, events] = await Promise.all([engrave(source), playback(source), listEvents(source)])
  const anchors = pages.flatMap(p => p.anchors)
  assert.deepEqual(anchors.filter(a => a.role === 'tuplet').map(a => a.a), tuplets.map(i => 'n:melody.1:' + i + '/tuplet'))
  const parsed = parseMidi(midi, bar_map).notes
  const notes = parsed.map(n => [n.key, n.time, n.end])
  // The template uses 96 bpm at 960 PPQ.
  const attacks = parsed.map(n => [n.key, Math.round(n.time * 1536), Math.round(n.end * 1536), n.velocity])
  return { events, anchors, notes, midi, attacks }
}

test('wrap written notes, a chord and its signs, then restore every member including the original rest', async () => {
  const music = "<g'^5 c'!_1>8\\p^\"dolce 🎵 3/2\"  d'8-3  e'8"
  const original = score(music + " r8 f'2")
  const result = await edit(original, { head: 1 })
  assert.equal(result, score(group(music) + " r8 r8 f'2"))
  const { events, anchors } = await render(result, [0])
  assert.deepEqual(events.map(e => e.duration), ['8', '8', '8', '8', '8', '2'])
  assert.equal(events.at(-1).onset, 256)
  assert.deepEqual(events[0].pitches, ["g'", "c'"])
  assert.ok(anchors.some(a => a.a === 'n:melody.1:0/h1'))
  assert.ok(anchors.some(a => a.a === 'n:melody.1:0/m2' && a.role === 'dynamic'))
  const restored = await edit(result, { ...plain, head: 1 })
  assert.equal(restored, original)
  await render(restored, [])
})

test('mixed values use their exact sum, with two or four members in the time of a triplet', async () => {
  for (const [body, last, timings] of [
    ["c'4 d'8", 1, [[60, 0, 640], [62, 640, 960]]],
    ["c'8 d'16 e'16 f'8", 3, [[60, 0, 320], [62, 320, 480], [64, 480, 640], [65, 640, 960]]],
  ]) {
    const original = score(body + " r8 g'2")
    const range = span(0, last)
    const grouped = await edit(original, range)
    assert.equal(grouped, score(group(body) + " r8 r8 g'2"))
    const { attacks, events } = await render(grouped, [0])
    assert.equal(events[0].tuplet.count, last + 1)
    assert.deepEqual(attacks.map(a => a.slice(0, 3)), [...timings, [67, 1920, 3840]])
    assert.equal(await edit(grouped, { ...range, ...plain }), original)
  }
})

test('retime an existing bracket without rewriting its whitespace, text, attacks or a following onset', async () => {
  const wrapped = ratio => "\\tuplet  " + ratio + " \t{  c'8^\"3/2\" d'8 e'8   }"
  const original = score(wrapped('3/2') + " r8 r8 g'2")
  assert.equal(await edit(original), original)
  const same = await edit(original, { actual: 6, normal: 4 })
  assert.equal(same, score(wrapped('6/4') + " r8 r8 g'2"))
  assert.deepEqual((await render(same, [0])).midi, (await render(original, [0])).midi)
  const short = await edit(original, { normal: 1 })
  assert.equal(short, score(wrapped('3/1') + " r8 r8 r8 g'2"))
  const long = await edit(short, { normal: 4 })
  assert.equal(long, score(wrapped('3/4') + " g'2"))
  assert.equal((await render(long, [0])).events.at(-1).onset, 256)
  const regular = await edit(long, plain)
  assert.equal(regular, score("c'8^\"3/2\" d'8 e'8 r8 g'2"))
  assert.equal((await render(regular, [])).events.at(-1).onset, 256)
})

test('an expanding duplet borrows part of a rest, and a quintuplet inserts only the time it releases', async () => {
  const result = await edit(score("c'8 d'8 r4 f'2"), { ...span(0, 1), actual: 2, normal: 3 })
  assert.equal(result, score(group("c'8 d'8", '2/3') + " r8 f'2"))
  assert.deepEqual((await render(result, [0])).notes, [[60, 0, 0.46875], [62, 0.46875, 0.9375], [65, 1.25, 2.5]])
  const five = "c'16 d'16 r16 f'16 g'16"
  const original = score(five + " r8. a'2")
  const quint = await edit(original, { ...span(0, 4), actual: 5, normal: 4 })
  assert.equal(quint, score(group(five, '5/4') + " r16 r8. a'2"))
  assert.equal((await render(quint, [0])).events.at(-1).onset, 256)
  assert.equal(await edit(quint, { ...span(0, 4), ...plain }), original)
})

test('voice-local timing and source offsets yield the correct global note and tuplet anchors', async () => {
  const upper = "c''2 d''2", lower = "a8 b8 <c' e'>8"
  const original = score(voices(upper, lower + ' r8 g2'))
  const changed = await edit(original, span(2, 4))
  assert.equal(changed, score(voices(upper, group(lower) + ' r8 r8 g2')))
  const { events, anchors } = await render(changed, [2])
  assert.deepEqual(events.slice(2, 5).map(e => [e.voice, e.tuplet.start, e.tuplet.index]),
    [[2, 2, 0], [2, 2, 1], [2, 2, 2]])
  assert.ok(anchors.some(a => a.a === 'n:melody.1:4/h1'))
  assert.equal(await edit(changed, { ...span(2, 4), ...plain }), original)
  await assert.rejects(edit(original, span(1, 3)), { code: 'unsupported_edit' })
})

test('only the selected voice changes time; staff playback and simultaneous unisons are protected', async () => {
  const other = 'g16. a16. b16 c4 d2'
  const original = score(voices("c'8\\p d'8-3 e'8 r8 f'2", other))
  const changed = await edit(original)
  const before = await render(original, []), after = await render(changed, [0])
  const lower = result => result.attacks.filter(([pitch]) => pitch < 60)
  assert.deepEqual(lower(after), lower(before))
  assert.deepEqual(after.events.filter(e => e.voice === 2).map(e => e.index), [6, 7, 8, 9, 10])
  assert.equal(await edit(changed, plain), original)
  for (const body of ["c'8 d'8\\f e'8", "c'8\\< d'8 e'8\\!", "c'8 d'8\\sustainOn e'8\\sustainOff"])
    await assert.rejects(edit(score(voices(body + " r8 f'2", other))), /another voice/)
  // The regrouped D lands before, rather than after, the parallel D.
  await assert.rejects(edit(score(voices("c'8 d'8 e'8 r8 f'2", "g16. d'16. b16 c4 d2"))), /another voice/)
  const silent = score(voices("c'8 d'8\\f e'8 r8 f'2", 'r2 g2'))
  await render(await edit(silent), [0])
})

test('complete ties, beams, slurs and breaths survive; a command after the bracket stays with the last note', async () => {
  for (const music of ["c'8~ c'8 e'8", "c'8[ d'8 e'8]", "c'8\\p(\\< d'8 e'8)\\f", "c'8 \\breathe d'8 e'8"]) {
    const original = score(music + ' r8 r2')
    const result = await edit(original)
    assert.equal(result, score(group(music) + ' r8 r8 r2'))
    await render(result, [0])
    assert.equal(await edit(result, plain), original)
  }
  const body = "c'8 d'8 e'8"
  const original = score(body + ' \\caesura r8 r2')
  const result = await edit(original)
  assert.equal(result, score(group(body) + ' \\caesura r8 r8 r2'))
  await render(result, [0])
  assert.equal(await edit(result, plain), original)
})

test('removing a compact bracket keeps dynamics separate at both ends', async () => {
  const original = score("d'4\\p" + group("c'8 d'8 e'8\\f") + " r8f'4.")
  const result = await edit(original, { ...span(1, 3), ...plain })
  assert.equal(result, score("d'4\\p c'8 d'8 e'8\\f f'4."))
  await render(result, [])
})

test('a rest inserted after a new group does not advance the lyrics or move the next sung onset', async () => {
  const { source } = await editScore(score("c'8 d'8 e'8 r8 f'2"), {
    stream: 'melody', bar: '1', index: 0, action: 'lyrics', verse: 1, text: 'Wie-der sin-gen',
  })
  const grouped = await edit(source)
  const { events, anchors } = await render(grouped, [0])
  assert.deepEqual(events.filter(e => e.lyricIndex != null).map(e => [e.pitches[0], e.lyricIndex]),
    [["c'", 0], ["d'", 1], ["e'", 2], ["f'", 3]])
  assert.equal(events.at(-1).onset, 256)
  assert.ok(anchors.some(a => a.a === 'l:0:3'))
  assert.equal(await edit(grouped, plain), source)
})

test('never stretch over a note, a marked rest, a different tuplet, a staff command or a barline', async () => {
  const body = group("c'8 d'8 e'8")
  for (const tail of ["g'4 r2", 'r4\\p r2', 'r4^"wait" r2', 'r4 \\breathe r2', 's4 r2',
    group('r8 r8 r8') + ' r2', '\\clef bass r4 r2'])
    await assert.rejects(edit(score(body + ' ' + tail), plain), { code: 'unsupported_edit' }, tail)
  await assert.rejects(edit(score("f'2. " + body, 'r1'), { ...span(1, 3), ...plain }), /unmarked rests/)
  await assert.rejects(edit(score("c'2 d'4 e'4", "f'4 g'4 r2"),
    { index: 1, end: { bar: '2', index: 0 } }), /one bar and voice/)
})

test('protect incomplete groups, cut lines, grace notes and manual beams even if the arithmetic fits', async () => {
  const triplet = group("c'8 d'8 e'8")
  for (const [music, range] of [
    [triplet + ' r4 r2', span(1, 2)], [triplet + ' r4 r2', span(0, 3)],
    ["e'8 " + triplet + ' r8 r2', span(0, 3)], [triplet + ' ' + triplet + ' r2', span(0, 5)],
    ["c'8~ c'8 d'8 e'8 f'2", span(1, 3)], ["c'8 d'8 e'8~ e'8 f'2", span()],
    ["c'8[ d'8 e'8 f'8] g'2", span(1, 3)], ["c'8( d'8 e'8 f'8) g'2", span()],
    ["c'8 \\clef bass d8 e8 f8 g2", span()], ["c'8 \\grace { f'16 } d'8 e'8 f'8 g'2", span()],
  ]) await assert.rejects(edit(score(music), range), { code: 'unsupported_edit' }, music)
  for (const [start, stop] of [['(', ')'], ['\\<', '\\!'], ['\\sustainOn', '\\sustainOff']])
    await assert.rejects(edit(score("b1" + start, "c'8 d'8 e'8 r8 f'2" + stop), {
      bar: '2', end: { bar: '2', index: 2 },
    }), /entire phrase/)
})

test('invalid ratios and inexact group ends cannot round away any part of a beat', async () => {
  const source = score("c'8 d'8 e'8 r8 f'2")
  for (const fields of [{ actual: 1 }, { actual: 0 }, { actual: 129 }, { actual: 2.5 }, { actual: '3' },
    { normal: 0 }, { normal: 129 }, { normal: '2' }, { normal: 3 }, { normal: 1.2 }, plain, span(1, 1)])
    await assert.rejects(edit(source, fields), { code: 'invalid_edit' })
  await assert.rejects(edit(source, span(0, 1)), /does not fit/)
  await assert.rejects(edit(score("c'4 d'4 r2"), span(0, 1)), /does not fit/)
  await assert.rejects(edit(source, { actual: 5, normal: 4 }), /does not fit/)
  await assert.rejects(edit(score("c'128 d'128 r64 r32 r16 r8 r4 r2"),
    { ...span(0, 1), actual: 8, normal: 7 }), /does not fit/)
})
