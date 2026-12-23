'use strict'

const { EngineError } = require('./engine-process.cjs')
const { branchTiming, delimiters, readVoicesInBar } = require('./voices.cjs')
const { speller, timed } = require('./rhythm.cjs')

function unsupported(message = 'Edit these voices in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}
function missing() { unsupported('Choose existing source voices and consecutive destination voices.') }
function crossing() { unsupported('A line or tie crosses the selection boundary.') }

// The outer cell is already proven by --slices. Verify the inner braces
// against actual parser positions, counting spacers but not grace children.
function readCell(context, cell, offset) {
  const { source, model, locations, eventsInBar } = context
  const { stream, i, duration, text } = cell
  const measure = model.measures[i], label = measure.label
  const views = measure.bars[stream].items[0].type === 'sim'
    ? readVoicesInBar(context, i, stream) : [{ measure, locations }]
  if (!views) unsupported()
  // delimiters expects one definition line. Normalize line breaks only in
  // the mask, preserving all character offsets and the original source.
  const prefix = stream + '.' + label + ' = { '
  const line = prefix + text.replace(/[\r\n]/g, ' ') + ' }'
  const parts = views.map(view => {
    const items = view.measure.bars[stream].items
    const timing = branchTiming(items)
    if (!timing || timing.length !== duration) unsupported()
    const events = view.events ?? eventsInBar(source, view.locations, view.measure, stream, i, {}, false, true)
    const leaves = timing.rows.filter(r => timed.has(r.item.type))
    if (events.length !== leaves.length) unsupported()
    const anchors = [], levels = [], pedal = []
    for (const [j, { path, item }] of leaves.entries()) {
      const at = view.locations.get('/measures/' + i + '/bars/' + stream + path)?.at
      if (!Number.isSafeInteger(at)) unsupported()
      if (item.type === 'skip') {
        if (item.post?.length || source[at] !== 's') unsupported()
        let start = at + 1
        while (source[start] === ' ' || source[start] === '\t') start++
        const { duration } = timing.events[j].data
        if (!source.startsWith(duration, start) || /[\d.*\/]/.test(source[start + duration.length] || '')) unsupported()
      } else if (events[j]?.item !== item) unsupported()
      anchors.push(at - offset + prefix.length)
      const { onset } = timing.events[j]
      for (const m of item.post ?? []) {
        if (m.kind === 'dynamic' || m.kind === 'hairpin') levels.push([onset, m.kind, m.value])
        if (m.name === 'sustainOn' || m.name === 'sustainOff') pedal.push([onset, m.name])
      }
    }
    const free = items.every(item => ['rest', 'mrest'].includes(item.type) && !item.post?.length &&
      !item.position && !item.tremolo)
    const sounds = events.some(event => event && event.tokens.length)
    const graces = timing.rows.reduce((n, row) => n + (row.item.type === 'grace' ? row.item.items.length : 0), 0)
    return { items, anchors, count: events.length, graces, first: events.findIndex(Boolean), free, sounds, levels, pedal }
  })
  const { groups } = delimiters(line, parts.map(p => p.anchors[0]), stream, label)
  const ranges = groups.map(({ start, end }, j) => {
    const part = parts[j]
    if (part.anchors.some(at => at <= start || at >= end)) unsupported()
    const inner = line.slice(start + 1, end - 1)
    const from = start + 1 - prefix.length + inner.search(/\S/)
    const until = from + inner.trim().length
    part.text = text.slice(from, until)
    return { from, until, close: end - prefix.length }
  })
  return { ...cell, label, ranges, parts, after: [...parts], changes: new Set() }
}

// Convert byte offsets from --slices to JS positions once, in file order.
// The two blocks can refer to disjoint voices of the very same cell.
function readCells(context, original, target) {
  const input = Buffer.from(context.source)
  const unique = new Map([...original, ...target].map(cell => [cell.start, cell]))
  const cells = new Map()
  let at = 0, offset = 0
  for (const cell of [...unique.values()].sort((a, b) => a.start - b.start)) {
    if (cell.start < at || input.toString('utf8', cell.start, cell.end) !== cell.text) unsupported()
    offset += input.toString('utf8', at, cell.start).length
    cells.set(cell.start, readCell(context, cell, offset))
    at = cell.end
    offset += cell.text.length
  }
  return cells
}

function silence(cell) {
  const values = cell.after.length === 1 ? [cell.rest]
    : speller(cell.duration, unsupported)(cell.duration, 0).map(d => 'r' + d)
  return { text: values.join(' '), count: values.length, first: 0,
    items: [{ type: 'rest' }], free: true, levels: [], pedal: [] }
}

function body({ parts, after, ranges, text }) {
  if (parts.length === 1) return after.length === 1 ? after[0].text
    : '<< ' + after.map(p => '{ ' + p.text + ' }').join(' \\\\ ') + ' >>'
  let at = 0, result = ''
  for (const [j, { from, until }] of ranges.entries()) {
    result += text.slice(at, from) + after[j].text
    at = until
  }
  const end = ranges.at(-1).close
  result += text.slice(at, end)
  for (const part of after.slice(parts.length)) result += ' \\\\ { ' + part.text + ' }'
  return result + text.slice(end)
}

// Unlike logical event addresses, engraving IDs include every grace.
// Both count a hidden spacer, and count an entire chord as one event.
function engravingRanges(parts, changes) {
  const ranges = []
  let start = 0
  for (const [j, part] of parts.entries()) {
    const end = start + part.count + (part.graces ?? 0)
    if (changes.has(j)) ranges.push([start, end])
    start = end
  }
  return ranges
}

// A solo bar and the first simultaneous branch are distinct playback voices. Check
// transitions inside each block with the span state that guards its edges.
function checkLines(cells, visitMusic) {
  const states = []
  let previous
  // An untouched parallel branch may legitimately continue an outside
  // slur or tie. readStaff already checked shared controls at both edges.
  const involved = cells.every(cell => cell.parts.length > 1)
    ? new Set(cells.flatMap(cell => [...cell.changes])) : null
  const open = state => Object.values(state).some(Boolean)
  for (const cell of cells) {
    if (previous && (previous.i + 1 !== cell.i || (previous.after.length === 1) !== (cell.after.length === 1)) &&
        states.some(open)) crossing()
    if (states.slice(cell.after.length).some(open)) crossing()
    for (const [j, part] of cell.after.entries()) {
      if (involved && !involved.has(j)) continue
      visitMusic(part.items, states[j] ??= {}, true, { count: 0 })
    }
    previous = cell
  }
  if (states.some(open)) crossing()
}

// A shared playback command can be transferred between branches without
// changing the staff timeline. Preserve onset and order at equal beats.
function timeline(parts, kind) {
  return parts.flatMap(part => part[kind]).sort((a, b) => a[0] - b[0])
}

// A changed absolute level can carry through silent bars, even beyond
// the target block. An untouched explicit level ends that uncertainty.
function guardControls(model, cells) {
  if (!cells.some(c => [...c.parts, ...c.after].some(p => p.levels.length || p.pedal.length))) return
  const stream = cells[0].stream
  if (cells.every(c => c.after.length === 1) &&
      !model.measures.some(m => m.bars[stream]?.items.some(item => item.type === 'sim'))) return
  const volume = () => unsupported('Dynamics would affect another voice on this staff.')
  const absolute = value => /^(?:p{1,5}|f{1,5}|mp|mf)$/.test(value)
  const reset = item => item.post?.some(m => m.kind === 'dynamic' && absolute(m.value)) ||
    (item.type === 'tuplet' && item.items.some(reset))
  const repeated = model.tail.some(row => row.value?.items?.some(item => item.type === 'repeat'))
  const byIndex = new Map(cells.map(cell => [cell.i, cell]))
  let dirty = false, oldPedal = false, newPedal = false
  for (let i = cells[0].i; i < model.measures.length; i++) {
    const cell = byIndex.get(i)
    if (!cell) {
      if (dirty) {
        const items = model.measures[i].bars[stream]?.items
        if (!items || items.some(item => item.type === 'sim')) volume()
        if (items.some(reset)) dirty = false
      }
      continue
    }
    const playing = cell.after.some((p, j) => !cell.changes.has(j) && (p.sounds || p.levels.length || p.pedal.length))
    const multiple = kind => [cell.parts, cell.after].some(parts => parts.filter(p => p[kind].length).length > 1)
    const before = timeline(cell.parts, 'levels'), after = timeline(cell.after, 'levels')
    if (JSON.stringify(before) !== JSON.stringify(after)) {
      if (multiple('levels') || repeated) volume()
      dirty = true
    } else if (after.some(([at, kind, value]) => kind === 'dynamic' && absolute(value) && (!playing || !at))) {
      dirty = false
    }
    if (dirty && playing) volume()
    const old = timeline(cell.parts, 'pedal'), next = timeline(cell.after, 'pedal')
    const changed = JSON.stringify(old) !== JSON.stringify(next)
    if ((changed && multiple('pedal')) || ((changed || oldPedal !== newPedal) && playing))
      unsupported('Another voice controls the pedal here.')
    if (old.length) oldPedal = old.at(-1)[1] === 'sustainOn'
    if (next.length) newPedal = next.at(-1)[1] === 'sustainOn'
  }
}

function mapStaffVoices(context, original, target) {
  const { change: { voices, operation, replace }, visitMusic } = context
  const reader = { ...context, eventsInBar: require('./edit.cjs').eventsInBar }
  const cells = readCells(reader, original, target)
  const exchange = operation === 'exchange'
  function assign(cell, index, value) {
    if (cell.changes.has(index)) unsupported('Source and destination overlap.')
    cell.changes.add(index)
    cell.after[index] = value
  }
  for (const [j, item] of original.entries()) {
    const src = cells.get(item.start), dst = cells.get(target[j].start)
    for (const { from, to } of voices) {
      const music = src.parts[from - 1], prior = dst.parts[to - 1]
      if (!music || (exchange && !prior)) missing()
      if (prior && !prior.free && !exchange && !replace) unsupported('The destination contains music or markings.')
      assign(dst, to - 1, music)
      if (exchange || operation === 'move') assign(src, from - 1, exchange ? prior : null)
    }
  }
  const staves = new Map(), rests = new Map(), patches = [], voiceRanges = []
  for (const cell of cells.values()) {
    if (!cell.changes.size) continue
    for (const [j, part] of cell.after.entries()) {
      if (part === undefined) missing()
      if (part === null) {
        const key = cell.after.length === 1 ? cell.rest : cell.duration
        if (!rests.has(key)) rests.set(key, silence(cell))
        cell.after[j] = rests.get(key)
      }
    }
    if (!staves.has(cell.stream)) staves.set(cell.stream, [])
    staves.get(cell.stream).push(cell)
    voiceRanges.push({ stream: cell.stream, bar: cell.label,
      before: engravingRanges(cell.parts, cell.changes), after: engravingRanges(cell.after, cell.changes) })
    const text = body(cell)
    if (text !== cell.text) patches.push({ start: cell.start, end: cell.end, text })
  }
  for (const staff of staves.values()) {
    staff.sort((a, b) => a.i - b.i)
    checkLines(staff, visitMusic)
    guardControls(context.model, staff)
  }
  const first = voices[0].to - 1
  for (const item of target) {
    if (item.stream !== target[0].stream) break
    const { after, stream, label } = cells.get(item.start)
    if (after[first].first < 0) continue
    const index = after.slice(0, first).reduce((sum, p) => sum + p.count, after[first].first)
    return { patches, voiceRanges, focus: { stream, bar: label, index, head: 0 } }
  }
  unsupported('Choose a visible note or rest.')
}

module.exports = { mapStaffVoices }
