'use strict'

const { EngineError } = require('./engine-process.cjs')
const { flatten, timed } = require('./rhythm.cjs')
const { linearAssemblies, staffReference } = require('./assembly.cjs')
const { repeatAssemblies } = require('./repeat-assemblies.cjs')

const names = new Set([
  'treble', 'bass', 'alto', 'tenor', 'soprano', 'mezzosoprano', 'baritone', 'varbaritone',
  'subbass', 'french', 'treble_8', 'treble^8', 'bass_8', 'bass^8', 'percussion',
])
const unsupported = (message = 'Edit this clef in score.ly.') => { throw new EngineError('unsupported_edit', message) }

// A staff may contain several named voices. A change to one of them
// alone would not represent a staff-wide change. Keep those in the source.
const staffCache = new WeakMap()
function staffAssemblies(snapshot) {
  if (staffCache.has(snapshot)) return staffCache.get(snapshot)
  const { model } = snapshot
  const staves = new Set()
  function visit(item) {
    if (item?.context === 'Staff') {
      const name = staffReference(item.music)
      if (name) staves.add(name)
      return
    }
    if (item?.music) visit(item.music)
    item?.items?.forEach(visit)
  }
  visit(model.tail.find(item => item.type === 'score'))
  const { assemblies: linear = linearAssemblies(snapshot) } = snapshot
  const assemblies = linear ?? repeatAssemblies(snapshot)
  const result = new Map()
  for (const assignment of model.tail) {
    if (assignment.type !== 'assign' || !staves.has(assignment.name)) continue
    const first = assignment.value?.items?.find(item => item.type === 'bar_ref' || item.type === 'repeat')
    const stream = first?.stream ?? first?.music?.items?.find(item => item.type === 'bar_ref')?.stream
    if (assemblies?.has(stream)) result.set(stream, assemblies.get(stream))
  }
  staffCache.set(snapshot, result)
  return result
}

function canSetClefs(snapshot, stream) {
  const staves = staffAssemblies(snapshot)
  return stream === undefined ? staves.size > 0 : staves.has(stream)
}

// A clef at beat one belongs to the assembly. Subsequent changes live in
// the measure definition, between two native timed-event positions.
function* places({ locations, model }, stream, i, frame) {
  const rows = flatten(model.measures[i].bars[stream]?.items)
  if (!frame || !rows) return
  let pending = frame.items.filter(item => item.type === 'clef')
  let previous, index = 0
  for (const { item, path, tuplet } of rows) {
    if (item.type === 'clef') pending.push(item)
    if (!timed.has(item.type)) continue
    const at = locations.get('/measures/' + i + '/bars/' + stream + path)?.at
    const placement = index ? 'inline' : i ? 'bar' : 'initial'
    yield { index, placement, pending, at, previous, tuplet, item, frame }
    pending = []
    previous = at
    index++
  }
}

// The parser locates note heads, but not inline clefs. Bound the search to
// the two adjacent events and skip quoted signs such as ^"\\clef bass".
function existing(source, place) {
  const { pending, at, previous, index, placement, frame } = place
  if (pending.length !== 1 || at == null) return
  const [{ value }] = pending
  if (!names.has(value)) return
  let start = pending[0].at
  if (index) {
    if (previous == null || previous >= at) return
    const tokens = source.slice(previous, at).matchAll(/%[^\r\n]*|"(?:\\.|[^"\\\r\n])*"|\\clef\b/g)
    const matches = Array.from(tokens).filter(m => m[0] === '\\clef')
    if (matches.length !== 1) return
    start = previous + matches[0].index
  } else if (!Number.isSafeInteger(start) || start < frame.start || start >= frame.end) return
  const token = /\\clef\s+("[a-z]+(?:[_^]8)?"|[a-z]+\b)/y
  token.lastIndex = start
  const match = token.exec(source)
  if (!match || token.lastIndex > (index ? at : frame.end)) return
  const quoted = match[1].startsWith('"')
  if ((quoted ? match[1].slice(1, -1) : match[1]) !== value) return
  return {
    start, end: token.lastIndex, valueAt: token.lastIndex - match[1].length, quoted,
    info: { value, placement, removable: placement !== 'initial' },
  }
}

function clefMap(snapshot, { sourceSpans = false } = {}) {
  const result = new Map()
  for (const [stream, frames] of staffAssemblies(snapshot)) {
    for (const [i, frame] of frames.entries()) {
      const bar = snapshot.model.measures[i].label
      for (const place of places(snapshot, stream, i, frame)) {
        if (!place.pending.length) continue
        const found = existing(snapshot.source, place)
        // Later printed changes use consecutive per-bar ordinals. If one
        // location is lost, a subsequent clef must not inherit its number.
        if (place.index && (!found || place.item.type === 'skip')) break
        if (!found) continue
        // Use the writer's verified bounds in the original UTF-16 source.
        // The text area normalizes line endings separately.
        if (sourceSpans) found.info.sourceSpan = { start: found.start, end: found.end }
        result.set(stream + '.' + bar + ':' + place.index, found.info)
      }
    }
  }
  return result
}

function editClef({ source, model, locations, i, event, change, focus }) {
  const { stream, index } = focus
  const { value } = change
  if (value !== '' && !names.has(value)) throw new EngineError('invalid_edit', 'Choose a supported clef.')
  const snapshot = { source, model, locations }
  const frame = staffAssemblies(snapshot).get(stream)?.[i]
  const place = Array.from(places(snapshot, stream, i, frame)).find(p => p.index === index)
  if (!place || place.item !== event.item || place.at == null || place.at !== (event.tokens[0]?.at ?? event.start))
    unsupported()
  if (place.tuplet?.index) unsupported('Place the clef before the first note of the tuplet.')
  const old = existing(source, place)
  if (!old && (place.pending.length || place.placement === 'initial')) unsupported()
  if (value === '') {
    if (!old) return { source, focus }
    if (!old.info.removable) throw new EngineError('invalid_edit', 'The initial clef cannot be removed.')
    const end = old.end + (source[old.end] === ' ' ? 1 : 0)
    const gap = /[a-zA-Z]/.test(source[old.start - 1]) && /[a-zA-Z]/.test(source[end]) ? ' ' : ''
    return { source: source.slice(0, old.start) + gap + source.slice(end), focus }
  }
  const text = old?.quoted || /[_^]/.test(value) ? '"' + value + '"' : value
  if (old) return { source: source.slice(0, old.valueAt) + text + source.slice(old.end), focus }

  let at = index ? event.start : frame.end
  if (index && place.tuplet) {
    // Inside a tuplet the native engine rejects clefs. Attach a change
    // for the first note immediately before its verified wrapper instead.
    const wrapper = /\\tuplet\s+(\d+)\/(\d+)\s*\{\s*$/.exec(source.slice(place.previous, at))
    if (!wrapper || +wrapper[1] !== place.tuplet.actual || +wrapper[2] !== place.tuplet.normal) unsupported()
    at -= wrapper[0].length
  }
  return { source: source.slice(0, at) + '\\clef ' + text + ' ' + source.slice(at), focus }
}

module.exports = { clefMap, editClef, canSetClefs }
