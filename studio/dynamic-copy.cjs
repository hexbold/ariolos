'use strict'

const { EngineError } = require('./engine-process.cjs')
const { projectVoice } = require('./voices.cjs')
const { sharedStaff } = require('./dynamic-voices.cjs')
const { flatten, timed } = require('./rhythm.cjs')
const { sameBeat } = require('./renderer/selection-context.js')

function invalid(message = 'Select dynamics or complete hairpins.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message = 'Select a continuous passage of simple notes and rests.') {
  throw new EngineError('unsupported_edit', message)
}
const cut = () => unsupported('Select the entire hairpin.')
const conflict = () => unsupported('The destination has a different hairpin.')
const address = ({ stream, bar, index }) => ({ stream, bar, index })
const at = (event, point) => event?.bar === point.bar && event.index === point.index
const key = event => event.bar + ':' + event.index
const valid = point => typeof point?.bar === 'string' && Number.isSafeInteger(point.index) && point.index >= 0
const inVoice = (event, stream, voice) => event.stream === stream && (event.voice ?? 1) === voice
const expression = sign => sign.kind === 'dynamic' || sign.kind === 'hairpin'
const opening = sign => sign.kind === 'hairpin' && sign.value !== '!'

function writtenSigns(row) {
  if (!row) unsupported()
  const signs = (row.item.post || []).filter(expression)
  if (signs.filter(m => m.kind === 'dynamic').length > 1)
    unsupported('There is more than one such marking. Edit them in score.ly.')
  return signs
}

// listEvents links only complete, unambiguous spans. Inspect the written
// signs too: an unclosed \< or a lone \! must not disappear from a copy.
function passage(snapshot, events, change) {
  const { stream, end } = change
  const first = events.find(e => e.stream === stream && at(e, change))
  const voice = first?.voice ?? 1
  const track = events.filter(e => inVoice(e, stream, voice))
  const start = track.indexOf(first), stop = track.findIndex(e => at(e, end))
  if (start < 0 || stop < start) invalid('Select a forward range on one staff.')
  for (const [point, event] of [[change, first], [end, track[stop]]]) {
    if ((point.voice !== undefined && point.voice !== voice) || (point.head !== undefined &&
        (!Number.isSafeInteger(point.head) || point.head < 0 || point.head >= Math.max(1, event.pitches.length)))) invalid()
  }
  const selected = track.slice(start, stop + 1)
  // Only the endpoints refer to this voice. Destination staves have their
  // own voice numbering and are resolved independently by beat.
  const view = projectVoice(snapshot.model, snapshot.locations, { ...address(change), end })
  const measures = view.model.measures
  const from = measures.findIndex(m => m.label === first.bar)
  const through = measures.findIndex(m => m.label === end.bar)
  let cursor = 0, open = null
  for (let i = 0; i <= through; i++) {
    const measure = measures[i]
    const rows = flatten(measure.bars[stream]?.items)?.filter(row => timed.has(row.item.type))
    if (!rows || (i >= from && !rows.length)) unsupported()
    const last = i === through ? view.change.end.index : rows.length - 1
    for (let j = 0; j <= last; j++) {
      if (i < from || (i === from && j < view.change.index)) {
        const sign = rows[j].item.post?.findLast(expression)
        if (sign) open = opening(sign)
        continue
      }
      if (!cursor && open) cut()
      const event = selected[cursor++]
      if (event?.bar !== measure.label || (event.voiceIndex ?? event.index) !== j ||
          !Number.isFinite(event.onset) || event.drums) unsupported()
      for (const sign of writtenSigns(rows[j])) {
        if (opening(sign)) {
          if (open || !event.hairpinEnd) cut()
          open = event.hairpinEnd
        } else {
          if ((sign.kind === 'hairpin' && !open) || (open && !at(event, open))) cut()
          open = null
        }
      }
    }
  }
  if (open) cut()
  if (cursor !== selected.length) unsupported()
  return selected
}

// Only the marked beats need matching attacks. A destination may subdivide
// the intervening music differently or have a printed rest at an endpoint.
function plan(snapshot, events, selected, { stream, voice = 1 }) {
  const rows = new Map(), endpoints = new Map(selected.map(e => [key(e), e]))
  const stops = new Set()
  for (const event of events) {
    if (!inVoice(event, stream, voice)) continue
    if (event.hairpinEnd) stops.add(key(event.hairpinEnd))
    if (!rows.has(event.bar)) rows.set(event.bar, [])
    rows.get(event.bar).push(event)
  }
  let written
  function target(event) {
    const matches = rows.get(event.bar)?.filter(e => sameBeat(e.onset, event.onset))
    if (matches?.length !== 1) unsupported('The destination has no event at this beat.')
    const point = matches[0]
    if (point.drums) unsupported()
    // A lone opener/stop has no link in listEvents. In particular it must
    // never turn the normal range command into an accidental toggle.
    if (point.postMarks.length) {
      written ??= new Map(projectVoice(snapshot.model, snapshot.locations, address(point)).model.measures
        .map(m => [m.label, m.bars[stream]?.items]))
      const items = flatten(written.get(point.bar))?.filter(r => timed.has(r.item.type))
      for (const sign of writtenSigns(items?.[point.voiceIndex ?? point.index])) {
        if (sign.kind === 'hairpin' && !(opening(sign) ? point.hairpinEnd : stops.has(key(point)))) conflict()
      }
    }
    return point
  }
  let first, changed
  const levels = [], lines = []
  for (const event of selected) {
    if (!event.dynamic && !event.hairpinEnd) continue
    const point = target(event)
    first ??= point
    if (event.dynamic) {
      if (point.dynamic && point.dynamic !== event.dynamic) unsupported('The destination has a different dynamic.')
      if (!point.dynamic) {
        changed ??= point
        levels.push({ action: 'dynamic', ...address(point), value: event.dynamic })
      }
    }
    if (event.hairpinEnd) {
      const last = endpoints.get(key(event.hairpinEnd))
      if (!last) cut()
      const end = address(target(last)), operation = event.hairpinDirection
      // The normal range action toggles a matching span or reverses one
      // pointing the other way. Neither is appropriate when copying.
      if (point.hairpinEnd) {
        if (!at(point.hairpinEnd, end) || point.hairpinDirection !== operation) conflict()
      } else {
        changed ??= point
        lines.push({ action: 'range', ...address(point), operation, end })
      }
    }
  }
  if (!first) invalid()
  return { focus: { ...address(changed ?? first), head: 0 }, steps: [...levels, ...lines] }
}

// Run in request order, retaining the native error code and diagnostics.
async function destinations(items, visit) {
  const results = []
  for (const [index, item] of items.entries()) {
    try {
      results.push(await visit(item))
    } catch (error) {
      if (items.length > 1 && error instanceof EngineError)
        error.message = 'Destination ' + (index + 1) + ': ' + error.message
      throw error
    }
  }
  return results
}

async function copyDynamics(source, change, signal) {
  const { editScore, listEvents, parse } = require('./edit.cjs')
  const { stream, end, to } = change || {}
  if (change?.action !== 'copyDynamics' || !valid(change) || !valid(end) ||
      typeof stream !== 'string' || (end.stream !== undefined && end.stream !== stream)) invalid()
  const requested = Array.isArray(to) ? to : [to]
  const streams = new Set([stream])
  if (!requested.length) invalid('Choose a different destination staff.')
  const targets = await destinations(requested, target => {
    if (Array.isArray(target) || typeof target?.stream !== 'string' || streams.has(target.stream) ||
        (target.voice !== undefined && ![1, 2, 3, 4].includes(target.voice)) ||
        Object.keys(target).some(k => k !== 'stream' && k !== 'voice')) invalid('Choose a different destination staff.')
    streams.add(target.stream)
    return { stream: target.stream, voice: target.voice }
  })
  const snapshot = await parse(source, signal)
  const { model } = snapshot
  function checkStaff(name) {
    if (!model.streams.includes(name)) invalid('Unknown staff or bar.')
    if (sharedStaff(model, name)) unsupported('Check the preceding voices in score.ly.')
  }
  checkStaff(stream)
  const events = await listEvents(source, { signal })
  const selected = passage(snapshot, events, change)
  const plans = await destinations(targets, target => {
    checkStaff(target.stream)
    return plan(snapshot, events, selected, target)
  })
  const focus = (plans.find(p => p.steps.length) ?? plans[0]).focus

  // Every plan addresses the same snapshot. Adding post-events preserves
  // those addresses. Keep the candidate private until even the last staff
  // passes the normal voice and overlap guards. Levels precede linked lines.
  await destinations(plans, async ({ steps }) => {
    for (const step of steps) source = (await editScore(source, step, { signal })).source
  })
  return { source, focus }
}

module.exports = { copyDynamics }
