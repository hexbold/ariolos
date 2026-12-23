// Local MuseScore General HQ SF3. Its 'smpl' chunk holds separate Ogg streams,
// so Web Audio decodes only the samples the next few bars need.
const fourCC = (bytes, i) => String.fromCharCode(...bytes.subarray(i, i + 4))

function tables(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  const u16 = i => view.getUint16(i, true), u32 = i => view.getUint32(i, true)
  if (fourCC(bytes, 0) !== 'RIFF' || fourCC(bytes, 8) !== 'sfbk') throw Error('Invalid SoundFont')
  const offsets = {}
  function scan(start, end, top) {
    for (let i = start; i + 8 <= end;) {
      const id = fourCC(bytes, i), data = i + 8, size = u32(i + 4)
      if (data + size > end) throw Error('Truncated SoundFont')
      if (top && id === 'LIST') scan(data + 4, data + size, false)
      else offsets[id] = data
      i = data + size
      // Some SF3 releases omit the usual RIFF pad byte.
      if ((size & 1) && bytes[i] === 0) i++
    }
  }
  scan(12, bytes.length, true)
  const {phdr, inst, shdr, smpl} = offsets
  for (const id of ['phdr','pbag','pgen','inst','ibag','igen','shdr','smpl']) {
    if (!offsets[id]) throw Error('Incomplete SoundFont')
  }
  // The final header in each table is a sentinel. Preset and instrument
  // generators have the same encoding but different references (41 / 53).
  function readZones(preset) {
    const header = preset ? phdr : inst, stride = preset ? 38 : 22
    const bag = preset ? offsets.pbag : offsets.ibag
    const gen = preset ? offsets.pgen : offsets.igen
    const zones = new Map()
    for (let n = 0; n + 1 < u32(header - 4) / stride; n++) {
      const h = header + n * stride, pos = h + (preset ? 24 : 20)
      const key = preset ? u16(h + 22) * 128 + u16(h + 20) : n
      const local = []
      let global = {}
      for (let j = u16(pos); j < u16(pos + stride); j++) {
        const zone = {...global}
        for (let k = u16(bag + 4 * j); k < u16(bag + 4 * j + 4); k++) {
          zone[u16(gen + 4 * k)] = view.getInt16(gen + 4 * k + 2, true)
        }
        if (zone[preset ? 41 : 53] == null) global = zone
        else local.push(zone)
      }
      zones.set(key, local)
    }
    return zones
  }
  const samples = []
  for (let n = 0; n + 1 < u32(shdr - 4) / 46; n++) {
    const p = shdr + 46 * n + 20
    const from = smpl + u32(p), to = smpl + u32(p + 4)
    const rate = u32(p + 16)
    if (!rate || from >= to || to > smpl + u32(smpl - 4) || fourCC(bytes, from) !== 'OggS') {
      throw Error('Unsupported SoundFont sample')
    }
    samples.push({from, to, rate, root: bytes[p + 20], cents: view.getInt8(p + 21),
      loopStart: u32(p + 8) / rate, loopEnd: u32(p + 12) / rate})
  }
  return {presets: readZones(true), instruments: readZones(false), samples}
}

const inRange = (range, value) => range == null || ((range & 255) <= value && value <= (range >>> 8))
const matches = (z, note) => inRange(z[43], note.key) && inRange(z[44], note.velocity)
const seconds = timecents => 2 ** (timecents / 1200)

// A deliberately small subset of SF3 for the provisioned GM bank. Respect key
// and velocity layers, tuning, stereo pairs, sample loops and volume envelopes.
export class SampleBank {
  constructor(bytes, context) {
    this.bytes = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)
    this.context = context
    this.font = tables(this.bytes)
    this.cache = new Map()
    this.size = 0
    this.active = 0
    this.pending = []
    this.layers = new WeakMap()
  }

  voices(note) {
    if (this.layers.has(note)) return this.layers.get(note)
    const {presets, instruments, samples} = this.font
    const zones = presets.get(note.bank * 128 + note.program)
      ?? presets.get(note.drum ? 128 * 128 : note.program) ?? []
    const layers = []
    for (const p of zones) {
      if (!matches(p, note)) continue
      for (const inst of instruments.get(p[41]) ?? []) {
        if (!matches(inst, note)) continue
        const sample = samples[inst[53]]
        if (!sample) continue
        const value = (i, fallback = 0) => (inst[i] ?? fallback) + (p[i] ?? 0)
        const cents = (note.key - (inst[58] ?? sample.root)) * value(56, 100)
          + value(51) * 100 + value(52) + sample.cents
        const release = seconds(value(38, -12000))
        layers.push({
          sample, rate: 2 ** (cents / 1200), pan: value(17) / 500,
          gain: 10 ** (-Math.max(0, value(48)) / 500),
          offset: Math.max(0, value(0) + 32768 * value(4)) / sample.rate,
          loop: !!(inst[54] & 1) && sample.loopEnd > sample.loopStart,
          attack: Math.max(.001, Math.min(.25, seconds(value(34, -12000)))),
          release: Math.min(1.6, Math.max(.055, release * .75))
        })
      }
    }
    this.layers.set(note, layers)
    return layers
  }

  // Limit parallel decodes and evict least-recently-used PCM. Playing nodes
  // keep their own references until the end of their release.
  prepare(note) {
    return Promise.all(this.voices(note).map(({sample}) => {
      const entry = this.cache.get(sample)
      if (entry) {
        this.cache.delete(sample)
        this.cache.set(sample, entry)
        return entry.ready
      }
      const item = {}
      item.ready = new Promise(resolve => {
        this.pending.push(async () => {
          try {
            const data = this.bytes.subarray(sample.from, sample.to)
            const buffer = await this.context.decodeAudioData(new Uint8Array(data).buffer)
            item.buffer = buffer
            item.size = buffer.length * buffer.numberOfChannels * 4
            this.size += item.size
            if (this.size > 96 * 1024 * 1024) {
              for (const [key, old] of this.cache) {
                if (!old.buffer || key === sample) continue
                this.cache.delete(key)
                this.size -= old.size
                if (this.size <= 80 * 1024 * 1024) break
              }
            }
          } catch {
            // Browser without Vorbis support: use the built-in synth instead.
          } finally {
            resolve()
            this.active--
            this.pump()
          }
        })
      })
      this.cache.set(sample, item)
      this.pump()
      return item.ready
    }))
  }

  pump() {
    while (this.active < 4 && this.pending.length) {
      this.active++
      void this.pending.shift()()
    }
  }

  sources(note, elapsed) {
    const layers = this.voices(note)
    if (!layers.length || layers.some(l => !this.cache.get(l.sample)?.buffer)) return null
    const sources = []
    for (const layer of layers) {
      const {sample, rate} = layer
      const buffer = this.cache.get(sample).buffer
      const loopEnd = Math.min(sample.loopEnd, buffer.duration)
      const loop = layer.loop && loopEnd > sample.loopStart
      let offset = layer.offset + elapsed * rate
      if (loop && offset >= loopEnd) {
        offset = sample.loopStart + (offset - sample.loopStart) % (loopEnd - sample.loopStart)
      }
      if (offset >= buffer.duration) continue
      const source = this.context.createBufferSource()
      source.buffer = buffer
      source.playbackRate.value = rate
      if (loop) {
        source.loop = true
        source.loopStart = sample.loopStart
        source.loopEnd = loopEnd
      }
      sources.push({...layer, source, offset})
    }
    return sources
  }
}
