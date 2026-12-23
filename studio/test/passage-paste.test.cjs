'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')

function piano(upper, lower = []) {
  const defs = upper.map((music, i) => 'upper.' + (i + 1) + ' = { ' + music + ' } % 🎵 upper.1\n' +
    'lower.' + (i + 1) + ' = { ' + (lower[i] || 'R1') + ' }').join('\n')
  let score = emptyScore('piano', 'Étude 🎼').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score.replaceAll('\n', '\r\n')
}

const voices = (...rows) => '<< ' + rows.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
const upper = (index = 0, bar = '1') => ({ stream: 'upper', bar, index })
const lower = (index = 0, bar = '1') => ({ stream: 'lower', bar, index })
const apply = (source, extra = {}) => editScore(source, {
  action: 'range', operation: 'place', ...upper(), end: upper(), to: lower(), ...extra,
})
async function rendered(result) {
  const { source, focus } = result
  assert.deepEqual((await check(source)).errors, [])
  const pages = (await engrave(source)).pages
  const event = (await listEvents(source)).find(e => e.stream === focus.stream && e.bar === focus.bar && e.index === focus.index)
  assert.ok(event)
  assert.ok(pages.some(p => p.anchors.some(a => a.line === event.line && a.col === event.col)))
  return event
}

test('place at an interior beat retains slurs, dynamics, text, head fingerings, breath and the source bytes', async () => {
  const music = '<c\'!-1 e\'?-3>8\\p(\\< d\'8^"Zart 100% )" e\'4)\\f \\breathe'
  const source = piano([music + ' r2'])
  const result = await apply(source, { end: upper(2), to: { ...lower(), offset: 192 } })
  assert.equal(result.source, piano([music + ' r2'], ['r4 r8 ' + music + ' r8']))
  assert.deepEqual(result.focus, { ...lower(2), head: 0 })
  assert.deepEqual(result.selectionEnd, { ...lower(4), head: 0 })
  assert.deepEqual(result.summary, { destinationEnd: '1' })
  assert.equal(result.clipboard, undefined)
  assert.deepEqual((await rendered(result)).pitches, ["c'", "e'"])
  assert.notDeepEqual((await playback(result.source)).midi, (await playback(source)).midi)
})

test('move stitches a split chord with one attack and leaves exactly the original silence behind', async () => {
  const source = piano(['<c\'!-1 e\'?-3>2\\p^"dolce" d\'4 r4', 'b2 r2'])
  const result = await apply(source, { operation: 'move', end: upper(1), to: { ...lower(), offset: 384 } })
  assert.equal(result.source, piano(['r2 r4 r4', 'b2 r2'],
    ['r2 r4 <c\'!-1 e\'?-3>4\\p^"dolce"~', "<c' e'>4 d'4 r2"]))
  assert.equal(result.summary.destinationEnd, '2')
  assert.deepEqual(result.selectionEnd, { ...lower(1, '2'), head: 0 })
  assert.equal(result.clipboard, undefined)
  const note = await rendered(result)
  assert.equal(note.tied, true)
  assert.equal(note.dynamic, 'p')
  assert.equal((await playback(result.source)).bar_map.bars.length, 2)
})

test('move an entire tuplet ahead of the destination, adjusting focus and retaining adjacent comments', async () => {
  const triplet = "\\tuplet 3/2 { c'8[ d'8 e'8] }"
  const source = piano([triplet + "\n f'4-. r2"])
  const result = await apply(source, { operation: 'move', end: upper(3), to: upper(4) })
  assert.equal(result.source, piano(['r4\n r4 ' + triplet + " f'4-."]))
  assert.deepEqual(result.focus, { ...upper(2), head: 0 })
  assert.deepEqual(result.selectionEnd, { ...upper(5), head: 0 })
  assert.equal((await rendered(result)).tuplet.index, 0)
  await assert.rejects(apply(source, { end: upper(1) }), /entire manual beam|entire tuplet/)
  await assert.rejects(apply(piano([triplet + ' r2.', 'R1']), { end: upper(2), to: { ...lower(), offset: 448 } }), /barline/)
})

test('paste before the original, then paste again using its updated address in the selected voice', async () => {
  const source = piano([voices("g'2 f'2", 'r2 c4 d4'), voices("a'1", 'r1')])
  const result = await apply(source, { index: 3, end: upper(4), to: upper(2) })
  assert.equal(result.source, piano([voices("g'2 f'2", 'c4 d4 c4 d4'), voices("a'1", 'r1')]))
  assert.deepEqual(result.clipboard, { ...upper(4), end: upper(5) })
  assert.deepEqual(result.focus, { ...upper(2), head: 0 })
  const second = await apply(result.source, { ...result.clipboard, to: upper(1, '2') })
  assert.equal(second.source, result.source.replace('r1 }', 'c4 d4 r2 }'))
  assert.equal((await rendered(second)).voice, 2)
  assert.deepEqual(second.selectionEnd, { ...upper(2, '2'), head: 0 })
  await assert.rejects(apply(source, { index: 3, end: upper(4), to: upper() }), /same voice/)
})

test('cross-staff move projects the two voices independently and returns the engraved destination index', async () => {
  const source = piano([voices("g'1", 'c4 d4 r2')], [voices('c2 d2', 'r1')])
  const result = await apply(source, { operation: 'move', index: 1, end: upper(2), to: { ...lower(2), offset: 128 } })
  assert.equal(result.source, piano([voices("g'1", 'r4 r4 r2')], [voices('c2 d2', 'r4 c4 d4 r4')]))
  assert.deepEqual(result.focus, { ...lower(3), head: 0 })
  assert.deepEqual(result.selectionEnd, { ...lower(4), head: 0 })
  assert.equal((await rendered(result)).voice, 2)
})

test('a pasted dynamic cannot override the MIDI velocity of the other voice, even inside a rest', async () => {
  const { parseMidi } = await import('../renderer/player-midi.js')
  const velocities = async score => parseMidi((await playback(score)).midi).notes
    .filter(n => n.key < 70).map(n => n.velocity)
  const lowerVoice = "g4\\ff a4 b4 c'4"
  const source = piano(["c''4\\pp d''4 e''4 f''4"], [voices(lowerVoice, 'r1')])
  const original = await velocities(source)
  assert.deepEqual(original, [110, 110, 110, 110])
  // Verify the native playback conflict without the editor.
  const conflict = source.replace('{ r1 }', "{ r4 c''4\\pp r2 }")
  assert.deepEqual(await velocities(conflict), [110, 36, 36, 36])
  for (const offset of [0, 128, 384]) {
    const to = { ...lower(4), offset }
    await assert.rejects(apply(source, { to }), /Dynamics would affect another voice/)
    const result = await apply(source, { to, index: 1, end: upper(1) })
    assert.deepEqual(await velocities(result.source), original)
    assert.equal((await rendered(result)).voice, 2)
  }
})

test('protect staff dynamics and hairpins both when moving out of a voice and when overwriting one', async () => {
  for (const music of ["c''4\\pp d''4 e''4 f''4", "c''4\\< d''4\\! e''4 f''4"]) {
    const other = "g4\\ff a4 b4 c'4"
    const copy = piano([music], [voices(other, 'r1')])
    await assert.rejects(apply(copy, { end: upper(1), to: lower(4) }), /Dynamics would affect another voice/)
    const move = piano([voices(other, music)])
    const request = { index: 4, end: upper(5) }
    await assert.rejects(apply(move, { ...request, operation: 'move' }), /Dynamics would affect another voice/)
    await rendered(await apply(move, request))
    const replace = piano(["a'4 b'4 r2"], [voices(other, music)])
    for (const operation of ['place', 'move']) {
      await assert.rejects(apply(replace, { operation, end: upper(1), to: lower(4), replace: true }),
        /Dynamics would affect another voice/)
    }
  }
})

test('a pasted dynamic can carry into later parallel music until an untouched absolute level takes over', async () => {
  const music = ["c''4\\pp r2.", 'R1']
  const parallel = voices("g4 a4 b4 c'4", 'e4 f4 g4 a4')
  const source = piano(music, ['r4\\ff r2.', parallel])
  await assert.rejects(apply(source, { to: lower(1) }), /Dynamics would affect another voice/)
  const reset = piano(music, ['r4\\ff r4 r2\\mf', parallel])
  const result = await apply(reset, { to: lower(1) })
  assert.equal(result.source, piano(music, ["r4\\ff c''4\\pp r2\\mf", parallel]))
  await rendered(result)
})

test('half time values scale the principal note, dots and tuplet members, keeping ornaments and source time intact', async () => {
  const music = "\\acciaccatura { g'16 } a'4.\\p b'8 \\tuplet 3/2 { c''8[ b'8 a'8] } r4"
  const result = await apply(piano([music]), { end: upper(4), scale: 'half', operation: 'move', to: { ...lower(), offset: 64 } })
  assert.equal(result.source, piano(['r4. r8 r4 r4'],
    ["r8 \\acciaccatura { g'16 } a'8.\\p b'16 \\tuplet 3/2 { c''16[ b'16 a'16] } r2"]))
  assert.deepEqual(result.focus, { ...lower(1), head: 0 })
  assert.deepEqual(result.selectionEnd, { ...lower(5), head: 0 })
  const event = await rendered(result)
  assert.equal(event.duration, '8.')
  assert.deepEqual(event.grace.notes, [{ pitch: "g'", duration: '16' }])
})

test('double values preserve an internal tie and split a new sustain at the target barline', async () => {
  const music = ["f'4~ f'4 a'4 g'4", 'R1']
  const result = await apply(piano(music), { end: upper(2), scale: 'double', to: { ...lower(), offset: 128 } })
  assert.equal(result.source, piano(music, ["r4 f'2~ f'4~", "f'4 a'2 r4"]))
  assert.deepEqual(result.selectionEnd, { ...lower(1, '2'), head: 0 })
  assert.equal((await rendered(result)).duration, '2')
  const whole = await apply(piano(["a'1\\p", 'R1']), { scale: 'double' })
  assert.equal(whole.source, piano(["a'1\\p", 'R1'], ["a'1\\p~", "a'1"]))
  assert.equal((await rendered(whole)).tied, true)
  assert.deepEqual(whole.selectionEnd, { ...lower(0, '2'), head: 0 })
})

test('reject unsafe scaling, including manual beams on quarters and a tremolo no shorter than the note', async () => {
  const tiny = 'c128 d128 e128 f128 g128 a128 b128 c128 r16 r8 r4 r2'
  await assert.rejects(apply(piano([tiny]), { scale: 'half' }), /scaled/)
  await assert.rejects(apply(piano(['c8[ d8] r2.']), { scale: 'double', end: upper(1) }), /scaled/)
  await assert.rejects(apply(piano(['c4:8 r2.']), { scale: 'half' }), /scaled/)
  await assert.rejects(apply(piano(['c4 r2.']), { scale: '1' }), /half or double/)
})

test('a passage crossing the original barline can fit one destination bar, retaining partial ties and grace notes', async () => {
  const left = "<c'~ e'>4", right = "<c' f'>4 \\acciaccatura { g'8 } a'4"
  const source = piano(['r2. ' + left, right + ' r2'])
  const result = await apply(source, { index: 1, end: upper(1, '2'), to: lower() })
  assert.equal(result.source, piano(['r2. ' + left, right + ' r2'], [left + ' ' + right + ' r4']))
  assert.equal((await rendered(result)).headMarks[0].tied, true)
})

test('an occupied target requires explicit replacement of entire events and their local markings', async () => {
  const source = piano(['c2 r2'], ['a4\\p( b4) c2'])
  await assert.rejects(apply(source), /contains music or markings/)
  const result = await apply(source, { replace: true })
  assert.equal(result.source, piano(['c2 r2'], ['c2 c2']))
  await rendered(result)
  await assert.rejects(apply(piano(['c4 r2.'], ['d2 r2']), { replace: true }), /complete events/)
  await assert.rejects(apply(piano(['c2 r2'], ['r4 % retain\n r4 c2']), { replace: true }), /comments|continuous passage/)
  await assert.rejects(apply(piano(['c2 r2'], ['r4 \\clef treble r4 c2']), { replace: true }), /comments/)
  await assert.rejects(apply(piano(['c4 r2.'], ['r4\\p r2.'])), /contains music or markings/)
})

test('pasting three eighths over quarters retains the second half of the cut note only with both flags', async () => {
  const music = ['c8 d8 e8 r8 r2']
  const source = piano(music, ['c4 d4 e4 r4'])
  const request = { end: upper(2) }
  await assert.rejects(apply(source, request), { code: 'unsupported_edit', message: 'The destination ends inside a note.' })
  await assert.rejects(apply(source, { ...request, replace: true }), /complete events/)
  await assert.rejects(apply(source, { ...request, replace: true, retainEnd: false }), /complete events/)
  await assert.rejects(apply(source, { ...request, retainEnd: true }), /valid paste destination/)
  await assert.rejects(apply(source, { ...request, replace: true, retainEnd: 'yes' }), /valid paste destination/)
  const result = await apply(source, { ...request, replace: true, retainEnd: true })
  assert.equal(result.source, piano(music, ['c8 d8 e8 d8 e4 r4']))
  assert.deepEqual(result.focus, { ...lower(), head: 0 })
  assert.deepEqual(result.selectionEnd, { ...lower(2), head: 0 })
  const events = (await listEvents(result.source)).filter(e => e.stream === 'lower')
  assert.deepEqual(events.map(e => e.onset), [0, 64, 128, 192, 256, 384])
  await rendered(result)
})

test('retaining a chord preserves spelling, remaining length and other voices when a move starts inside a rest', async () => {
  const other = 'g4 a4 b4 c4'
  const source = piano(["d'4 e'4 r2"], [voices(other, 'r4 <fs  a>2 b4')])
  const result = await apply(source, { operation: 'move', to: { ...lower(4), offset: 64 },
    replace: true, retainEnd: true })
  assert.equal(result.source, piano(["r4 e'4 r2"], [voices(other, "r8 d'4 <fs  a>4. b4")]))
  assert.deepEqual(result.selectionEnd, { ...lower(5), head: 0 })
  await rendered(result)
})

test('a retained attack can use tied values and adjusts the clipboard when it precedes the source', async () => {
  const source = piano(['d2 c8. r16 r4'])
  const result = await apply(source, { index: 1, end: upper(1), to: upper(), replace: true, retainEnd: true })
  assert.equal(result.source, piano(['c8. d16~ d4 c8. r16 r4']))
  assert.deepEqual(result.clipboard, { ...upper(3), end: upper(3) })
  assert.deepEqual(result.selectionEnd, { ...upper(), head: 0 })
  await rendered(result)
  const { parseMidi } = await import('../renderer/player-midi.js')
  assert.deepEqual(parseMidi((await playback(result.source)).midi).notes.map(n => n.key), [48, 50, 48])
})

test('a cut never detaches a partial tie, slur, glissando, fingering or other protected marking', async () => {
  for (const target of [
    '<c~ e>4 <c f>4 r2', '<c e>4 <c~ f>4 <c g>2', 'c4~ c4 r2', 'c4( d4) r2', 'c4\\( d4\\) r2',
    'c4\\glissando d4 r2', 'c4 d4\\p r2', 'c4 d4-. r2', 'c4 d4:16 r2', 'c4 <d-1 f-3>4 r2',
    'c4 d!4 r2', 'c4 d?4 r2', 'c4 \\grace { c16 } d4 r2', 'c4 d4 \\breathe r2', 'c4 r4\\p r2',
    'c4 \\tuplet 3/2 { d4 e4 f4 } r4',
  ]) {
    const source = piano(['a4. r8 r2'], [target])
    await assert.rejects(apply(source), /complete events/, target)
    await assert.rejects(apply(source, { replace: true, retainEnd: true }), /complete events/, target)
  }
})

test('protect incoming and outgoing spans, beams, shortened attacks, overlapping ranges and score limits', async () => {
  for (const music of ['c4~ c4 r2', 'c4\\glissando d4 r2', 'c4( d4 e4) r4', 'c4\\< d4 e4\\! r4',
    'c4\\sustainOn d4 e4\\sustainOff r4', 'c8[ d8 e8 f8] r2']) {
    await assert.rejects(apply(piano([music]), { index: 1, end: upper(1) }), /entire/)
  }
  await assert.rejects(apply(piano(['c4( d4) r2'])), /entire/)
  await assert.rejects(apply(piano(['c4 r2.'], ['c4( d4 e4) r4']), { replace: true, to: lower(1) }), /entire/)
  await assert.rejects(apply(piano(['c2-. r2', 'R1']), { to: { ...lower(), offset: 384 } }), /barline/)
  await assert.rejects(apply(piano(['c4 d4 r2']), { to: upper(1), end: upper(1), replace: true }), /overlap/)
  await assert.rejects(apply(piano(['c2 r2']), { to: { ...lower(), offset: 384 } }), /Add bars/)
  for (const offset of [-1, 0.5, '128', null, 512]) {
    await assert.rejects(apply(piano(['c2 r2']), { to: { ...lower(), offset } }), /destination/)
  }
  await assert.rejects(apply(piano(['c2 r2']), { replace: 'yes' }), /destination/)
})

test('moving an adjacent compact chord leaves a token boundary between the dynamic and the new rest', async () => {
  const result = await apply(piano(["r4<c' e'>4\\p r2"]), { operation: 'move', index: 1, end: upper(1), to: upper() })
  assert.equal(result.source, piano(["<c' e'>4\\p r4 r2"]))
  assert.equal((await rendered(result)).dynamic, 'p')
})

test('paste across a voice change only between complete musical phrases', async () => {
  const destination = ['R1', voices('r1', 'c1')]
  const options = { to: { ...lower(), offset: 384 } }
  await assert.rejects(apply(piano(['c2 r2', 'R1'], destination), options), /barline/)
  await assert.rejects(apply(piano(['c4( d4) r2', 'R1'], destination), { ...options, end: upper(1) }), /entire/)
  const result = await apply(piano(['c4 d4 r2', 'R1'], destination), { ...options, end: upper(1) })
  assert.equal(result.source, piano(['c4 d4 r2', 'R1'], ['r2 r4 c4', voices('d4 r4 r2', 'c1')]))
  await rendered(result)
})

test('preserve lyric alignment on a sung staff', async () => {
  const source = emptyScore('empty', 'Song').replace('{ R1 }', "{ c'4 r4 d'2 }")
  const point = { stream: 'melody', bar: '1', index: 0 }
  const sung = await editScore(source, { ...point, action: 'lyrics', verse: 1, text: 'Gu-ten' })
  for (const operation of ['place', 'move']) {
    await assert.rejects(apply(sung.source, { ...point, operation, end: point, to: { ...point, index: 1 } }), /lyrics/)
  }
})
