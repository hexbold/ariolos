'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')

const address = { stream: 'melody', bar: '1', index: 0, head: 0 }
const score = music => emptyScore('empty', 'Etüde')
  .replace('melody.1 =', "% 🎼 <g'^5 e'? cs'!_3~>4-1-.\\p\nmelody.1 =")
  .replace('R1', music).replaceAll('\n', '\r\n')

async function apply(source, change, head = change.head ?? 0) {
  const result = await editScore(source, { ...address, ...change })
  assert.deepEqual(result.focus, { ...address, index: change.index ?? 0, head })
  return result.source
}

// engrave validates the complete score. Match glyphs by native IDs, not
// drawing order: the first written tone may be the highest on the staff.
async function glyphs(source, index, slots) {
  const anchors = (await engrave(source)).pages[0].anchors
  for (const [slot, token] of Object.entries(slots)) {
    const id = 'n:melody.1:' + index + '/' + slot
    const anchor = anchors.find(a => a.a === id)
    assert.ok(anchor, id)
    assert.ok(source.split('\n')[anchor.line - 1].startsWith(token, anchor.col), id + ' → ' + token)
  }
}

test('printed digits resolve to the right head despite gaps, ties and chord-level marks', async () => {
  const music = "<g'^5 e'? cs'!_3~>4-1-.^\"_3~\"\\p <b cs'>4 r2"
  const source = score(music)
  const [chord] = await listEvents(source)
  assert.equal(chord.chord, true)
  assert.equal(chord.tied, false)
  assert.equal(chord.fingering, '1')
  assert.deepEqual(chord.headMarks, [
    { fingering: '5', tied: false, suffix: '' },
    { fingering: '', tied: false, suffix: '?' },
    { fingering: '3', tied: true, suffix: '!' },
  ])
  assert.deepEqual(chord.postMarks, [
    { kind: 'fingering', value: '5', head: 0 }, { kind: 'fingering', value: '3', head: 2 },
    { kind: 'fingering', value: '1' }, { kind: 'articulation', value: '-.' }, { kind: 'text', value: '_3~', direction: 'up' },
    { kind: 'dynamic', value: 'p' },
  ])
  await glyphs(source, 0, { h2: "cs'!", t2: '~', m0: '^5', m1: '_3', m2: '-1', m3: '-.', m4: '^"', m5: '\\p' })
  const digit = await apply(source, { action: 'fingering', markIndex: 1, value: '0' }, 2)
  assert.equal(digit, score(music.replace('_3~>', '_0~>')))
  const removed = await apply(digit, { action: 'fingering', markIndex: 0, head: 2, value: '' }, 0)
  assert.equal(removed, digit.replace("= { <g'^5", "= { <g'"))
  const whole = await apply(removed, { action: 'fingering', markIndex: 1, value: '4' })
  assert.equal(whole, removed.replace('_0~>4-1', '_0~>4-4'))
  const final = await apply(whole, { action: 'dynamic', markIndex: 4, value: 'mf' })
  assert.equal(final, whole.replace('"\\p', '"\\mf'))
  await glyphs(final, 0, { t2: '~', m0: '_0', m1: '-4', m2: '-.', m3: '^"', m4: '\\mf' })
})

test('second-voice triplet edits keep the global focus after a spacer and tie by pitch', async () => {
  const music = "<< { <e'' g''>1 } \\\\ { s4 \\tuplet 3/2 { <c' e'?>8\\p <e' d'>8 f'8 } g'2 } >>"
  const point = { index: 2, head: 1 }
  const digit = await apply(score(music), { ...point, action: 'headFingering', value: '2' })
  const forced = await apply(digit, { ...point, action: 'accidental', value: 'force' })
  const tied = await apply(forced, { ...point, action: 'headTie' })
  assert.equal(tied, score(music.replace("e'?>", "e'!-2~>")))
  const events = await listEvents(tied)
  assert.deepEqual(events.map(e => e.index), [0, 2, 3, 4, 5])
  const chord = events[1]
  assert.deepEqual([chord.voice, chord.voiceIndex, chord.tuplet.start, chord.tuplet.index], [2, 1, 2, 0])
  assert.deepEqual(chord.headMarks[1], { fingering: '2', tied: true, suffix: '!' })
  assert.equal(chord.fingering, '')
  await glyphs(tied, 2, { h1: "e'!", t1: '~', m0: '-2', m1: '\\p', tuplet: '\\tuplet' })
  const unbound = await apply(tied, { ...point, action: 'headTie' })
  assert.equal(unbound, forced)
  const plain = await apply(unbound, { index: 2, action: 'fingering', markIndex: 0, value: '' }, 1)
  assert.equal(plain, score(music.replace("e'?>", "e'!>")))
  assert.equal(await apply(plain, { ...point, action: 'accidental', value: 'cautionary' }), score(music))
})

test('a partial tie crosses a bar line in its own voice when branch offsets change', async () => {
  const source = score("<< { g''2 f''2 } \\\\ { a4 <c' e'!-3>2. } >>")
    .replace('melody = {', "melody.2 = { << { g''1 } \\\\ { <e' g'>1 } >> }\r\nmelody = {")
    .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
  const change = { index: 3, head: 1, action: 'headTie' }
  const tied = await apply(source, change)
  assert.equal(tied, source.replace('!-3>', '!-3~>'))
  await glyphs(tied, 3, { h1: "e'!", t1: '~', m0: '-3' })
  assert.equal(await apply(tied, change), source)
  const otherVoice = source.replace("g''1", "e'1").replace("<e' g'>1", "g1")
  await assert.rejects(apply(otherVoice, change), { code: 'unsupported_edit' })
})

test('one tone continues into a free rest only with an explicit length, keeping the other chord tones short', async () => {
  const start = score("<c'-1 e'!_3 g'-5>4\\p r4 r2")
  const change = { ...address, head: 1, action: 'headTie', duration: '8' }
  const tied = await editScore(start, change)
  assert.equal(tied.source, start.replace('_3 g', '_3~ g').replace(' r4 r2', " e'8 r8 r2"))
  assert.deepEqual(tied.focus, { ...address, index: 1 })
  await glyphs(tied.source, 0, { t1: '~', m0: '-1', m1: '_3', m2: '-5' })
  const changed = await editScore(tied.source, { ...tied.focus, action: 'transpose', semitones: 1 })
  assert.equal(changed.source, tied.source.replace("e'!", "f'!").replace("e'8", "f'8"))
  const { midi, bar_map } = await playback(changed.source)
  const { parseMidi } = await import('../renderer/player-midi.js')
  const notes = parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
  assert.deepEqual(notes, [[60, 0, .625], [65, 0, .9375], [67, 0, .625]])
  for (const gap of ['r4\\p', 's4', "d'4", 'r8 d8', 'r4\\breathe']) {
    await assert.rejects(editScore(start.replace(' r4', ' ' + gap), { ...change, duration: '4' }),
      { code: 'unsupported_edit' }, gap)
  }
  await assert.rejects(editScore(start, { ...change, duration: '3' }), { code: 'invalid_edit' })
})

test('continuing the lower voice across a barline uses its target index and leaves the upper voice alone', async () => {
  const source = score("<< { g''2 f''2 } \\\\ { a2. <c' e'!-3>4 } >>")
    .replace('melody = {', "melody.2 = { << { g''1 } \\\\ { r2 r2 } >> }\r\nmelody = {")
    .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
  const result = await editScore(source, { ...address, action: 'headTie', duration: '4', index: 3, head: 1 })
  assert.equal(result.source, source.replace('!-3>', '!-3~>').replace('r2 r2', "e'4 r4 r2"))
  assert.deepEqual(result.focus, { ...address, bar: '2', index: 1 })
  await glyphs(result.source, 3, { t1: '~', h1: "e'!" })
})

test('accidental spelling respects the key and keeps printed signs independent of the pitch', async () => {
  const source = score("<d'!_3  a'^5>1").replace('\\key c \\major', '\\key d \\minor')
  const spell = (s, value) => apply(s, { action: 'accidental', value })
  const alternate = await spell(source, 'enharmonic')
  assert.equal(alternate, source.replace("d'!_3", "eff'!_3"))
  assert.deepEqual((await playback(alternate)).midi, (await playback(source)).midi)
  const natural = await spell(alternate, 'natural')
  const cautionary = await spell(natural, 'cautionary')
  assert.equal(cautionary, source.replace("d'!_3", "e'?_3"))
  await glyphs(cautionary, 0, { h0: "e'?", h1: "a'", m0: '_3', m1: '^5' })
  const auto = await spell(cautionary, 'auto')
  assert.equal(auto, source.replace("d'!_3", "e'_3"))
  const [chord] = await listEvents(auto)
  assert.deepEqual(chord.pitches, ["e'", "a'"])
  assert.deepEqual(chord.headMarks.map(m => m.suffix), ['', ''])
})

test('deleting a neighbour keeps a marked single head and all of its local signs', async () => {
  const source = score("<g'  e'?^2~>4\\p <b e'>4 r2")
  const result = await apply(source, { action: 'delete' })
  assert.equal(result, source.replace("<g'  e'", "<e'"))
  const [survivor] = await listEvents(result)
  assert.deepEqual(survivor.headMarks, [{ fingering: '2', tied: true, suffix: '?' }])
  await glyphs(result, 0, { h0: "e'?", t0: '~', m0: '^2', m1: '\\p' })
})

test('compact notation preserves distinct events and distinct chord tones after edits', async () => {
  const source = score("<c' e'>4<c' f'>4r2")
  const tied = await apply(source, { action: 'headTie' })
  assert.equal(tied, score("<c'~ e'>4<c' f'>4r2"))
  await glyphs(tied, 0, { t0: '~' })
  assert.equal(await apply(tied, { action: 'headTie' }), source)
  for (const [music, change, pitches] of [
    ['<c-1e>1', { action: 'headFingering', value: '' }, ['c', 'e']],
    ['<c!e>1', { action: 'accidental', value: 'auto' }, ['c', 'e']],
    ['<b,e>1', { action: 'accidental', value: 'enharmonic' }, ['cf', 'e']],
    ['<b,e>1', { action: 'pitch', pitch: 'c' }, ['c', 'e']],
    ['<b,e>1', { action: 'range', operation: 'transpose', semitones: 1, end: { bar: '1', index: 0 } }, ['c', 'f']],
  ]) {
    const result = await apply(score(music), change)
    assert.equal(result, score('<' + pitches.join(' ') + '>1'))
    assert.deepEqual((await listEvents(result))[0].pitches, pitches)
    await glyphs(result, 0, { h0: pitches[0], h1: pitches[1] })
  }
})

test('invalid targets, ambiguous signs and incomplete partial ties are refused', async () => {
  const reject = (music, change, code = 'unsupported_edit') =>
    assert.rejects(editScore(score(music), { ...address, ...change }), { code })
  const chord = "<c'-1 e'>4\\p r4 c'2"
  await reject(chord, { action: 'headTie' })
  await reject(chord, { action: 'headFingering', value: '6' }, 'invalid_edit')
  await reject(chord, { action: 'fingering', markIndex: 1, value: '' }, 'invalid_edit')
  await reject(chord, { action: 'fingering', markIndex: 0, to: { ...address, index: 1 } })
  await reject(chord, { index: 1, action: 'accidental', value: 's' }, 'invalid_edit')
  await reject(chord, { index: 2, action: 'headFingering', value: '3' }, 'invalid_edit')
  await reject("<c' cs'>1", { action: 'accidental', value: 's' }, 'invalid_edit')
  await reject("<< { <c' e'>1 } \\\\ { c'1 } >>", { action: 'headTie' })
  assert.equal(await apply(score("<c' e'>4~ <c' e'>4 r2"), { action: 'headTie' }),
    score("<c' e'~>4 <c' e'>4 r2"))
  const partial = "<c'~ e'>4 <c' e'>4 r2"
  await reject(partial, { action: 'tie' })
  for (const index of [0, 1])
    await reject(partial, { action: 'range', operation: 'clear', index, end: { bar: '1', index } })
  const repeated = "<c'-2-1 e'>4 g'4 r2"
  assert.deepEqual((await listEvents(score(repeated))).map(e => e.index), [1, 2])
  await reject(repeated, { action: 'headFingering', value: '3' })
})
