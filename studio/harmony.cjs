'use strict'

const { EngineError } = require('./engine-process.cjs')
const { parseHarmony, transposeHarmony } = require('./renderer/harmony.js')
const { durations, ticks, eventTicks, flatten, timed } = require('./rhythm.cjs')
const { tieHeads } = require('./common-ties.cjs')
const { staffReference } = require('./assembly.cjs')

function invalid(message = 'Choose a single chord symbol.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message = 'Edit these chord symbols in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}
const occupied = () => unsupported('This position already has a chord symbol.')
const written = value => '\\markup { \\bold ' + JSON.stringify(value) + ' }'

// Plain labels, other markup and chord-like text below the staff remain
// independent instructions. Require the precise form written by Studio.
function harmonySlot(mark) {
  if (mark?.kind !== 'markup' || mark.dir !== 'up' || typeof mark.lily !== 'string') return null
  const match = /^\\markup \{ \\bold "([^"\\\r\n]+)" \}$/.exec(mark.lily)
  const parsed = match && parseHarmony(match[1])
  return parsed && written(parsed.value) === mark.lily ? { kind: 'harmony', ...parsed } : null
}

function locate({ source, event, change: { markIndex }, marks }) {
  let mark, slot
  for (const candidate of event.post) {
    const parsed = harmonySlot(candidate)
    if (!parsed) continue
    if (mark) unsupported()
    mark = candidate
    slot = parsed
  }
  if (markIndex === undefined) {
    if (mark) occupied()
    return { start: event.end, end: event.end }
  }
  if (!mark || !Number.isSafeInteger(markIndex) || event.slots[markIndex] !== mark) invalid()
  const { start, end, token } = marks(source, event, mark)
  // The parser can normalize spaces in markup. Never use a normalized
  // length to replace a different or longer expression in the file.
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < event.end ||
      end !== start + 1 + mark.lily.length || token !== '^' + mark.lily || source.slice(start, end) !== token)
    unsupported()
  return { start, end, token, ...slot }
}

// An interval has a written distance as well as a sounding distance.
// Apply the same spelling as the notes, leaving quality and extensions alone.
function harmonyIntervalPatch({ source, event, marks, markIndex, spell }) {
  const { start, end, root, quality, bass } = locate({ source, event, change: { markIndex }, marks })
  if (!root) return null // N.C.
  function move(name) {
    const { step, alter } = spell({ step: name[0].toLowerCase(),
      alter: name[1] === '#' ? 1 : name[1] === 'b' ? -1 : 0 })
    if (Math.abs(alter) > 1) invalid('This interval requires a double accidental in a chord symbol.')
    return step.toUpperCase() + ['b', '', '#'][alter + 1]
  }
  const value = move(root) + quality + (bass ? '/' + move(bass) : '')
  if (parseHarmony(value)?.value !== value) unsupported()
  return { start, end, text: '^' + written(value) }
}

function move({ source, event, change: { to }, model, staffModel = model, locations,
  eventsInBar, separateCommand, patchRange }, original) {
  const { stream, bar } = event.data
  const message = 'Move the chord symbol within the same staff and voice.'
  const i = model.measures.findIndex(m => m.label === to?.bar)
  if (i < 0 || to.stream !== stream || !Number.isSafeInteger(to.index) || to.index < 0) invalid(message)
  // The index is already local. A missing branch or a switch between solo and
  // parallel voice 1 is still a break.
  const from = model.measures.findIndex(m => m.label === bar)
  const parallel = n => staffModel.measures[n].bars[stream]?.items[0]?.type === 'sim'
  for (let n = Math.min(from, i); n <= Math.max(from, i); n++) {
    if (!model.measures[n]?.bars[stream]?.items.length || parallel(n) !== parallel(from)) unsupported(message)
  }
  const target = eventsInBar(source, locations, model.measures[i], stream, i, {})[to.index]
  if (!target) unsupported(message)
  if (to.head !== undefined && (!Number.isSafeInteger(to.head) || to.head < 0 ||
      to.head >= Math.max(1, target.tokens.length))) invalid(message)
  const focus = { stream, bar: to.bar, index: to.index, head: 0 }
  if (target.start === event.start) return { source, focus }
  if (target.post.some(harmonySlot)) occupied()
  const { start, end, token } = original
  const result = patchRange(source, [
    { start, end, text: separateCommand(source, start, end, '') },
    { start: target.end, end: target.end, text: separateCommand(source, target.end, target.end, token) },
  ])
  return { source: result, focus }
}

const values = new Map(durations.flatMap(base => ['', '.', '..'].map(dots =>
  [ticks(base + dots), base + dots])))
const unsafeSplit = () => unsupported('Split only plain notes, chords or rests in a single voice without lyrics or repeats.')

function simpleStaff(node) {
  if (node.context === 'Staff') return !!staffReference(node.music)
  return node.music ? simpleStaff(node.music) : !node.items || node.items.every(simpleStaff)
}

// Keep the attack and its complete chain in this measure. In particular,
// never extend a partial tie or introduce a second attack into a unison.
function checkChain({ source, event, events, i, marks, focus: { index, stream }, priorSpan, staffModel }) {
  let first = index
  while (events[first - 1]?.data.tied) first--
  if (priorSpan(staffModel, events[first].data, 'tie')) unsafeSplit()
  const previous = first ? events[first - 1].item : i &&
    flatten(staffModel.measures[i - 1].bars[stream]?.items)?.findLast(row => timed.has(row.item.type))?.item
  if (previous?.post?.some(m => m.name === 'glissando')) unsafeSplit()
  const pitches = new Set(event.data.pitches)
  for (let j = first; ; j++) {
    const e = events[j]
    if (!e || e.data.tremolo || e.tokens.some(t => t.tied || t.fingering || t.suffix) ||
        e.tokens.length !== pitches.size || e.data.pitches.some(p => !pitches.has(p)) ||
        [...tieHeads(e).values()].includes(null)) unsafeSplit()
    let harmony = false, tie = false
    for (const mark of e.post) {
      if (!harmony && harmonySlot(mark)) harmony = true
      else if (!tie && pitches.size && mark.kind === 'tie' && !mark.dir &&
          marks(source, e, mark).token === '~') tie = true
      else unsafeSplit()
    }
    if (!tie) break
  }
}

// The offset counts 512ths of a whole note from the event. Exactly two written
// values keep later addresses predictable; never turn one harmony into a voice.
function splitHarmony(context, value) {
  const { source, event, events, i, staffModel, change, focus, priorSpan, marks } = context
  const { offset } = change
  const { stream, index } = focus
  const length = eventTicks(event.data)
  if (!Number.isSafeInteger(offset) || offset <= 0 || offset >= length)
    invalid('Choose a position inside the selected note or rest.')
  if (change.split !== true) invalid('Confirm splitting this note or rest to add a chord symbol.')
  const a = values.get(offset), b = values.get(length - offset)
  if (!a || !b) invalid('Choose a position that leaves two writable durations.')

  const items = staffModel.measures[i].bars[stream].items
  if (staffModel.tail.some(row => row.value?.type === 'lyrics' ||
      row.value?.items?.some(item => item.type === 'repeat') || (row.type === 'score' && !simpleStaff(row))) ||
      items.some((item, j) => !['note', 'chord', 'rest', 'mrest'].includes(item.type) ||
        events[j]?.item !== item || events[j].data.beam) ||
      !Number.isSafeInteger(event.onset) || (change.voice !== undefined && change.voice !== 1) ||
      ['slur', 'phrasing_slur', 'trillSpan', 'hairpin', 'pedal'].some(kind => priorSpan(staffModel, focus, kind)))
    unsafeSplit()
  checkChain(context)

  // An existing tie stays in its original place among the onset marks,
  // and a second tie continues from the new segment to the old target.
  const { start, headEnd, durationAt, end, data } = event
  const after = marks(source, event).end
  const sounding = event.tokens.length > 0
  const head = sounding ? source.slice(start, headEnd) : 'r'
  const first = head + source.slice(headEnd, durationAt) + a + (sounding && !data.tied ? '~' : '') +
    source.slice(end, after)
  const second = head + b + (data.tied ? '~' : '') + '^' + written(value)
  return {
    source: source.slice(0, start) + first + ' ' + second + source.slice(after),
    focus: { ...focus, index: index + 1, head: 0 },
  }
}

function editHarmony(context) {
  const { source, change, focus, separateCommand } = context
  const { action, markIndex, value, semitones, preferFlats, to, offset = 0, split = false } = change
  const transpose = semitones !== undefined
  if (action !== 'harmony' || change.direction !== undefined || typeof split !== 'boolean' || to?.offset !== undefined ||
      [value, semitones, to].filter(v => v !== undefined).length !== 1 ||
      (markIndex === undefined && (value === undefined || value === '')) ||
      (preferFlats !== undefined && (!transpose || typeof preferFlats !== 'boolean')) ||
      (transpose && !Number.isSafeInteger(semitones))) invalid()
  if (split || offset !== 0) {
    if (markIndex !== undefined || !value) invalid()
    const parsed = parseHarmony(value)
    if (!parsed) invalid('Enter a valid chord symbol.')
    return splitHarmony(context, parsed.value)
  }
  const original = locate(context)
  if (to !== undefined) return move(context, original)
  const next = transpose ? transposeHarmony(original.value, semitones, preferFlats) :
    value === '' ? '' : parseHarmony(value)?.value
  if (!next && value !== '') invalid('Enter a valid chord symbol.')
  if (next === original.value) return { source, focus }
  const { start, end } = original
  const replacement = separateCommand(source, start, end, next ? '^' + written(next) : '')
  return { source: source.slice(0, start) + replacement + source.slice(end), focus }
}

module.exports = { harmonySlot, editHarmony, harmonyIntervalPatch }
