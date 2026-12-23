'use strict'

const { EngineError } = require('./engine-process.cjs')
const { linearAssemblies, focusAt } = require('./assembly.cjs')
const { meterRows, meterLength } = require('./meter-change.cjs')
const { durations, ticks, writtenDuration, eventTicks } = require('./rhythm.cjs')
const { voicesInBar } = require('./voices.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported(message = 'Edit this pickup in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}

const values = durations.flatMap(base => ['', '.', '..'].map(dots => base + dots))
const lengths = values.map(value => [ticks(value), value]).sort(([a], [b]) => b - a)
// For a sounding pickup the difference of two dotted lengths may require
// several rests, or be smaller than the shortest representable rest.
const silence = ['']
for (let n = 1; n <= lengths[0][0]; n++) {
  for (const [size, value] of lengths) {
    const tail = silence[n - size]
    if (tail !== undefined) { silence[n] = 'r' + value + (tail && ' ' + tail); break }
  }
}

const isMark = item => item.type === 'mark' || item.kind === 'section_label' || item.kind === 'mark'
const pointer = stream => '/measures/0/bars/' + stream

// Keep comments belonging to the first full measure with its definition.
function beforeComments(source, at, comments) {
  for (const comment of (comments || []).slice().reverse()) {
    const start = source.lastIndexOf('\n', at - 2) + 1
    if (source.slice(start, at).replace(/^[ \t]*|[\r\n]+$/g, '') !== '%' + comment) return
    at = start
  }
  return at
}

// parse --full locates leaves, not enclosing braces. Check each definition
// against its first native position and ignore braces in text and comments.
function definitions({ source, model, locations }) {
  const first = model.measures[0], found = new Map(), positions = new Map()
  for (const [key, { at }] of locations) {
    const match = /^\/measures\/0\/bars\/([A-Za-z]+)\/items\//.exec(key)
    if (match && !positions.has(match[1])) positions.set(match[1], at)
    if (positions.size === model.streams.length) break
  }
  const header = /^[ \t]*([A-Za-z]+)\.(\d+)\s*=\s*(\\drummode\s*)?\{/gm
  const token = /%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"|[{}"]/g
  for (const stream of model.streams) {
    const bar = first.bars[stream], decl = header.exec(source), pos = positions.get(stream)
    if (!decl || decl[1] !== stream || decl[2] !== first.label || !!decl[3] !== (bar.mode === 'drum')) return
    const groups = []
    let depth = 1, start
    token.lastIndex = header.lastIndex
    while (depth) {
      const m = token.exec(source)
      if (!m || m[0] === '"') return
      if (m[0] === '{' && ++depth === 2) start = token.lastIndex
      if (m[0] === '}' && --depth === 1) groups.push([start, m.index])
    }
    const begin = header.lastIndex, end = token.lastIndex - 1
    if (!(pos >= begin && pos < end)) return
    found.set(stream, { at: decl.index, begin, end, groups })
    header.lastIndex = end + 1
  }
  return found
}

// Consume only leading unmarked rests. From the first attack on, everything stays
// byte for byte, at the same distance from the downbeat.
function lead(source, locations, path, items, begin, end) {
  const at = begin + /^\s*/.exec(source.slice(begin, end))[0].length
  let last = at, length = 0, count = 0
  for (const [i, item] of items.entries()) {
    if (!['rest', 'mrest'].includes(item.type) || item.position || item.post?.length) break
    const pos = locations.get(path + '/items/' + i)?.at
    const written = writtenDuration(item)
    if (!written || !(pos >= last && pos < end) || source.slice(last, pos).trim()) return
    const symbol = item.type === 'mrest' ? 'R' : 'r'
    if (source[pos] !== symbol) return
    const durationAt = pos + 1 + /^[ \t]*/.exec(source.slice(pos + 1, end))[0].length
    if (!source.startsWith(written.duration, durationAt)) return
    last = durationAt + written.duration.length
    if (last > end || !/[\s}%]/.test(source[last])) return
    length += eventTicks(written)
    count++
  }
  const empty = count === items.length && !source.slice(last, end).trim()
  if (!empty && items.some(item => item.type === 'mrest')) return
  if (length && !empty && source[last] === ' ') last++
  return { at, end: last, length, empty }
}

function pickupVoices(context, stream, def) {
  const { model, locations, source } = context
  const { items } = model.measures[0].bars[stream]
  if (!items.some(item => item.type === 'sim'))
    return [lead(source, locations, pointer(stream), items, def.begin, def.end)]
  const voices = voicesInBar(model, locations, 0, stream)
  if (!voices || voices.length !== def.groups.length) return
  return voices.map((voice, i) => lead(source, voice.locations, pointer(stream),
    voice.measure.bars[stream].items, ...def.groups[i]))
}

function locate(context) {
  const { source, model, assemblies = linearAssemblies(context) } = context
  const first = model.measures[0]
  if (!assemblies || !['0', '1'].includes(first?.label)) return
  const row = meterRows({ ...context, assemblies })?.get(first.label)
  const defs = definitions(context)
  if (!row || !defs) return
  const meter = row.info.meter, old = row.pickup || 0
  const duration = old ? values.find(value => ticks(value) === old) : ''
  if (duration === undefined) return
  const staves = [], voices = []
  let removable = !!old && model.measures[1]?.label === '1'
  for (const stream of model.streams) {
    const [opening, next] = assemblies.get(stream)
    const def = defs.get(stream), bar = first.bars[stream]
    const commands = opening.items.filter(item => item.type !== 'comment')
    const mark = commands.find(isMark)
    if (!old) {
      // An existing rehearsal mark belongs to bar 1, after the new pickup.
      if (mark && mark !== commands.at(-1)) return
      staves.push({ stream, at: mark?.at ?? opening.end, drum: bar.mode === 'drum' })
      continue
    }
    const partial = commands.find(item => item.type === 'partial')
    const token = /\\partial\s+(1|2|4|8|16|32|64|128)(\.{0,2})(?=\s|%|\\)/y
    token.lastIndex = partial.at
    const match = token.exec(source)
    if (!match || match[1] + match[2] !== duration || token.lastIndex > opening.end) return
    const branches = pickupVoices(context, stream, def)
    if (!branches || branches.some(v => !v || v.length > old || (v.empty && v.length !== old))) return
    voices.push(...branches)
    // Removing bar 0 must not move its signs to bar 1 or collapse two
    // different time signatures, keys or tempos into the assembly head.
    if (mark || next?.items.some(item => item.type !== 'comment' && !isMark(item)) ||
        bar.comments?.some(comment => comment.startsWith('@')) || bar.trailing_comment?.startsWith('@') ||
        source.slice(def.at, def.end).includes('%') || branches.some(v => !v.empty)) removable = false
    staves.push({ def, start: partial.at, end: token.lastIndex, ref: opening.end, after: next?.start })
  }
  const at = beforeComments(source, defs.get(model.streams[0]).at, first.bars[model.streams[0]].comments)
  if (!old && at === undefined) return
  const limit = meterLength(meter)
  const options = values.filter(value => {
    const length = ticks(value)
    return length < limit && voices.every(voice => silence[voice.length + length - old] !== undefined)
  })
  if (!options.length && !removable) return
  return { info: { duration, meter, removable, values: options }, at, staves, voices, old }
}

function pickupInfo(context) { return locate(context)?.info }

function editPickup(context) {
  const { source, model, change } = context
  const value = change?.value
  if (change?.action !== 'pickup' || change.remove !== undefined || (value !== '' && !values.includes(value)))
    invalid('Choose a pickup duration or clear it.')
  const selected = focusAt(model, change)
  const state = locate(context)
  if (!state) unsupported()
  const { info, staves, voices, at, old } = state
  if (!value && !old) invalid('There is no pickup to remove.')
  if (value === info.duration) return { source, focus: selected }
  if (value && ticks(value) >= meterLength(info.meter)) invalid('Choose a pickup shorter than the opening measure.')
  if (value && !info.values.includes(value)) unsupported('This change would cut into the pickup music.')
  const patches = []
  if (!old) {
    const newline = source.includes('\r\n') ? '\r\n' : '\n'
    const bars = []
    for (const { stream, at: point, drum } of staves) {
      bars.push(stream + '.0 = ' + (drum ? '\\drummode ' : '') + '{ r' + value + ' }' + newline)
      patches.push([point, point, '\\partial ' + value + ' \\' + stream + '.0 | '])
    }
    patches.push([at, at, bars.join('')])
  } else if (!value) {
    if (!info.removable) unsupported('Only remove a silent pickup with no attached changes or marks.')
    for (const { def, start, end, ref, after } of staves) {
      const newline = /^[ \t]*\r?\n/.exec(source.slice(def.end + 1))
      patches.push([def.at, def.end + 1 + (newline?.[0].length || 0), ''])
      patches.push([start, end + Number(source[end] === ' '), ''])
      patches.push([ref, after + Number(source[after] === ' '), ''])
    }
  } else {
    for (const { end } of staves) patches.push([end - info.duration.length, end, value])
    for (const voice of voices) {
      const rests = silence[voice.length + ticks(value) - old]
      patches.push([voice.at, voice.end, rests + (rests && !voice.empty ? ' ' : '')])
    }
  }
  const chunks = []
  let pos = 0
  for (const [start, end, text] of patches.sort((a, b) => a[0] - b[0])) {
    if (start < pos || end < start || end > source.length) unsupported()
    chunks.push(source.slice(pos, start), text)
    pos = end
  }
  return { source: chunks.join('') + source.slice(pos),
    focus: { stream: selected.stream, bar: value ? '0' : '1', index: 0, head: 0 } }
}

module.exports = { pickupInfo, editPickup }
