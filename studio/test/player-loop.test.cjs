'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { playback } = require('../engine.cjs')
const { Player } = require('../renderer/player.js')

function song(bars, order, first = 1) {
  const defs = bars.map((music, i) => 'melody.' + (i + first) + ' = { ' + music + ' }')
  const refs = bars.map((_, i) => '\\melody.' + (i + first) + ' |')
  return playback(emptyScore('empty', 'Loop')
    .replace('melody.1 = { R1 }', defs.join('\n'))
    .replace('\\melody.1 |', order || refs.join(' ')))
}

const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-8, a + ' should equal ' + b)

// Keep the real scheduler and its sample offsets and stop times. Only
// replace the audio device with a manually advanced clock and one layer.
function transport(t) {
  const reports = [], voices = []
  const player = new Player(state => reports.push(state))
  const param = {
    setValueAtTime() {}, linearRampToValueAtTime() {}, exponentialRampToValueAtTime() {},
    cancelScheduledValues() {}, setTargetAtTime() {},
  }
  const node = () => ({ connect() {}, disconnect() {}, gain: param, pan: param })
  const context = player.context = {
    currentTime: 11, resume() {}, close() {}, createGain: node, createStereoPanner: node,
  }
  player.bank = {
    prepare() {},
    sources(note, elapsed) {
      const source = {
        ...node(), buffer: {}, detune: param, key: note.key, harmony: !!note.harmony,
        start(time, offset) { this.startTime = time; this.offset = offset },
        stop(time) { this.stopTime = time },
      }
      voices.push(source)
      return [{ source, attack: .01, release: 1.5, gain: 1, offset: elapsed }]
    },
  }
  t.after(() => player.dispose())
  const load = ({ midi, bar_map }) => player.load(midi, bar_map)
  const play = async () => { await player.play(); clearInterval(player.timer) }
  const advance = time => { context.currentTime = player.origin + time; player.tick() }
  return { player, reports, voices, load, play, advance }
}

test('a range follows complete repeat passes and chooses the second occurrence when needed', async t => {
  const { player, reports, load } = transport(t)
  assert.equal(player.setLoop(1, 2), false)
  const music = await song(["c'1", "d'1", "e'1", "f'1"],
    '\\melody.1 | \\repeat volta 2 { \\melody.2 | \\melody.3 | } \\melody.4 |')
  await load(music)
  assert.deepEqual(music.bar_map.bars.map(b => b.n), [1, 2, 3, 2, 3, 4])
  assert.equal(player.loop, null)
  assert.ok(player.setLoop('2', '3'))
  assert.deepEqual(player.loop, { first: 2, last: 3, start: 2.5, end: 12.5 })
  assert.ok(player.setLoop(3, 4))
  assert.deepEqual(player.loop, { first: 3, last: 4, start: 10, end: 15 })
  assert.equal(reports.at(-1).loop, player.loop)
  assert.equal(reports.at(-1).bar, 3)
  assert.equal(player.time, 10)
  assert.ok(player.seekBar(4))
  assert.equal(player.time, 12.5)
  assert.ok(player.seekBar('3'))
  assert.equal(player.time, 10)
  const active = player.loop
  for (const [a, b] of [[4, 3], [0, 3], [2, 5], ['2x', 4], [null, 3], [2.1, 4], [1, Infinity]]) {
    assert.equal(player.setLoop(a, b), false)
    assert.equal(player.loop, active)
  }
  player.seek(14.98)
  player.stop()
  assert.equal(player.time, 10)
  assert.equal(player.loop, active)
  player.seek(15)
  assert.equal(player.loop, null)
  player.setLoop(3, 4)
  player.seekBar(2)
  assert.equal(player.loop, null)
  assert.equal(reports.at(-1).loop, null)
  player.setLoop(2, 2)
  await load(music)
  assert.equal(player.loop, null)
  assert.equal(player.time, 0)
  await load({ ...music, bar_map: { bars: [{ n: 1, seconds: 0 }, { n: 2, seconds: 0 }] } })
  assert.equal(player.setLoop(1, 2), false)
  await load({ ...music, bar_map: { bars: [{ n: 1, seconds: 0 }, { n: 3, seconds: 1 }] } })
  assert.equal(player.setLoop(1, 3), false)
})

test('two alternative endings alone have no continuous playback without the intervening repeat', async t => {
  const { player, load } = transport(t)
  const music = await song(["g'4", "c'1", "d'1", "e'1"],
    '\\partial 4 \\melody.0 | \\repeat volta 2 { \\melody.1 | } ' +
    '\\alternative { { \\melody.2 | } { \\melody.3 | } }', 0)
  await load(music)
  assert.deepEqual(music.bar_map.bars.map(b => b.n), [0, 1, 2, 1, 3])
  assert.equal(player.setLoop(2, 3), false)
  assert.ok(player.setLoop(1, 3))
  assert.deepEqual(player.loop, { first: 1, last: 3, start: .625, end: 10.625 })
  assert.ok(player.setLoop('0', '0'))
  assert.deepEqual(player.loop, { first: 0, last: 0, start: 0, end: .625 })
})

test('CC64, an incoming tie and a held harmony resume at the correct offset and never bleed into a new pass', async t => {
  const { player, reports, voices, load, play, advance } = transport(t)
  const music = await song(["c'2\\sustainOn d'2~", "d'2 e'2", "f'2 g'2\\sustainOff"])
  await load(music)
  const original = player.score.notes.map(n => [n.key, n.time, n.end])
  assert.ok(player.setLoop(2, 2))
  assert.ok(player.setHarmonies([{ measure: 0, onset: 0, keys: [48] }, { measure: 2, onset: 0, keys: [49] }]))
  const { start, end } = player.loop
  await play()
  const origin = player.origin
  assert.deepEqual(voices.map(v => [v.key, v.harmony]), [[60, false], [48, true], [62, false]])
  for (const v of voices) {
    near(v.offset, v.key === 62 ? 1.25 : 2.5)
    near(v.startTime, origin + start)
  }
  advance(3.65)
  assert.equal(voices.at(-1).key, 64)
  assert.ok(voices.every(v => v.stopTime <= origin + end))
  advance(end - .1)
  assert.equal(voices.length, 7)
  for (const v of voices.slice(4)) near(v.startTime, origin + end)
  advance(end + .15)
  near(player.time, start + .15)
  assert.equal(reports.at(-1).bar, 2)
  assert.ok(!voices.some(v => v.key === 65 || v.key === 49))
  player.pause()
  near(player.time, start + .15)
  assert.equal(player.playing, false)
  voices.length = 0
  await play()
  near(player.time, start + .15)
  near(voices[0].offset, start + .15)
  player.pause()
  player.seek(4.9)
  voices.length = 0
  await play()
  assert.equal(voices.length, 7)
  assert.deepEqual(voices.slice(4).map(v => v.key), [60, 48, 62])
  for (const v of voices.slice(4)) near(v.startTime, player.origin + end)
  advance(end + .01)
  player.pause()
  near(player.time, start + .01)
  player.clearLoop()
  near(player.time, start + .01)
  assert.equal(player.loop, null)
  assert.deepEqual(player.score.notes.map(n => [n.key, n.time, n.end]), original)
})

test('a pickup shorter than one scheduler tick repeats on the audio clock, even after a stalled renderer', async t => {
  const { player, voices, load, play, advance } = transport(t)
  await load(await song(["c'128", "d'1"], '\\partial 128 \\melody.0 | \\melody.1 |', 0))
  assert.ok(player.setLoop(0, 0))
  const period = player.loop.end
  assert.ok(period < .025)
  await play()
  assert.ok(voices.length > 2)
  for (let i = 1; i < 80; i++) advance(.017 * i)
  for (const [i, v] of voices.entries()) {
    assert.equal(v.key, 60)
    near(v.startTime, player.origin + period * i)
    near(v.stopTime, player.origin + period * (i + 1))
  }
  const count = voices.length
  advance(period * 5000 + .004)
  near(player.time, .004)
  assert.ok(voices.length > count + 1 && voices.length < count + 20)
  near(voices[count + 1].startTime, player.origin + period * 5001)
  const scheduled = voices.length
  player.tick()
  assert.equal(voices.length, scheduled)
})

test('changing practice speed replaces the queued loop while preserving held notes, ties and accompaniment', async t => {
  const { player, reports, voices, load, play, advance } = transport(t)
  await load(await song(["c'2\\sustainOn d'2~", "d'2 e'2", "f'2 g'2\\sustainOff"]))
  assert.ok(player.setLoop(2, 2))
  assert.ok(player.setHarmonies([{ measure: 0, onset: 0, keys: [48] }]))
  const loop = player.loop
  player.setSpeed(.5)
  await play()
  assert.deepEqual(voices.map(v => v.key), [60, 48, 62])
  for (const [i, v] of voices.entries()) {
    near(v.offset, [5, 5, 2.5][i])
    near(v.startTime, player.origin + loop.start / .5)
  }
  advance((loop.end - .06) / .5)
  assert.equal(voices.length, 7)
  const pending = voices.slice(4)
  const now = player.context.currentTime
  player.setSpeed(2)
  assert.equal(player.loop, loop)
  near(player.time, loop.end - .06)
  const cutoff = now + .03
  assert.ok(pending.every(v => v.stopTime < v.startTime))
  assert.equal(voices.length, 10)
  for (const v of voices.slice(0, 4)) near(v.stopTime, cutoff)
  for (const [i, v] of voices.slice(7).entries()) {
    near(v.offset, [1.25, 1.25, .625][i])
    near(v.startTime, cutoff)
  }
  player.context.currentTime = cutoff + .125
  player.tick()
  near(player.time, loop.start + .25)
  player.setSpeed(.25)
  near(reports.at(-1).time, loop.start + .25)
  assert.equal(reports.at(-1).bar, 2)
  assert.equal(voices.length, 10)
  player.context.currentTime += .5
  player.pause()
  near(player.time, loop.start + .375)
  player.setSpeed(1.5)
  await play()
  near(voices.at(-1).offset, (1.25 + .375) / 1.5)
  player.stop()
  near(player.time, loop.start)
  assert.equal(player.speed, 1.5)
})

test('changing speed during preroll, on a loop boundary and after a missed pass never doubles the attack', async t => {
  const { player, voices, load, play } = transport(t)
  await load(await song(["c'128", "d'1"], '\\partial 128 \\melody.0 | \\melody.1 |', 0))
  assert.ok(player.setLoop(0, 0))
  await play()
  const start = voices[0].startTime, period = player.loop.end
  const old = voices.slice()
  player.setSpeed(.25)
  assert.ok(old.every(v => v.stopTime < v.startTime))
  const audible = () => voices.filter(v => v.stopTime > v.startTime && v.stopTime > player.context.currentTime)
  near(audible()[0].startTime, start)
  near(audible()[0].stopTime, start + period / .25)
  player.context.currentTime = start + period / .25
  for (const speed of [2, .75, .35, 1.5]) {
    player.setSpeed(speed)
    near(player.time, 0)
    const active = audible()
    near(active[0].startTime, player.context.currentTime)
    for (const [i, v] of active.entries()) {
      near(v.startTime, player.context.currentTime + i * period / speed)
      near(v.stopTime, player.context.currentTime + (i + 1) * period / speed)
    }
  }
  player.context.currentTime += (period * 1000 + .005) / player.speed
  player.setSpeed(.5)
  near(player.time, .005)
  near(audible()[0].offset, .01)
  near(audible()[1].startTime, player.context.currentTime + (period - .005) / .5)
})

test('enabling or clearing a loop during playback cancels scheduled passes and keeps the transport running', async t => {
  const { player, voices, load, play, advance } = transport(t)
  await load(await song(["c'4^\"rit.\" d'4 e'4 f'4", "g'2\\fermata a'2", "b'1"]))
  const resume = async () => { await new Promise(resolve => setImmediate(resolve)); clearInterval(player.timer) }
  await play()
  advance(.3)
  assert.ok(player.setLoop(2, 2))
  await resume()
  const { start, end } = player.loop
  assert.ok(player.playing)
  near(player.time, start)
  const before = voices.length
  advance(end - .002)
  assert.equal(voices.length, before + 2)
  const pending = voices.at(-1)
  near(pending.startTime, player.origin + end)
  player.clearLoop()
  await resume()
  assert.ok(player.playing)
  near(player.time, end - .002)
  assert.equal(player.loop, null)
  assert.ok(pending.stopTime < pending.startTime)
  assert.equal(voices.at(-1).key, 71)
  advance(player.duration)
  assert.equal(player.playing, false)
})
