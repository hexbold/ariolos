'use strict'

const { EngineError } = require('./engine-process.cjs')
const { sound } = require('./tie-chain.cjs')
const { wholeTie } = require('./common-ties.cjs')
const { bounds } = require('./rhythm.cjs')

function unsupported(message = 'Use simple notes, rests and matching articulations.') {
  throw new EngineError('unsupported_edit', message)
}
function rhythm() { unsupported('Choose single-note lines with the same rhythm.') }
function crossing() { unsupported('A tied note would change staves.') }

const ordinary = new Set(['accent', 'tenuto', 'staccato', 'staccatissimo', 'marcato', 'portato', 'espressivo'])
const spans = new Set(['slur', 'phrasing_slur', 'beam'])

// Head signs go after the duration on an individual note, inside the
// brackets on a chord. Never infer a head for a whole-chord finger number.
function readEvent({ source, marks, checkPitch }, event) {
  if (!event || event.grace || event.trailingCommand || event.data.tremolo || event.data.alternating) unsupported()
  const { data, tokens, post } = event
  if (!tokens.length && post.length) unsupported()
  const tie = wholeTie(event)
  let finger = '', common = ''
  const shared = []
  const range = marks(source, event, undefined, (mark, start, end) => {
    const text = source.slice(start, end)
    if (mark === tie) common = text
    else if (mark.kind === 'fingering' && !data.chord && !finger && /^[0-5]$/.test(mark.value)) finger = text
    else if ((mark.kind === 'articulation' && ordinary.has(mark.name)) || spans.has(mark.kind))
      shared.push({ kind: mark.kind, value: mark.value, text })
    else unsupported()
  })
  if (!range) unsupported()
  const sign = span => span ? source.slice(span.start, span.end) : ''
  const heads = tokens.map((token, j) => {
    const pitch = checkPitch(data.pitches[j])
    return { pitch, key: sound(pitch), name: pitch + token.suffix,
      finger: sign(token.finger) || finger, tie: sign(token.tie) || common }
  })
  return { event, heads, shared, end: range.end }
}

// Keep the source rhythm as a template, including complete tuplet braces.
// Verify the entire body before taking whitespace or grouping from it.
function readLine(context, cell) {
  const { source, model, locations, eventsInBar, marks } = context
  const { i, stream } = cell
  const measure = model.measures[i]
  if (measure.bars[stream].items.some(item => item.type === 'sim')) unsupported()
  if (cell.free) return null
  const events = eventsInBar(source, locations, measure, stream, i, {})
  if (!events.length || events.at(-1)?.finish !== cell.duration) unsupported()
  const slots = events.map(e => readEvent(context, e))
  let start, end
  for (let j = 0; j < events.length;) {
    const group = events[j].data.tuplet
    const count = group?.count ?? 1
    const range = group ? bounds(source, events.slice(j, j + count), marks)
      : { start: events[j].start, end: slots[j].end }
    if (end != null && (range.start < end || !/^\s*$/.test(source.slice(end, range.start)))) unsupported()
    start ??= range.start
    end = range.end
    j += count
  }
  if (source.slice(start, end) !== cell.text) unsupported()
  return { slots, start, end }
}

function sameGrid(a, b) {
  if (a.slots.length !== b.slots.length) return false
  return a.slots.every(({ event }, j) => {
    const other = b.slots[j].event
    const t = event.data.tuplet, u = other.data.tuplet
    return event.onset === other.onset && event.finish === other.finish && t?.index === u?.index &&
      t?.count === u?.count && t?.actual === u?.actual && t?.normal === u?.normal
  })
}

// A following underscore or portato would become part of the name of
// the preceding command, e.g. a downward tie after \espressivo.
function append(left, right) {
  return left + (/[a-zA-Z]$/.test(left) && /^-?_/.test(right) ? ' ' : '') + right
}

function markings(slot) {
  return slot.shared.reduce((text, m) => append(text, m.text), '')
}

// Preserve a common tie as one sign. Different directions, or a subset
// of the pitches, stay attached to their own heads.
function written(heads, duration, signs) {
  if (!heads.length) return 'r' + duration
  const first = heads[0]
  if (heads.length === 1) return first.name + duration + first.finger + append(signs, first.tie)
  const common = heads.every(h => h.tie === first.tie) ? first.tie : ''
  const body = heads.map(h => h.name + h.finger + (common ? '' : h.tie)).join(' ')
  return '<' + body + '>' + duration + append(signs, common)
}

// Work in the separate lines, whether they are the input or the output.
// A tie cannot follow a pitch to another staff after a change of rank.
// A shared beam or slur needs the same participating lines throughout.
function follow(state, lines, shared) {
  for (const [j, head] of lines.entries()) {
    if (state.ties[j] && state.ties[j] !== head?.pitch) crossing()
    state.ties[j] = head?.tie ? head.pitch : null
  }
  const active = lines.map(h => h ? '1' : '0').join('')
  if (state.spans.size && state.active !== active) unsupported()
  state.active = active
  for (const { kind, value } of shared) {
    if (!spans.has(kind)) continue
    const opens = value === '(' || value === '['
    if (opens === state.spans.has(kind)) unsupported()
    if (opens) state.spans.add(kind)
    else state.spans.delete(kind)
  }
}

function arrangeBar(context, cells, state) {
  const { source, explode } = context
  if (cells.some(c => c.duration !== cells[0].duration)) rhythm()
  if (explode && cells.slice(1).some(c => !c.free)) unsupported('The destination contains music or markings.')
  const rows = cells.map(cell => readLine(context, cell))
  const template = rows.find(Boolean)
  if (!template) {
    follow(state, rows, [])
    return cells.map((c, i) => !explode && i ? c.rest : c.text)
  }
  if (rows.some(row => row && !sameGrid(template, row))) rhythm()
  const output = cells.map(() => [])
  let cursor = template.start
  for (const [j, { event, end }] of template.slots.entries()) {
    const slots = rows.map(row => row?.slots[j])
    const sounding = slots.filter(s => s?.heads.length)
    if (!explode && sounding.some(s => s.event.data.chord)) rhythm()
    const heads = sounding.flatMap(s => s.heads).sort((a, b) => a.key - b.key)
    if (heads.length > rows.length) unsupported('Choose enough staves for every chord tone.')
    if (heads.some((h, n) => n && h.key === heads[n - 1].key))
      unsupported('Each chord tone must have a distinct sounding pitch.')
    if (heads.length) state.pitched = true
    if (heads.length > 1) state.chord = true
    const shared = sounding[0]?.shared ?? []
    const signs = sounding.length ? markings(sounding[0]) : ''
    if (sounding.some(s => markings(s) !== signs)) unsupported()
    const lines = slots.map((slot, k) => explode ? heads.at(-1 - k) : slot?.heads[0])
    for (let k = 1; k < lines.length; k++) if (lines[k]) state.moved.add(cells[k].stream)
    follow(state, lines, shared)
    const gap = source.slice(cursor, event.start) || (j ? ' ' : '')
    for (let k = 0; k < (explode ? rows.length : 1); k++) {
      const notes = explode ? (lines[k] ? [lines[k]] : []) : heads
      output[k].push(gap, written(notes, event.data.duration, signs))
    }
    cursor = end
  }
  const suffix = source.slice(cursor, template.end)
  return cells.map((cell, j) => !explode && j ? cell.rest : output[j].join('') + suffix)
}

// The destination staff keeps its interpretation, and no dynamic occurs inside
// the arrangement, so only the inherited level matters. A swell, a transient or
// parallel commands leave it uncertain until a later absolute mark.
function inheritedLevel(model, stream, start) {
  let level = 'mf'
  function read(item, uncertain = false) {
    const nested = uncertain || ['sim', 'grace', 'repeat'].includes(item.type)
    for (const mark of item.post ?? []) {
      if (mark.kind === 'hairpin') level = null
      if (mark.kind === 'dynamic')
        level = !nested && /^(?:p{1,5}|f{1,5}|mp|mf|n)$/.test(mark.value) ? mark.value : null
    }
    for (const child of item.items ?? []) read(child, nested)
    if (item.music) read(item.music, true)
  }
  for (let i = 0; i < start; i++) {
    const items = model.measures[i].bars[stream]?.items
    if (!items) level = null
    else for (const item of items) read(item)
  }
  return level
}

function arrangeStaves(context, original) {
  const { operation, streams, bar } = context.change
  const explode = operation === 'explode'
  const { eventsInBar, marks, checkPitch } = require('./edit.cjs')
  const reader = { ...context, explode, eventsInBar, marks, checkPitch }
  const state = { ties: [], spans: new Set(), moved: new Set() }
  const count = original.length / streams.length
  const patches = []
  for (let n = 0; n < count; n++) {
    const cells = streams.map((_, j) => original[j * count + n])
    const music = arrangeBar(reader, cells, state)
    for (const [j, { start, end, text }] of cells.entries())
      if (music[j] !== text) patches.push({ start, end, text: music[j] })
  }
  if (state.ties.some(Boolean)) crossing()
  if (state.spans.size) unsupported()
  if (explode && !state.chord) unsupported('Select at least one chord.')
  if (!state.pitched) unsupported('Select at least one pitched note.')
  const result = { patches, focus: { stream: streams[0], bar, index: 0, head: 0 } }
  if (state.moved.size && original[0].i > 0) {
    const level = inheritedLevel(context.model, streams[0], original[0].i)
    if (!level || [...state.moved].some(s => inheritedLevel(context.model, s, original[0].i) !== level))
      result.staffDynamics = true
  }
  return result
}

module.exports = { arrangeStaves }
