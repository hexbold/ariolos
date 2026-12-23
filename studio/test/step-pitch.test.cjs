'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { inspect, engrave, playback } = require('../engine.cjs')
const { listEvents, editScore } = require('../edit.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')
const { rhythmPitch, repitchPoint } = require('../renderer/step-pitch.js')

const score = (...bars) => emptyScore('empty', 'Rhythmus 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))

async function engraved(source) {
  const [summary, { pages }, events] = await Promise.all([inspect(source), engrave(source), listEvents(source)])
  return makeIndex({ pages, summary }, events).ordered
}

function expectPoint(point, event, head = 0) {
  assert.ok(point)
  assert.equal(point.event, event)
  assert.equal(point.head, head)
}

test('rhythm input lands exactly on the engraved middle line in each supported pitched clef', async () => {
  const names = {
    treble: "b'", bass: 'd', alto: "c'", tenor: 'a', soprano: "g'", mezzosoprano: "e'",
    baritone: 'f', varbaritone: 'f', subbass: 'b,', french: "d''",
    treble_8: 'b', 'treble^8': "b''", bass_8: 'd,', 'bass^8': "d'",
  }
  for (const [clef, expected] of Object.entries(names)) {
    const literal = clef.includes('8') ? '"' + clef + '"' : clef
    const source = score('R1').replace('\\clef treble', '\\clef ' + literal)
    const [rest] = await listEvents(source)
    const pitch = rhythmPitch(rest)
    assert.equal(pitch, expected, clef)
    assert.equal(rhythmPitch({ ...rest, clef: literal }), expected)
    const { source: written } = await editScore(source, { action: 'input', stream: rest.stream,
      bar: rest.bar, index: rest.index, pitch, duration: '1' })
    const [event] = await engraved(written)
    assert.equal(event.pitches[0], expected)
    const a = event.heads[0]
    const position = (a.top + a.height / 2 - event.staff.y) / event.staff.space
    assert.ok(Math.abs(position - 2) < 0.02, clef)
  }
})

test('rhythm spelling follows major, minor and local clef or key changes without guessing an unknown staff', async () => {
  const source = score("r2 \\clef bass r2", 'R1', 'R1', 'R1')
    .replace('\\key c \\major', '\\key g \\minor')
    .replace('\\melody.2 |', '\\key e \\major \\melody.2 |')
    .replace('\\melody.3 |', '\\key bf \\minor \\melody.3 |')
    .replace('\\melody.4 |', '\\clef "treble^8" \\key f \\major \\melody.4 |')
  const notes = await engraved(source)
  assert.deepEqual(notes.map(rhythmPitch), ["bf'", 'd', 'ds', 'df', "bf''"])
  for (const clef of [undefined, null, '', 'percussion', 'unknown', 'treble_15', 'constructor'])
    assert.equal(rhythmPitch({ clef }), null)
  assert.equal(rhythmPitch(null), null)
})

test('beginning on a reordered continuation corrects one tied pitch without changing the other heads', async () => {
  const music = p => score('<' + p + "-1 e'-3 g'-5>2~ <g' " + p + " e'>2~",
    "<g' e' " + p + " b'>4 r4 <a' fs'>2")
  const source = music("c'")
  const notes = await engraved(source)
  const point = repitchPoint(notes[1], 1)
  expectPoint(point, notes[1], 1)
  const { event, head } = point
  const edit = pitch => editScore(source, { action: 'pitch', stream: event.stream, bar: event.bar, index: event.index, head, pitch })
  const changed = await edit("d'")
  assert.equal(changed.source, music("d'"))
  assert.deepEqual(changed.focus, { stream: 'melody', bar: '1', index: 1, head: 1 })
  await assert.rejects(edit("g'"), /already in the chord/)
  const updated = await engraved(changed.source)
  assert.deepEqual(updated.map(n => n.pitches.length), [3, 3, 4, 0, 2])
  // All three reordered heads are tied, but the B in the next bar is not.
  expectPoint(repitchPoint(updated[0], 0, true), updated[2], 3)
  expectPoint(repitchPoint(updated[1], 1, true), updated[2], 3)
  expectPoint(repitchPoint(updated[2], 3, true), updated[4], 0)
  assert.equal(repitchPoint(updated[4], 0, true), null)
  const { midi, bar_map } = await playback(changed.source)
  assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => n.key).sort((a, b) => a - b), [62, 64, 66, 67, 69, 71])
})

test('advance identifies the free chord head by pitch even when its old index is now occupied by a tie', async () => {
  const source = score("<c'~ e'-2 g'~>4 <g' c' f'>4 r4 d'4")
  const [before, target, rest, final] = await engraved(source)
  for (const head of [0, 1, 2]) expectPoint(repitchPoint(before, head, true), target, 2)
  expectPoint(repitchPoint(target, 0), target, 0)
  expectPoint(repitchPoint(rest), final)
  expectPoint(repitchPoint(target, 2, true), final)
  const changed = await editScore(source, { action: 'pitch', stream: target.stream, bar: target.bar,
    index: target.index, head: repitchPoint(before, 1, true).head, pitch: "a'" })
  assert.equal(changed.source, score("<c'~ e'-2 g'~>4 <g' c' a'>4 r4 d'4"))
})

test('a changing partial tie chain exposes new attacks, including notes with a different octave', async () => {
  const [one, two, three, four] = await engraved(score("c'4~ <c' e'~>4 <e'~ a'>4 e'4"))
  expectPoint(repitchPoint(one, 0, true), two, 1)
  expectPoint(repitchPoint(two, 1, true), three, 1)
  assert.equal(repitchPoint(three, 1, true), null)
  expectPoint(repitchPoint(four), four)
  const [start, chord] = await engraved(score("c'2~ <c' c''>2"))
  expectPoint(repitchPoint(start, 0, true), chord, 1)
})

test('rests and tied tuplets are skipped in print order while principal notes retain their grace groups', async () => {
  const notes = await engraved(score('R1', "r2. \\tuplet 3/2 { c'8~ c'8~ c'8 }", "\\grace { d'8 f'16 } e'2 r2"))
  expectPoint(repitchPoint(notes[0]), notes[2])
  expectPoint(repitchPoint(notes[2], 0, true), notes[5])
  assert.equal(notes[5].grace.notes.length, 2)
  assert.equal(repitchPoint(notes[5], 0, true), null)
  assert.equal(repitchPoint(notes[6]), null)
  assert.equal(repitchPoint(null), null)
})

test('parallel voices stay isolated even when the global event indices change between measures', async () => {
  const notes = await engraved(score("<< { a'1 } \\\\ { b2~ b2~ } >>", "<< { c''2 d''2 } \\\\ { b4 r4 e'2 } >>"))
  expectPoint(repitchPoint(notes[0], 0, true), notes[3])
  expectPoint(repitchPoint(notes[1], 0, true), notes[7])
  assert.equal(notes[7].index, 4)
  assert.equal(notes[7].voice, 2)
  assert.equal(repitchPoint(notes[4], 0, true), null)
  for (const bars of [["<< { c'1 } \\\\ { b1 } >>", "e'1"], ["c'1", "<< { e'1 } \\\\ { b1 } >>"]]) {
    const [first] = await engraved(score(...bars))
    assert.equal(repitchPoint(first, 0, true), null)
  }
})

test('spacers block automatic advance, including trailing spacers at the barline in repeated music', async () => {
  for (const source of [score("c'4 s4 d'2"), score("c'1", 's1', "d'1"), score("c'2 s2", "d'1"),
    score("c'2 s2", "d'1").replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | }')]) {
    const [first] = await engraved(source)
    assert.equal(repitchPoint(first, 0, true), null)
  }
})
