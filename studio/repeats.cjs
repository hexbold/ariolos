'use strict'

const { EngineError } = require('./engine-process.cjs')
const { focusAt } = require('./assembly.cjs')
const { timed } = require('./rhythm.cjs')

function invalid(message = 'Choose a repeat range and a count from 2 to 999.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message = 'Edit these repeats in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}
function verify(ok) { if (!ok) unsupported() }
const validCount = count => Number.isSafeInteger(count) && count >= 2 && count <= 999
const settings = new Set(['clef', 'key', 'tempo', 'time', 'partial', 'mark', 'section_label', 'ottava', 'barline', 'comment'])

// parse --full lists each written measure once. Follow it in written order,
// matching every brace, reference and bar check; only volta wrappers are editable.
function readStaff(source, mask, cursor, sequence, measures) {
  const tokens = /\\([A-Za-z]+)\.(\d+)|\\(?:repeat|alternative)\b|[{}|]/g
  tokens.lastIndex = cursor
  const bars = [], repeats = []
  let stream
  function take(text) {
    const token = tokens.exec(mask)
    verify(token && token[0] === text)
    return token.index
  }
  function items(sequence, outer) {
    verify(sequence?.type === 'seq')
    for (let i = 0; i < sequence.items.length; i++) {
      const item = sequence.items[i]
      if (item.type === 'bar_ref') {
        stream ??= item.stream
        verify(item.stream === stream && item.label === measures[bars.length]?.label &&
          sequence.items[++i]?.type === 'barcheck')
        const token = '\\' + stream + '.' + item.label
        const start = take(token), check = take('|')
        verify(!mask.slice(start + token.length, check).trim())
        bars.push({ start, end: check + 1 })
      } else if (item.type === 'repeat') {
        verify(outer && item.kind === 'volta' && validCount(item.count))
        repeat(item)
      } else verify(settings.has(item.type === 'verbatim' ? item.kind : item.type))
    }
  }
  function repeat(item) {
    const at = take('\\repeat'), open = take('{')
    const prefix = /\\repeat\s+volta\s+(\d+)\s*\{/dy
    prefix.lastIndex = at
    const match = prefix.exec(source)
    verify(match && prefix.lastIndex === open + 1 && Number(match[1]) === item.count)
    const start = bars.length, endings = []
    const spans = [[at, open + 1 + Number(source[open + 1] === ' ')]]
    items(item.music, false)
    verify(bars.length > start)
    let close = take('}')
    // Drop exactly the space inserted after the last bar check. A comment
    // or a newline inside the repeated music always stays with its music.
    const cut = () => source.slice(close - 2, close) === '| ' ? close - 1 : close
    const alternatives = item.alternatives || []
    verify(alternatives.length <= item.count)
    for (const [j, ending] of alternatives.entries()) {
      if (!j) { take('\\alternative'); take('{') }
      const next = take('{')
      const seam = source.slice(close, next + 1)
      verify(j ? /^\}\s*\{$/.test(seam) : /^\}\s*\\alternative\s*\{\s*\{$/.test(seam))
      spans.push([cut(), next + 1])
      endings.push(bars.length)
      items(ending, false)
      verify(bars.length > endings.at(-1))
      close = take('}')
    }
    const last = alternatives.length ? take('}') : close
    verify(!source.slice(close + 1, last).trim())
    spans.push([cut(), last + 1])
    repeats.push({ start, end: bars.length - 1, count: item.count, endings, spans, digits: match.indices[1] })
  }
  items(sequence, true)
  take('}')
  verify(bars.length === measures.length)
  return { stream, bars, repeats, next: tokens.lastIndex }
}

function sameRange(a, b) {
  return a.start === b.start && a.end === b.end && a.endings.length === b.endings.length &&
    a.endings.every((n, i) => n === b.endings[i])
}

function locate({ source, model, locations }) {
  const { streams, measures, tail } = model
  verify(streams.length && measures.length && locations?.size)
  verify(measures.every(m => streams.every(s => m.bars[s]?.items?.length)))
  let last = -1
  const prefix = '/measures/' + (measures.length - 1) + '/bars/'
  for (const [p, { at }] of locations) {
    if (p.startsWith(prefix) && Number.isSafeInteger(at)) last = Math.max(last, at)
  }
  verify(last >= 0 && last < source.length)
  // Keep the UTF-16 offsets of all tokens. Braces and references inside
  // literal text, rehearsal labels and comments are never structural.
  const mask = ' '.repeat(last) + source.slice(last).replace(/%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"/g,
    text => ' '.repeat(text.length))
  verify(!mask.includes('"'))
  const opening = /(?<![A-Za-z0-9_\\])([A-Za-z][A-Za-z0-9_]*)\s*=\s*\{/g
  const staff = new Map()
  let repeats
  for (const item of tail) {
    if (item.type !== 'assign' || item.value?.type !== 'seq') continue
    const header = opening.exec(mask)
    verify(header && header[1] === item.name)
    const part = readStaff(source, mask, opening.lastIndex, item.value, measures)
    opening.lastIndex = part.next
    verify(streams.includes(part.stream) && !staff.has(part.stream))
    staff.set(part.stream, part)
    repeats ??= part.repeats
    verify(repeats.length === part.repeats.length && repeats.every((r, i) =>
      sameRange(r, part.repeats[i]) && r.count === part.repeats[i].count))
  }
  verify(staff.size === streams.length)
  return { staff, repeats }
}

function repeatMap(context) {
  const result = new Map()
  let repeats
  try { ({ repeats } = locate(context)) } catch (e) {
    if (e.code === 'unsupported_edit') return result
    throw e
  }
  const label = i => context.model.measures[i].label
  for (const m of context.model.measures) result.set(m.label, {})
  for (const [number, r] of repeats.entries()) {
    const info = { start: label(r.start), end: label(r.end), count: r.count, number }
    if (r.endings.length) info.endings = r.endings.map(label)
    for (let i = r.start; i <= r.end; i++) result.set(label(i), info)
  }
  return result
}

// A repeat jump must never redirect a tie or separate the two ends of a
// line. Track each written voice, including notes in tuplets and chords.
function visit(items, open) {
  let notes = 0
  for (const item of items) {
    if (item.items) {
      verify(['tuplet', 'grace', 'seq'].includes(item.type))
      notes += visit(item.items, open)
      continue
    }
    if (!timed.has(item.type)) continue
    notes += item.notes?.length || 1
    open.next = item.notes?.some(head => head.post?.some(m => m.kind === 'tie')) || false
    for (const { kind, value, name } of item.post || []) {
      if (kind === 'tie' || name === 'glissando') open.next = true
      if (kind === 'slur' || kind === 'phrasing_slur' || kind === 'beam')
        open[kind] = (open[kind] || 0) + (value === '(' || value === '[' ? 1 : -1)
      if (kind === 'hairpin' || kind === 'dynamic') open.hairpin = value === '<' || value === '>'
      if (name === 'sustainOn' || name === 'sustainOff') open.pedal = name === 'sustainOn'
      if (name === 'startTrillSpan' || name === 'stopTrillSpan') open.trill = name === 'startTrillSpan'
    }
  }
  return notes
}

function checkMusic({ streams, measures }, repeats, boundaries = repeats) {
  const cuts = new Set()
  for (const r of boundaries) {
    if (r) for (const at of [r.start, ...r.endings, r.end + 1]) cuts.add(at)
  }
  const passes = Array(measures.length).fill(1)
  for (const r of repeats) {
    const [first = r.end + 1, second = r.end + 1] = r.endings
    passes.fill(r.count, r.start, first)
    if (r.endings.length) passes.fill(r.count - r.endings.length + 1, first, second)
  }
  // Bound expansion before handing the result to the native MIDI renderer.
  // The player handles up to 100,000 bars and 1,000,000 MIDI events.
  const tooLong = () => unsupported('This repeat would make playback too long.')
  if (passes.reduce((sum, n) => sum + n, 0) > 100000) tooLong()
  let notes = 0
  for (const stream of streams) {
    const voices = []
    for (const [i, measure] of measures.entries()) {
      const items = measure.bars[stream].items
      const parts = items.length === 1 && items[0].type === 'sim' ? items[0].items : null
      if (parts) verify(parts.every((part, j) => part.type === (j % 2 ? 'voice_sep' : 'seq')))
      const branches = parts ? parts.filter(part => part.type === 'seq') : [{ items }]
      for (const [j, branch] of branches.entries())
        notes += passes[i] * visit(branch.items, voices[j] ??= {})
      if (notes > 500000) tooLong()
      if (cuts.has(i + 1) && voices.some(voice => Object.values(voice).some(Boolean)))
        unsupported('A line or tie crosses a repeat boundary.')
    }
  }
}

// Ordinary note edits leave the wrappers in place but may introduce a tie,
// line or extra notes at any jump. Validate the entire candidate in one pass.
function checkRepeatMusic(context) {
  const { repeats } = locate(context)
  checkMusic(context.model, repeats)
}

function request(measures, change, previous) {
  if (change?.action !== 'repeat' || ![true, false, undefined].includes(change.remove)) invalid()
  if (change.remove) {
    if (['start', 'end', 'count', 'endings'].some(key => change[key] !== undefined)) invalid()
    if (!previous) invalid('There is no repeat in this measure.')
    return
  }
  const index = label => measures.findIndex(m => m.label === label)
  const start = change.start === undefined ? previous?.start ?? index(change.bar) : index(change.start)
  const end = change.end === undefined ? previous?.end : index(change.end)
  const count = change.count === undefined ? previous?.count ?? 2 : change.count
  if (start < 0 || !Number.isInteger(end) || end < start || !validCount(count)) invalid()
  let endings = previous?.endings || []
  const bad = () => invalid('Choose consecutive endings after the common measures.')
  if (change.endings !== undefined) {
    if (!Array.isArray(change.endings) || change.endings.length > count || change.endings.length === 1) bad()
    endings = Array.from(change.endings, index)
  }
  if (endings.length > count || endings.some((n, i) => n > end || n <= (i ? endings[i - 1] : start))) bad()
  return { start, end, count, endings }
}

function editRepeat(context) {
  const { source, model, change } = context
  if (!change) invalid()
  const focus = focusAt(model, change)
  const { staff, repeats } = locate(context)
  const i = model.measures.findIndex(m => m.label === focus.bar)
  const number = repeats.findIndex(r => r.start <= i && i <= r.end)
  const previous = repeats[number]
  const next = request(model.measures, change, previous)
  const remaining = repeats.filter(r => r !== previous)
  if (next && remaining.some(r => r.start <= next.end && next.start <= r.end))
    invalid('This passage overlaps another repeat.')
  const unchanged = previous && next && sameRange(previous, next)
  if (unchanged && previous.count === next.count) return { source, focus }
  if (next) remaining.push(next)
  checkMusic(model, remaining, [previous, next])
  const patches = []
  for (const part of staff.values()) {
    const old = part.repeats[number]
    // Keep an unchanged opening in its original place, even if it wraps
    // a tempo, key or rehearsal command before the first reference.
    const sameStart = old && next && old.start === next.start
    if (sameStart && old.count !== next.count) patches.push([...old.digits, String(next.count)])
    if (unchanged) continue
    const sameEnd = old && next && old.end === next.end && !!old.endings.length === !!next.endings.length
    if (old) {
      if (!sameStart) patches.push([...old.spans[0], ''])
      for (const span of old.spans.slice(1, -1)) patches.push([...span, ''])
      if (!sameEnd) patches.push([...old.spans.at(-1), ''])
    }
    if (!next) continue
    // Put the entire alternative seam just after the previous bar check.
    // The following bar's comments and settings then stay inside its ending.
    const insert = (at, text) => patches.push([at, at, text])
    if (!sameStart) insert(part.bars[next.start].start, '\\repeat volta ' + next.count + ' { ')
    for (const [j, first] of next.endings.entries())
      insert(part.bars[first - 1].end, j ? ' } {' : ' } \\alternative { {')
    if (!sameEnd) insert(part.bars[next.end].end, next.endings.length ? ' } }' : ' }')
  }
  const chunks = []
  let pos = 0
  for (const [start, end, text] of patches.sort((a, b) => a[0] - b[0] || a[1] - b[1])) {
    verify(start >= pos && end >= start && end <= source.length)
    chunks.push(source.slice(pos, start), text)
    pos = end
  }
  return { source: chunks.join('') + source.slice(pos), focus }
}

module.exports = { repeatMap, editRepeat, checkRepeatMusic, repeatLocations: locate }
