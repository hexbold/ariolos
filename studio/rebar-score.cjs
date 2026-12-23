'use strict'

const { EngineError, parseJSON, withEngine } = require('./engine-process.cjs')
const { SOURCE_BYTES } = require('./engine.cjs')
const { linearAssemblies } = require('./assembly.cjs')
const { restFor } = require('./append-bar.cjs')
const { signaturePatches, meterLength, editMeterChange } = require('./meter-change.cjs')
const { eventTicks, flatten, timed } = require('./rhythm.cjs')
const { rebarVoice } = require('./rebar.cjs')

function unsupported() {
  throw new EngineError('unsupported_edit', 'Edit this passage in score.ly before rebarring.')
}

// --slices locates the actual definitions, not references in comments, lyrics
// or strings. Convert their UTF-8 byte ranges to JS offsets in one pass.
async function definitions({ source, model: { measures, streams }, signal }) {
  const input = Buffer.from(source)
  const { sliceable, slices } = await withEngine(signal, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--slices'], input)))
  if (!sliceable || slices?.length !== measures.length * streams.length) unsupported()
  let offset = 0, byte = 0
  function at(next) {
    if (!Number.isSafeInteger(next) || next < byte || next > input.length) unsupported()
    offset += input.toString('utf8', byte, next).length
    byte = next
    return offset
  }
  const first = measures[0].label === '0' ? 0 : 1
  return measures.map(({ label }, i) => {
    if (label !== String(first + i)) unsupported()
    return streams.map((stream, j) => {
      const part = slices[i * streams.length + j]
      const start = at(part.start), end = at(part.end)
      const name = stream + '.' + label
      if (part.stream !== stream || part.label !== label || !source.startsWith(name, start)) unsupported()
      return { start, end, name }
    })
  })
}

function safeEntrance(model, stream, start, priorSpan) {
  if (!start) return
  const address = { stream, bar: model.measures[start].label, index: 0 }
  for (const kind of ['tie', 'slur', 'phrasing_slur', 'hairpin', 'trillSpan', 'pedal', 'beam'])
    if (priorSpan(model, address, kind)) unsupported()
  const previous = flatten(model.measures[start - 1].bars[stream].items)?.findLast(e => timed.has(e.item.type))
  if (!previous || previous.item.post?.some(m => m.name === 'glissando' || (m.kind === 'beam' && m.value === '[')))
    unsupported()
}

// A sign belongs to the original attack. Any tie introduced at a new
// barline is written after those signs, with no copy on the continuation.
function readMarks(source, event, marks, open) {
  const { post } = event
  for (const [i, mark] of post.entries()) {
    if (mark.kind === 'tie') {
      if (i !== post.length - 1 || mark.dir) unsupported()
    } else if (['slur', 'phrasing_slur'].includes(mark.kind)) {
      if (mark.value === '(' && !open.has(mark.kind)) open.add(mark.kind)
      else if (mark.value !== ')' || !open.delete(mark.kind)) unsupported()
    } else if (mark.kind === 'hairpin') {
      if (['<', '>'].includes(mark.value) && !open.has(mark.kind)) open.add(mark.kind)
      else if (mark.value !== '!' || !open.delete(mark.kind)) unsupported()
    } else if (mark.kind === 'dynamic') open.delete('hairpin')
    else if (!['fingering', 'text', 'articulation'].includes(mark.kind)) unsupported()
  }
  event.markedEnd = marks(source, event).end
  const end = post.at(-1)?.kind === 'tie' ? marks(source, event, post.at(-1)).start : event.markedEnd
  if (post.length > Number(event.data.tied)) event.onsetMarks = source.slice(event.end, end)
}

function readStaff(context, stream, staff, start, stop, length) {
  const { source, model, locations, assemblies, defs, eventsInBar, marks, priorSpan } = context
  const bars = [], open = new Set()
  for (let i = start; i < stop; i++) {
    const measure = model.measures[i], content = measure.bars[stream]
    // Preserve all written changes at their original musical time. Only
    // comments can sit between the bars whose boundaries will disappear.
    if ((i !== start && assemblies.get(stream)[i].items.some(item => item.type !== 'comment')) ||
        content.comments?.some(comment => comment.startsWith('@')) || content.trailing_comment?.startsWith('@') ||
        content.items.some(item => !['note', 'chord', 'rest', 'mrest'].includes(item.type))) unsupported()
    const events = eventsInBar(source, locations, measure, stream, i, {})
    if (!events.length || events.length !== content.items.length || !events.every(Boolean)) unsupported()
    let duration = 0
    for (const event of events) {
      readMarks(source, event, marks, open)
      duration += eventTicks(event.data)
    }
    const def = defs[i][staff]
    if (duration !== length || !/^\s*=\s*\{\s*$/.test(source.slice(def.start + def.name.length, events[0].start)) ||
        !/^\s*\}$/.test(source.slice(events.at(-1).markedEnd, def.end))) unsupported()
    bars.push(events)
  }
  if (open.size) unsupported()
  safeEntrance(model, stream, start, priorSpan)
  return bars
}

// Insert every new bar in every stream together, just before the next
// explicit change. Leave all subsequent music and instructions verbatim.
function extend({ source, model, assemblies, defs }, stop, added, patches) {
  const end = defs[stop - 1].at(-1).end
  const newline = /^[ \t]*(?:%[^\r\n]*)?(\r?\n)/.exec(source.slice(end))
  if (!newline) unsupported()
  const split = end + newline[0].length
  const first = Number(model.measures[stop - 1].label) + 1
  const lines = []
  const refs = model.streams.map(() => [])
  for (const [j, music] of added.entries()) {
    for (const [staff, stream] of model.streams.entries()) {
      const name = stream + '.' + (first + j)
      lines.push(name + ' = { ' + music[staff] + ' }')
      refs[staff].push(' \\' + name + ' |')
    }
  }
  patches.push([split, split, lines.join(newline[1]) + newline[1]])
  for (const [staff, stream] of model.streams.entries()) {
    const assembly = assemblies.get(stream)
    const last = assembly[stop - 1].end
    const ref = /^\\[A-Za-z]+\.\d+[ \t\r\n]*\|/.exec(source.slice(last))
    if (!ref || !ref[0].startsWith('\\' + defs[stop - 1][staff].name)) unsupported()
    const after = last + ref[0].length
    patches.push([after, after, refs[staff].join('')])
    for (let i = stop; i < model.measures.length; i++) {
      const { name, start } = defs[i][staff], at = assembly[i].end + 1
      if (!source.startsWith(name, at)) unsupported()
      const replacement = stream + '.' + (Number(model.measures[i].label) + added.length)
      patches.push([start, start + name.length, replacement], [at, at + name.length, replacement])
    }
  }
}

async function rebarScore(context) {
  const { source, model, change } = context
  const assemblies = linearAssemblies(context)
  const { row, rows, patches, meter, focus } = signaturePatches({ ...context, assemblies })
  const start = row.i + Number(!!row.pickup)
  let stop = model.measures.length
  for (const current of rows.values()) {
    if (current.i > row.i && current.info.explicit) { stop = current.i; break }
  }
  const from = row.info.meter, length = meterLength(meter)
  if (length === meterLength(from) || start >= stop) return editMeterChange(context)
  if (model.tail.some(item => item.value?.type === 'lyrics')) unsupported()
  const defs = await definitions(context)
  const work = { ...context, assemblies, defs }
  const before = stop - start, first = model.measures[start].label
  const voices = model.streams.map((stream, staff) => {
    const bars = readStaff(work, stream, staff, start, stop, meterLength(from))
    const result = rebarVoice({ source, bars, length, trimEnd: true })
    if (focus.stream === stream && focus.bar === first) {
      const position = result.positions[0][focus.index]
      focus.bar = String(Number(first) + (position?.bar ?? 0))
      focus.index = position?.index ?? 0
    }
    return { ...result, bars }
  })
  const after = Math.max(before, ...voices.map(v => v.music.length))
  if (after * voices.length * 12 > SOURCE_BYTES) unsupported()
  const silence = restFor(meter), added = []
  for (let i = 0; i < after; i++) {
    const music = voices.map(voice => voice.music[i] || silence)
    if (i >= before) added.push(music)
    else for (const [staff, voice] of voices.entries()) {
      const bar = voice.bars[i]
      patches.push([bar[0].start, bar.at(-1).markedEnd, music[staff]])
    }
  }
  if (added.length) extend(work, stop, added, patches)
  let at = 0
  const parts = []
  for (const [start, end, text] of patches.sort((a, b) => a[0] - b[0] || a[1] - b[1])) {
    if (start < at || end < start || end > source.length) unsupported()
    parts.push(source.slice(at, start), text)
    at = end
  }
  parts.push(source.slice(at))
  const result = parts.join('')
  if (Buffer.byteLength(result) > SOURCE_BYTES) unsupported()
  const ties = voices.reduce((n, voice) => n + voice.ties, 0)
  return { source: result, focus, summary: { start, first, before, after, from, to: meter, ties, staves: voices.length } }
}

module.exports = { rebarScore, definitions }
