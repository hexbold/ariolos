'use strict'

const { EngineError } = require('./engine-process.cjs')
const { voicesInBar } = require('./voices.cjs')
const { flatten, timed, setTimes, writtenDuration } = require('./rhythm.cjs')
const { meterChanges, meterLength } = require('./meter-change.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')

function invalid() { throw new EngineError('invalid_edit', 'Choose a visible or hidden rest.') }
function unsupported(message = 'Only an unmarked rest outside a tuplet can change visibility.') {
  throw new EngineError('unsupported_edit', message)
}

function metersFor(snapshot) {
  return snapshot.meters?.size ? snapshot.meters :
    meterChanges({ ...snapshot, assemblies: writtenAssemblies(snapshot) })
}

function branches({ model, locations, projections }, i, stream) {
  const measure = model.measures[i], staff = measure.bars[stream]
  if (!staff?.items?.length || staff.mode === 'drum') return []
  if (staff.items[0].type !== 'sim') return [{ measure, locations, offset: 0, voice: 1 }]
  if (projections?.has(staff)) return projections.get(staff)
  const views = voicesInBar(model, locations, i, stream) || []
  projections?.set(staff, views)
  return views
}

// A spacer has a parser position and a timed index, but no printed rest.
// Keep it out of the editor's visible event chain and free-rest consumers.
function restsInBar(snapshot, i, stream, meter, hiddenOnly) {
  const { source } = snapshot
  const views = branches(snapshot, i, stream), result = []
  for (const { measure, locations, offset, voice } of views) {
    const bar = measure.label, items = measure.bars[stream].items
    if (hiddenOnly && !items.some(item => item.type === 'skip')) continue
    const rows = flatten(items)?.filter(row => timed.has(row.item.type))
    if (!rows?.length) continue
    // Scales are legal on s and R but not r. Only claim such a slot when
    // it spans an entire monophonic measure of a known length.
    const full = views.length === 1 && bar !== '0' && items.length === 1 && !!meter
    const timeline = rows.map(({ item, tuplet }) => {
      const written = writtenDuration(full && item.type === 'skip' ? { ...item, type: 'mrest' } : item)
      return written && { data: { ...written, tuplet } }
    })
    if (timeline.some(e => !e)) continue
    setTimes(timeline)
    if (meter && bar !== '0' && timeline.at(-1).finish !== meterLength(meter.meter)) continue
    for (const [voiceIndex, row] of rows.entries()) {
      const { item, path, tuplet, trailingCommand } = row
      const letter = { rest: 'r', mrest: 'R', skip: 's' }[item.type]
      if (!letter || (hiddenOnly && letter !== 's') || (letter === 'R' && !full) ||
          item.position || item.post?.length || item.tremolo || tuplet || trailingCommand) continue
      const { onset, data } = timeline[voiceIndex]
      const loc = locations.get('/measures/' + i + '/bars/' + stream + path)
      if (!Number.isSafeInteger(onset) || !Number.isSafeInteger(loc?.at) || source[loc.at] !== letter) continue
      let at = loc.at + 1, duration = data.duration
      while (source[at] === ' ' || source[at] === '\t') at++
      if (duration.endsWith('/1') && !source.startsWith(duration, at)) duration = duration.slice(0, -2)
      if (!source.startsWith(duration, at) || /[\d.*\/]/.test(source[at + duration.length] || '')) continue
      const point = { stream, bar, index: offset + voiceIndex, voice, voiceIndex, onset, duration,
        fullRest: full, line: loc.line, col: loc.col }
      if (data.durationTicks) point.durationTicks = data.durationTicks
      if (meter) point.meter = meter
      result.push({ at: loc.at, letter, point })
    }
  }
  return result
}

function hiddenRests(snapshot) {
  const { model, visibleEvents } = snapshot
  const result = []
  // The renderer also calls drum and tempo-adjacent rests free for input.
  // Only enable hiding those confirmed here by the same checks as an edit.
  const candidates = new Map()
  for (const event of visibleEvents ?? []) {
    if (!event.freeRest) continue
    const key = event.stream + '.' + event.bar
    if (!candidates.has(key)) candidates.set(key, new Map())
    candidates.get(key).set(event.index, event)
  }
  let meters
  for (const [i, measure] of model.measures.entries()) {
    for (const stream of model.streams) {
      const free = candidates.get(stream + '.' + measure.label)
      const items = measure.bars[stream]?.items
      if (!free && !items?.some(item => item.type === 'skip' ||
          (item.type === 'sim' && item.items?.some(seq => seq.items?.some(e => e.type === 'skip'))))) continue
      meters ??= metersFor(snapshot)
      for (const { letter, point } of restsInBar(snapshot, i, stream, meters.get(measure.label), !free)) {
        if (letter === 's') result.push(point)
        else free?.delete(point.index)
      }
      if (free) for (const event of free.values()) event.visibilityLocked = true
    }
  }
  return result
}

// Prefer the next printed note or rest in this voice, then the preceding one,
// skipping positions about to disappear. A blank bar keeps a selection here.
function neighbor(snapshot, i, point, eventsInBar, hiding) {
  const { source, model } = snapshot
  const { stream, voice, index } = point
  const printed = e => e && !hiding.has(e.start)
  const last = model.measures.length - 1
  for (let distance = 0; distance <= Math.max(i, last - i); distance++) {
    for (const n of distance ? [i + distance, i - distance] : [i]) {
      if (n < 0 || n > last) continue
      const views = branches(snapshot, n, stream).sort((a, b) => Number(b.voice === voice) - Number(a.voice === voice))
      for (const view of views) {
        const events = eventsInBar(source, view.locations, view.measure, stream, n, {})
        const at = n === i ? index - view.offset : n < i ? events.length : -1
        // A branch made entirely invisible should leave the cursor on
        // the same beat of another voice, regardless of its global offset.
        const next = n === i && view.voice !== voice
          ? events.findLast(e => printed(e) && e.onset <= point.onset) ?? events.find(printed)
          : events.find((e, j) => j > at && printed(e)) ?? events.findLast((e, j) => j < at && printed(e))
        if (next) return { stream, bar: view.measure.label, index: view.offset + next.data.index, head: 0 }
      }
    }
  }
  unsupported('Keep at least one visible note or rest in this staff.')
}

function visibility({ source, model, locations, change, eventsInBar = require('./edit.cjs').eventsInBar }, batch) {
  const { action, visible } = change ?? {}
  const targets = batch ? change?.targets : [change]
  if (action !== (batch ? 'batchRestVisibility' : 'restVisibility') || typeof visible !== 'boolean' ||
      !Array.isArray(targets) || !targets.length || targets.length > 512) invalid()
  const snapshot = { source, model, locations, projections: new Map() }
  const labels = new Map(model.measures.map((m, i) => [m.label, i]))
  const streams = new Set(model.streams), bars = new Map(), first = new Map()
  const seen = new Set(), patches = []
  let meters
  for (const target of targets) {
    if (!target || typeof target !== 'object' || Array.isArray(target)) invalid()
    const { stream, bar, index, voice, head = 0 } = target
    const i = labels.get(bar)
    if (i === undefined || !streams.has(stream) || !Number.isSafeInteger(index) || index < 0 || head !== 0 ||
        ((batch || voice !== undefined) && (!Number.isSafeInteger(voice) || voice < 1 || voice > 4))) invalid()
    const key = stream + '.' + bar
    if (!bars.has(key)) {
      meters ??= metersFor(snapshot)
      const rests = restsInBar(snapshot, i, stream, meters.get(bar), false)
      bars.set(key, new Map(rests.map(rest => [rest.point.index, rest])))
    }
    const rest = bars.get(key).get(index)
    if (!rest) unsupported()
    const { at, letter, point } = rest
    // Global indices alone cannot prove that a stale target still belongs
    // to the requested voice. Only single-rest changes may be idempotent.
    const unchanged = visible === (letter !== 's')
    if ((voice !== undefined && voice !== point.voice) || seen.has(at) || (batch && unchanged)) invalid()
    seen.add(at)
    if (!first.has(stream)) first.set(stream, { i, point })
    if (!unchanged) patches.push({ start: at, end: at + 1, text: visible ? (point.fullRest ? 'R' : 'r') : 's' })
  }
  let focus
  for (const { i, point } of first.values()) {
    const { stream, bar, index } = point
    // Check every affected staff even after picking the first focus.
    const next = visible ? { stream, bar, index, head: 0 } : neighbor(snapshot, i, point, eventsInBar, seen)
    focus ??= next
  }
  return { source: patches.length ? require('./edit.cjs').patchRange(source, patches) : source, focus }
}

function editRestVisibility(context) { return visibility(context, false) }
function editBatchRestVisibility(context) { return visibility(context, true) }

module.exports = { hiddenRests, editRestVisibility, editBatchRestVisibility }
