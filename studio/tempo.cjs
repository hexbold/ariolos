'use strict'

const { EngineError } = require('./engine-process.cjs')
const { focusAt } = require('./assembly.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')
const { ticks } = require('./rhythm.cjs')

const invalid = () => { throw new EngineError('invalid_edit', 'Choose a valid tempo, note value and label.') }
const unsupported = () => { throw new EngineError('unsupported_edit', 'Edit this tempo in score.ly.') }
const defaultTempo = { bpm: 60, unit: '4', label: '', explicit: false }

function valid({ bpm, unit, label }) {
  return Number.isSafeInteger(bpm) && bpm > 0 && bpm <= 0xffffffff &&
    typeof unit === 'string' && /^(?:1|2|4|8|16|32|64|128)\.{0,2}$/.test(unit) &&
    typeof label === 'string' && label.length <= 320 && label.isWellFormed() &&
    !/[\p{Cc}\p{Bidi_Control}\u2028\u2029\u200b\ufeff]/u.test(label) &&
    (!label || /[^\s\p{Default_Ignorable_Code_Point}]/u.test(label)) && Array.from(label).length <= 160
}

// Use the parser's decoded values and verify the literal at the matched
// assembly command. Do not truncate a tempo range or a text-only marking.
function read(source, row, command) {
  const { at, unit, text, bpm } = command
  if (!unit || unit.dots > 2 || bpm?.length !== 1 || !Number.isSafeInteger(at) || at < row.start || at >= row.end) return
  const info = { bpm: bpm[0], unit: String(unit.base) + '.'.repeat(unit.dots || 0), label: text ?? '', explicit: true }
  if (!valid(info)) return
  const token = /\\tempo([ \t]+)(?:("(?:\\[^\r\n]|[^"\\\r\n])*")([ \t]*))?(\d+\.*)([ \t]*=[ \t]*)(\d+)(?=\s|\\|%|$)/y
  token.lastIndex = at
  const match = token.exec(source)
  if (!match || token.lastIndex > row.end || match[4] !== info.unit || Number(match[6]) !== info.bpm) return
  try {
    if ((match[2] && JSON.parse(match[2])) !== text) return
  } catch { return }
  return { info, at, end: token.lastIndex, match }
}

function insideBar(item) {
  return item.type === 'tempo' || item.items?.some(insideBar) || (item.music && insideBar(item.music))
}

// The parser locates the notes around an inline tempo, not the tempo. Keep their
// paths, and keep the tempo a barrier for operations that move phrases.
function beatItems(items) {
  return items?.every(item => ['note', 'chord', 'rest', 'tempo'].includes(item.type))
}

function inlineTempos({ source, model, locations }, i, stream) {
  const measure = model.measures[i]
  const { eventsInBar } = require('./edit.cjs')
  const events = eventsInBar(source, locations, measure, stream, i, {}, true)
  const result = []
  let index = 0
  for (const command of measure.bars[stream].items) {
    if (command.type !== 'tempo') { index++; continue }
    const previous = events[index - 1], event = events[index]
    if (!previous || !event || !(event.onset > 0) || !Number.isSafeInteger(event.onset)) return
    const start = previous.end, end = event.start
    const masked = source.slice(start, end).replace(/%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"/g,
      token => ' '.repeat(token.length))
    const offset = masked.indexOf('\\tempo')
    if (masked.includes('"') || offset < 0 || offset !== masked.lastIndexOf('\\tempo')) return
    const found = read(source, { start, end }, { ...command, at: start + offset })
    if (!found || masked.slice(found.end - start).trim()) return
    result.push({ ...found, stream, index, onset: event.onset })
  }
  return result
}

function inherited({ bpm, unit }) {
  return { bpm, unit, label: '', explicit: false }
}

// Barline tempos live in the first assembly, inline marks in a staff's music. The
// engraver numbers marks per bar across all staves; MIDI has one tempo track.
function locate(context) {
  const { source, model } = context
  const assemblies = writtenAssemblies(context)
  if (!assemblies) return
  const first = model.streams[0]
  for (const [stream, rows] of assemblies) {
    if (stream !== first && rows.some(r => r.items.some(m => m.type === 'tempo'))) return
  }
  const rows = assemblies.get(first)
  const result = new Map()
  const linear = !model.tail.some(row => row.value?.type === 'lyrics' ||
    row.value?.items?.some(item => item.type === 'repeat'))
  let active = defaultTempo
  for (const [i, measure] of model.measures.entries()) {
    const row = rows[i]
    const commands = row.items.filter(m => m.type === 'tempo')
    if (commands.length > 1) return
    if (commands.length) {
      const found = read(source, row, commands[0])
      if (!found) return
      result.set(measure.label, found)
      active = inherited(found.info)
    } else {
      // The initial tempo precedes a rehearsal mark or pickup. Later time,
      // key and clef changes can remain immediately before the new tempo.
      const before = !i && row.items.find(m => m.type === 'mark' || m.kind === 'section_label' || m.type === 'partial')
      const at = before ? before.at : row.end
      if (!Number.isSafeInteger(at) || at < row.start || at > row.end || source[at] !== '\\') return
      result.set(measure.label, { info: { ...active }, at, end: at })
    }
    const beats = [], streams = new Set()
    for (const stream of model.streams) {
      const { mode, items } = measure.bars[stream]
      const readable = mode !== 'drum' && beatItems(items)
      // Placing a repeat around an existing inline mark must not disable
      // the barline controls. Only offer new edits on a linear timeline.
      if (linear && readable) streams.add(stream)
      if (!items.some(insideBar)) continue
      if (!readable) return
      const found = inlineTempos(context, i, stream)
      if (!found) return
      for (const mark of found) beats.push(mark)
    }
    beats.sort((a, b) => a.onset - b.onset)
    for (const [j, beat] of beats.entries()) {
      if (beat.onset === beats[j - 1]?.onset) return
      beat.info.anchor = 'm:' + measure.label + '/tempo.' + j
      active = inherited(beat.info)
    }
    Object.assign(result.get(measure.label), { beats, streams, i })
  }
  return result
}

// A synchronous note on another staff is not a second editable copy of
// this mark. There is only one printed symbol at that moment.
function beatSlot(row, event) {
  if (!event || !row?.streams.has(event.data.stream) || !Number.isSafeInteger(event.onset) || event.onset <= 0) return
  const { beats } = row
  let lo = 0, hi = beats.length
  while (lo < hi) {
    const m = (lo + hi) >>> 1
    if (beats[m].onset <= event.onset) lo = m + 1
    else hi = m
  }
  const prior = beats[lo - 1]
  if (prior?.onset === event.onset)
    return prior.stream === event.data.stream && prior.index === event.data.index ? prior : undefined
  return { info: inherited(prior?.info ?? row.info), at: event.start, end: event.start, onset: event.onset }
}

function eventTempo(row, event) {
  if (!row) return
  event.data.tempo = row.info
  const slot = beatSlot(row, event)
  if (slot) event.data.beatTempo = slot.info
  const span = event.data.sourceSpan
  if (!span) return
  // The printed barline tempo is shared by all staves. A part may keep
  // only the second staff, so retain the original command's address.
  if (row.match) span.tempo = { start: row.at, end: row.end }
  if (slot?.match) span.beatTempo = { start: slot.at, end: slot.end }
}

function tempoMap(context) {
  const result = new Map()
  for (const [bar, { info }] of locate(context) || []) result.set(bar, info)
  return result
}

function tempoAt(context) {
  return locate(context)?.get(context.bar)?.info ?? null
}

// A numeric tempo with a label such as "rit." can become a ramp. Check the MIDI
// changes at every boundary in this bar, including marks on other staves. The
// engine may omit an exactly redundant tempo.
async function verifyBeat(result, row, onset, info, signal) {
  const { playback } = require('./engine.cjs')
  const { parseMidi } = require('./renderer/player-midi.js')
  const fail = () => { throw new EngineError('unsupported_edit', 'Use a fixed, playable tempo at this beat.') }
  const { midi, bar_map } = await playback(result.source, { signal })
  const { timeline } = parseMidi(midi, bar_map)
  const bar = timeline?.bars[row.i]
  if (!bar || bar.measure !== row.i) fail()
  const { ppq, tempos } = timeline
  const expected = row.beats.filter(b => b.onset !== onset)
  if (info) expected.push({ onset, info })
  expected.sort((a, b) => a.onset - b.onset)
  expected.unshift({ onset: 0, info: row.info })
  let j = 0
  while (j + 1 < tempos.length && tempos[j + 1].tick <= bar.tick) j++
  for (const mark of expected) {
    const tick = bar.tick + mark.onset * ppq / 128
    if (!Number.isSafeInteger(tick) || tick >= bar.end || tempos[j + 1]?.tick < tick) fail()
    if (tempos[j + 1]?.tick === tick) j++
    // Ariolos truncates the MIDI tempo to whole microseconds per quarter.
    const micros = Math.floor(60000000 * 128 / (ticks(mark.info.unit) * mark.info.bpm))
    if (Math.round(tempos[j].secondsPerTick * ppq * 1e6) !== micros) fail()
  }
  if (tempos[j + 1]?.tick < bar.end) fail()
  return result
}

function editTempo(context) {
  const { source, model, change } = context
  if (change?.action !== 'tempo' || ![undefined, true, false].includes(change.remove) ||
      ![undefined, true, false].includes(change.atBeat)) invalid()
  const focus = focusAt(model, change)
  const row = locate(context)?.get(change.bar)
  let found = row
  if (change.atBeat) {
    if (!row?.streams.has(change.stream) || (change.voice !== undefined && change.voice !== 1)) unsupported()
    const { eventsInBar } = require('./edit.cjs')
    const events = eventsInBar(source, context.locations, model.measures[row.i], change.stream, row.i, {}, true)
    found = beatSlot(row, events[change.index])
  }
  if (!found) unsupported()
  const { info, at, end, match } = found
  const finish = (source, changed) => change.atBeat
    ? verifyBeat({ source, focus }, row, found.onset, changed, context.signal) : { source, focus }
  if (change.remove) {
    if (['bpm', 'label', 'unit'].some(key => change[key] !== undefined)) invalid()
    if (!match) {
      if (change.atBeat) invalid()
      throw new EngineError('invalid_edit', 'This measure has no tempo marking.')
    }
    // Drop a single separator, never indentation, a newline or a comment.
    const after = source[end] === ' ' && !(change.atBeat && /[A-Za-z]/.test(source[at - 1]))
    const before = !after && source[at - 1] === ' ' && /\S/.test(source[at - 2]) && /[\r\n]/.test(source[end])
    return finish(source.slice(0, at - Number(before)) + source.slice(end + Number(after)))
  }
  const { bpm, unit, label = info.label } = change
  if (!valid({ bpm, unit, label })) invalid()
  const quoted = match && label === info.label ? match[2] : label && JSON.stringify(label)
  const title = quoted ? quoted + (match?.[3] ?? ' ') : ''
  const number = match && bpm === info.bpm ? match[6] : String(bpm)
  const token = '\\tempo' + (match?.[1] ?? ' ') + title + unit + (match?.[5] ?? ' = ') + number
  return finish(source.slice(0, at) + token + (match ? '' : ' ') + source.slice(end), { unit, bpm })
}

module.exports = { tempoAt, tempoMap, editTempo, tempoTimeline: locate, eventTempo, beatItems, insideBar }
