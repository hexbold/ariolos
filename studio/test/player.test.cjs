'use strict'

const {test} = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')

// 96 ticks per quarter. Unrolled MIDI with two tracks exercises port,
// running-status and tempo handling separately from Ariolos' bar metadata.
function midi(...tracks) {
  const bytes = [77,84,104,100, 0,0,0,6, 0,1, 0,tracks.length, 0,96]
  for (const track of tracks) {
    const data = [...track, 0,255,47,0]
    bytes.push(77,84,114,107, 0,0,0,data.length, ...data)
  }
  return Uint8Array.from(bytes)
}

const piano = midi(
  [0,255,88,4,3,2,24,8, 96,255,81,3,15,66,64],
  [0,144,60,96, 48,64,80, 48,60,0, 96,64,0, 96,67,88, 96,67,0]
)
const bars = {bars: [{n: 0, seconds: 0}, {n: 1, seconds: .5}, {n: 1, seconds: 2.5}]}

test('tempo, running status, bar lengths, pickup and first occurrence of repeats', async () => {
  const {parseMidi} = await import('../renderer/player-midi.js')
  const song = parseMidi(piano)
  assert.deepEqual(song.notes.map(n => [n.key, n.time, n.end]), [[60,0,.5],[64,.25,1.5],[67,2.5,3.5]])
  assert.equal(song.duration, 3.5)
  assert.deepEqual(song.bars, [{time: 0, n: 1}, {time: 2.5, n: 2}])
  const {Player} = await import('../renderer/player.js')
  const progress = []
  const player = new Player(p => progress.push(p))
  await player.load(piano, bars)
  assert.deepEqual(progress[0], {time: 0, duration: 3.5, bar: 0, playing: false, loop: null})
  assert.equal(player.seekBar(1), true)
  assert.equal(progress.at(-1).time, .5)
  assert.equal(player.seekBar(2), false)
  player.seek(80)
  assert.equal(player.time, 3.5)
  player.dispose()
})

test('pedal and sostenuto across staves, instrument assignment and separate MIDI ports', async () => {
  const {parseMidi} = await import('../renderer/player-midi.js')
  const {notes} = parseMidi(midi(
    [0,176,64,127, 96,176,64,0, 48,176,66,127, 96,176,66,0],
    [0,192,42, 0,144,60,63, 48,60,0, 48,62,70, 48,64,73, 48,62,0, 0,64,0],
    [0,255,33,1,1, 0,144,60,82, 48,60,0]
  ))
  assert.deepEqual(notes.map(n => [n.program,n.key,n.end]), [[42,60,.5],[0,60,.25],[42,62,1.25],[42,64,1]])
})

test('malformed MIDI fails promptly and does not play an old document', async () => {
  const {Player} = await import('../renderer/player.js')
  const player = new Player()
  await player.load(piano)
  for (const file of [piano.subarray(0, 16), midi([0,72,80]), midi([0,255,81,120]), midi([255,255,255,255])]) {
    await assert.rejects(player.load(file), /MIDI/)
    assert.equal(player.duration, 0)
    assert.equal(player.playing, false)
  }
  player.dispose()
})

class Param {
  events = []
  setValueAtTime(value, time) { this.value = value; this.events.push({ value, time }) }
  linearRampToValueAtTime() {}
  exponentialRampToValueAtTime() {}
  setTargetAtTime(value) { this.value = value }
  cancelScheduledValues(time) { this.events = this.events.filter(e => e.time < time) }
}
class FakeContext {
  currentTime = 0
  sampleRate = 48000
  sources = []
  createGain() { return {gain: new Param(), connect() {}, disconnect() {}} }
  createStereoPanner() { return {...this.createGain(), pan: new Param()} }
  createDynamicsCompressor() {
    return {...this.createGain(), knee: {}, ratio: {}, attack: {}, threshold: {}, release: {}}
  }
  createOscillator() {
    const source = {...this.createGain(), frequency: {}, detune: new Param(),
      start(time, offset) { this.startTime = time; this.offset = offset },
      stop(time) { this.endTime = time }}
    this.sources.push(source)
    return source
  }
  createBufferSource() { return Object.assign(this.createOscillator(), {playbackRate: {}}) }
  async decodeAudioData(bytes) {
    assert.equal(Buffer.from(bytes, 0, 4).toString(), 'OggS')
    return {duration: 7, length: 7*44100, numberOfChannels: 1}
  }
  async resume() {}
  async close() { this.closed = true }
}

function install(t, loadSoundfont) {
  globalThis.AudioContext = FakeContext
  globalThis.window = {studio: {loadSoundfont}}
  t.after(() => { delete globalThis.AudioContext; delete globalThis.window })
}

test('Web Audio clock, seek into sounding notes, pause, volume and natural end', async t => {
  install(t, async () => null)
  const {Player} = await import('../renderer/player.js')
  const player = new Player()
  t.after(() => player.dispose())
  await player.load(piano)
  player.setVolume(.65)
  await player.play()
  const ctx = player.context
  assert.equal(player.master.gain.value, .65)
  assert.ok(ctx.sources.length)
  ctx.currentTime = player.origin + .3
  player.tick()
  player.pause()
  assert.equal(player.playing, false)
  assert.equal(player.time, .3)
  assert.ok(ctx.sources.every(v => v.endTime < .4))
  player.setVolume(2)
  assert.equal(player.master.gain.value, 1)
  player.seek(1)
  await player.play()
  assert.ok(ctx.sources.some(v => v.startTime > .3 && Math.abs(v.frequency.value - 329.628) < .001))
  ctx.currentTime = player.origin + 10
  player.tick()
  assert.equal(player.playing, false)
  assert.equal(player.time, player.duration)
  player.stop()
  assert.equal(player.time, 0)
  player.dispose()
  assert.equal(ctx.closed, true)
})

const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-8, a + ' should equal ' + b)

test('practice speed uses a score clock, cancels old attacks and leaves audition in real seconds', async t => {
  install(t, async () => null)
  const {Player} = await import('../renderer/player.js')
  const progress = [], player = new Player(p => progress.push(p))
  t.after(() => player.dispose())
  assert.equal(player.speed, 1)
  player.setSpeed(.01)
  assert.equal(player.speed, .25)
  for (const value of [NaN, '1.5', Infinity, undefined, null]) player.setSpeed(value)
  assert.equal(player.speed, .25)
  player.setSpeed(3)
  assert.equal(player.speed, 2)
  await player.load(piano, bars)
  const original = structuredClone(player.score)
  await player.play()
  clearInterval(player.timer)
  const ctx = player.context
  const e4 = () => ctx.sources.filter(s => Math.abs(s.frequency.value - 329.628) < .001)
  const pending = e4()[0], root = ctx.sources[0]
  near(pending.startTime, player.origin + .125)
  ctx.currentTime = player.origin + .0625
  player.setSpeed(.25)
  near(player.time, .125)
  assert.ok(player.playing)
  assert.equal(player.duration, 3.5)
  assert.ok(pending.endTime < pending.startTime)
  assert.equal(e4().length, 1)
  near(root.endTime, ctx.currentTime + 1.5 + .265)
  ctx.currentTime += .375
  player.tick()
  assert.equal(e4().length, 2)
  near(e4()[1].startTime, ctx.currentTime + .125)
  ctx.currentTime += .125
  player.pause()
  near(player.time, .25)
  player.setSpeed(1.5)
  ctx.currentTime += 1
  near(player.time, .25)
  const at = ctx.sources.length
  await player.audition([69])
  const preview = ctx.sources[at]
  assert.equal(preview.frequency.value, 440)
  near(preview.endTime - preview.startTime, .24 + .265)
  player.setSpeed(.5)
  near(preview.endTime - preview.startTime, .24 + .265)
  assert.ok(player.seekBar(1))
  await player.play()
  clearInterval(player.timer)
  ctx.currentTime = player.origin + 2.6 / player.speed
  player.tick()
  near(progress.at(-1).time, 2.6)
  assert.equal(progress.at(-1).bar, 1)
  player.setSpeed(2)
  ctx.currentTime += .45
  player.tick()
  assert.equal(player.playing, false)
  assert.equal(player.time, 3.5)
  assert.deepEqual(player.score, original)
})

test('retime bends, pan and CC64 release on a sounding oscillator without a new attack', async t => {
  install(t, async () => null)
  const {Player} = await import('../renderer/player.js')
  const player = new Player()
  t.after(() => player.dispose())
  // A4 bends up at .125, key up under pedal at .25, pan at .375,
  // bend down at .5 and pedal up at .75, all in score seconds.
  await player.load(midi([0,144,69,100, 24,224,0,96, 24,176,64,127, 0,144,69,0,
    24,176,10,96, 24,224,0,32, 48,176,64,0]))
  player.setSpeed(.5)
  await player.play()
  clearInterval(player.timer)
  const ctx = player.context, count = ctx.sources.length
  const [{source, stereo}] = player.voices
  const bend = source.detune.events
  assert.deepEqual(bend.map(e => e.value), [0, 100, 100, -100])
  near(bend[1].time, player.origin + .25)
  near(bend[3].time, player.origin + 1)
  near(source.endTime, player.origin + 1.5 + .265)
  ctx.currentTime = player.origin + .625
  player.setSpeed(2)
  near(player.time, .3125)
  assert.equal(ctx.sources.length, count)
  assert.equal(source.frequency.value, 440)
  const adjusted = source.detune.events.filter(e => e.time >= ctx.currentTime)
  assert.deepEqual(adjusted.map(e => e.value), [100, 100, -100])
  near(adjusted[0].time, ctx.currentTime)
  near(adjusted[2].time, ctx.currentTime + (.5 - .3125) / 2)
  near(stereo.pan.events.find(e => e.value === .5).time, ctx.currentTime + (.375 - .3125) / 2)
  near(source.endTime, ctx.currentTime + (.75 - .3125) / 2 + .265)
  ctx.currentTime += .125
  player.setSpeed(.25)
  near(player.time, .5625)
  assert.equal(source.detune.events.at(-1).value, -100)
  near(source.endTime, ctx.currentTime + (.75 - .5625) / .25 + .265)
  assert.equal(ctx.sources.length, count)
})

test('document changes and pause cancel an outstanding instrument load', async t => {
  let release
  install(t, () => new Promise(resolve => { release = resolve }))
  const {Player} = await import('../renderer/player.js')
  const player = new Player()
  t.after(() => player.dispose())
  await player.load(piano)
  const first = player.play()
  await player.load(midi([0,144,70,99, 96,70,0]))
  const second = player.play()
  player.pause()
  release(null)
  await Promise.all([first, second])
  assert.equal(player.playing, false)
  assert.equal(player.context.sources.length, 0)
  assert.equal(player.duration, .5)
})

test('a speed chosen while preparing the audio device governs the first notes and survives a reload', async t => {
  const ready = Promise.withResolvers()
  install(t, () => ready.promise)
  const {Player} = await import('../renderer/player.js')
  const player = new Player()
  t.after(() => player.dispose())
  await player.load(piano, bars)
  player.seek(.125)
  const starting = player.play()
  player.setSpeed(2)
  ready.resolve(null)
  await starting
  clearInterval(player.timer)
  assert.equal(player.time, .125)
  near(player.context.sources[0].startTime, .025)
  near(player.context.sources.at(-1).startTime, .025 + (.25 - .125) / 2)
  await player.load(piano, bars)
  assert.equal(player.speed, 2)
  assert.equal(player.time, 0)
  assert.equal(player.duration, 3.5)
})

const fontPath = process.env.LIVE_SOUNDFONT_PATH || path.resolve(__dirname, '../assets/MuseScore_General_HQ.sf3')
test('provisioned HQ SF3 selects stereo samples, loops and seeks into a ringing piano',
  {skip: !fs.existsSync(fontPath) && 'Run npm run fetch:sounds to get the sound bank.'}, async t => {
    install(t, async () => fs.readFileSync(fontPath))
    const {Player} = await import('../renderer/player.js')
    const player = new Player()
    t.after(() => player.dispose())
    await player.load(piano)
    player.seek(.15)
    await player.play()
    assert.ok(player.bank.cache.size >= 2 && player.bank.cache.size < 30)
    const sources = player.context.sources
    assert.ok(sources.length >= 2)
    assert.ok(sources.some(s => s.loop && Math.abs(s.offset/s.playbackRate.value - .15) < .001 && s.loopEnd > s.loopStart))
    assert.ok(sources.every(s => s.buffer && s.playbackRate.value > .8 && s.playbackRate.value < 1.2))
    const sounding = sources.filter(s => s.startTime === sources[0].startTime)
    const queued = sources.slice(sounding.length)
    const rates = sounding.map(s => s.playbackRate.value)
    player.context.currentTime = player.origin + .2
    player.setSpeed(.25)
    near(player.time, .2)
    assert.deepEqual(sounding.map(s => s.playbackRate.value), rates)
    assert.ok(sounding.every(s => s.endTime > player.context.currentTime + 1.2))
    assert.ok(queued.length && queued.every(s => s.endTime < s.startTime))
    const rescheduled = sources.slice(sounding.length + queued.length)
    assert.deepEqual(rescheduled.map(s => s.playbackRate.value), queued.map(s => s.playbackRate.value))
    for (const s of rescheduled) near(s.startTime, player.context.currentTime + .2)
  })
