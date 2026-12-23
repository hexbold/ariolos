'use strict'

const { EngineError } = require('./engine-process.cjs')
const { separate } = require('./chord-heads.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported(message = 'Each tie needs one matching pitch in the next note or chord.') {
  throw new EngineError('unsupported_edit', message)
}

// Tie by written name and octave. The MIDI renderer cannot distinguish
// two unisons within a chord, even if they have different spellings.
function heads(event) {
  const result = new Map(), sounds = new Map()
  for (const [head, name] of event.data.pitches.entries()) {
    const { step, alter, octave } = (event.item.notes?.[head] ?? event.item).pitch
    const sound = octave * 12 + [0, 2, 4, 5, 7, 9, 11]['cdefgab'.indexOf(step)] + alter
    if (sounds.has(sound)) {
      result.set(sounds.get(sound), null)
      result.set(name, null)
    } else {
      sounds.set(sound, name)
      result.set(name, head)
    }
  }
  return result
}

// Voice projection has already made all event indices local. Never jump
// over a spacer, a missing voice, or a measure with unsupported contents.
function* pairs({ source, model, staffModel = model, locations, i, events, change, eventsInBar }) {
  const { stream, index, end } = change
  const nextBar = index + 1 === events.length
  let last = nextBar ? i + 1 : i, stop = nextBar ? 0 : index + 1
  if (end !== undefined) {
    last = model.measures.findIndex(m => m.label === end?.bar)
    stop = end?.index
    if (last < i || (end?.stream !== undefined && end.stream !== stream) ||
        !Number.isSafeInteger(stop) || stop < 0 || (last === i && stop <= index))
      invalid('Select a forward range on one staff.')
  } else if (last >= model.measures.length) unsupported('A tie needs a following note or rest.')
  let from, left, parallel
  for (let n = i; n <= last; n++) {
    const row = n === i ? events : eventsInBar(source, locations, model.measures[n], stream, n, {})
    if (!row.length) unsupported('Choose a target in the same voice.')
    if (n === last && stop >= row.length) invalid('Unknown range endpoint.')
    // The engine keeps a parallel voice distinct from a single staff melody,
    // even when both would appear as voice 1 in the editor.
    const simultaneous = staffModel.measures[n].bars[stream].items[0]?.type === 'sim'
    for (let j = n === i ? index : 0; j <= (n === last ? stop : row.length - 1); j++) {
      const target = row[j]
      if (!target) unsupported('Select a continuous passage of simple notes and rests.')
      if (target.data.alternating) unsupported('Remove the alternating tremolo first.')
      const right = heads(target)
      if (from) yield { from, target, left, right, sameVoice: parallel === simultaneous }
      from = target
      left = right
      parallel = simultaneous
    }
  }
}

function add(event, head, text = '~') {
  const token = event.tokens[head]
  const at = event.data.chord ? token.at + token.text.length : event.end
  return { start: at, end: at, text }
}

function wholeTie(event) {
  const ties = event.post.filter(m => m.kind === 'tie')
  if (ties.length > 1 || (ties.length && event.tokens.some(t => t.tied))) unsupported()
  return ties[0]
}

// Completing a matching chord restores a whole tie, so the complete
// duration remains editable. Never discard an explicit head direction.
function completeChord(source, from, target) {
  if (!from.data.chord || from.tokens.length !== target.tokens.length ||
      from.data.pitches.some(p => !target.data.pitches.includes(p))) return
  const patches = []
  for (const { tie } of from.tokens) {
    if (!tie) continue
    if (source.slice(tie.start, tie.end) !== '~') return
    patches.push({ ...tie, text: separate(source, tie.start, tie.end, '') })
  }
  patches.push({ start: from.end, end: from.end, text: '~' })
  return patches
}

// The engraver gives every arc its own /tN, even for one whole-chord sign.
// Keep that sign's direction on each remaining head. A caller adding a new
// tone passes -1 to keep every existing head tied and leave the new one free.
function partialPatches({ source, event, head, marks, separateCommand }) {
  const mark = wholeTie(event)
  if (!mark || !event.tokens.length || !Number.isSafeInteger(head) || head < -1 ||
      head >= event.tokens.length || [...heads(event).values()].includes(null)) unsupported()
  if (head === -1 && !event.data.chord) return []
  const { start, end, token } = marks(source, event, mark)
  const patches = [{ start, end, text: separateCommand(source, start, end, '') }]
  for (const i of event.tokens.keys()) {
    if (i !== head) patches.push(add(event, i, token))
  }
  return patches
}

function editCommonTies(context) {
  const { source, change, focus, patchRange, marks, separateCommand } = context
  const split = change.action === 'headTie'
  if (split && change.end !== undefined) invalid('Select a chord tone.')
  const pending = [], existing = []
  for (const { from, target, left, right, sameVoice } of pairs(context)) {
    if (from.end > target.start || from.data.stream !== target.data.stream ||
        from.data.voice !== target.data.voice) unsupported()
    const whole = wholeTie(from)
    if (split && (!whole || !from.data.chord || !from.tokens[focus.head])) invalid('Select a chord tone.')
    if (whole) existing.push({ event: from, mark: whole })
    const before = pending.length
    for (const [name, head] of left) {
      if (!right.has(name)) {
        if (whole || from.tokens[head]?.tied) unsupported()
        continue
      }
      if (!sameVoice) unsupported('Choose a target in the same voice.')
      if (head == null || right.get(name) == null) unsupported()
      if (whole) continue
      const token = from.tokens[head]
      if (token.tied) existing.push({ tie: token.tie })
      else {
        if (target.grace) unsupported('Remove the grace group first.')
        if (from.post.some(m => m.name === 'laissezVibrer')) unsupported('Remove the laissez vibrer sign first.')
        pending.push(add(from, head))
      }
    }
    if (pending.length > before) {
      const whole = completeChord(source, from, target)
      if (whole) pending.splice(before, pending.length - before, ...whole)
    }
  }

  // A partially connected phrase only gains missing ties. Once complete,
  // one more invocation clears the selected connections in a single edit.
  if (pending.length) return { source: patchRange(source, pending), focus }
  if (!existing.length) unsupported('No common pitches in consecutive notes or chords.')
  if (split) {
    const patches = partialPatches({ source, event: existing[0].event, head: focus.head, marks, separateCommand })
    return { source: patchRange(source, patches), focus }
  }
  const patches = []
  for (const { event, mark, tie } of existing) {
    if (tie) {
      patches.push({ ...tie, text: separate(source, tie.start, tie.end, '') })
      continue
    }
    const { start, end } = marks(source, event, mark)
    patches.push({ start, end, text: separateCommand(source, start, end, '') })
  }
  return { source: patchRange(source, patches), focus }
}

module.exports = { editCommonTies, partialPatches, tieHeads: heads, wholeTie, completeChord }
