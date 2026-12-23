'use strict'

const { isDeepStrictEqual } = require('node:util')
const { EngineError } = require('./engine-process.cjs')
const { inspect, playback } = require('./engine.cjs')
const { parse, eventsInBar, patchRange } = require('./edit.cjs')
const { tempoTimeline } = require('./tempo.cjs')
const { locateLyrics } = require('./lyrics.cjs')
const { instrumentCatalog } = require('./renderer/instrument-catalog.js')
const { arrangeStreams, projectStreams } = require('./ensemble-streams.cjs')

const catalog = new Map(instrumentCatalog.map(p => [p.instrument, p]))
const sounds = new Set(instrumentCatalog.flatMap(p => p.sound ? [p.sound] : []))
const names = new Map([['instrumentName', 'name'], ['shortInstrumentName', 'short'], ['midiInstrument', 'sound']])
const kinds = new Map([['Staff', 'staff'], ['PianoStaff', 'piano'], ['DrumStaff', 'drum']])
function unsupported() { throw new EngineError('unsupported_edit', 'Edit this ensemble in score.ly.') }
function invalid(message = 'Choose a valid ensemble.') { throw new EngineError('invalid_edit', message) }

// Native positions skip the score block. Walk the context tree over its exact
// tokens, so a reference in a title or comment never selects an instrument.
function readLayout(snapshot) {
  const { source, model } = snapshot
  const score = model.tail.at(-1)
  if (score?.type !== 'score' || !score.items?.length) unsupported()
  const tokens = /%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"|\\[a-zA-Z]+/g
  let open
  for (const token of source.matchAll(tokens)) {
    if (token[0] !== '\\score') continue
    if (open) unsupported()
    open = token
  }
  if (!open) unsupported()
  let at = open.index + open[0].length
  const gap = /\s*/y
  const whitespace = () => { gap.lastIndex = at; gap.exec(source); at = gap.lastIndex }
  function take(value) {
    whitespace()
    if (!source.startsWith(value, at)) unsupported()
    at += value.length
  }
  take('{')
  whitespace()
  const start = at
  const parts = [], ids = [], lyrics = new Map()
  let byStart
  function reference(music, begin) {
    // Voice wrappers survive removal of the last verse. The lyric reader's verified
    // spans keep a name or comment from binding a verse to the wrong instrument.
    // Plain references, also in repeats, need no linear assembly.
    if (music?.type !== 'ref') {
      if (!byStart) {
        const { staves } = locateLyrics(snapshot)
        byStart = new Map(Array.from(staves, ([id, staff]) => [staff.start, { id, staff }]))
      }
      const { id, staff } = byStart.get(begin) || {}
      if (!staff?.voice || staff.ref < at || staff.assembly !== id) unsupported()
      at = staff.verses.at(-1)?.end ?? staff.end
      ids.push(id)
      lyrics.set(id, staff)
      return id
    }
    if (!/^[a-zA-Z]+$/.test(music.name)) unsupported()
    take('\\' + music.name)
    ids.push(music.name)
    return music.name
  }
  function readPart(node, join, directive) {
    const kind = kinds.get(node.context)
    if (!kind || node.keyword !== 'new') unsupported()
    whitespace()
    const begin = at
    take('\\new')
    take(node.context)
    take('\\with')
    take('{')
    const fields = new Map()
    const part = { kind, join, name: '', short: '' }
    for (const prop of node.with || []) {
      const field = names.get(prop.name)
      if (!field || fields.has(field) || prop.type !== 'assign' || typeof prop.value !== 'string') unsupported()
      take(prop.name)
      take('=')
      take(prop.value)
      fields.set(field, { start: at - prop.value.length, end: at })
      try { part[field] = JSON.parse(prop.value) } catch { unsupported() }
      if (typeof part[field] !== 'string') unsupported()
    }
    const insert = at
    take('}')
    if (kind === 'drum' ? fields.has('sound') : !part.sound) unsupported()
    if (kind === 'piano') {
      if (node.music?.type !== 'sim') unsupported()
      take('<<')
      part.streams = []
      for (const hand of node.music.items) {
        if (hand.context === 'Lyrics' && byStart) continue
        if (hand.context !== 'Staff' || hand.keyword !== 'new') unsupported()
        whitespace()
        const handStart = at
        take('\\new')
        take('Staff')
        part.streams.push(reference(hand.music, handStart))
      }
      if (part.streams.length !== 2) unsupported()
      take('>>')
    } else part.streams = [reference(node.music, begin)]
    part.id = part.streams[0]
    const adjacentLyrics = kind === 'staff' && !!lyrics.get(part.id)?.verses.length
    parts.push({ part, fields, insert, begin, end: at, directive, adjacentLyrics })
  }
  function collection(items, grouped) {
    let count = 0, directive
    for (const node of items) {
      if (node.context === 'Lyrics' && byStart) continue
      if (node.type === 'comment') {
        if (directive || !/^@instrument [\w.-]+$/.test(node.text)) unsupported()
        directive = '%' + node.text
        take(directive)
        continue
      }
      if (node.context === 'StaffGroup') {
        if (grouped || directive || node.keyword !== 'new' || node.music?.type !== 'sim') unsupported()
        take('\\new')
        take('StaffGroup')
        take('<<')
        collection(node.music.items, true)
        take('>>')
      } else readPart(node, grouped && count > 0, directive)
      directive = undefined
      count++
    }
    if (!count || directive || (grouped && count === 1)) unsupported()
  }
  const root = score.items[0]
  if (root.type === 'sim') {
    take('<<')
    collection(root.items, false)
    take('>>')
  } else collection([root], false)
  const end = at
  if (!byStart && model.tail.some(row => row.value?.type === 'lyrics')) unsupported()
  whitespace()
  if (!/^(?:\\(?:layout|midi)\b|%|})/.test(source.slice(at))) unsupported()
  if (ids.length !== model.streams.length || ids.some((id, i) => id !== model.streams[i])) unsupported()
  for (const { part } of parts) {
    for (const stream of part.streams) {
      if (model.measures.some(m => (m.bars[stream]?.mode === 'drum') !== (part.kind === 'drum'))) unsupported()
    }
  }
  return { start, end, parts, lyrics }
}

// Printed anchor numbers change with staff order. The underlying words,
// connectors and their sung onsets must still match in each retained part.
function checkSingers(before, after, streams) {
  const signature = staff => staff && [staff.voice, staff.slots, staff.verses.map(v => [v.def.name, v.def.rows])]
  for (const stream of streams) {
    if (!isDeepStrictEqual(signature(before.lyrics.get(stream)), signature(after.lyrics.get(stream)))) unsupported()
  }
}

async function readEnsemble(source, { signal } = {}) {
  return readLayout({ source, ...await parse(source, signal) }).parts.map(item => item.part)
}

function nextId(prefix, used) {
  // A stream identifier is letters only. Avoid aliases and removed IDs
  // as well, so undo, focus and old annotations stay unambiguous.
  for (let n = 0; ; n++) {
    let suffix = ''
    for (let k = n; k; k = Math.floor((k - 1) / 26)) suffix = String.fromCharCode(65 + (k - 1) % 26) + suffix
    const id = prefix + suffix
    if (!used.has(id)) { used.add(id); return id }
  }
}

function label(value, max) {
  if (typeof value !== 'string' || value.length > max || !value.isWellFormed() || /["\\\p{Cc}]/u.test(value))
    invalid('Check the name and abbreviation.')
  return value.trim()
}

function resolveParts(snapshot, layout, change) {
  const { parts, remove = [] } = change
  if (!Array.isArray(parts) || !parts.length || !Array.isArray(remove)) invalid()
  const remaining = new Map(layout.parts.map(o => [o.part.id, o]))
  const used = new Set([...snapshot.model.streams, ...snapshot.model.tail.map(node => node.name)])
  for (const id of remove) if (!remaining.delete(id)) invalid()
  const resolved = parts.map((row, i) => {
    if (!row || typeof row !== 'object' || (row.id === undefined) === (row.instrument === undefined)) invalid()
    const existing = remaining.get(row.id)
    const base = existing?.part ?? catalog.get(row.instrument)
    if (!base) invalid()
    if (existing) remaining.delete(row.id)
    const join = row.join ?? (i > 0 && !!base.join)
    if (typeof join !== 'boolean' || (!i && join)) invalid()
    const name = label(row.name ?? base.name, 64)
    const short = label(row.short ?? base.short, 24)
    const sound = row.sound ?? base.sound
    if (base.kind === 'drum' ? sound !== undefined : sound !== base.sound && !sounds.has(sound))
      invalid('Choose a supported sound.')
    if (existing?.directive && sound !== base.sound) unsupported()
    const streams = existing ? base.streams : base.kind === 'piano'
      ? [nextId(base.instrument + 'Upper', used), nextId(base.instrument + 'Lower', used)]
      : [nextId(base.instrument + 'Part', used)]
    const directive = existing?.directive || (base.instrumentId && sound === base.sound ? '%@instrument ' + base.instrumentId : '')
    return { existing, name, short, sound, join, streams, directive, kind: base.kind, clef: base.clef }
  })
  // Omitting a part from a stale or truncated payload must never delete it.
  if (remaining.size) invalid('List each removed instrument explicitly.')
  return resolved
}

function replacement(source, start, end, patches) {
  let text = ''
  for (const patch of patches.sort((a, b) => a.start - b.start)) {
    if (patch.start < start || patch.end > end) unsupported()
    text += source.slice(start, patch.start) + patch.text
    start = patch.end
  }
  return text + source.slice(start, end)
}

function fieldPatches(row) {
  const { part, fields, insert } = row.existing
  const patches = []
  for (const [property, field] of names) {
    if (row[field] === part[field]) continue
    const text = JSON.stringify(row[field])
    const range = fields.get(field)
    patches.push(range ? { ...range, text } :
      { start: insert, end: insert, text: ' ' + property + ' = ' + text })
  }
  return patches
}

function renderLayout(source, layout, rows) {
  // Changing a printed name or sound does not reformat its surroundings.
  if (layout.parts.length === rows.length && rows.every((r, i) =>
    r.existing === layout.parts[i] && r.join === r.existing.part.join))
    return replacement(source, 0, source.length, rows.flatMap(fieldPatches))
  const newline = source.includes('\r\n') ? '\r\n' : '\n'
  const indent = /[ \t]*$/.exec(source.slice(0, layout.start))[0]
  const groups = []
  for (const row of rows) {
    if (!row.join) groups.push([])
    groups.at(-1).push(row)
  }
  function render(row, depth) {
    const pad = indent + '  '.repeat(depth)
    const { existing, streams, kind, directive } = row
    if (existing) {
      const text = replacement(source, existing.begin, existing.end, fieldPatches(row))
      const lines = text.split(/\r?\n/)
      const prior = /[ \t]*$/.exec(source.slice(0, existing.begin))[0]
      return [...(directive ? [pad + directive] : []), pad + lines[0],
        ...lines.slice(1).map(line => pad + (line.startsWith(prior) ? line.slice(prior.length) : line))]
    }
    const def = { name: row.name, short: row.short, sound: row.sound, instrument: directive?.slice(13) }
    if (kind === 'piano') def.hands = streams.map(id => ({ id }))
    else Object.assign(def, { id: streams[0], drums: kind === 'drum' })
    return require('./templates.cjs').renderPart(def, pad)
  }
  const outer = groups.length > 1 || (rows.length === 1 && (rows[0].directive || rows[0].existing?.adjacentLyrics))
  const depth = outer ? 1 : 0
  const lines = outer ? [indent + '<<'] : []
  const pad = indent + '  '.repeat(depth)
  for (const group of groups) {
    if (group.length > 1) lines.push(pad + '\\new StaffGroup <<')
    for (const row of group) lines.push(...render(row, depth + Number(group.length > 1)))
    if (group.length > 1) lines.push(pad + '>>')
  }
  if (outer) lines.push(indent + '>>')
  return source.slice(0, layout.start) + lines.join(newline).slice(indent.length) + source.slice(layout.end)
}

async function editEnsemble(source, change, { signal } = {}) {
  const snapshot = { source, ...await parse(source, signal) }
  const layout = readLayout(snapshot)
  const rows = resolveParts(snapshot, layout, change)
  const order = rows.flatMap(row => row.streams.map((id, i) => {
    if (row.existing) return { id }
    return row.kind === 'drum' ? { id, drums: true } : { id, clef: i ? 'bass' : row.clef }
  }))
  const selected = change.selected ?? 0
  if (!Number.isSafeInteger(selected) || !rows[selected]) invalid()
  const updated = renderLayout(source, layout, rows)
  const candidate = await arrangeStreams({ ...snapshot, original: source, source: updated }, order, { signal })
  const updatedLayout = readLayout({ source: candidate, ...await parse(candidate, signal) })
  checkSingers(layout, updatedLayout, order.map(s => s.id))
  const after = updatedLayout.parts.map(item => item.part)
  if (after.length !== rows.length || after.some((p, i) => p.kind !== rows[i].kind ||
      p.streams.join() !== rows[i].streams.join() || p.join !== rows[i].join ||
      p.name !== rows[i].name || p.short !== rows[i].short || p.sound !== rows[i].sound)) unsupported()

  const stream = rows[selected].streams.includes(change.stream) ? change.stream : rows[selected].streams[0]
  const bar = snapshot.model.measures.find(m => m.label === change.bar)?.label ?? snapshot.model.measures[0].label
  const same = change.stream === stream && change.bar === bar
  const index = same && Number.isSafeInteger(change.index) && change.index >= 0 ? change.index : 0
  const head = same && Number.isSafeInteger(change.head) && change.head >= 0 ? change.head : 0
  return { source: candidate, focus: { stream, bar, index, head }, summary: {
    before: layout.parts.length, after: rows.length, staves: order.length, previousStaves: snapshot.model.streams.length,
    parts: after.map(p => ({ streams: p.streams, staves: p.streams.length, name: p.name, short_name: p.short })),
    added: rows.filter(r => !r.existing).length, removed: change.remove?.length || 0,
    label: rows[selected].name || stream,
  } }
}

// Numeric tempos with text can induce ramps. Compare the effective native
// clock, including pickups and the end of each bar, before using a copy.
async function clock(source, signal) {
  const { parseMidi } = require('./renderer/player-midi.js')
  const { midi, bar_map } = await playback(source, { signal })
  const { timeline } = parseMidi(midi, bar_map)
  if (!timeline) unsupported()
  const { bars, tempos, ppq } = timeline
  return {
    bars: bars.map(b => [b.measure, b.tick / ppq, b.end / ppq]),
    tempos: tempos.map(t => [t.tick / ppq, Math.round(t.secondsPerTick * ppq * 1e6)]),
  }
}

// Restore each missing command once, on the first simple staff with that
// exact onset. The target's own note index can differ from the owner's.
async function restorePartTempos(original, editSource, { model, locations }, tempi, signal) {
  const transfers = new Map(), patches = []
  for (const [bar, row] of tempi) {
    const missing = row.beats.filter(b => !model.streams.includes(b.stream))
    if (!missing.length) continue
    const measure = model.measures[row.i], targets = new Map()
    for (const stream of model.streams) {
      if (!row.streams.has(stream)) continue
      const events = eventsInBar(editSource, locations, measure, stream, row.i, {}, true)
      for (const [index, e] of events.entries()) {
        if (e && events[index - 1] && !targets.has(e.onset)) targets.set(e.onset, e)
      }
    }
    for (const beat of missing) {
      const target = targets.get(beat.onset)
      if (!target) throw new EngineError('unsupported_edit', 'This part has no matching onset for a tempo change.')
      const { at, end, stream, index, info } = beat
      patches.push({ start: target.start, end: target.start, text: original.slice(at, end) + ' ' })
      transfers.set(info.anchor, { stream: target.data.stream, index: target.data.index,
        owner: { stream, bar, index }, sourceSpan: { start: at, end } })
    }
  }
  if (!patches.length) unsupported()
  const source = patchRange(editSource, patches)
  const next = await parse(source, signal)
  const after = tempoTimeline({ source, ...next })
  if (after?.size !== tempi.size) unsupported()
  for (const [bar, row] of tempi) {
    const result = after.get(bar)
    if (!result || row.i !== result.i || !isDeepStrictEqual(row.info, result.info) ||
        row.beats.length !== result.beats.length) unsupported()
    for (const [j, beat] of row.beats.entries()) {
      const target = transfers.get(beat.info.anchor) || beat
      const found = result.beats[j]
      if (target.stream !== found.stream || target.index !== found.index ||
          beat.onset !== found.onset || !isDeepStrictEqual(beat.info, found.info)) unsupported()
    }
    for (const stream of model.streams) {
      const music = m => m.measures[row.i].bars[stream].items.filter(item => item.type !== 'tempo')
      if (!isDeepStrictEqual(music(model), music(next.model))) unsupported()
    }
  }
  const [whole, part] = await Promise.all([clock(original, signal), clock(source, signal)])
  if (!isDeepStrictEqual(whole, part)) unsupported()
  return { source, transfers }
}

// A part is only a rendering input. Read the instrument and all its staves (both
// piano hands) from the score. The caller validates the result.
async function projectPart(source, id, { signal } = {}) {
  const [parsed, summary] = await Promise.all([parse(source, signal), inspect(source, { signal })])
  const layout = readLayout({ source, ...parsed })
  const parts = layout.parts.map(item => item.part)
  const index = parts.findIndex(part => part.id === id)
  if (index < 0) invalid('Choose an existing part.')
  const part = parts[index]
  if (summary.parts.length !== parts.length ||
      !isDeepStrictEqual(summary.parts[index].streams, part.streams)) unsupported()
  if (parts.length === 1) return { source, editSource: source, part, parts }

  const existing = layout.parts[index]
  const row = { ...part, join: false, existing, directive: existing.directive }
  const layoutSource = renderLayout(source, layout, [row])
  const omitLyrics = []
  for (const [stream, staff] of layout.lyrics) {
    if (!part.streams.includes(stream)) for (const { def } of staff.verses) omitLyrics.push(def)
  }
  const { editSource: text, tempi } = await projectStreams({ ...parsed, original: source, source: layoutSource },
    part.streams, { signal, omitLyrics })
  const projected = await parse(text, signal)
  const result = readLayout({ source: text, ...projected })
  checkSingers(layout, result, part.streams)
  if (result.parts.length !== 1 || !isDeepStrictEqual(result.parts[0].part, { ...part, join: false }) ||
      result.parts[0].directive !== existing.directive) unsupported()
  const original = parsed.model.measures
  if (projected.model.measures.length !== original.length || projected.model.measures.some((bar, i) =>
    bar.label !== original[i].label || part.streams.some(stream =>
      !isDeepStrictEqual(bar.bars[stream].items, original[i].bars[stream].items)))) unsupported()
  const display = tempi ? await restorePartTempos(source, text, projected, tempi, signal) : { source: text }
  return { ...display, editSource: text, part, parts }
}

module.exports = { readEnsemble, editEnsemble, projectPart }
