'use strict'

const { EngineError, parseJSON, withEngine } = require('./engine-process.cjs')
const { restFor } = require('./append-bar.cjs')
const { repeatLocations } = require('./repeats.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')
const { meterRows } = require('./meter-change.cjs')
const { keyChanges } = require('./key-change.cjs')
const { tempoMap, tempoTimeline, insideBar: inlineTempo } = require('./tempo.cjs')
const { rehearsalMap } = require('./rehearsal.cjs')

const clefs = new Set(['treble', 'bass', 'alto', 'tenor', 'soprano', 'mezzosoprano', 'baritone',
  'varbaritone', 'subbass', 'french', 'treble_8', 'treble^8', 'bass_8', 'bass^8'])
const literals = /%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"/g
const globalSign = item => ['tempo', 'mark', 'section_label'].includes(item.kind || item.type)

function invalid() { throw new EngineError('invalid_edit', 'Choose a valid staff order and clefs.') }
function unsafe() { throw new EngineError('unsupported_edit', 'Edit this ensemble in score.ly.') }
function occupied() { throw new EngineError('unsupported_edit', 'Remove only staves with unmarked rests.') }

function splice(source, start, end, patches) {
  const chunks = []
  for (const [at, stop, text] of patches.sort((a, b) => a[0] - b[0])) {
    if (at < start || stop < at || stop > end) unsafe()
    chunks.push(source.slice(start, at), text)
    start = stop
  }
  return chunks.join('') + source.slice(start, end)
}

// Keep complete lines, including a trailing comment and any preceding
// comment lines. Quoted labels and music are always copied verbatim.
function block(source, at, end, limit) {
  const after = source.indexOf('\n', end) + 1
  let start = source.lastIndexOf('\n', at - 1) + 1
  if (!after || start < limit || !/^[ \t]*$/.test(source.slice(start, at)) ||
      !/^[ \t]*(?:%[^\r\n]*)?\r?\n$/.test(source.slice(end, after))) unsafe()
  let line = start
  while (line > limit) {
    const prior = source.lastIndexOf('\n', line - 2) + 1
    const text = source.slice(prior, line).trimStart()
    if (prior < limit || prior >= line || (text && !text.startsWith('%'))) break
    if (text) start = prior
    line = prior
  }
  return { start, end: after, text: source.slice(start, after) }
}

// A removed part can still have editorial comments. Keep their text, but
// never detach a structured directive and attach it to the next staff.
function comments(text, newline) {
  const lines = []
  for (const [literal] of text.matchAll(literals)) {
    if (!literal.startsWith('%')) continue
    if (literal.startsWith('%@')) unsafe()
    lines.push(literal + newline)
  }
  return lines.join('')
}

function rearrange(ctx, records, create, separator) {
  const { source, order, keep, omitted, newline } = ctx
  const parts = [...records.values()]
  const gaps = parts.slice(1).map((part, i) => source.slice(parts[i].end, part.start))
  if (gaps.some(text => text.trim())) unsafe()
  const before = []
  for (const [id, part] of records) {
    if (!keep.has(id)) before.push(omitted(part.text, newline))
  }
  const text = order.map((stream, i) => (i ? gaps[i - 1] ?? separator : '') + create(stream)).join('')
  return [parts[0].start, parts.at(-1).end, before.join('') + text]
}

// --slices supplies UTF-8 byte offsets, whereas the assembly offsets below
// are UTF-16. Convert each span once, in source order, without reprinting it.
function definitions(ctx, slices) {
  const { source, model: { streams, measures }, meters, newline, patches } = ctx
  const input = Buffer.from(source)
  let byte = 0, pos = 0, limit = 0, n = 0
  for (const measure of measures) {
    const records = new Map()
    for (const stream of streams) {
      const slice = slices[n++]
      if (slice?.stream !== stream || slice.label !== measure.label || slice.start < byte || slice.end <= slice.start) unsafe()
      const start = pos + input.toString('utf8', byte, slice.start).length
      pos = start + input.toString('utf8', slice.start, slice.end).length
      byte = slice.end
      if (!source.startsWith(stream + '.' + measure.label, start) || source[pos - 1] !== '}') unsafe()
      const part = block(source, start, pos, limit)
      records.set(stream, part)
      limit = part.end
    }
    const { info, pickup } = meters.get(measure.label)
    let rest = restFor(info.meter)
    if (pickup) {
      const { dur } = ctx.assemblies.get(streams[0])[0].items.find(item => item.type === 'partial')
      if (![1, 2, 4, 8, 16, 32, 64, 128].includes(dur.base)) unsafe()
      rest = 'r' + dur.base + '.'.repeat(dur.dots || 0)
    }
    patches.push(rearrange(ctx, records, ({ id, drums }) =>
      records.get(id)?.text ?? id + '.' + measure.label + ' = ' + (drums ? '\\drummode ' : '') +
        '{ ' + rest + ' }' + newline, ''))
  }
  return limit
}

function silent(item) {
  if (item.type === 'voice_sep' || item.type === 'comment') return true
  if (item.type === 'sim' || item.type === 'seq') return item.items.every(silent)
  return ['rest', 'mrest'].includes(item.type) && !item.post?.length && !item.position
}

function embeddedSetting(item) {
  return ['time', 'partial', 'barline', 'key'].includes(item.kind || item.type) || item.items?.some(embeddedSetting)
}

function readParts(ctx, staff, limit) {
  const { source, model, assemblies } = ctx
  const parts = new Map()
  let boundaries
  for (const [stream, form] of staff) {
    const rows = assemblies.get(stream)
    const start = rows[0].start, end = form.next
    const at = source.lastIndexOf('\n', start - 1) + 1
    if (/^[ \t]*([A-Za-z]+)[ \t]*=[ \t]*\{$/.exec(source.slice(at, start))?.[1] !== stream) unsafe()
    const part = block(source, at, end, limit)
    limit = part.end
    const drum = model.measures[0].bars[stream].mode === 'drum'
    for (const measure of model.measures) {
      const entry = measure.bars[stream]
      if ((entry.mode === 'drum') !== drum || entry.items.some(embeddedSetting)) unsafe()
    }
    const marks = rows.map(row => row.items.filter(item => item.type === 'barline').map(item => item.value))
    const sequence = model.tail.find(item => item.type === 'assign' && item.name === stream)?.value.items
    if (!sequence) unsafe()
    marks.push(sequence.slice(sequence.findLastIndex(i => ['repeat', 'barcheck'].includes(i.type)) + 1)
      .filter(item => item.type === 'barline').map(item => item.value))
    const signature = JSON.stringify(marks)
    boundaries ??= signature
    if (signature !== boundaries) unsafe()
    parts.set(stream, { ...part, stream, rows, drum, startBody: start, endBody: end - 1,
      wrappers: form.repeats.flatMap(r => r.spans), changes: [] })
  }
  return parts
}

const commands = {
  tempo: /\\tempo\s+(?:"(?:\\[^\r\n]|[^"\\\r\n])*"\s*)?\d+\.*\s*=\s*\d+/y,
  mark: /\\mark\s*\\default/y,
  section_label: /\\sectionLabel\s*"(?:\\[^\r\n]|[^"\\\r\n])*"/y,
  clef: /\\clef\s+(?:"[a-z]+(?:[_^]8)?"|[a-z]+)/y,
  key: /\\key\s+[a-g][fs]?\s*\\(?:major|minor)/y,
}

function command(source, item) {
  const pattern = commands[item.kind || item.type]
  pattern.lastIndex = item.at
  const token = pattern.exec(source)?.[0]
  if (!token || !/[\s\\%]/.test(source[pattern.lastIndex] || ' ')) unsafe()
  return token
}

function omit(source, at, text) {
  const end = at + text.length
  if (source[end] === ' ') return [at, end + 1, '']
  return [at, end, '']
}

// Transfer global signs once, to the same side of each repeat boundary.
// In particular an opening tempo before a volta must not restart on pass 2.
function globals(ctx, first, target) {
  if (target === first) return
  const { source, model, meters } = ctx
  if (tempoMap(ctx).size !== model.measures.length || rehearsalMap(ctx).size !== model.measures.length) unsafe()
  let wrapper = 0
  for (const [i, row] of first.rows.entries()) {
    for (const item of row.items) {
      if (!globalSign(item)) continue
      const text = command(source, item)
      const next = target.rows[i]
      let at = next.items.find(m => m.type === 'partial')?.at ?? next.end
      while (first.wrappers[wrapper]?.[1] <= item.at) wrapper++
      if (first.wrappers[wrapper]?.[0] < row.end) at = Math.min(at, target.wrappers[wrapper][0])
      if (at < next.start || at > next.end) unsafe()
      // In Studio templates the opening tempo shares the time-signature
      // line. Moving it back restores the original line byte for byte.
      if (!i && item.type === 'tempo') {
        const { signatures } = meters.get(model.measures[0].label)
        const from = signatures.find(m => m.at >= row.start && m.end <= row.end)
        const to = signatures.find(m => m.at >= next.start && m.end <= at)
        if (from && to && source.slice(from.end, item.at) === ' ' && (!wrapper || target.wrappers[wrapper - 1][1] <= to.at)) {
          first.changes.push([from.end, item.at + text.length, ''])
          target.changes.push([to.end, to.end, ' ' + text])
          continue
        }
      }
      first.changes.push(omit(source, item.at, text))
      target.changes.push([at, at, text + ' '])
    }
  }
}

// Copy only the common musical form. Local clefs, instrument-specific
// comments and signs belonging to the first staff are not new staff data.
function newStaff(ctx, template, spec, first, top, newline) {
  const { source, model } = ctx
  const { id, drums, clef } = spec
  const part = { ...template, changes: [] }
  if (top) globals(ctx, first, part)
  for (const [i, row] of part.rows.entries()) {
    for (const item of row.items) {
      const kind = item.kind || item.type
      if (kind === 'ottava') unsafe()
      if (kind === 'clef' || (kind === 'key' && drums) || globalSign(item)) {
        part.changes.push(omit(source, item.at, command(source, item)))
      }
    }
    const ref = '\\' + part.stream + '.' + model.measures[i].label
    if (!source.startsWith(ref, row.end)) unsafe()
    part.changes.push([row.end, row.end + ref.length, '\\' + id + '.' + model.measures[i].label])
  }
  const body = splice(source, part.startBody, part.endBody, part.changes)
    .replace(literals, text => text[0] === '%' ? '' : text).replace(/[ \t]+(?=\r?\n)/g, '').trim()
  const key = template.drum ? '\\key c \\major ' : ''
  const settings = drums ? '' : '\\clef ' + (/[_^]/.test(clef) ? '"' + clef + '"' : clef) + ' ' + key
  return id + ' = {' + newline + '  ' + settings + body + newline + '}' + newline
}

async function prepare(snapshot, order, signal, omitted) {
  const { source, original = source, model, locations } = snapshot
  const { streams, measures } = model
  const ctx = { source, model, locations, order, keep: new Set(order.map(s => s.id)), omitted,
    newline: source.includes('\r\n') ? '\r\n' : '\n', patches: [] }
  const parsed = await withEngine(signal, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--slices'], Buffer.from(original))))
  if (!parsed.sliceable || parsed.slices?.length !== measures.length * streams.length) unsafe()
  let form
  try { form = repeatLocations(ctx) } catch (error) {
    if (error.code === 'unsupported_edit') unsafe()
    throw error
  }
  const end = [...form.staff.values()].at(-1).next
  if (source.slice(0, end) !== original.slice(0, end)) unsafe()
  ctx.assemblies = writtenAssemblies(ctx)
  if (!ctx.assemblies) unsafe()
  ctx.meters = meterRows(ctx)
  if (ctx.meters?.size !== measures.length) unsafe()
  const limit = definitions(ctx, parsed.slices)
  ctx.parts = readParts(ctx, form.staff, limit)
  return ctx
}

function assemble(ctx) {
  const { source, order, model: { streams }, parts, patches, newline } = ctx
  const top = order[0].id, first = parts.get(streams[0])
  const pitched = streams.find(s => !parts.get(s).drum)
  if (pitched && order.some(s => !parts.has(s.id) && !s.drums) && !keyChanges(ctx).size) unsafe()
  if (parts.has(top)) globals(ctx, first, parts.get(top))
  const additions = new Map()
  for (const spec of order) if (!parts.has(spec.id)) {
    const stream = (!spec.drums && pitched) || streams[0]
    additions.set(spec.id, newStaff(ctx, parts.get(stream), spec, first, spec.id === top, newline))
  }
  patches.push(rearrange(ctx, parts, ({ id }) => {
    const part = parts.get(id)
    return part ? splice(source, part.start, part.end, part.changes) : additions.get(id)
  }, newline))
  return splice(source, 0, source.length, patches)
}

// Every writable edit must prove that the omitted instruments are empty.
// Neither the edit payload nor caller options can relax this check.
async function arrangeStreams(snapshot, order, { signal } = {}) {
  const { streams, measures } = snapshot.model
  if (!Array.isArray(order) || !order.length) invalid()
  const keep = new Set()
  for (const spec of order) {
    if (typeof spec?.id !== 'string' || !/^[A-Za-z]+$/.test(spec.id) || keep.has(spec.id)) invalid()
    if (!streams.includes(spec.id) && (![undefined, false, true].includes(spec.drums) ||
        (spec.drums ? spec.clef !== undefined : !clefs.has(spec.clef)))) invalid()
    keep.add(spec.id)
  }
  if (streams.length === order.length && streams.every((s, i) => order[i].id === s)) return snapshot.source
  const ctx = await prepare(snapshot, order, signal, comments)
  for (const [stream, { rows }] of ctx.parts) {
    if (keep.has(stream)) continue
    for (const [i, measure] of measures.entries()) {
      if (!measure.bars[stream].items.every(silent)) occupied()
      if (rows[i].items.some(item => item.type === 'ottava' || (i && item.type === 'clef') ||
          (stream !== streams[0] && globalSign(item)))) unsafe()
    }
  }
  return assemble(ctx)
}

// A read-only part can use a contiguous group of existing staves in the
// original order. Keep other players' annotations out of the temporary text.
async function projectStreams(snapshot, ids, { signal, omitLyrics = [] } = {}) {
  const { streams } = snapshot.model
  if (!Array.isArray(ids) || !ids.length) invalid()
  const start = streams.indexOf(ids[0])
  if (start < 0 || !ids.every((id, i) => id === streams[start + i])) invalid()
  const ctx = await prepare(snapshot, ids.map(id => ({ id })), signal, () => '')
  // These offsets refer to the unchanged prefix before the assemblies.
  // Remove only verified lyric definitions from the temporary projection.
  for (const { start, end } of omitLyrics) ctx.patches.push([start, end, ''])
  let tempi
  for (const [stream, { rows }] of ctx.parts) {
    if (stream !== streams[0] && rows.some(row => row.items.some(globalSign))) unsafe()
    // Omitted inline marks need a matching onset in the rendered part.
    // Keep them separate from the source used for written-pitch edits.
    if (!ctx.keep.has(stream) && snapshot.model.measures.some(m => m.bars[stream].items.some(inlineTempo))) {
      tempi ??= tempoTimeline(ctx)
      if (!tempi) unsafe()
    }
  }
  return { editSource: assemble(ctx), tempi }
}

module.exports = { arrangeStreams, projectStreams }
