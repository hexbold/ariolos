'use strict'

const { EngineError } = require('./engine-process.cjs')
const { playback } = require('./engine.cjs')
const { durations, ticks, timed, flatten, setTimes, padding, writtenDuration, speller } = require('./rhythm.cjs')

function unsupported(message = 'Edit these voices in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}

const rests = new Map(durations.flatMap(base => ['', '.', '..'].map(dots =>
  [ticks(base + dots), 'r' + base + dots])))

// Use the actual written length (pickups, meter changes) and a tuplet's performed
// time with spacers. Staff instructions and nested groups need their own placement.
function branch(items) {
  return measureBranch(items, false)
}

function measureBranch(items, readOnly) {
  const rows = flatten(items, { tupletGraces: readOnly })
  if (!rows?.length) return
  const events = []
  for (const { item, tuplet } of rows) {
    if (readOnly && (item.type === 'grace' || item.type === 'ottava' ||
        (item.type === 'command' && item.name === 'tempo'))) continue
    if (item.type === 'command' && events.length && ['breathe', 'caesura'].includes(item.name)) continue
    const written = writtenDuration(item)
    if (!timed.has(item.type) || !written || (tuplet && written.durationTicks) ||
        item.tremolo === 0 || item.position || item.notes?.some(note => note.post?.some(m => !['fingering', 'tie'].includes(m.kind)))) return
    events.push({ data: { tuplet, ...written } })
  }
  setTimes(events)
  const length = events.at(-1)?.finish
  if (Number.isSafeInteger(length) && length > 0) return { rows, length, events }
}

const pathFor = (i, stream) => '/measures/' + i + '/bars/' + stream

// Read-only views keep parser /items/N positions. A tempo takes no beat or index
// but blocks edits that move notes, delete rests or rewrite a voice.
function musicForReading(items) {
  if (!items.some(item => item.type === 'tempo')) return items
  return items.map(item => item.type === 'tempo' ? { type: 'command', name: 'tempo' } : item)
}

// Only these branches leave the staff's clef context intact. An ottava
// within a single branch must not silently affect a later staff position.
function readableVoiceItems(items) {
  return Array.isArray(items) && !!flatten(musicForReading(items), { tupletGraces: true })?.every(({ item }) =>
    timed.has(item.type) || item.type === 'grace' ||
    (item.type === 'command' && ['breathe', 'caesura', 'tempo'].includes(item.name)))
}

// The engraving numbers timed events in source order across branches. A spacer
// takes an index without an anchor; a chord takes one, with a /hN per head. The
// single-voice reader gets branch-local addresses and unchanged file positions.
function voicesInBar(model, locations, i, stream) {
  return projectBranches(model, locations, i, stream, false)
}

function projectBranches(model, locations, i, stream, readOnly) {
  const measure = model.measures[i]
  const bar = measure?.bars[stream]
  if (!bar || bar.mode === 'drum' || bar.items?.length !== 1 || bar.items[0].type !== 'sim') return null
  const parts = bar.items[0].items
  if (![3, 5, 7].includes(parts.length)) return null
  const prefix = pathFor(i, stream)
  const result = []
  let offset = 0, length
  for (const [k, seq] of parts.entries()) {
    if (k % 2) {
      if (seq.type !== 'voice_sep') return null
      continue
    }
    if (seq.type !== 'seq') return null
    const items = readOnly ? musicForReading(seq.items) : seq.items
    const info = measureBranch(items, readOnly)
    // The engine also accepts shorter secondary voices. Do not silently fill
    // missing beats or change the overall duration of these passages.
    if (!info || (length && info.length !== length)) return null
    length = info.length
    const positions = new Map()
    for (const { path, item } of info.rows) {
      const actual = prefix + '/items/0/items/' + k + path
      if (item.type === 'grace') {
        for (const j of item.items.keys()) {
          const child = '/items/' + j
          const position = locations.get(actual + child)
          if (!position) return null
          positions.set(prefix + path + child, position)
        }
      }
      if (!timed.has(item.type)) continue
      const position = locations.get(actual)
      if (!position) return null
      positions.set(prefix + path, position)
      for (const h of item.notes?.keys() || []) {
        const head = locations.get(actual + '/notes/' + h)
        if (!head) return null
        positions.set(prefix + path + '/notes/' + h, head)
      }
    }
    result.push({
      voice: result.length + 1, offset, count: info.events.length, locations: positions,
      measure: { label: measure.label, bars: { [stream]: { ...bar, items } } },
      ...(readOnly && { readOnly: true }),
    })
    offset += info.events.length
  }
  return result
}

// Projects a verified bar for display and pitch-only edits. The logical index
// counts spacers but not graces; the engraving index counts every grace too.
function readVoicesInBar({ source, model, locations, eventsInBar }, i, stream, context = {}) {
  const parts = voicesInBar(model, locations, i, stream) ?? projectBranches(model, locations, i, stream, true)
  if (!parts) return null
  let graces = 0
  for (const part of parts) {
    part.events = eventsInBar(source, part.locations, part.measure, stream, i, { ...context }, false, true)
    if (!part.readOnly) continue
    if (part.events.length !== part.count) return null
    const rows = flatten(part.measure.bars[stream].items, { tupletGraces: true }).filter(row => timed.has(row.item.type))
    for (const [j, event] of part.events.entries()) {
      if (!event) {
        const { item } = rows[j]
        if (item.type !== 'skip' || item.post?.length) return null
        continue
      }
      if (!Number.isFinite(event.onset) || !Number.isFinite(event.finish)) return null
      // One missed ornament would shift the anchors of every later voice.
      const count = rows[j].graceGroup?.items.length ?? 0
      if ((event.grace?.tokens.length ?? 0) !== count) return null
      graces += count
      if (graces) event.data.engravingIndex = part.offset + j + graces
      event.data.voiceLimited = true
    }
  }
  return parts
}

// The parser gives leaf positions, not { } or << >> spans. Splice within the one
// definition line after checking its syntax, ignoring quoted or commented braces.
function delimiters(source, starts, stream, label) {
  const begin = source.lastIndexOf('\n', starts[0] - 1) + 1
  const end = source.indexOf('\n', starts[0])
  const line = source.slice(begin, end < 0 ? undefined : end)
  const mask = line.replace(/"(?:\\.|[^"\\])*"|%[^\r\n]*/g, s => ' '.repeat(s.length))
  const outer = /^[ \t]*([a-zA-Z]+)\.(\d+)[ \t]*=[ \t]*(\{.*\})[ \t]*\r?$/d.exec(mask)
  if (!outer || outer[1] !== stream || outer[2] !== label) unsupported()
  const [a, b] = outer.indices[3]
  const groups = []
  // Match just the branch braces, leaving any inner tuplet untouched.
  const level = starts.length === 1 ? 1 : 2
  let depth = 0, from, cursor = a, shape = ''
  for (const m of mask.matchAll(/[{}]/g)) {
    if (m[0] === '{') {
      if (++depth === level) from = m.index
    } else if (depth-- === level) {
      groups.push({ start: begin + from, end: begin + m.index + 1 })
      shape += mask.slice(cursor, from) + '{}'
      cursor = m.index + 1
    }
  }
  shape = (shape + mask.slice(cursor, b)).replace(/[ \t]/g, '')
  if (groups.length !== starts.length ||
      groups.some(({ start, end }, n) => !(start < starts[n] && starts[n] < end))) unsupported()
  if (shape !== (level === 1 ? '{}' : '{<<' + groups.map(() => '{}').join('\\\\') + '>>}')) unsupported()
  return { start: begin + a, end: begin + b, groups }
}

// A shorter group mid-bar has no whole-bar projection, so keep branches equal in
// length. Plain skips take native indices but get no printed rest or caret.
function selectedRests(current, offset, change) {
  const { stream, bar, index, end } = change
  const invalid = () => { throw new EngineError('invalid_edit', 'Select a continuous passage in a single bar and voice.') }
  if (end?.bar !== bar || (end.stream !== undefined && end.stream !== stream) ||
      !Number.isSafeInteger(end.index) || end.index < index) invalid()
  const first = index - offset, last = end.index - offset
  const leaves = current.rows.filter(row => timed.has(row.item.type))
  if (!leaves[last] ||
      leaves.slice(first, last + 1).some(row => row.item.type === 'skip' || row.item.alternating)) invalid()
  for (const [at, head] of [[first, change.head], [last, end.head]]) {
    if (head !== undefined && (!Number.isSafeInteger(head) || head < 0 ||
        head >= (leaves[at].item.notes?.length || 1))) invalid()
  }
  const start = current.events[first].onset, stop = current.events[last].finish
  const unspellable = () => unsupported('Choose a passage with writable start and end times.')
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(stop) || stop <= start ||
      current.length > 256 * 512) unspellable()
  const spell = speller(current.length, unspellable)
  const before = spell(start, 0).map(d => 's' + d)
  const visible = spell(stop - start, start).map(d => 'r' + d)
  const after = spell(current.length - stop, stop).map(d => 's' + d)
  return { music: [...before, ...visible, ...after].join(' '), index: before.length }
}

function wholeRests(current, index) {
  // Place an onset at the selected beat without copying notes. Inside a tuplet use
  // the group's start, since a fractional beat would need its own tuplet.
  const { length, events } = current
  const event = events[index]
  let beat = event.onset
  if (beat % 4 && event.data.tuplet) beat = events[event.data.tuplet.start].onset
  const split = beat > 0 && beat % 4 === 0 && length % 4 === 0
  const before = split ? padding(0, beat).trim() : ''
  const music = split ? before + padding(beat, length - beat) : rests.get(length) || padding(0, length).trim()
  return { music, index: before ? before.split(' ').length : 0 }
}

function editVoices(source, model, locations, i, change) {
  const { action, stream, bar: label, voice, index } = change || {}
  const measure = model.measures[i]
  if (!['addVoice', 'removeVoice'].includes(action) || !measure || measure.label !== label ||
      !model.streams.includes(stream) || !Number.isSafeInteger(index) || index < 0)
    throw new EngineError('invalid_edit', 'Choose an existing measure and staff.')
  const bar = measure.bars[stream]
  if (!bar || bar.mode === 'drum') unsupported()
  const voices = voicesInBar(model, locations, i, stream)
  const first = branch(voices ? voices[0].measure.bars[stream].items : bar.items)
  if (!first) unsupported()
  const count = voices?.length || 1
  const total = voices ? voices.at(-1).offset + voices.at(-1).count : first.events.length
  if (index >= total) throw new EngineError('invalid_edit', 'Unknown event in this measure.')
  const starts = voices ? voices.map(v => v.locations.values().next().value.at)
    : [locations.get(pathFor(i, stream) + first.rows[0].path)?.at]
  if (!starts.every(Number.isSafeInteger)) unsupported()
  const { start, end, groups } = delimiters(source, starts, stream, label)
  const focus = { stream, bar: label, index: 0, head: 0 }
  if (action === 'addVoice') {
    if (count === 4) unsupported('A staff can contain at most four voices.')
    const active = voices?.find(v => index >= v.offset && index < v.offset + v.count)
    const current = active ? branch(active.measure.bars[stream].items) : first
    const offset = active?.offset ?? 0
    const rest = change.end === undefined ? wholeRests(current, index - offset) : selectedRests(current, offset, change)
    const extra = ' \\\\ { ' + rest.music + ' }'
    const at = groups.at(-1).end
    const result = voices ? source.slice(0, at) + extra + source.slice(at)
      : source.slice(0, start) + '{ << ' + source.slice(start, end) + extra + ' >> }' + source.slice(end)
    focus.index = total + rest.index
    return { source: result, focus }
  }

  // Removing an inner branch would change the identity of every later voice.
  if (!voices || (voice !== undefined && voice !== count)) unsupported('Only the last voice can be removed.')
  const last = groups.at(-1)
  const items = voices.at(-1).measure.bars[stream].items
  const symbols = { rest: 'r', mrest: 'R', skip: 's' }
  const literal = items.map(item => {
    if (!symbols[item.type] || item.post?.length)
      unsupported('Only an empty voice without markings can be removed.')
    return symbols[item.type] + writtenDuration(item).duration
  }).join('')
  if (source.slice(last.start, last.end).replace(/[ \t]/g, '') !== '{' + literal + '}')
    unsupported('Only an empty voice without markings can be removed.')
  const result = count === 2 ? source.slice(0, start) + source.slice(groups[0].start, groups[0].end) + source.slice(end)
    : source.slice(0, groups.at(-2).end) + source.slice(last.end)
  return { source: result, focus }
}

// Changing a solo bar into simultaneous music can break a tie or slur
// to the next bar, even when the new voice contains only silent events.
async function checkVoicePlayback(source, candidate, signal) {
  try {
    const before = await playback(source, { signal })
    const after = await playback(candidate, { signal })
    if (!before.midi.equals(after.midi)) unsupported('Adding this voice would change playback.')
  } catch (error) {
    if (error.code === 'invalid_score') unsupported()
    throw error
  }
}

// Resolve engraved addresses (all voices in source order) before the single-voice
// edits. Projected bars still point at the source bytes. Blank measures interrupt
// voices 2–4 at a monophonic bar. A more complex voice is read only for edits at
// an existing attack; its zero-time commands never enter a rewrite.
function localEdit(change) {
  // A line only inserts or removes marks at existing onsets. Both the
  // original and any moved endpoint must resolve inside the same voice.
  if (change.action === 'range') return ['slur', 'phraseSlur', 'crescendo', 'decrescendo',
    'trillSpan', 'pedal'].includes(change.operation)
  return ['pitch', 'transpose', 'accidental', 'headFingering', 'fingering',
    'articulation', 'dynamic', 'text', 'harmony'].includes(change.action) &&
    ['end', 'moveStart', 'moveEnd', 'to', 'split', 'offset'].every(field => change[field] === undefined)
}

function projectVoice(model, locations, change, reader) {
  const { stream, index } = change
  const branches = new Map(), extended = new Map()
  const localOnly = reader && localEdit(change)
  for (const [j, measure] of model.measures.entries()) {
    const group = measure.bars[stream]?.items[0]
    if (group?.type !== 'sim') continue
    let voices = voicesInBar(model, locations, j, stream)
    if (!voices && localOnly && group.items.every(seq => seq.type === 'voice_sep' ||
        (seq.type === 'seq' && readableVoiceItems(seq.items)))) {
      voices = readVoicesInBar({ ...reader, model, locations }, j, stream)
      if (voices) extended.set(j, voices)
    }
    if (voices) branches.set(measure.label, voices)
    else if ([change, change.end, change.moveStart, change.moveEnd, change.to].some(point =>
      point?.bar === measure.label && (point.stream === undefined || point.stream === stream))) unsupported()
  }
  if (!branches.size) return { model, locations, change }
  const origin = branches.get(change.bar)
  const voice = origin ? origin.find(v => index >= v.offset && index < v.offset + v.count)?.voice : 1
  if (!voice) throw new EngineError('invalid_edit', 'Unknown event in this measure.')
  const positions = new Map(locations)
  const measures = model.measures.map(measure => {
    const voices = branches.get(measure.label)
    if (!voices && voice === 1) return measure
    const branch = voices?.[voice - 1]
    if (branch) for (const [key, pos] of branch.locations) positions.set(key, pos)
    const bar = branch?.measure.bars[stream] || { items: [] }
    return { ...measure, bars: { ...measure.bars, [stream]: bar } }
  })
  const local = point => {
    if (point?.stream !== undefined && point.stream !== stream) return point
    const voices = branches.get(point?.bar)
    if (!voices && voice === 1) return point
    const branch = voices?.[voice - 1]
    if (!branch || !Number.isSafeInteger(point.index) ||
        point.index < branch.offset || point.index >= branch.offset + branch.count)
      unsupported('Choose a target in the same voice.')
    return { ...point, index: point.index - branch.offset }
  }
  const request = { ...local(change) }
  for (const key of ['end', 'moveStart', 'moveEnd', 'to']) {
    if (request[key] !== undefined) request[key] = local(request[key])
  }
  const restore = focus => {
    const branch = focus.stream === stream && branches.get(focus.bar)?.[voice - 1]
    return branch ? { ...focus, index: focus.index + branch.offset } : focus
  }
  return { model: { ...model, measures }, locations: positions, change: request, restore, extended }
}

// Dynamics at simultaneous attacks share the same staff. Include grace
// groups in the read-only timeline without adding an extra beat.
function branchTiming(items) {
  return measureBranch(musicForReading(items), true)
}

module.exports = { localEdit, branchTiming, voicesInBar, readVoicesInBar, readableVoiceItems, musicForReading,
  editVoices, checkVoicePlayback, projectVoice, branch, delimiters }
