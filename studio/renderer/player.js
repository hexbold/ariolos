import {atOrBefore, harmonyNotes, parseMidi} from './player-midi.js'
import {SampleBank} from './player-samples.js'

const clamp = (x, min, max) => Math.min(max, Math.max(min, x))
const LOOKAHEAD = .22
// MIDI event sums and the bar map can differ by tiny rounding errors.
const EPS = 1e-8
const barNumber = n => typeof n === 'string' && /^\d+$/.test(n) ? Number(n) : n

// Find a complete run in performed order. For 1 2 3 2 3 4, bars 3–4
// start on the second 3, while 2–3 includes both passes. Never include a
// bar outside the selection or silently lose an ending.
function loopRange({bars, duration}, first, last) {
  if (!Number.isSafeInteger(first) || !Number.isSafeInteger(last) || first < 0 || last < first) return null
  let start, end
  const seen = new Set()
  for (const [i, bar] of bars.entries()) {
    if (bar.n < first || bar.n > last) {
      if (end != null) break
      start = undefined
      seen.clear()
      continue
    }
    if (start == null && bar.n === first) start = bar.time
    if (start == null) continue
    const next = bars[i + 1]?.time ?? duration
    if (next <= bar.time || next > duration + EPS) return null
    seen.add(bar.n)
    if (bar.n === last && seen.size === last - first + 1) end = Math.min(next, duration)
  }
  // Reject invalid or sub-millisecond periods before running the lookahead.
  return end != null && end - start >= .001 ? Object.freeze({first, last, start, end}) : null
}

const passAt = (time, loop) => Math.floor((time - loop.start + EPS) / (loop.end - loop.start))

function scorePosition(time, loop, duration) {
  if (!loop) return Math.min(time, duration)
  return Math.max(loop.start, time - passAt(time, loop) * (loop.end - loop.start))
}

// A compact additive synth keeps scores playable without the optional sample
// library. Each partial decays separately, particularly on piano and plucks.
function syntheticVoices(ctx, note) {
  const {program, key, drum} = note
  const hz = 440 * 2 ** ((key - 69) / 12)
  if (drum) {
    const kick = key === 35 || key === 36
    const source = ctx.createBufferSource()
    const buffer = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * .38), ctx.sampleRate)
    const x = buffer.getChannelData(0)
    let phase = 0, last = 0
    for (let i = 0; i < x.length; i++) {
      const t = i / ctx.sampleRate, noise = Math.random() * 2 - 1
      phase += Math.PI * 2 * (kick ? 53 + 95 * Math.exp(-t * 58) : 180) / ctx.sampleRate
      x[i] = kick ? Math.sin(phase) * Math.exp(-t * 13)
        : ((noise - last) * .5 + (key < 42 ? .45 * Math.sin(phase) : 0)) * Math.exp(-t * 22)
      last = noise
    }
    source.buffer = buffer
    return [{source, attack: .001, gain: .55, release: .2}]
  }
  const pluck = program < 16 || (program >= 24 && program < 40) || program === 45 || program === 46
  const bowed = program >= 40 && program < 56 && !pluck
  const partials = pluck ? [1, .52, .26, .12, .09, .052] :
    bowed ? [1, .55, .35, .28, .17, .12, .08] :
    program >= 56 && program < 72 ? [1, .22, .47, .12, .24] : [1, .15, .08]
  return partials.flatMap((weight, i) => {
    const freq = hz * (i + 1) * (pluck ? 1 + .00012 * i * i : 1)
    if (freq > ctx.sampleRate * .45) return []
    const source = ctx.createOscillator()
    source.frequency.value = freq
    return [{source, attack: pluck ? .003 : bowed ? .068 : .025, gain: weight * .33,
      release: pluck ? .26 : .16, decay: pluck ? (.45 + i * .58) * (hz / 260) ** .42 : 0}]
  })
}

function output(ctx) {
  const master = ctx.createGain()
  const safety = ctx.createDynamicsCompressor()
  safety.threshold.value = -3
  safety.ratio.value = 18
  safety.knee.value = 4
  safety.attack.value = .002
  safety.release.value = .18
  master.connect(safety)
  safety.connect(ctx.destination)
  return master
}

// MIDI controls and note ends follow score time; attack, decay, samples and
// release run in real seconds. Updating a held voice keeps its phase and pitch.
function automate(active, origin, speed, cutoff, at) {
  const {note, voice, source, envelope, dynamics, stereo, when, elapsed} = active
  const {gain, attack, decay = 0, pan = 0} = voice
  const release = note.harmony ? Math.min(voice.release, .05) : voice.release
  const end = Math.min(origin + note.end / speed, cutoff - Math.min(.005, (cutoff - at) / 2))
  const level = Math.max(1e-6, gain * .58 * (note.velocity / 100) ** 1.6)
  const peak = Math.min(end, when + Math.max(.003, attack - elapsed))
  const levelAt = t => Math.max(1e-6, level * Math.min(1, (t - when + elapsed) / attack)
    * Math.exp(-decay * (t - when + elapsed)))
  if (active.end != null) {
    for (const param of [envelope.gain, dynamics.gain, stereo.pan, source.detune])
      param.cancelScheduledValues(at)
  }
  envelope.gain.setValueAtTime(at === when ? 0 : levelAt(at), at)
  if (peak > at) envelope.gain.linearRampToValueAtTime(levelAt(peak), peak)
  if (end > peak) envelope.gain.exponentialRampToValueAtTime(levelAt(end), end)
  envelope.gain.exponentialRampToValueAtTime(.000001, Math.min(end + release, cutoff))
  const first = Math.max(0, atOrBefore(note.controls, (at - origin) * speed + EPS))
  for (let i = first; i < note.controls.length; i++) {
    const c = note.controls[i], time = i === first ? at : origin + c.time / speed
    if (time >= end) break
    dynamics.gain.setValueAtTime(c.gain, time)
    stereo.pan.setValueAtTime(clamp(c.pan + pan, -1, 1), time)
    source.detune.setValueAtTime(c.bend, time)
  }
  active.end = end
  active.stop = Math.min(end + release + .005, cutoff)
}

export class Player {
  constructor(onProgress = () => {}) {
    this.onProgress = onProgress
    this.playing = false
    this.loop = null
    this.duration = this.position = this.generation = 0
    this.volume = .8
    this.rate = 1
    this.voices = new Set()
  }

  get speed() {
    return this.rate
  }

  // origin is the AudioContext instant corresponding to score second zero.
  clock(now) {
    return Math.max(this.position, (now - this.origin) * this.speed)
  }

  get time() {
    if (!this.playing) return this.position
    return scorePosition(this.clock(this.context.currentTime), this.loop, this.duration)
  }

  report() {
    const {time, duration, playing} = this
    const bars = this.score?.bars ?? []
    const bar = bars[atOrBefore(bars, time)]?.n ?? null
    this.onProgress({time, duration, playing, bar, loop: this.loop})
  }

  async load(bytes, barMap) {
    this.halt()
    this.loop = null
    this.duration = this.position = 0
    this.score = this.playNotes = null
    this.score = parseMidi(bytes, barMap)
    this.playNotes = this.score.notes
    this.duration = this.score.duration
    this.report()
    // Warm up the first bars in the background; only Play waits for them.
    // A file switch invalidates any pending start.
    const generation = this.generation
    clearTimeout(this.warmup)
    this.warmup = setTimeout(() => {
      if (generation === this.generation && !this.disposed && globalThis.AudioContext) {
        this.prepare().then(() => {
          if (generation === this.generation) this.prefetch(0, 3 * this.speed)
        }).catch(() => {})
      }
    }, 0)
  }

  // Only swap the transport's schedule while idle. Keep the decoded score
  // unchanged so toggling parts or replaying can never double the chords.
  setHarmonies(points) {
    if (!this.score || this.disposed || this.starting || this.playing) return false
    this.playNotes = this.score.notes
    const extra = harmonyNotes(this.score, points)
    if (!extra) return false
    if (extra.length) this.playNotes = this.playNotes.concat(extra).sort((a, b) => a.time - b.time)
    return true
  }

  async prepare() {
    if (!this.context) {
      this.context = new AudioContext({latencyHint: 'interactive'})
      this.master = output(this.context)
      this.master.gain.value = this.volume
      this.ready = (async () => {
        const font = await globalThis.window?.studio?.loadSoundfont?.()
        if (font && !this.disposed) this.bank = new SampleBank(font, this.context)
      })().catch(() => { this.bank = null })
    }
    await this.ready
  }

  prefetch(from, to, start = this.position) {
    if (!this.bank) return
    const pending = []
    const notes = this.loopNotes ?? this.playNotes
    for (let i = from; i < notes.length && notes[i].time <= to; i++) {
      if (notes[i].end > start) pending.push(this.bank.prepare(notes[i]))
      this.warmed = i + 1
    }
    return Promise.all(pending)
  }

  async play() {
    if (this.disposed || !this.duration || this.playing) return
    if (this.position >= this.duration) this.position = 0
    const ticket = ++this.generation
    this.starting = true
    try {
      // Call resume synchronously inside the player's click handler.
      const ready = this.prepare()
      await Promise.all([ready, this.context?.resume()])
      if (ticket !== this.generation) return
      const loop = this.loop
      // Include ties, pedal-held notes and accompaniment already sounding
      // on entry. Keep their earlier onset for the sample offset.
      this.loopNotes = loop ? this.playNotes.filter(n => n.time < loop.end - EPS && n.end > loop.start + EPS) : null
      this.pass = this.next = this.warmed = 0
      const warm = []
      const ahead = .9 * this.speed
      if (loop && this.position > loop.start && this.position + ahead >= loop.end)
        warm.push(this.prefetch(0, loop.start + ahead, loop.start))
      warm.push(this.prefetch(0, this.position + ahead))
      await Promise.all(warm)
      if (ticket !== this.generation) return
      this.origin = this.context.currentTime + .025 - this.position / this.speed
      this.playing = true
      this.timer = setInterval(() => this.tick(), 25)
      this.tick()
    } finally {
      if (ticket === this.generation) this.starting = false
    }
  }

  tick() {
    const loop = this.loop
    const time = this.clock(this.context.currentTime)
    if (!loop && time + EPS >= this.duration) {
      clearInterval(this.timer)
      this.playing = false
      this.position = this.duration
      this.report()
      return
    }
    const notes = this.loopNotes ?? this.playNotes
    // AudioContext is the clock. Schedule the next pass before the current
    // one ends, without restarting a timer or accumulating interval jitter.
    const period = loop ? loop.end - loop.start : 0
    const playingPass = loop ? passAt(time, loop) : 0
    if (this.pass < playingPass) {
      // A suspended renderer can miss several entire passes.
      this.pass = playingPass
      this.next = this.warmed = 0
    }
    for (;;) {
      const shift = this.pass * period
      const from = this.pass ? loop.start : this.position
      const cursor = Math.max(from, time - shift)
      const until = time + LOOKAHEAD * this.speed - shift
      if (this.bank && this.warmed < notes.length && notes[this.warmed].time < cursor + 3 * this.speed) {
        this.prefetch(this.warmed, cursor + 4 * this.speed, cursor)
      }
      while (this.next < notes.length && notes[this.next].time <= until) {
        const note = notes[this.next++]
        if (note.end > cursor) this.schedule(note, this.origin + shift / this.speed, from, loop?.end)
      }
      if (!loop || until < loop.end) break
      this.pass++
      this.next = this.warmed = 0
    }
    this.report()
  }

  // Instrument feedback is independent of transport time.
  async audition(keys,velocity=70,drum=false,program=0) {
    if (this.disposed || !this.volume || this.starting || this.playing) return
    const ticket = this.generation
    const ready = this.prepare()
    await Promise.all([ready, this.context.resume()])
    if (ticket !== this.generation) return
    if (drum || !Number.isInteger(program) || program < 0 || program > 127) program = 0
    const pitches = keys.slice(0, 12).filter(key => Number.isInteger(key) && key >= 0 && key <= 127)
    const end = program >= 24 && program <= 31 && pitches.length > 1 ? .72 : .24
    const notes = Array.from(pitches, key => ({time:0, end, key, velocity, program,
      bank:drum?128:0, drum, controls:[{time:0, gain:.65, pan:0, bend:0}]}))
    if (program && this.bank) {
      await Promise.all(notes.map(note => this.bank.prepare(note)))
      if (ticket !== this.generation) return
    }
    const origin = this.context.currentTime
    for (const note of notes) this.schedule(note, origin)
  }

  schedule(note, origin = this.origin, from = 0, until = Infinity) {
    const ctx = this.context
    const speed = this.playing ? this.speed : 1
    const when = Math.max(ctx.currentTime, origin + Math.max(note.time, from) / speed)
    const cutoff = origin + until / speed
    if (Math.min(origin + note.end / speed, cutoff) <= when) return
    const elapsed = Math.max(0, when - origin - note.time / speed)
    const layers = this.bank?.sources(note, elapsed) ?? syntheticVoices(ctx, note)
    for (const voice of layers) {
      const {source} = voice
      const envelope = ctx.createGain(), dynamics = ctx.createGain(), stereo = ctx.createStereoPanner()
      source.connect(envelope)
      envelope.connect(dynamics)
      dynamics.connect(stereo)
      stereo.connect(this.master)
      const active = {source, voice, note, dynamics, stereo, envelope, elapsed, when, transport: this.playing}
      automate(active, origin, speed, cutoff, when)
      this.voices.add(active)
      source.onended = () => {
        this.voices.delete(active)
        source.disconnect()
        envelope.disconnect()
        dynamics.disconnect()
        stereo.disconnect()
      }
      if (source.buffer) source.start(when, voice.offset ?? elapsed)
      else source.start(when)
      source.stop(active.stop)
    }
  }

  setSpeed(factor) {
    if (this.disposed || !Number.isFinite(factor)) return
    const speed = clamp(factor, .25, 2)
    if (this.speed === speed) return
    if (!this.playing) {
      this.rate = speed
      return
    }

    // Keep the playhead fixed, even before the first attack or several
    // passes into a short loop. Discard only the scheduled lookahead.
    const now = this.context.currentTime
    const start = this.origin + this.position / this.speed
    const time = this.clock(now)
    const loop = this.loop
    const pass = loop ? passAt(time, loop) : 0
    const position = scorePosition(time, loop, this.duration)
    const notes = this.loopNotes ?? this.playNotes
    // The scheduler can be ahead by a whole loop, or behind after a stall.
    // Resume at the first unsounded note, including any missed attacks.
    const scheduled = pass === this.pass ? this.next : pass < this.pass ? notes.length : 0
    this.next = this.warmed = now + EPS < start ? 0 : Math.min(scheduled, atOrBefore(notes, position + EPS) + 1)
    this.pass = 0
    this.rate = speed
    this.position = position
    this.origin = Math.max(start, now) - position / speed
    const cutoff = loop ? this.origin + loop.end / speed : Infinity
    for (const active of this.voices) {
      if (!active.transport || active.stop <= now + EPS) continue
      if (active.when > now + EPS) {
        active.source.stop(now)
        this.voices.delete(active)
      } else if (active.end > now && active.note.end > position) {
        automate(active, this.origin, speed, cutoff, Math.max(active.when, now))
        active.source.stop(active.stop)
      } else if (active.stop > cutoff) {
        // A release already sounding must not bleed into a faster loop.
        active.dynamics.gain.setTargetAtTime(0, Math.max(now, cutoff - .005), .001)
        active.stop = cutoff
        active.source.stop(cutoff)
      }
    }
    this.tick()
  }

  halt() {
    this.generation++
    const transport = this.starting || this.playing
    this.starting = this.playing = false
    this.loopNotes = null
    clearInterval(this.timer)
    clearTimeout(this.warmup)
    // A typed note sounds before its page is drawn. Let that short tone ring.
    if (!transport) return
    for (const {source, dynamics, when} of this.voices) {
      const now = this.context.currentTime
      dynamics.gain.cancelScheduledValues(now)
      dynamics.gain.setTargetAtTime(0, now, .003)
      source.stop(when > now ? now : now + .02)
    }
    this.voices.clear()
  }

  pause() {
    this.position = this.time
    this.halt()
    this.report()
  }

  stop() {
    this.halt()
    this.position = this.loop?.start ?? 0
    this.report()
  }

  setLoop(first, last) {
    if (!this.score || this.disposed) return false
    const loop = loopRange(this.score, barNumber(first), barNumber(last))
    if (!loop) return false
    this.loop = loop
    this.seek(loop.start)
    return true
  }

  clearLoop() {
    if (!this.loop) return
    const position = this.time
    this.loop = null
    this.seek(position)
  }

  seek(seconds) {
    if (!Number.isFinite(seconds)) return
    if (this.loop && (seconds < this.loop.start || seconds >= this.loop.end)) this.loop = null
    const resume = this.playing || this.starting
    this.halt()
    this.position = clamp(seconds, 0, this.duration)
    this.report()
    if (resume && this.position < this.duration) {
      void this.play().catch(() => this.pause())
    }
  }

  seekBar(n) {
    n = barNumber(n)
    const bars = this.score?.bars
    const inside = this.loop && bars?.find(b => b.n === n && b.time >= this.loop.start && b.time < this.loop.end)
    const bar = inside || bars?.find(b => b.n === n)
    if (bar) this.seek(bar.time)
    return !!bar
  }

  setVolume(value) {
    if (!Number.isFinite(value)) return
    this.volume = clamp(value, 0, 1)
    if (this.master) this.master.gain.setTargetAtTime(this.volume, this.context.currentTime, .01)
  }

  dispose() {
    if (this.disposed) return
    this.disposed = true
    this.halt()
    this.loop = this.score = this.playNotes = this.bank = null
    void this.context?.close()
  }
}
