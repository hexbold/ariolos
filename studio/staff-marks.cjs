'use strict'

const { EngineError } = require('./engine-process.cjs')
const { staffReference } = require('./assembly.cjs')
const { toggleArticulations } = require('./expressions.cjs')
const { timed, flatten } = require('./rhythm.cjs')
const { voicesInBar } = require('./voices.cjs')

function invalid(message = 'Choose a range of whole measures on one or more staves.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message = 'Edit this staff range in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}

// Several independently assembled streams may share one staff in an
// imported score. They cannot safely receive one dynamic per stream.
function checkStaves(node) {
  if (node.context === 'Staff') {
    if (!staffReference(node.music)) unsupported()
  } else if (node.type === 'context') checkStaves(node.music)
  else node.items?.forEach(checkStaves)
}

// Keep native slots for spacers, including the ones before a second voice.
// Neither a hidden spacer nor a grace note is a place to add a new sign.
function eventsAt({ source, model, locations, eventsInBar }, stream, i, startOnly) {
  const measure = model.measures[i]
  const voices = voicesInBar(model, locations, i, stream) || [{ measure, locations, offset: 0 }]
  const points = []
  for (const voice of voices) {
    const items = voice.measure.bars[stream].items
    const notes = flatten(items)?.filter(row => timed.has(row.item.type))
    const events = eventsInBar(source, voice.locations, voice.measure, stream, i, {})
    if (!events.length || events.length !== notes?.length) unsupported()
    for (let j = 0; j < (startOnly ? 1 : events.length); j++) {
      const event = events[j]
      if (notes[j].item.type === 'skip') {
        if (startOnly && notes[j].item.post?.some(m => m.kind === 'dynamic')) unsupported()
        continue
      }
      if (!event || (startOnly && event.onset !== 0)) unsupported()
      if (startOnly || event.tokens.length) points.push({ event, index: voice.offset + j })
    }
  }
  return points
}

function openHairpin(model, stream, start) {
  const open = []
  for (let i = 0; i < start; i++) {
    const items = model.measures[i].bars[stream].items
    const parts = items.length === 1 && items[0].type === 'sim'
      ? items[0].items.filter(row => row.type === 'seq').map(row => row.items) : [items]
    for (const [voice, part] of parts.entries()) {
      const rows = flatten(part)
      if (!rows) unsupported('Check the preceding voices in score.ly.')
      for (const { item } of rows) for (const mark of item.post || []) {
        if (mark.kind === 'hairpin') open[voice] = mark.value !== '!'
        if (mark.kind === 'dynamic') open[voice] = false
      }
    }
  }
  return open.some(Boolean)
}

function dynamicAt(context, stream, i) {
  const { source, model, change, marks, separateCommand } = context
  const points = eventsAt(context, stream, i, true)
  if (!points.length) unsupported()
  const marked = points.filter(({ event }) => event.post.some(mark => mark.kind === 'dynamic'))
  if (marked.length > 1) unsupported('Another voice has a dynamic at this position.')
  const point = marked[0] ?? points[0]
  const { event } = point
  const signs = event.post.filter(mark => mark.kind === 'dynamic')
  if (signs.length > 1) unsupported('There is more than one such marking. Edit them in score.ly.')
  const sign = signs[0]
  if (sign?.value === change.value) return { point }
  // An existing dynamic may already close a hairpin. Replacing it at its
  // exact position preserves the endpoint, but adding a new one cuts it.
  if (!sign && openHairpin(model, stream, i)) unsupported('Adding this dynamic would change a hairpin.')
  const { start, end, token } = sign ? marks(source, event, sign)
    : { start: event.end, end: event.end, token: '\\' }
  const prefix = sign ? token.slice(0, -sign.value.length) : token
  const text = separateCommand(source, start, end, prefix + change.value)
  return { point, replacing: !!sign, patch: { start, end, text } }
}

function editStaffMarks(context) {
  const { source, model, change, dynamics, patchRange } = context
  const { operation, streams, bar, endBar = bar, value, replace } = change
  const first = model.measures.findIndex(m => m.label === bar)
  const last = model.measures.findIndex(m => m.label === endBar)
  if (change.action !== 'staffMarks' || !['articulation', 'dynamic'].includes(operation) ||
      first < 0 || last < first || !Array.isArray(streams) || !streams.length ||
      new Set(streams).size !== streams.length || !streams.every(s => model.streams.includes(s)) ||
      ![undefined, false, true].includes(replace) || (replace && operation !== 'dynamic')) invalid()
  checkStaves(model.tail.find(node => node.type === 'score'))
  let firstPoint, patches
  if (operation === 'dynamic') {
    if (!dynamics.has(value)) invalid('Choose a supported dynamic or articulation.')
    const targets = streams.map(stream => dynamicAt(context, stream, first))
    if (!replace && targets.some(target => target.replacing))
      unsupported('The selection already starts with a different dynamic.')
    firstPoint = targets[0].point
    patches = targets.flatMap(target => target.patch ? [target.patch] : [])
  } else {
    const selected = []
    for (let i = first; i <= last; i++) for (const stream of streams) {
      const points = eventsAt(context, stream, i, false)
      firstPoint ??= points[0]
      for (const { event } of points) selected.push(event)
    }
    // Toggle once over the entire selection. Toggling each voice separately
    // could remove the sign from one voice while adding it to another.
    patches = toggleArticulations({ ...context, selected, value })
  }
  const { stream, bar: focusBar } = firstPoint.event.data
  return { source: patchRange(source, patches), focus: { stream, bar: focusBar, index: firstPoint.index, head: 0 },
    summary: { destinationEnd: endBar } }
}

module.exports = { editStaffMarks }
