'use strict'

const { EngineError, parseJSON, withEngine } = require('./engine-process.cjs')
const { staffReference } = require('./assembly.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')
const { meterRows, meterLength } = require('./meter-change.cjs')
const { restFor } = require('./append-bar.cjs')
const { lyricMap } = require('./lyrics.cjs')
const { timed } = require('./rhythm.cjs')

function invalid(message = 'Choose a range of whole measures on one or more staves.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message = 'Edit this staff range in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}
function protectedCell() { unsupported('Keep comments and changes outside the selected measures.') }
function crossing() { unsupported('A line or tie crosses the selection boundary.') }

function request(model, change) {
  const { action, operation, streams, bar, endBar = bar, to, replace, voices } = change
  const valid = names => Array.isArray(names) && names.length && new Set(names).size === names.length &&
    names.every(name => model.streams.includes(name))
  const index = label => model.measures.findIndex(m => m.label === label)
  const start = index(bar), last = index(endBar)
  const arrange = operation === 'explode' || operation === 'implode'
  if (action !== 'staffRange' || (!arrange && !['place', 'move', 'clear', 'exchange'].includes(operation)) ||
      !valid(streams) || start < 0 || last < start || ![undefined, true, false].includes(replace)) invalid()
  if (arrange) {
    if (to !== undefined || replace !== undefined || voices !== undefined ||
        streams.length < 2 || streams.length > 4) invalid('Choose two to four adjacent staves in score order.')
    return { from: { streams, start, last }, arrange }
  }
  if (operation === 'exchange' && replace !== undefined) invalid('An exchange cannot replace music.')
  // A mapping is opt-in. A malformed or empty selection must never
  // collapse into the ordinary paste of all voices.
  if (voices !== undefined) {
    const voice = n => Number.isSafeInteger(n) && n >= 1 && n <= 4
    if (operation === 'clear' || !Array.isArray(voices) || !voices.length || voices.length > 4 ||
        Array.from(voices).some(pair => !voice(pair?.from) || !voice(pair?.to)) ||
        new Set(voices.map(pair => pair.from)).size !== voices.length ||
        new Set(voices.map(pair => pair.to)).size !== voices.length)
      invalid('Choose each source and destination voice only once.')
  }
  const from = { streams, start, last }
  if (operation === 'clear') {
    if (to !== undefined || replace) invalid()
    return { from }
  }
  const target = to?.streams === undefined ? streams : to.streams
  const dest = index(to?.bar)
  if (dest < 0 || !valid(target) || target.length !== streams.length)
    invalid('Choose one destination staff for each source staff.')
  const through = dest + last - start
  if (through >= model.measures.length) unsupported('Add bars to fit the entire passage.')
  if (dest <= last && start <= through && streams.some(stream => target.includes(stream)) &&
      (!voices || voices.some(src => voices.some(dst => src.from === dst.to))))
    unsupported('Source and destination overlap.')
  return { from, into: { streams: target, start: dest, last: through } }
}

// Each selected stream must own its staff. The score block, not the
// order of bar definitions in the source, determines their printed order.
function checkStaves({ model }) {
  const refs = new Set()
  function visit(node) {
    if (node.context === 'Staff' || node.context === 'DrumStaff') {
      const name = staffReference(node.music)
      if (!name || refs.has(name)) unsupported()
      refs.add(name)
    } else if (node.type === 'context') visit(node.music)
    else node.items?.forEach(visit)
  }
  const score = model.tail.find(row => row.type === 'score')
  if (!score) unsupported()
  visit(score)
  if (refs.size !== model.streams.length) unsupported()
  return [...refs]
}

// Keep one span state per written voice. Reading the preceding measures is
// essential for a slur or hairpin with both endpoints outside the selection.
function visitMusic(items, state, selected, info) {
  for (const item of items) {
    if (item.type === 'comment') {
      if (selected) protectedCell()
      continue
    }
    if (item.type === 'tuplet') {
      info.free = false
      visitMusic(item.items, state, selected, info)
      continue
    }
    if (item.type === 'grace') {
      if (!item.items?.every(note => note.type === 'note' && !note.post?.length)) unsupported()
      info.free = false
      continue
    }
    if (!timed.has(item.type)) {
      if (item.type === 'command' && ['breathe', 'caesura'].includes(item.name)) {
        info.free = false
        continue
      }
      if (selected) protectedCell()
      if (item.items || item.music) unsupported()
      continue
    }
    if (item.type !== 'skip') info.first ??= info.count
    info.count++
    if (!['rest', 'mrest'].includes(item.type) || item.position || item.post?.length || item.tremolo) info.free = false
    state.next = !!item.notes?.some(head => head.post?.some(m => m.kind === 'tie'))
    for (const { kind, name, value } of item.post || []) {
      if (kind === 'tie' || name === 'glissando') state.next = true
      if (['slur', 'phrasing_slur', 'beam'].includes(kind)) {
        const opening = value === '(' || value === '['
        state[kind] = (state[kind] || 0) + (opening ? 1 : -1)
        if (state[kind] < 0) crossing()
      }
      if (kind === 'hairpin' || kind === 'dynamic') state.hairpin = value === '<' || value === '>'
      if (name === 'sustainOn' || name === 'sustainOff') state.pedal = name === 'sustainOn'
      if (name === 'startTrillSpan' || name === 'stopTrillSpan') state.trill = name === 'startTrillSpan'
    }
  }
}

function readStaff(model, stream, { start, last }, mapped) {
  const voices = [], cells = []
  // A local slur or tie in an untouched simultaneous branch may run
  // through either edge. A pedal or hairpin affects the entire staff.
  // Keep the full guard if adding voices could change solo identities.
  const parallel = mapped && model.measures.slice(start, last + 1).every(measure => {
    const items = measure.bars[stream].items
    return items.length === 1 && items[0].type === 'sim'
  })
  function checkBoundary() {
    if (voices.some((voice, j) => parallel && !mapped.has(j + 1)
      ? voice.pedal || voice.hairpin : Object.values(voice).some(Boolean))) crossing()
  }
  for (let i = 0; i <= last; i++) {
    if (i === start) checkBoundary()
    const bar = model.measures[i].bars[stream]
    const info = { free: true, count: 0, drum: bar.mode === 'drum' }
    const items = bar.items
    const parts = items.length === 1 && items[0].type === 'sim' ? items[0].items : null
    if (parts && (![3, 5, 7].includes(parts.length) ||
        parts.some((p, k) => p.type !== (k % 2 ? 'voice_sep' : 'seq')))) unsupported()
    const branches = parts ? parts.filter(part => part.type === 'seq') : [{ items }]
    for (const [j, branch] of branches.entries())
      visitMusic(branch.items, voices[j] ??= {}, i >= start, info)
    if (i < start) continue
    if (!info.count) unsupported()
    if ([...(bar.comments || []), bar.trailing_comment].some(c => c?.trimStart().startsWith('@'))) protectedCell()
    cells.push({ ...info, i, stream })
  }
  checkBoundary()
  return cells
}

// --slices gives UTF-8 offsets including the name, '=' and braces. Splice only the
// body; whitespace and adjacent comments stay, even with braces or labels in them.
function body(input, slice, cell, label) {
  const { start, end, stream } = slice
  const raw = input.toString('utf8', start, end)
  const header = /^([A-Za-z]+)\.(\d+)\s*=\s*(\\drummode\s*)?\{/.exec(raw)
  if (!header || header[1] !== stream || header[2] !== label || !!header[3] !== cell.drum ||
      stream !== cell.stream || slice.label !== label || !raw.endsWith('}')) unsupported()
  const music = raw.slice(header[0].length, -1)
  const first = music.search(/\S/)
  if (first < 0) protectedCell()
  const begin = start + Buffer.byteLength(header[0]) + Buffer.byteLength(music.slice(0, first))
  const text = music.trim()
  return { start: begin, end: begin + Buffer.byteLength(text), text }
}

async function editStaffRange(context) {
  const { source, model, change, signal } = context
  const { from, into, arrange } = request(model, change)
  const staves = checkStaves(context)
  if (arrange) {
    const first = staves.indexOf(from.streams[0])
    if (first < 0 || from.streams.some((stream, j) => stream !== staves[first + j]))
      invalid('Choose two to four adjacent staves in score order.')
  }
  const assemblies = writtenAssemblies(context)
  const rows = meterRows({ ...context, assemblies })
  if (!rows) unsupported()
  const exchange = change.operation === 'exchange'
  const clear = change.operation === 'move' || change.operation === 'clear'
  if (model.tail.some(row => row.value?.type === 'lyrics')) {
    const lyrics = lyricMap({ ...context, assemblies })
    const changed = [...(clear || exchange || arrange ? from.streams : []), ...(into?.streams || [])]
    if (!lyrics.size || changed.some(s => lyrics.get(s)?.verses.length))
      unsupported('Move or paste passages with lyrics in score.ly.')
  }
  const input = Buffer.from(source)
  const { sliceable, slices } = await withEngine(signal, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--slices'], input)))
  if (!sliceable || slices?.length !== model.measures.length * model.streams.length) unsupported()
  function read(block) {
    return block.streams.flatMap(stream => {
      const staff = model.streams.indexOf(stream)
      const mapped = change.voices && new Set(change.voices.map(pair => block === from ? pair.from : pair.to))
      return readStaff(model, stream, block, mapped).map(cell => {
        const slice = slices[cell.i * model.streams.length + staff]
        const label = model.measures[cell.i].label
        const { pickup, info } = rows.get(label)
        const duration = pickup || meterLength(info.meter)
        const rest = restFor(pickup ? pickup + '/512' : info.meter)
        return { ...cell, ...body(input, slice, cell, label), duration, rest }
      })
    })
  }
  const original = read(from), target = into && read(into)
  if (target) for (const [j, cell] of target.entries()) {
    if (cell.drum !== original[j].drum) unsupported('Keep percussion on a percussion staff.')
    if (cell.duration !== original[j].duration)
      unsupported('The source and destination measures must have the same length.')
  }
  const block = into || from
  let focus = { stream: block.streams[0], bar: model.measures[block.start].label,
    index: target ? original[0].first ?? 0 : 0, head: 0 }
  const patches = []
  const summary = { destinationEnd: model.measures[block.last].label }
  let voiceRanges
  if (change.voices || arrange) {
    if (original.some(cell => cell.drum)) unsupported(arrange
      ? 'Choose pitched staves for chords.' : 'Voice mapping requires pitched staves.')
    const result = arrange
      ? require('./staff-chords.cjs').arrangeStaves(context, original)
      : require('./staff-voices.cjs').mapStaffVoices({ ...context, visitMusic }, original, target)
    focus = result.focus
    voiceRanges = result.voiceRanges
    if (result.staffDynamics) summary.staffDynamics = true
    for (const patch of result.patches) patches.push(patch)
  } else if (target) {
    for (const [j, cell] of target.entries()) {
      // Both bodies and both UTF-8 ranges belong to the same untouched
      // snapshot. An exchange must never read back an already pasted cell.
      patches.push({ ...cell, text: original[j].text })
      if (exchange) patches.push({ ...original[j], text: cell.text })
    }
    if (!exchange && !change.replace && target.some(cell => !cell.free)) unsupported('The destination contains music or markings.')
  }
  if (clear && !change.voices) for (const cell of original) patches.push({ ...cell, text: cell.rest })
  let at = 0
  const chunks = []
  for (const { start, end, text } of patches.sort((a, b) => a.start - b.start)) {
    if (start < at || end <= start || end > input.length) unsupported()
    chunks.push(input.subarray(at, start), Buffer.from(text))
    at = end
  }
  chunks.push(input.subarray(at))
  return { source: Buffer.concat(chunks).toString('utf8'), focus, summary, ...(voiceRanges && { voiceRanges }) }
}

module.exports = { editStaffRange }
