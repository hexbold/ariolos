'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { playback } = require('../engine.cjs')
const { parseMidi, harmonyNotes } = require('../renderer/player-midi.js')
const { Player } = require('../renderer/player.js')

function score(music, order, pickup = false) {
  const defs = music.map((bar, i) => 'melody.' + (pickup ? i : i + 1) + ' = { ' + bar + ' }')
  return emptyScore('empty', 'Chords').replace('melody.1 = { R1 }', defs.join('\n'))
    .replace('\\melody.1 |', order)
}
const point = (measure, onset, ...keys) => ({ measure, onset, keys })
const notes = rows => rows.map(n => [n.key, n.time, n.end])

test('harmony attacks follow the actual ritardando and fermata, sustaining through the last silent measure', async () => {
  const s = score(["c'4^\"rit.\" d'4 e'4 f'4", "g'2\\fermata a'2", 'R1'],
    '\\melody.1 | \\melody.2 | \\melody.3 |')
  const { midi, bar_map } = await playback(s)
  const song = parseMidi(midi, bar_map)
  const d = song.notes[1].time, a = song.notes[5].time
  assert.notEqual(d, song.bars[1].time / 4)
  assert.notEqual(a, (song.bars[1].time + song.bars[2].time) / 2)
  const chords = harmonyNotes(song, [point(1, 256, 50, 53), point(0, 128, 48, 52, 55)])
  assert.deepEqual(notes(chords), [
    [48, d, a], [52, d, a], [55, d, a], [50, a, song.duration], [53, a, song.duration],
  ])
  assert.ok(chords.every(n => !n.drum && n.program === 0 && n.bank === 0 && n.velocity < 70))
})

test('a pickup, two endings and N.C. follow played order, with silence after jumping back', async () => {
  const s = score(["g'4", "c'4 d'4 e'4 f'4", "a'1", "b'1", "c''1"],
    '\\partial 4 \\melody.0 | \\repeat volta 2 { \\melody.1 | } ' +
    '\\alternative { { \\melody.2 | } { \\melody.3 | } } \\melody.4 |', true)
  const { midi, bar_map } = await playback(s)
  assert.deepEqual(bar_map.bars.map(b => b.measure), [0, 1, 2, 1, 3, 4])
  const song = parseMidi(midi, bar_map)
  const chords = harmonyNotes(song, [point(0, 0, 44), point(1, 128, 48), point(2, 0, 49), point(4, 0)])
  assert.deepEqual(notes(chords), [
    [44, 0, 1.25], [48, 1.25, 3.125], [49, 3.125, 5.625], [48, 6.25, 10.625],
  ])
  assert.equal(harmonyNotes(song, [point(0, 128, 44)]), null, 'the pickup ends at 128')
})

test('single-bar repeats stop the previous harmony and tuplets use the native rounded MIDI tick', async () => {
  const s = score(["\\tuplet 7/4 { c'8 d'8 e'8 f'8 g'8 a'8 b'8 } r2", 'R1'],
    '\\repeat volta 2 { \\melody.1 | } \\melody.2 |')
  const { midi, bar_map } = await playback(s)
  const song = parseMidi(midi, bar_map)
  const chords = harmonyNotes(song, [point(0, 256 / 7, 48)])
  assert.deepEqual(notes(chords), [[48, song.notes[1].time, 2.5], [48, song.notes[8].time, 7.5]])
  const sameBar = harmonyNotes(song, [point(0, 256, 50), point(0, 128), point(0, 0, 48)])
  assert.deepEqual(notes(sameBar), [
    [48, 0, .625], [50, 1.25, 2.5], [48, 2.5, 3.125], [50, 3.75, 7.5],
  ])
})

test('invalid points or missing timing leave the original score playable without stale chords', async t => {
  const { midi, bar_map } = await playback(score(["c'1"], '\\melody.1 |'))
  const player = new Player()
  t.after(() => player.dispose())
  const ok = point(0, 128, 48)
  await player.load(midi, bar_map)
  for (const bad of [null, {}, point(-1, 0, 51), point(1, 0, 51), point(0, 512, 51), point(0, Infinity, 51),
    point(0, -1, 51), point(0, 0, NaN), point(0, 0, 62.5), point(0, 0, 128), point(0, 0, -1),
    point(0, 0, 60, 60), point(0, 0, ...Array.from({ length: 13 }, (_, i) => i + 48)), point(0, 128, 55)]) {
    assert.ok(player.setHarmonies([ok]))
    assert.equal(player.setHarmonies([ok, bad]), false)
    assert.equal(player.playNotes, player.score.notes)
  }
  for (const map of [undefined, { ...bar_map, ppq: 120 }, { bars: [{ n: 1, seconds: 0 }] },
    { bars: new Array(1) }, { ...bar_map, bars: [{ ...bar_map.bars[0], end_tick: 1920 }] },
    { bars: [{ ...bar_map.bars[0], tick: 40 }] }]) {
    await player.load(midi, map)
    assert.equal(player.setHarmonies([ok]), false)
    assert.deepEqual(notes(player.playNotes), [[60, 0, 2.5]])
  }
})

// Intercept just before Web Audio. Exercise the same play/seek/tick paths
// as the desktop without opening an audio device or relying on wall time.
function transport(t) {
  const player = new Player(), scheduled = []
  player.context = { currentTime: 0, resume() {}, close() {} }
  player.schedule = note => scheduled.push(note)
  t.after(() => player.dispose())
  return { player, scheduled }
}

test('the overlay is replaceable while stopped, plays on seek and never mutates MIDI or leaks into another score', async t => {
  const { player, scheduled } = transport(t)
  const { midi, bar_map } = await playback(score(["c'2 d'2"], '\\melody.1 |'))
  const original = Buffer.from(midi)
  await player.load(midi, bar_map)
  const points = [point(0, 0, 48, 52), point(0, 256, 50)]
  assert.ok(player.setHarmonies(points))
  assert.ok(player.setHarmonies(points))
  player.seek(.5)
  await player.play()
  assert.deepEqual(scheduled.map(n => n.key), [60, 48, 52])
  assert.equal(player.setHarmonies([]), false)
  player.context.currentTime = player.origin + 1.1
  player.tick()
  assert.deepEqual(scheduled.map(n => n.key), [60, 48, 52, 62, 50])
  player.stop()
  scheduled.length = 0
  assert.ok(player.setHarmonies([]))
  await player.play()
  assert.deepEqual(scheduled.map(n => n.key), [60])
  player.pause()
  assert.ok(player.setHarmonies(points))
  await player.load(midi, bar_map)
  assert.deepEqual(notes(player.playNotes), [[60, 0, 1.25], [62, 1.25, 2.5]])
  assert.deepEqual(midi, original)
})

test('guitar chord audition prepares its own program and leaves single notes and default piano brief', async t => {
  const { player, scheduled } = transport(t)
  const prepared = []
  player.bank = { prepare(note) { prepared.push(note.program) } }
  await player.audition([40, 47, 52], 73, false, 24)
  await player.audition([64], 73, false, 24)
  await player.audition([48, 55])
  assert.deepEqual(prepared, [24, 24, 24, 24])
  assert.deepEqual(scheduled.map(n => [n.key, n.program, n.end]), [
    [40, 24, .72], [47, 24, .72], [52, 24, .72], [64, 24, .24], [48, 0, .24], [55, 0, .24],
  ])
})

test('changing scores during guitar preparation cancels the previous preview', async t => {
  const { player, scheduled } = transport(t)
  const { midi, bar_map } = await playback(score(['R1'], '\\melody.1 |'))
  const loading = Promise.withResolvers(), ready = Promise.withResolvers()
  player.bank = { prepare() { loading.resolve(); return ready.promise } }
  const preview = player.audition([40, 47, 52], 73, false, 24)
  await loading.promise
  await player.load(midi, bar_map)
  ready.resolve()
  await preview
  assert.deepEqual(scheduled, [])
})
