'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { previewEdit } = require('../session.cjs')

function piano(upper, lower = []) {
  const defs = upper.map((music, i) => 'upper.' + (i + 1) + ' = { ' + music + " } % 🎵 c'4\n" +
    'lower.' + (i + 1) + ' = { ' + (lower[i] || 'R1') + ' }').join('\n')
  let score = emptyScore('piano', 'Étude 🎼').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score.replaceAll('\n', '\r\n')
}

const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const note = (pitch, index = 0, head = 0, bar = '1', stream = 'upper') => ({ stream, bar, index, head, pitch })
const shift = (semitones, ...targets) => ({ action: 'batchPitches', semitones, targets })
const spell = (spelling, ...targets) => ({ action: 'batchPitches', spelling, targets })

async function rendered(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { makeIndex } = await import('../renderer/notation.js')
  const { parseMidi } = await import('../renderer/player-midi.js')
  const [{ pages }, summary, events, { midi, bar_map }] = await Promise.all([
    engrave(source), inspect(source), listEvents(source), playback(source),
  ])
  const index = makeIndex({ pages, summary }, events)
  const notes = parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
  const ties = pages.flatMap(p => p.anchors.filter(a => a.role === 'tie').map(a => a.a)).sort()
  return { index, notes, ties, midi }
}

test('filter on duration, staff and bar then raise only the three selected quarter notes', async () => {
  const piece = music => piano([music, "c'4 d'4 e'2"], ['c4 d4 e2'])
  const source = piece("c'4 d'4 e'4 f'8 g'8")
  const before = await rendered(source)
  const targets = before.index.ordered.filter(e => e.stream === 'upper' && e.bar === '1' && e.duration === '4')
    .map(e => note(e.pitches[0], e.index))
  assert.deepEqual(targets, [note("c'"), note("d'", 1), note("e'", 2)])
  const request = shift(1, ...targets)
  const result = await previewEdit(source, request)
  assert.deepEqual(result, await editScore(source, request))
  assert.equal(result.source, piece("cs'4 ds'4 f'4 f'8 g'8"))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 0, head: 0 })
  const after = await rendered(result.source)
  assert.deepEqual(after.notes, before.notes.map(([k, t, e]) => [k + (t < 1.875 && k >= 60 ? 1 : 0), t, e]))
})

test('the final chord can use a pitch simultaneously vacated by another selected head', async () => {
  const source = piano(["<c'!-1 cs'?-2 d'-3>1"])
  const all = [note("c'"), note("cs'", 0, 1), note("d'", 0, 2)]
  const result = await editScore(source, shift(1, ...all.reverse()))
  assert.equal(result.source, piano(["<cs'!-1 d'?-2 ds'-3>1"]))
  assert.equal(result.focus.head, 2)
  assert.deepEqual((await rendered(result.source)).notes.map(n => n[0]), [61, 62, 63])
  await assert.rejects(editScore(source, shift(1, note("c'"), note("cs'", 0, 1))), /already in the chord/)
  await assert.rejects(editScore(piano(["<c' df'>1"]), shift(1, note("c'"))), /already in the chord/)
  const compact = await editScore(piano(["<c'f'>1"]), shift(-12, note("c'"), note("f'", 0, 1)))
  assert.equal(compact.source, piano(['<c f>1']))
  assert.deepEqual((await rendered(compact.source)).notes.map(n => n[0]), [48, 53])
})

test('crossing two heads keeps the native head, fingering and tie IDs on their original source tokens', async () => {
  const piece = p => piano(['<' + p + "!-1~ g'?-5>2 <g'-3 " + p + '-1>2'])
  const result = await editScore(piece("c'"), shift(12, note("c'"), note("c'", 1, 1)))
  assert.equal(result.source, piece("c''"))
  const { index, notes, ties } = await rendered(result.source)
  const event = index.byID.get('n:upper.1:0')
  assert.deepEqual(event.pitches, ["c''", "g'"])
  assert.ok(event.heads[0].top < event.heads[1].top)
  for (const [j, anchor] of event.heads.entries()) {
    assert.equal(anchor.a, 'n:upper.1:0/h' + j)
    assert.ok(result.source.split('\n')[anchor.line - 1].startsWith(event.pitches[j], anchor.col))
  }
  const digits = index.marks.flat().filter(m => m.event === event && m.role === 'fingering')
  assert.deepEqual(digits.map(m => [m.headIndex, m.value]).sort(), [[0, '1'], [1, '5']])
  assert.deepEqual(ties, ['n:upper.1:0/t0'])
  assert.deepEqual(notes.filter(n => n[0] === 72), [[72, 0, 2.5]])
})

test('partial ties follow one voice across changing flat indices, with independently selected notes on another staff', async () => {
  const piece = (p, bass) => piano([
    voices("g'2 f'2", 'r2 <' + p + "!-1~ e'?-3>2"),
    voices("a'1", "<f'-2 " + p + '^ 1>4 r2.'),
  ], ['c1', 'r4 ' + bass + '2.'])
  const source = piece("c'", 'd')
  const a = note("c'", 3), b = note("c'", 1, 1, '2'), other = note('d', 1, 0, '2', 'lower')
  const result = await editScore(source, shift(-1, b, other, a))
  assert.equal(result.source, piece('b', 'df'))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '2', index: 1, head: 1 })
  const printed = await rendered(result.source)
  assert.equal(printed.index.byID.get('n:upper.2:1').voice, 2)
  assert.deepEqual(printed.ties, ['n:upper.1:3/t0'])
  assert.deepEqual(printed.notes.filter(n => n[0] === 59), [[59, 1.25, 3.125]])
  for (const half of [a, b]) await assert.rejects(editScore(source, shift(-1, other, half)), /entire tie/)
  const local = await editScore(source, shift(-1, note("e'", 3, 1)))
  assert.equal(local.source, source.replace("e'?-3", "ef'?-3"))
})

test('whole-chord ties and tuplets need both ends of each selected pitch, leaving grace notes and later attacks alone', async () => {
  const piece = p => piano(["\\grace { c'16 } <" + p + " e'>4~ \\tuplet 3/2 { <e' " + p + '~>8 ' + p + "8~ " + p + "8 } c'2"])
  const all = [note("c'"), note("c'", 1, 1), note("c'", 2), note("c'", 3)]
  const source = piece("c'")
  const result = await editScore(source, shift(1, ...all))
  assert.equal(result.source, piece("cs'"))
  const before = await rendered(source), after = await rendered(result.source)
  assert.deepEqual(before.ties, after.ties)
  assert.equal(after.ties.length, 4)
  assert.deepEqual(after.notes.map(n => n[0]), [60, 61, 64, 60])
  for (const omitted of all)
    await assert.rejects(editScore(source, shift(1, ...all.filter(t => t !== omitted))), /entire tie/)
})

test('enharmonic corrections preserve MIDI, courtesy accidentals and the octave at B sharp', async () => {
  const source = piano(["<cs'!~ e'>4 <e' cs'?>4 ds'4 bs'4"])
  const flat = await editScore(source, spell('flats', note("cs'"), note("cs'", 1, 1), note("ds'", 2), note("bs'", 3)))
  assert.equal(flat.source, piano(["<df'!~ e'>4 <e' df'?>4 ef'4 c''4"]))
  const sharp = await editScore(flat.source, spell('sharps', note("df'"), note("df'", 1, 1), note("ef'", 2)))
  assert.equal(sharp.source, source.replace("bs'4", "c''4"))
  assert.deepEqual((await rendered(flat.source)).midi, (await rendered(source)).midi)
  assert.deepEqual((await rendered(sharp.source)).midi, (await rendered(source)).midi)
  await assert.rejects(editScore(source, spell('flats', note("cs'"))), /entire tie/)
})

test('do not bypass an incoming tie hidden inside an unsupported previous bar or an ambiguous chord', async () => {
  const preceding = "\\grace { " + "d'16 ".repeat(17) + "} c'1~"
  const hidden = piano([voices("g'2", "c'1~"), voices("a'1", "c'1")])
  for (const [source, target] of [
    [piano([preceding, "c'1"]), note("c'", 0, 0, '2')],
    [hidden, note("c'", 1, 0, '2')],
    [piano(["<c'-6~ e'>2 c'2"]), note("c'", 1)],
    [piano(["c'2~ <c' c'>2"]), note("c'")],
    [piano(["c'4~ s4 c'2"]), note("c'")],
  ]) await assert.rejects(editScore(source, shift(1, target)), { code: 'unsupported_edit' })
})

test('stale pitches, duplicate addresses, invalid intervals and notes outside the playable range abort the batch', async () => {
  const source = piano(["c'4 d'4 r2"])
  for (const target of [null, {}, note("c'"), note("cs'", 1), note("d'", 1, 1), note("d'", 1, -1),
    note("d'", 1, '0'), note("d'", 2), note("d'", -1), note("d'", 0.5), note("d'", 1, 0, 1),
    note("d'", 1, 0, '2'), note("d'", 1, 0, '1', 'unknown'), note("d'\\p", 1)])
    await assert.rejects(editScore(source, shift(1, note("c'"), target)), { code: 'invalid_edit' })
  for (const change of [shift(1), shift('1', note("c'")), shift(2, note("c'")), shift(0, note("c'")),
    spell('sharp', note("c'")), { ...shift(1, note("c'")), spelling: 'flats' }])
    await assert.rejects(editScore(source, change), { code: 'invalid_edit' })
  for (const [pitch, n] of [["g''''''", 1], ['c,,,', -1], ['c,,,', -12]])
    await assert.rejects(editScore(piano([pitch + '1']), shift(n, note(pitch))), /out of range/)
})

test('whole-attack transposition follows grace groups once per chord across staves and preserves native timings', async () => {
  const music = ["\\acciaccatura{b16\tcs' 32.} <c'!-1 e'?-3>2\\p~ <e' c'>2", "\\grace { b8 } c'1"]
  const source = piano(music, ["\\appoggiatura { df8. f16 } e2 r2", 'R1'])
  const targets = [note("e'", 0, 1), note("c'"), note("e'", 1), note("c'", 1, 1), note('e', 0, 0, '1', 'lower')]
  const request = { ...shift(1, ...targets), includeGrace: true }
  const result = await previewEdit(source, request)
  assert.equal(result.source, piano(["\\acciaccatura{c'16\td' 32.} <cs'!-1 f'?-3>2\\p~ <f' cs'>2", music[1]],
    ["\\appoggiatura { d8. fs16 } f2 r2", 'R1']))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 0, head: 1 })
  const before = await rendered(source), after = await rendered(result.source)
  assert.deepEqual(before.ties, after.ties)
  assert.deepEqual(after.notes, before.notes.map(([key, start, end]) => [key + (start < 2.5 ? 1 : 0), start, end]))
  const chord = after.index.byID.get('n:upper.1:0')
  assert.deepEqual(chord.grace.notes.map(n => n.pitch), ["c'", "d'"])
  assert.deepEqual(chord.graceHeads.map(a => a.a), ['n:upper.1:0/h0', 'n:upper.1:1/h0'])
})

test('grace notes use flat spellings downward and retain the original accidentals over octaves', async () => {
  const music = "\\slashedGrace { df'8 fss'16 b'32 } cs''1"
  const source = piano([music])
  const transpose = async n => (await editScore(source, { ...shift(n, note("cs''")), includeGrace: true })).source
  assert.equal(await transpose(-1), piano(["\\slashedGrace { c'8 gf'16 bf'32 } c''1"]))
  assert.equal(await transpose(-12), piano(["\\slashedGrace { df8 fss16 b32 } cs'1"]))
  const raised = await transpose(12)
  assert.equal(raised, piano(["\\slashedGrace { df''8 fss''16 b''32 } cs'''1"]))
  await rendered(raised)
  const ordinary = await editScore(source, shift(1, note("cs''")))
  assert.equal(ordinary.source, piano([music.replace("cs''1", "d''1")]))
  assert.deepEqual(await editScore(source, { ...shift(1, note("cs''")), includeGrace: false }), ordinary)
})

test('including graces rejects partial chords, respelling, collisions and an out-of-range grace before publishing', async () => {
  const source = piano(["\\grace { d'8 } <c' e'>2 <a c'>2"])
  const request = (n, ...targets) => ({ ...shift(n, ...targets), includeGrace: true })
  for (const head of [note("c'"), note("e'", 0, 1), note('a', 1)])
    await assert.rejects(editScore(source, request(1, head)), /all heads/)
  for (const change of [{ ...spell('flats', note("c'")), includeGrace: true },
    { ...shift(1, note("c'")), includeGrace: 'yes' }])
    await assert.rejects(editScore(source, change), /semitone or octave/)
  await assert.rejects(editScore(piano(["\\grace { c'8 } <cs' df'>1"]),
    request(1, note("cs'"), note("df'", 0, 1))), /already in the chord/)
  for (const [pitch, n] of [["g''''''", 1], ["f''''''", 12], ['c,,,', -1], ['c,,,', -12]]) {
    const piece = piano(["a'2 \\grace { " + pitch + "16 } d'2"])
    await assert.rejects(previewEdit(piece, request(n, note("a'"), note("d'", 1))), /out of range/)
  }
})
