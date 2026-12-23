// Standard MIDI files emitted by Ariolos use PPQ and one tempo track. Merge
// before applying the pedals: both piano staves can share a channel.
function invalid() {
  throw new Error('Ungültige oder nicht unterstützte MIDI-Datei.')
}

export function atOrBefore(rows, time) {
  let lo = 0, hi = rows.length
  while (lo < hi) {
    const mid = (lo + hi) >>> 1
    if (rows[mid].time <= time) lo = mid + 1
    else hi = mid
  }
  return lo - 1
}

function eventsOf(bytes) {
  if (!(bytes instanceof Uint8Array)) bytes = new Uint8Array(bytes)
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  if (bytes.length < 14 || view.getUint32(0) !== 0x4d546864 ||
      view.getUint32(4) < 6 || view.getUint16(8) > 1) invalid()
  const tracks = view.getUint16(10), ppq = view.getUint16(12)
  if (!tracks || !ppq || (ppq & 0x8000)) invalid()
  const events = []
  let offset = 8 + view.getUint32(4), endTick = 0
  for (let t = 0; t < tracks; t++) {
    if (offset + 8 > bytes.length || view.getUint32(offset) !== 0x4d54726b) invalid()
    let pos = offset + 8, tick = 0, running = 0, port = 0
    offset = pos + view.getUint32(offset + 4)
    if (offset > bytes.length) invalid()
    function byte() {
      if (pos >= offset) invalid()
      return bytes[pos++]
    }
    function vlq() {
      let n = 0
      for (let i = 0; i < 4; i++) {
        const b = byte()
        n = n * 128 + (b & 127)
        if (!(b & 128)) return n
      }
      invalid()
    }
    while (pos < offset) {
      tick += vlq()
      if (events.length > 1_000_000) invalid()
      if (bytes[pos] >= 128) running = byte()
      if (!running) invalid()
      if (running >= 0xf0) {
        if (![0xf0, 0xf7, 0xff].includes(running)) invalid()
        const kind = running === 0xff ? byte() : null
        running = 0
        const len = vlq()
        if (pos + len > offset) invalid()
        if (kind === 0x2f) break
        if (kind === 0x21 && len === 1) port = bytes[pos]
        if (kind === 0x51 && len === 3) {
          const tempo = (bytes[pos] << 16) | (bytes[pos + 1] << 8) | bytes[pos + 2]
          if (tempo) events.push({tick, tempo})
        }
        if (kind === 0x58 && len >= 2 && bytes[pos] && bytes[pos + 1] <= 7) {
          events.push({tick, meter: ppq * 4 * bytes[pos] / (2 ** bytes[pos + 1])})
        }
        pos += len
      } else {
        const type = running >>> 4, channel = port * 16 + (running & 15)
        const a = byte(), b = type === 12 || type === 13 ? 0 : byte()
        if (a > 127 || b > 127) invalid()
        events.push({tick, type, channel, a, b})
      }
    }
    endTick = Math.max(endTick, tick)
  }
  events.sort((a, b) => a.tick - b.tick)
  return {events, ppq, endTick}
}

function makeChannel() {
  return {
    program: 0, bank: 0, pedal: false, sostenuto: false, open: new Set(),
    volume: 100, expression: 127, pan: 0, bend: 0,
    controls: [{time: 0, gain: 1, pan: 0, bend: 0}]
  }
}

function control(ch, a, b, time) {
  switch (a) {
    case 0: ch.bank = b; return
    case 7: ch.volume = b; break
    case 10: ch.pan = (b - 64) / 64; break
    case 11: ch.expression = b; break
    case 64: ch.pedal = b >= 64; return
    case 66:
      if (ch.sostenuto !== (b >= 64)) {
        ch.sostenuto = b >= 64
        for (const note of ch.open) note.held = ch.sostenuto && note.down
      }
      return
    case 120: case 123:
      for (const note of ch.open) note.down = false
      return
    case 121:
      ch.pedal = ch.sostenuto = false
      for (const note of ch.open) note.held = false
      ch.expression = 127
      ch.bend = 0
      break
    case 'pitch': ch.bend = (b - 8192) * 200 / 8192; break
    default: return
  }
  const gain = (ch.volume / 100 * ch.expression / 127) ** 2
  ch.controls.push({time, gain, pan: ch.pan, bend: ch.bend})
}

export function parseMidi(bytes, barMap) {
  const {events, ppq, endTick} = eventsOf(bytes)
  const channels = new Map(), notes = []
  // The engine's played order is authoritative for pickups and repeats.
  const provided = barMap?.bars
  const bars = Array.isArray(provided) && provided.length <= 100_000 && !provided.includes(undefined) &&
    provided.every((b, i) => Number.isInteger(b?.n) && Number.isFinite(b.seconds) && b.seconds >= 0 &&
      (!i || b.seconds >= provided[i-1].seconds))
    ? provided.map(b => ({time: b.seconds, n: b.n})) : []
  const inferBars = !bars.length
  let meter = ppq * 4, nextBar = 0, secondsPerTick = .5 / ppq, tick = 0, seconds = 0
  // Keep the unfolded tick intervals separate from the display bar numbers.
  // Only an engine bar map can identify a written measure on repeated passes.
  const timeline = !inferBars && (barMap.ppq == null || barMap.ppq === ppq) &&
    provided.at(-1).end_tick === (barMap.duration_ticks ?? endTick) &&
    provided.every((b, i) => Number.isSafeInteger(b.measure) && b.measure >= 0 &&
      b.tick === (i ? provided[i-1].end_tick : 0) &&
      Number.isSafeInteger(b.end_tick) && b.end_tick > b.tick && b.end_tick <= endTick)
    ? {ppq, bars: provided.map(b => ({measure: b.measure, tick: b.tick, end: b.end_tick})),
      tempos: [{tick, seconds, secondsPerTick}]} : null
  function advance(target) {
    if (inferBars) {
      while (nextBar < target) {
        if (bars.length >= 100_000) invalid()
        bars.push({n: bars.length + 1, time: seconds + (nextBar - tick) * secondsPerTick})
        nextBar += meter
      }
    }
    seconds += (target - tick) * secondsPerTick
    tick = target
  }
  for (const event of events) {
    advance(event.tick)
    if (event.tempo) {
      secondsPerTick = event.tempo / 1e6 / ppq
      timeline?.tempos.push({tick, seconds, secondsPerTick})
      continue
    }
    if (event.meter) { meter = event.meter; nextBar = tick; continue }
    const {type, channel, a, b} = event
    if (!channels.has(channel)) channels.set(channel, makeChannel())
    const ch = channels.get(channel)
    if (type === 12) ch.program = a
    else if (type === 14) control(ch, 'pitch', a + b * 128, seconds)
    else if (type === 9 && b) {
      if (ch.open.size >= 1024) invalid()
      const drum = channel % 16 === 9
      const note = {time: seconds, channel, key: a, velocity: b, program: ch.program,
        bank: drum ? 128 : ch.bank, drum, controls: ch.controls, down: true}
      ch.open.add(note)
      notes.push(note)
    } else if (type === 8 || type === 9 || type === 11) {
      if (type === 11) {
        control(ch, a, b, seconds)
        if (![64, 66, 120, 121, 123].includes(a)) continue
      } else {
        for (const note of ch.open) {
          if (note.down && note.key === a) { note.down = false; break }
        }
      }
      for (const note of ch.open) {
        if ((type === 11 && a === 120) || (!note.down && !note.held && !ch.pedal)) {
          note.end = seconds
          ch.open.delete(note)
        }
      }
    }
  }
  advance(endTick)
  const duration = Math.max(seconds, Number.isFinite(barMap?.duration_seconds) ? barMap.duration_seconds : 0)
  for (const note of notes) note.end ??= duration
  return {duration, bars, notes: notes.filter(note => note.end > note.time), timeline}
}

// Resolve a single staff's chord symbols in played order. A bad address,
// duplicate attack or incomplete map disables the entire accompaniment.
export function harmonyNotes(score, points) {
  const limit = 100_000
  if (!Array.isArray(points) || points.length > limit) return null
  if (!points.length) return []
  if (!score?.timeline) return null
  const {bars, ppq, tempos} = score.timeline
  const groups = new Map()
  for (const point of points) {
    if (!point || !Number.isSafeInteger(point.measure) || point.measure < 0 ||
        !Number.isFinite(point.onset) || point.onset < 0 ||
        !Array.isArray(point.keys) || point.keys.length > 12) return null
    const {measure, onset, keys} = point
    for (const key of keys) if (!Number.isInteger(key) || key < 0 || key > 127) return null
    if (new Set(keys).size !== keys.length) return null
    if (!groups.has(measure)) groups.set(measure, [])
    groups.get(measure).push({offset: Math.round(onset * ppq / 128), keys})
  }
  for (const group of groups.values()) group.sort((a, b) => a.offset - b.offset)

  const notes = [], seen = new Set()
  const controls = [{time: 0, gain: .65, pan: 0, bend: 0}]
  let tempo = 0, previous = -1, attacks = 0, time = 0, held = []
  function release(end) {
    for (const key of held) notes.push({time, end, key, velocity: 50, program: 0,
      bank: 0, drum: false, controls, harmony: true})
    held = []
  }
  // Ritardandi and fermatas can introduce multiple changes inside a bar.
  // Walk the same tempo events as the melody, including changes on a beat.
  function secondsAt(tick) {
    while (tempos[tempo + 1]?.tick <= tick) tempo++
    const change = tempos[tempo]
    return change.seconds + (tick - change.tick) * change.secondsPerTick
  }
  for (const bar of bars) {
    if (bar.measure <= previous) release(secondsAt(bar.tick))
    previous = bar.measure
    const group = groups.get(bar.measure)
    if (!group) continue
    seen.add(bar.measure)
    let last = -1
    for (const {offset, keys} of group) {
      attacks += Math.max(keys.length, 1)
      if (attacks > limit || offset <= last || bar.tick + offset >= bar.end) return null
      last = offset
      const start = secondsAt(bar.tick + offset)
      release(start)
      time = start
      held = keys
    }
  }
  if (seen.size !== groups.size) return null
  release(score.duration)
  return notes
}
