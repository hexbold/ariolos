'use strict'

const { EngineError } = require('./engine-process.cjs')
const { linearAssemblies } = require('./assembly.cjs')
const { readVoicesInBar } = require('./voices.cjs')
const { flatten, timed, ticks } = require('./rhythm.cjs')
const { sound } = require('./tie-chain.cjs')

const kinds = new Set(['grace', 'acciaccatura', 'appoggiatura', 'slashedGrace'])
const pitchToken = /^[a-g](?:s{1,2}|f{1,2})?(?:'{1,6}|,{1,3})?$/
const durationToken = /^(?:1|2|4|8|16|32|64|128)\.{0,2}$/
const invalid = message => { throw new EngineError('invalid_edit', message) }
const unsupported = () => { throw new EngineError('unsupported_edit', 'Edit this grace group in score.ly.') }

function spaces(source, at) {
  while (source[at] === ' ' || source[at] === '\t') at++
  return at
}

function plainNote(item) {
  const { step, alter, octave } = item.pitch || {}
  const { base, dots = 0 } = item.dur || {}
  if (item.type !== 'note' || item.post?.length || item.tremolo !== undefined || item.accidental ||
      item.position || item.dur?.scale || !Number.isInteger(alter) || Math.abs(alter) > 2 ||
      !Number.isInteger(octave) || octave < 0 || octave > 9 || !Number.isInteger(base) ||
      !Number.isInteger(dots) || dots < 0 || dots > 2) return
  const pitch = step + (alter > 0 ? 's' : 'f').repeat(Math.abs(alter)) +
    (octave >= 3 ? "'".repeat(octave - 3) : ','.repeat(3 - octave))
  const duration = String(base) + '.'.repeat(dots)
  if (pitchToken.test(pitch) && durationToken.test(duration)) return { pitch, duration }
}

// Only grace notes have parser locations. Match every byte from the command to
// the principal note; never swallow a clef, ottava, comment or fingering.
function readGroup({ source, locations, pointer, event, graceGroup }, spacing) {
  const { kind, items, type } = graceGroup || {}
  if (type !== 'grace' || !kinds.has(kind) || !Array.isArray(items) || !items.length || items.length > 16 ||
      !event?.tokens?.length || !Number.isSafeInteger(event.start)) return null
  if (event.data.tuplet && !/^\/measures\/\d+\/bars\/[^/]+\/items\/\d+\/items\/\d+$/.test(pointer)) return null
  const at = index => locations.get(pointer + '/items/' + index)?.at
  const first = at(0)
  if (!Number.isSafeInteger(first) || first < 0 || first >= event.start) return null
  const start = source.lastIndexOf('\\', first)
  if (start < 0 || !source.startsWith('\\' + kind, start)) return null
  let end = start + kind.length + 1
  const brace = spaces(source, end)
  if (source[brace] !== '{') return null
  const notes = [], tokens = []
  for (const [j, item] of items.entries()) {
    const note = plainNote(item)
    const position = spaces(source, j ? end : brace + 1)
    if (!note || position !== at(j) || !source.startsWith(note.pitch, position)) return null
    const afterPitch = position + note.pitch.length
    const durationAt = spaces(source, afterPitch)
    if (!source.startsWith(note.duration, durationAt)) return null
    if (spacing) spacing.push({ before: source.slice(end, position), gap: source.slice(afterPitch, durationAt) })
    end = durationAt + note.duration.length
    notes.push(note)
    tokens.push({ at: position, pitch: item.pitch })
  }
  const close = spaces(source, end)
  if (source[close] !== '}' || spaces(source, close + 1) !== event.start) return null
  if (spacing) spacing.push({ tail: source.slice(end, close + 1) })
  return { kind, notes, tokens, start, end: close + 1 }
}

function graceAt(context) {
  return readGroup(context)
}

const timedRows = items => flatten(items, { tupletGraces: true })?.filter(row => timed.has(row.item.type))

// A spacer is a real break in a voice. Only treat a missing event as a
// spacer when the native parser confirms it, including in adjacent bars.
function voiceParts(context, i, stream) {
  const parts = readVoicesInBar(context, i, stream)
  if (!parts) unsupported()
  for (const part of parts) {
    if (part.events.length !== part.count) unsupported()
    if (part.events.every(Boolean)) continue
    const rows = timedRows(part.measure.bars[stream].items)
    if (rows?.length !== part.count) unsupported()
    for (const [j, event] of part.events.entries()) {
      if (!event && (rows[j].item.type !== 'skip' || rows[j].item.post?.length)) unsupported()
    }
  }
  return parts
}

// Inserting or removing a grace would retarget an incoming glissando.
// A tie can also acquire an unintended same-pitch grace as its endpoint.
function guardIncoming(context) {
  const { source, model, locations, i, events, focus, eventsInBar, branch } = context
  const { stream, index } = focus
  let previous
  if (index) previous = events[index - 1]
  else {
    if (!branch && !linearAssemblies({ source, model, locations })?.has(stream)) unsupported()
    if (!i) return
    const measure = model.measures[i - 1]
    if (branch && measure.bars[stream].items.some(item => item.type === 'sim')) {
      // The number of notes in preceding voices can change at each bar.
      // Follow the voice number, never the global index of its last note.
      const parts = voiceParts(context, i - 1, stream)
      previous = parts[branch.voice - 1]?.events.at(-1)
    } else {
      previous = eventsInBar(source, locations, measure, stream, i - 1, {}, !!branch, true).at(-1)
      if (!previous) unsupported()
    }
  }
  if (!previous && branch) return
  if (!previous) unsupported()
  if (previous.data.tied || previous.tokens.some(note => note.tied) ||
      previous.post.some(mark => mark.kind === 'command' && mark.name === 'glissando'))
    throw new EngineError('unsupported_edit', 'Remove the incoming tie or glissando first.')
}

// At 960 PPQ the grace group gets at most half the principal's time.
// Preserve a separate MIDI attack for every repeated pitch.
function graceLimit({ duration, tuplet }) {
  if (!tuplet) return 16
  const { actual, normal } = tuplet
  return Math.min(16, Math.floor(ticks(duration) * 960 * normal / (128 * actual * 2)))
}

function editGrace(context) {
  const { source, model, locations, i, event, events, change, focus } = context
  const { kind, notes, remove } = change
  if (change.action !== 'grace' || change.to !== undefined || change.markIndex !== undefined ||
      ![undefined, false, true].includes(remove) || (remove && (kind !== undefined || notes !== undefined)))
    invalid('Choose a grace group.')
  if (!remove) {
    if (!kinds.has(kind) || !Array.isArray(notes) || !notes.length || notes.length > 16)
      invalid('Choose a grace style and one to sixteen notes.')
    for (const note of notes) {
      if (typeof note?.pitch !== 'string' || !pitchToken.test(note.pitch) ||
          typeof note.duration !== 'string' || !durationToken.test(note.duration))
        invalid('Choose a pitch and duration for each grace note.')
    }
  }
  if (!event.tokens.length) invalid('Select at least one pitched note.')
  const items = (context.branch?.measure ?? model.measures[i]).bars[focus.stream].items
  // Event indices count only principal beats, while parser paths count
  // every group and command inside the tuplet. Match both before splicing.
  const rows = timedRows(items)
  const row = rows?.[focus.index]
  if (!row || row.item !== event.item || events[focus.index] !== event || !!row.tuplet !== !!event.data.tuplet) unsupported()
  if (row.tuplet) {
    if (!Number.isFinite(event.finish) || (!context.branch && !linearAssemblies(context)?.has(focus.stream))) unsupported()
    if (!remove && notes.length > graceLimit(event.data)) invalid('Choose fewer grace notes for this short tuplet note.')
    if (!remove && notes.some(n => 48 + sound(n.pitch) > 127)) invalid('Choose a pitch and duration for each grace note.')
  }
  const spacing = []
  const group = row.graceGroup
  let start = event.start, end = start
  if (group) {
    const pointer = '/measures/' + i + '/bars/' + focus.stream + group.path
    const read = readGroup({ source, locations: context.branch?.locations ?? locations, pointer, event, graceGroup: group }, spacing)
    if (!read || read.start !== event.grace?.start || read.end !== event.grace.end) unsupported()
    start = read.start
    end = read.end
  } else if (event.grace) unsupported()
  else if (remove) invalid('This note has no grace group.')
  const previous = rows[focus.index - 1]?.item
  if (!row.tuplet || previous?.type !== 'skip' || previous.post?.length) guardIncoming(context)

  let text = ''
  if (remove) {
    if (source.slice(end, event.start) === ' ') end++
    // Compact input can otherwise turn \p\grace{d8}e4 into \pe4.
    if (/[A-Za-z]/.test(source[start - 1] || '') && /^[a-g]$/.test(source[end])) text = ' '
  } else {
    // Reuse the original wrapper and per-note whitespace on edits. Newly
    // added notes get a single separating space and an explicit duration.
    text = '\\' + kind
    for (const [n, note] of notes.entries()) {
      text += (spacing[n]?.before ?? (n ? ' ' : ' { ')) + note.pitch + (spacing[n]?.gap ?? '') + note.duration
    }
    text += spacing.at(-1)?.tail ?? ' } '
  }
  // The focus counts principal events. Native engraving indices also
  // count each grace head and are refreshed by the caller after parsing.
  return { source: source.slice(0, start) + text + source.slice(end), focus }
}

// A grace plays in at most half its principal's time. An attack on the same MIDI
// key in another voice can split a held note or mask the grace. Later entries
// need no pitch restriction.
function graceEnd(event, notes) {
  const written = notes.reduce((sum, n) => sum + ticks(n.duration), 0)
  return event.onset + Math.min((event.finish - event.onset) / 2, written)
}

function guardUnisons(parts, branch, event, notes) {
  const principal = new Set(event.data.pitches.map(sound))
  const keys = new Set(principal)
  for (const { pitch } of notes) {
    const key = sound(pitch)
    if (48 + key < 0 || 48 + key > 127) invalid('Choose a pitch and duration for each grace note.')
    keys.add(key)
  }
  const end = graceEnd(event, notes)
  for (const part of parts) {
    if (part === branch) continue
    for (const other of part.events) {
      if (!other || other.finish <= event.onset || other.onset > end) continue
      // The final grace ends at the boundary, but the delayed principal
      // can start exactly there and merge with the other voice's attack.
      const active = other.onset === end ? principal : keys
      const group = other.grace?.notes
      if (other.data.pitches.some(p => active.has(sound(p))) ||
          (group && graceEnd(other, group) > event.onset && group.some(n => active.has(sound(n.pitch)))))
        throw new EngineError('unsupported_edit', 'A grace note or its principal would overlap the same pitch in another voice.')
    }
  }
}

// A repitch must not create a collision that inserting the grace would reject.
// Check only newly sounding pitches, also continuations in other bars.
function guardVoicePitches(context, original, stream) {
  for (const [i, before] of original) {
    const after = voiceParts(context, i, stream)
    for (const [v, part] of after.entries()) {
      if (part.count !== before[v]?.count) unsupported()
      for (const [j, event] of part.events.entries()) {
        if (!event) continue
        const old = before[v].events[j]?.data.pitches
        if (!old) unsupported()
        const added = event.data.pitches.map(sound).filter(k => !old.some(p => sound(p) === k))
        if (!added.length) continue
        for (const other of after) {
          if (other === part) continue
          for (const peer of other.events) {
            if (!peer || peer.finish <= event.onset || event.finish <= peer.onset) continue
            const grace = peer.grace?.notes
            const peerEnd = grace ? graceEnd(peer, grace) : null
            const delayed = (event.grace && peer.onset <= graceEnd(event, event.grace.notes)) ||
              (grace && event.onset <= peerEnd)
            if ((delayed && peer.data.pitches.some(p => added.includes(sound(p)))) ||
                (grace && event.onset < peerEnd && grace.some(n => added.includes(sound(n.pitch)))))
              throw new EngineError('unsupported_edit', 'A grace note or its principal would overlap the same pitch in another voice.')
          }
        }
      }
    }
  }
}

function editVoiceGrace(context) {
  const { model, i, change } = context
  const { stream, bar, index, head = 0 } = change
  if (model.measures[i]?.label !== bar || !model.streams.includes(stream) ||
      !Number.isSafeInteger(index) || index < 0 || !Number.isSafeInteger(head) || head < 0)
    invalid('Choose an event in the current score.')
  if (!linearAssemblies(context)?.has(stream)) unsupported()
  const parts = voiceParts(context, i, stream)
  const branch = parts.find(p => index >= p.offset && index < p.offset + p.count)
  if (!branch) invalid('Unknown event in this measure.')
  const local = index - branch.offset
  const event = branch.events[local]
  if (!event || event.data.index !== local || event.data.alternating || !Number.isFinite(event.finish)) unsupported()
  if (head >= Math.max(1, event.tokens.length)) invalid('Unknown note in this chord.')
  const focus = { stream, bar, index, head }
  const result = editGrace({ ...context, branch, event, events: branch.events, focus: { ...focus, index: local } })
  if (!change.remove) guardUnisons(parts, branch, event, change.notes)
  return { source: result.source, focus }
}

module.exports = { graceAt, graceLimit, editGrace, editVoiceGrace, guardVoicePitches }
