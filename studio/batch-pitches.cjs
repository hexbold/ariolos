'use strict'

const { EngineError } = require('./engine-process.cjs')
const { voicesInBar } = require('./voices.cjs')
const { hiddenTie } = require('./tie-chain.cjs')
const { tieHeads, wholeTie } = require('./common-ties.cjs')
const { separate } = require('./chord-heads.cjs')
const { flatten, timed } = require('./rhythm.cjs')
const { toggleArticulations } = require('./expressions.cjs')

function invalid(message = 'Select matching noteheads in the current score.') {
  throw new EngineError('invalid_edit', message)
}
function ambiguous() {
  throw new EngineError('unsupported_edit', 'Each tie needs one matching pitch in the next note or chord.')
}

// Keep global head addresses for the selection, and branch-local event
// numbers for following ties. Read each neighbouring staff/bar only once.
function reader({ source, model, locations, eventsInBar }) {
  const cache = new Map()
  return (stream, i) => {
    const measure = model.measures[i]
    if (!measure) return []
    const id = stream + '.' + measure.label
    if (!cache.has(id)) {
      const voices = voicesInBar(model, locations, i, stream)
      const parts = voices || [{ measure, locations, offset: 0, voice: 1 }]
      const rows = parts.map(({ measure, locations, offset, voice }) => ({
        stream, i, offset, voice, parallel: !!voices, items: measure.bars[stream]?.items,
        events: eventsInBar(source, locations, measure, stream, i, {}),
      }))
      // Unsupported grace groups and unequal parallel voices can hide the
      // entire preceding measure. Its last attack may still be tied forward.
      if (!voices && !rows[0].events.length) {
        const items = rows[0].items
        const last = flatten(items)?.findLast(r => timed.has(r.item.type))
        if (hiddenTie(last ? [last.item] : items, 0)) ambiguous()
      }
      cache.set(id, rows)
    }
    return cache.get(id)
  }
}

// Every affected edge must have both of its original heads selected.
// Matching by pitch allows a chord to be reordered or only partly tied.
function checkTies(rows, selected, read) {
  const checked = new Set()
  const tied = e => e.data.tied || e.tokens.some(t => t.tied)
  function pair(left, right, sameVoice) {
    if (checked.has(left)) return
    checked.add(left)
    if (!sameVoice || !right || right.grace || left.end > right.start) ambiguous()
    const whole = wholeTie(left)
    const from = tieHeads(left), to = tieHeads(right)
    for (const [head, token] of left.tokens.entries()) {
      if (!whole && !token.tied) continue
      const old = left.data.pitches[head]
      const target = to.get(old)
      if (from.get(old) !== head || target == null) ambiguous()
      if (selected.has(token) !== selected.has(right.tokens[target]))
        throw new EngineError('unsupported_edit', 'Select the entire tie.')
    }
  }
  for (const [event, row] of rows) {
    const { stream, i, voice, parallel, events } = row
    const j = event.data.index
    const prev = j ? row : read(stream, i - 1)[voice - 1]
    if (prev) {
      const index = j ? j - 1 : prev.events.length - 1
      const left = prev.events[index]
      if (!left && hiddenTie(prev.items, index)) ambiguous()
      if (left && tied(left)) pair(left, event, prev.parallel === parallel)
    }
    if (!tied(event)) continue
    const inside = j + 1 < events.length
    const next = inside ? row : read(stream, i + 1)[voice - 1]
    pair(event, next?.events[inside ? j + 1 : 0], next?.parallel === parallel)
  }
}

function sound({ step, alter, octave }) {
  return 12 * (octave + 1) + [0, 2, 4, 5, 7, 9, 11]['cdefgab'.indexOf(step)] + alter
}

// Grace notes and principal tones share the same spelling and range
// checks. Only the original pitch token changes, never its written value.
function pitchEdit(context, start, old, pitch, patches) {
  const { source, change: { semitones, spelling }, transpose, checkPitch, sharpNames, flatNames, octaveMarks } = context
  const midi = sound(pitch) + (semitones ?? 0)
  const octave = Math.abs(semitones) === 12 ? pitch.octave + semitones / 12 : Math.floor(midi / 12) - 1
  if (midi < 0 || midi > 127 || octave < 0 || octave > 9) invalid('The transposed pitch is out of range.')
  const text = checkPitch(spelling ? (spelling === 'sharps' ? sharpNames : flatNames)[midi % 12] + octaveMarks(octave)
    : transpose(pitch, semitones))
  if (text !== old) {
    const end = start + old.length
    if (!source.startsWith(old, start)) invalid()
    patches.push({ start, end, text: separate(source, start, end, text) })
  }
  return { text, midi }
}

// Validate the final chord as a whole. A selected C may move to C sharp
// when the existing C sharp moves to D in the same operation.
function chordEdits(context, event, selected, patches) {
  const written = new Set(), sounding = new Map()
  for (const [head, token] of event.tokens.entries()) {
    const pitch = (event.item.notes?.[head] || event.item).pitch
    const old = event.data.pitches[head], original = sound(pitch)
    const { text, midi } = selected.has(token) ? pitchEdit(context, token.at, old, pitch, patches)
      : { text: old, midi: original }
    if (written.has(text) || (sounding.has(midi) && sounding.get(midi) !== original))
      invalid('This pitch is already in the chord.')
    written.add(text)
    sounding.set(midi, original)
  }
}

// Resolve every selected head on the same snapshot. The event map can
// then address a whole chord once, even when several heads were picked.
function selectedHeads(context) {
  const { model, change: { action, targets } } = context
  if (!Array.isArray(targets) || !targets.length) invalid()
  const bars = new Map(model.measures.map((m, i) => [m.label, i]))
  const streams = new Set(model.streams), read = reader(context)
  const rows = new Map(), selected = new Set()
  let focus
  for (const point of targets) {
    if (!point || typeof point !== 'object' || Array.isArray(point)) invalid()
    if (action === 'batchArticulation' && Object.keys(point).some(k => !['stream', 'bar', 'index', 'head', 'pitch'].includes(k)))
      invalid()
    const { stream, bar, index, head, pitch } = point
    if (!streams.has(stream) || !bars.has(bar) || !Number.isSafeInteger(index) || index < 0 ||
        !Number.isSafeInteger(head) || head < 0 || typeof pitch !== 'string') invalid()
    const row = read(stream, bars.get(bar)).find(r => index >= r.offset && index < r.offset + r.events.length)
    const event = row?.events[index - row.offset]
    if (!event || event.data.pitches[head] !== pitch) invalid()
    const token = event.tokens[head]
    if (selected.has(token)) invalid('Select each notehead only once.')
    selected.add(token)
    rows.set(event, row)
    focus ??= { stream, bar, index, head }
  }
  return { rows, selected, read, focus }
}

function editBatchArticulation(context) {
  const { source, change, patchRange, marks, separateCommand } = context
  if (change.action !== 'batchArticulation') invalid()
  const { rows, focus } = selectedHeads(context)
  // An articulation belongs to a single attack, even on a tied note.
  // Toggle once across every selected staff and voice.
  const patches = toggleArticulations({ source, selected: [...rows.keys()], value: change.value, marks, separateCommand })
  return { source: patchRange(source, patches), focus }
}

function editBatchPitches(context) {
  const { source, change, patchRange } = context
  const { semitones, spelling, includeGrace } = change
  if (change.action !== 'batchPitches') invalid()
  if (![undefined, false, true].includes(includeGrace) || (includeGrace && spelling !== undefined))
    invalid('Grace notes can only be moved by a semitone or octave.')
  if (spelling === undefined ? ![1, -1, 12, -12].includes(semitones)
    : semitones !== undefined || !['sharps', 'flats'].includes(spelling))
    invalid('Move the note by a semitone or octave.')
  const { rows, selected, read, focus } = selectedHeads(context)
  if (includeGrace) for (const event of rows.keys())
    if (event.tokens.some(token => !selected.has(token)))
      invalid('Select all heads of each chord to transpose grace notes.')
  checkTies(rows, selected, read)
  const patches = []
  for (const event of rows.keys()) {
    chordEdits(context, event, selected, patches)
    if (includeGrace && event.grace) {
      for (const [j, { at, pitch }] of event.grace.tokens.entries())
        pitchEdit(context, at, event.grace.notes[j].pitch, pitch, patches)
    }
  }
  return { source: patchRange(source, patches), focus }
}

module.exports = { editBatchPitches, editBatchArticulation }
