'use strict'

// Audio of the supplied sound bank: chooses samples and levels as the live player does.
// The engine decodes and mixes them.

const { open } = require('node:fs/promises')
const { createHash } = require('node:crypto')
const { parseMidi, atOrBefore } = require('./renderer/player-midi.js')
const { SampleBank } = require('./renderer/player-samples.js')
const { MiB, EngineError } = require('./engine-process.cjs')

const rate = 44100
const maxFrames = Math.floor((128 * MiB - 44) / 4)
const bankHash = '59808788ee5d6e1b908f2b5ec717aba529c96973903c68139a35835f6db8d511'
const tooLong = () => { throw new EngineError('midi_too_long', 'Audio export is too large. Export a shorter section.') }

async function readBank(file) {
  const handle = await open(file, 'r')
  try {
    const stat = await handle.stat()
    if (stat.isFile() && stat.size === 85881707) {
      const bytes = await handle.readFile()
      if (createHash('sha256').update(bytes).digest('hex') === bankHash) return new SampleBank(bytes)
    }
    throw new EngineError('soundfont_missing', 'The sound bank is damaged. Run npm run fetch:sounds in studio/ again.')
  } finally { await handle.close() }
}

// Outside an instrument's sampled range retain its timbre by transposing
// the nearest available zone. Drum keys never substitute other instruments.
function layers(bank, note) {
  const exact = bank.voices(note)
  if (exact.length || note.drum) return exact
  // The quietest piano layer starts at velocity 3. Keep the actual incoming
  // velocity for amplitude even when selecting that layer for velocities 1–2.
  const velocity = Math.max(3, note.velocity)
  for (let distance = 0; distance < 128; distance++) {
    for (const key of [note.key - distance, note.key + distance]) {
      if (key < 0 || key > 127) continue
      const found = bank.voices({ ...note, velocity, key })
      if (found.length) return found.map(v => ({ ...v, rate: v.rate * 2 ** ((note.key - key) / 12) }))
    }
  }
  throw new EngineError('synth_failed', 'No sample available for MIDI program ' + (note.program + 1))
}

// One record per player layer. Each controller segment ends at an absolute
// sample frame. Continue the last settings through the release of the note.
function voiceRecord(note, layer, start, end, release) {
  const { sample, rate: speed } = layer
  const controls = note.controls
  const first = Math.max(0, atOrBefore(controls, note.time))
  const last = Math.max(first, atOrBefore(controls, note.end - 1e-8))
  const count = last - first + 1
  if (count > 100000) tooLong()
  const record = Buffer.alloc(32 + count * 16)
  const fields = [start, end, release, Math.round(layer.attack * rate),
    Math.round(layer.offset * sample.rate), layer.loop ? Math.round(sample.loopStart * sample.rate) : 0,
    layer.loop ? Math.round(sample.loopEnd * sample.rate) : 0, count]
  fields.forEach((value, i) => record.writeUInt32LE(value, i * 4))
  const level = layer.gain * .58 * (note.velocity / 100) ** 1.6
  for (let i = first; i <= last; i++) {
    const c = controls[i], pos = 32 + (i - first) * 16
    const through = i === last ? end + release : Math.min(end, Math.round(controls[i + 1].time * rate))
    const angle = Math.min(2, Math.max(0, c.pan + layer.pan + 1)) * Math.PI / 4
    record.writeUInt32LE(through, pos)
    record.writeFloatLE(speed * sample.rate / rate * 2 ** (c.bend / 1200), pos + 4)
    record.writeFloatLE(level * c.gain * Math.cos(angle), pos + 8)
    record.writeFloatLE(level * c.gain * Math.sin(angle), pos + 12)
  }
  return record
}

async function renderPCM(ctx, midi, file) {
  ctx.signal?.throwIfAborted()
  const { duration, notes } = parseMidi(midi)
  let frames = Math.max(1, Math.ceil(duration * rate))
  if (frames > maxFrames || notes.length > 100000) tooLong()
  const bank = await readBank(file)
  const groups = new Map()
  let size = 0
  for (const note of notes) {
    const start = Math.round(note.time * rate), end = Math.max(start + 1, Math.round(note.end * rate))
    for (const layer of layers(bank, note)) {
      const release = Math.max(1, Math.round(layer.release * rate))
      frames = Math.max(frames, end + release)
      if (frames > maxFrames) tooLong()
      const voice = voiceRecord(note, layer, start, end, release)
      size += voice.length
      if (size > 32 * MiB) tooLong()
      if (!groups.has(layer.sample)) groups.set(layer.sample, [])
      groups.get(layer.sample).push(voice)
    }
  }
  // Send only verified, referenced Ogg streams. Grouping by sample means
  // the engine decodes each stream once and retains only one at a time.
  const header = Buffer.alloc(12)
  header.write('AOS1')
  header.writeUInt32LE(frames, 4)
  header.writeUInt32LE(groups.size, 8)
  const chunks = [header]
  for (const [{ from, to }, voices] of groups) {
    const group = Buffer.alloc(8)
    group.writeUInt32LE(to - from, 0)
    group.writeUInt32LE(voices.length, 4)
    chunks.push(group, bank.bytes.subarray(from, to))
    for (const voice of voices) chunks.push(voice)
  }
  ctx.signal?.throwIfAborted()
  const pcm = await ctx.run(['audio', 'mix'], Buffer.concat(chunks), { max: frames * 4, timeout: 240000 })
  if (pcm.length !== frames * 4) throw new EngineError('synth_failed', 'Incomplete stereo audio.')
  return pcm
}

module.exports = { renderPCM }
