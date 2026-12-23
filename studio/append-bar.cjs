'use strict'
const { staffReference } = require('./assembly.cjs')
const { repeatLocations, checkRepeatMusic } = require('./repeats.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')
const { flatten, timed } = require('./rhythm.cjs')

const { EngineError, parseJSON, withEngine } = require('./engine-process.cjs')

function unsupported() {
  throw new EngineError('unsupported_edit',
    'Append needs a simple bar sequence and one stream per staff. Edit this score in the source view.')
}

function complex() {
  throw new EngineError('unsupported_edit',
    'Edit this bar in score.ly. Check for changes of meter, voices or spans across the bar line.')
}

function restFor(meter) {
  const match = /(?:^|\s)(\d+)\/(\d+)$/.exec(meter)
  if (!match) unsupported()
  const length = Number(match[1]) / Number(match[2])
  // Strict meters have power-of-two denominators, so these comparisons are exact.
  if (length === 2) return 'R\\breve'
  for (let base = 1; base <= 128; base *= 2) {
    for (let dots = 0; dots <= 2; dots++) {
      if (length === (2 - 2 ** -dots) / base) return 'R' + base + '.'.repeat(dots)
    }
  }
  return 'R1*' + match[1] + '/' + match[2]
}

// Independent voices sharing a staff need spacers, as do pedal streams.
function simpleStaves(node) {
  if (!node) return false
  if (node.type === 'context') {
    if (node.context === 'Staff') return !!staffReference(node.music)
    if (node.context === 'DrumStaff') return node.music.type === 'ref'
    return simpleStaves(node.music)
  }
  return !node.items || node.items.every(simpleStaves)
}

function containsBarline(item) {
  return item.type === 'barline' || item.kind === 'barline' || item.items?.some(containsBarline)
}

// Only a single literal barline attached to a checked reference can move
// independently of the settings and rehearsal marks for the following bar.
function boundaries(sequence, length, refuse) {
  const lines = Array(length).fill('')
  let bar = -1
  const items = sequence.filter(item => item.type !== 'comment').filter((item, i, all) => {
    if (item.type === 'bar_ref') bar++
    if (item.type !== 'barline') return true
    if (all[i - 1]?.type !== 'barcheck' || all[i - 2]?.type !== 'bar_ref' ||
        !['||', '|.'].includes(item.value)) refuse()
    lines[bar] = item.value
    return false
  })
  return { items, lines }
}

function readAssembly({ streams, measures, tail }, { first, target, action, block, leading }, form) {
  const append = action === 'append'
  const refuse = append ? unsupported : complex
  if (!simpleStaves(tail.find(item => item.type === 'score'))) refuse()
  const outside = block && action === 'insertBar'
  if (!append && !leading && form?.repeats.some(r => r.start <= target && first <= r.end &&
      !(outside && r.end === first))) complex()
  const remaining = new Set(streams)
  let meter, barlines
  for (const assignment of tail) {
    if (assignment.type === 'score' || assignment.type === 'comment') continue
    if (block && assignment.value?.type === 'lyrics') continue
    if (assignment.type !== 'assign' || assignment.value.type !== 'seq') {
      if (!append) complex()
      continue
    }
    // repeatLocations has checked the wrappers and their synchronization.
    // Read each printed bar once, regardless of the number of passes.
    const sequence = form ? assignment.value.items.flatMap(item => {
      if (item.type !== 'repeat') return item
      const written = [item.music, ...(item.alternatives || [])].flatMap(part => part.items)
      if (written.some(containsBarline)) refuse()
      return written
    }) : assignment.value.items
    const { items, lines } = boundaries(sequence, measures.length, refuse)
    const refs = items.filter(item => item.type === 'bar_ref')
    // Unknown jumps and terminal commands need an explicit placement decision.
    if (items.some(item => item.type === 'repeat') || items.at(-1)?.type !== 'barcheck'
        || refs.length !== measures.length || items.at(-2) !== refs.at(-1)) refuse()
    const { stream } = refs[0]
    if (!remaining.delete(stream)
        || refs.some((ref, i) => ref.stream !== stream || ref.label !== measures[i].label)) refuse()
    if (measures.some(m => m.bars[stream].items.some(containsBarline)) ||
        (barlines && lines.some((value, i) => value !== barlines[i]))) refuse()
    barlines = lines
    const position = items.indexOf(refs[target])
    if (!append) {
      // A setting before a later bar belongs to that bar. Removing its reference
      // alone would silently apply the change to the following measure.
      const start = items.indexOf(refs[first])
      if (action === 'removeBar' && first && items[start - 1]?.type !== 'barcheck') complex()
      if (action === 'removeBar' && !first && items.slice(0, start)
        .some(item => item.type === 'mark' || item.kind === 'section_label')) complex()
      // Copies inherit the settings at their start. An interior change
      // would either go missing on a copy or move to a new bar on removal.
      if (position - start !== 2 * (target - first) || lines.slice(first, target).some(Boolean)) complex()
      for (const [i, item] of items.entries()) {
        if (item.type === 'bar_ref' && items[i + 1]?.type !== 'barcheck') complex()
        if (!['bar_ref', 'barcheck', 'time', 'clef', 'key', 'tempo', 'partial', 'mark'].includes(item.type)
            && !['time', 'section_label'].includes(item.kind)) complex()
      }
    }
    const time = items.slice(0, position).findLast(item => item.type === 'time' || item.kind === 'time')
    // Grouped meters are emitted as verbatim commands by score parse.
    const active = time?.value ?? time?.lily
    if (!active || (meter && active !== meter)) refuse()
    meter = active
  }
  if (remaining.size) refuse()
  // Only a terminal final stroke follows the end of the piece. Don't
  // discard a marked boundary or merge two strokes when deleting a bar.
  const previous = barlines[first - 1]
  const final = target === measures.length - 1 && barlines[target] === '|.'
  const attached = final ? '' : barlines[target]
  if (action === 'removeBar' && (attached || (final && previous))) complex()
  return { rest: restFor(meter), attached, previous, staff: form?.staff }
}

// Every bar starts and ends on the stream's own staff, so a bar moves as a
// whole with the changes to the other staff inside it.
const settled = items => items.filter(item => item.type !== 'change')
  .map(item => item.type === 'tuplet' ? { ...item, items: settled(item.items) } : item)

// A tie (including a partial chord tie) or glissando ends on the next
// timed event in that voice. All other lines have explicit endpoints.
function follow(items, open, selected) {
  const rows = flatten(settled(items))
  if (!rows) complex()
  for (const { item } of rows) {
    if (!timed.has(item.type)) {
      if (item.type === 'grace' || (item.type === 'clef' && !selected) ||
          (item.type === 'command' && ['breathe', 'caesura'].includes(item.name))) continue
      complex()
    }
    open.next = false
    for (const note of item.notes || []) {
      for (const mark of note.post || []) {
        if (mark.kind === 'tie') open.next = true
        else if (mark.kind !== 'fingering') complex()
      }
    }
    for (const { kind, value, name } of item.post || []) {
      if (kind === 'tie' || name === 'glissando') open.next = true
      else if (kind === 'slur' || kind === 'phrasing_slur' || kind === 'beam')
        open[kind] = (open[kind] || 0) + (value === '(' || value === '[' ? 1 : -1)
      else if (kind === 'hairpin' || kind === 'dynamic') open.hairpin = value === '<' || value === '>'
      else if (name === 'sustainOn' || name === 'sustainOff') open.pedal = name === 'sustainOn'
      else if (name === 'startTrillSpan' || name === 'stopTrillSpan') open.trill = name === 'startTrillSpan'
      else if (!['text', 'articulation', 'fingering'].includes(kind) &&
          !['noBeam', 'arpeggio', 'laissezVibrer'].includes(name)) complex()
    }
  }
}

// Keep both edges of the block closed, even when retargeting a tie
// would pass validation. Lines entirely within the block move intact.
function checkSpans({ streams, measures }, { first, target, action }, form) {
  // The candidate check below verifies every repeat exit in all voices.
  // Earlier closed passages need not obey the simpler bar-edit restrictions.
  const range = action === 'duplicateBar' || action === 'removeBar'
  const prior = form?.repeats.findLast(r => r.end < first || (!range && r.end === first))
  for (const stream of streams) {
    const voices = []
    const crossing = () => voices.some(voice => Object.values(voice).some(Boolean))
    for (let i = prior ? prior.end + 1 : 0; i <= target; i++) {
      const current = measures[i].bars[stream]
      const selected = range && i >= first
      if (selected && i === first && crossing()) complex()
      // Avoid detaching a structured directive from the music it describes.
      if (selected &&
          (current.comments?.some(comment => comment.startsWith('@')) || current.trailing_comment?.startsWith('@'))) complex()
      const parts = current.items.length === 1 && current.items[0].type === 'sim' && current.items[0].items
      if (parts) {
        // A monophonic bar and the first simultaneous branch are different
        // playback voices. Never close another voice's open tie or pedal.
        for (const [j, part] of parts.entries()) {
          if (part.type !== (j % 2 ? 'voice_sep' : 'seq')) complex()
          if (j % 2 === 0) follow(part.items, voices[1 + j / 2] ??= {}, selected)
        }
      } else follow(current.items, voices[0] ??= {}, selected)
    }
    if (crossing()) complex()
  }
}

// A bar inserted first has no preceding bar check. Initial clef, key, meter and
// tempo go before it; a rehearsal mark or repeat opening stays on the first bar.
function beginning(snapshot, form) {
  const rows = writtenAssemblies(snapshot)
  if (!rows) complex()
  const positions = new Map()
  for (const [stream, [row]] of rows) {
    const repeat = form?.staff.get(stream).repeats[0]
    let at = repeat?.start === 0 ? repeat.spans[0][0] : row.end
    for (const item of row.items) {
      if (item.type === 'comment') continue
      if (!Number.isSafeInteger(item.at) || item.type === 'partial') complex()
      if (item.type === 'mark' || item.kind === 'section_label') at = Math.min(at, item.at)
      else if (item.at >= at) complex()
    }
    positions.set(stream, { at, ref: row.end })
  }
  return positions
}

function silentBars({ streams, measures }, target, first, count, rest) {
  return Array.from({ length: count }, (_, i) => streams.map(stream => {
    const mode = measures[target].bars[stream].mode === 'drum' ? '\\drummode ' : ''
    return stream + '.' + (first + i) + ' = ' + mode + '{ ' + rest + ' }'
  }))
}

// The parser supplies UTF-8 byte ranges for variable definitions. Change only
// the label prefix in later bars, including when a label gains or loses a digit.
function definitions(input, slices, model, plan, rest) {
  const { streams, measures } = model
  const { target, action, count, delta, leading } = plan
  const remove = action === 'removeBar'
  const first = plan.first * streams.length
  const last = leading ? -1 : (target + 1) * streams.length - 1
  const end = slices[Math.max(0, last)].end
  const split = input.indexOf(10, end) + 1
  if (!split || !/^[ \t]*(?:%[^\r\n]*)?\r?\n$/.test(input.toString('utf8', end, split))) complex()
  const newline = input[split - 2] === 13 ? '\r\n' : '\n'
  const additions = remove ? [] : action === 'duplicateBar' ? Array.from({ length: count }, () => []) :
    silentBars(model, target, leading ? 1 : +measures[target].label + 1, count, rest)
  const chunks = []
  let at = 0
  if (leading) {
    at = input.lastIndexOf(10, slices[0].start - 1) + 1
    if (!/^[ \t]*$/.test(input.toString('utf8', at, slices[0].start))) complex()
    // Include comments bound to the first definition in its original block.
    for (const comment of (measures[0].bars[streams[0]].comments || []).toReversed()) {
      const prev = input.lastIndexOf(10, at - 2) + 1
      if (prev >= at || input.toString('utf8', prev, at).trimStart().replace(/\r?\n$/, '') !== '%' + comment) complex()
      at = prev
    }
    chunks.push(input.toString('utf8', 0, at))
    for (const lines of additions) chunks.push(lines.join(newline), newline, newline)
  }
  for (let i = first; i < slices.length; i++) {
    const { start, end, stream, label } = slices[i]
    const prefix = stream + '.' + label
    if (start < at || input.toString('utf8', start, start + prefix.length) !== prefix) complex()
    if (i > last) {
      chunks.push(input.toString('utf8', at, start), stream + '.' + (+label + delta))
      at = start + prefix.length
    } else if (remove) {
      // Keep any comment outside the parser's span, even on the removed line.
      const from = input.lastIndexOf(10, start - 1) + 1
      const next = input.indexOf(10, end) + 1
      if (from < at || !next || !/^[ \t]*$/.test(input.toString('utf8', from, start))) complex()
      const trailing = input.toString('utf8', end, next)
      if (!/^[ \t]*(?:%[^\r\n]*)?\r?\n$/.test(trailing)) complex()
      const blank = i % streams.length === 0 && from >= at + newline.length &&
        input.toString('utf8', from - 2 * newline.length, from) === newline.repeat(2)
      chunks.push(input.toString('utf8', at, blank ? from - newline.length : from))
      if (trailing.includes('%')) chunks.push(input.toString('utf8', from, start), trailing)
      at = next
    } else {
      if (action === 'duplicateBar') {
        const n = Math.floor((i - first) / streams.length)
        additions[n].push(stream + '.' + (+label + count) + input.toString('utf8', start + prefix.length, end))
      }
      if (i === last) {
        chunks.push(input.toString('utf8', at, split))
        for (const lines of additions) chunks.push(newline, lines.join(newline), newline)
        at = split
      }
    }
  }
  const tailStart = Math.max(at, slices.at(-1).end)
  chunks.push(input.toString('utf8', at, tailStart))
  return { text: chunks.join(''), tail: input.toString('utf8', tailStart), newline }
}

// Assembly offsets are absent from --slices. Ignore quoted strings and comments,
// and verify the complete sequence against the parser before accepting a splice.
function references(tail, { streams, measures }, plan, newline, { attached, previous, staff }, offset) {
  const { first, target, action, count, delta, leading } = plan
  const remove = action === 'removeBar'
  const seen = new Map(streams.map(stream => [stream, 0]))
  const token = /%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"|( ?)\\([A-Za-z]+)\.(\d+)\s*\|([ \t]*%[^\r\n]*\r?\n)?/dg
  const line = /(?:\s|%[^\r\n]*\r?\n)*\\bar\b\s*"(\|\||\|\.)"([ \t]*%[^\r\n]*\r?\n)?/y
  const chunks = []
  let at = 0
  for (const match of tail.matchAll(token)) {
    const [text, space, stream, label, comment] = match
    if (!stream) continue
    const i = seen.get(stream)
    if (measures[i]?.label !== label) complex()
    const part = staff?.get(stream)
    if (part && part.bars[i].start !== offset + match.index + space.length) complex()
    seen.set(stream, i + 1)
    if (i < (remove ? first : target)) continue
    if (leading || i > target) {
      if (leading && !i) {
        const point = leading.get(stream)
        if (!point || point.ref !== offset + match.index + space.length || point.at - offset < at) complex()
        chunks.push(tail.slice(at, point.at - offset))
        for (let j = 1; j <= count; j++) chunks.push('\\' + stream + '.' + j + ' | ')
        at = point.at - offset
      }
      const [start, end] = match.indices[3]
      chunks.push(tail.slice(at, start), String(+label + delta))
      at = end
    } else if (remove) {
      // A reference placed after a line comment occupies its own line.
      // Remove the indentation with it, but never a trailing comment.
      const end = match.index + text.length
      if (!comment && tail.startsWith(newline, end)) {
        const start = tail.lastIndexOf('\n', match.index - 1) + 1
        if (/^[ \t]*$/.test(tail.slice(start, match.index))) {
          chunks.push(tail.slice(at, start))
          at = end + newline.length
          continue
        }
      }
      const before = tail[match.index - 1]
      const separator = before === '|' || before === '}' || (previous && before === '"')
      chunks.push(tail.slice(at, match.index + (separator ? 0 : space.length)))
      at = end - (comment?.length || 0)
      if (!first && i === target && !comment && tail[at] === ' ') at++
    } else {
      let end = match.index + text.length, afterComment = comment
      const last = part?.repeats.find(r => r.end === target)
      if (last) {
        // The last reference may be inside the last ending. Append after
        // the complete outer wrapper, before an optional final stroke.
        const close = last.spans.at(-1)[1] - offset
        if (close < end || tail[close - 1] !== '}') complex()
        afterComment = /^[ \t]*%[^\r\n]*\r?\n/.exec(tail.slice(close))?.[0]
        end = close + (afterComment?.length || 0)
      }
      if (attached) {
        line.lastIndex = end
        const stroke = line.exec(tail)
        if (stroke?.[1] !== attached) complex()
        end = line.lastIndex
        afterComment = stroke[2]
      }
      chunks.push(tail.slice(at, end))
      for (let j = 1; j <= count; j++) {
        const ref = '\\' + stream + '.' + (+label + j) + ' |'
        chunks.push(afterComment ? '  ' + ref + newline : ' ' + ref)
      }
      at = end
    }
  }
  if ([...seen.values()].some(count => count !== measures.length)) complex()
  return chunks.join('') + tail.slice(at)
}

// A silent bar changes no sung onset. Copying or deleting any syllable's
// position, even one skipped with _, would shift all following lyrics.
function checkLyrics(source, model, locations, { first, target }) {
  const verses = model.tail.filter(row => row.value?.type === 'lyrics')
  if (!verses.length) return
  const { lyricMap } = require('./lyrics.cjs')
  const labels = new Set(model.measures.slice(first, target + 1).map(m => m.label))
  let total = 0
  if (locations) for (const voice of lyricMap({ source, model, locations }).values()) {
    if (!voice.verses.length) continue
    total += voice.verses.length
    if (voice.slots.some(slot => labels.has(slot.bar)))
      throw new EngineError('unsupported_edit', 'This change would shift the lyrics.')
  }
  if (total !== verses.length) throw new EngineError('unsupported_edit', 'Edit these lyrics in score.ly.')
}

// One edit per block, on unedited offsets. The caller checks and engraves it.
async function changeBars(source, { action, stream, bar, endBar, count, operation }, signal, block = false) {
  const append = action === 'append', remove = action === 'removeBar'
  const range = remove || action === 'duplicateBar'
  const input = Buffer.from(source)
  const before = block && operation === 'insertBefore'
  const needLocations = source.includes('\\repeat') || (before && bar === '1') ||
    (block && range && source.includes('\\lyricmode'))
  const parsed = needLocations ? await require('./edit.cjs').parse(source, signal) : null
  const [model, { sliceable, slices }] = await withEngine(signal, async ({ run }) => [
    parsed?.model ?? parseJSON(await run(['score', 'parse'], input)),
    parseJSON(await run(['score', 'parse', '--slices'], input)),
  ])
  const { streams, measures } = model
  if (!sliceable || !measures.length || !streams.length || slices.length !== measures.length * streams.length
      || slices.some(({ stream, label }, i) => stream !== streams[i % streams.length]
        || label !== measures[Math.floor(i / streams.length)].label)
      || measures.some((m, i) => m.label !== String(i + (measures[0].label === '0' ? 0 : 1))))
    (append ? unsupported : complex)()
  if ((block || append) && stream === undefined) stream = streams[0]
  if (!streams.includes(stream)) throw new EngineError('invalid_edit', 'Choose an existing stream.')
  const selected = append ? measures.length - 1 : measures.findIndex(m => m.label === bar)
  if (selected < 0) throw new EngineError('invalid_edit', 'Choose an existing measure.')
  if (before && bar === '0') complex()
  const first = before && selected > 0 ? selected - 1 : selected
  const target = block && range && endBar !== undefined ? measures.findIndex(m => m.label === endBar) : first
  if (target < first) throw new EngineError('invalid_edit', 'Choose a block of consecutive bars.')
  if (!block || range) count = target - first + 1
  const delta = remove ? -count : count
  const plan = { action, first, target, count, delta, block }
  const label = measures[target].label
  if (remove && +measures.at(-1).label <= count)
    throw new EngineError('unsupported_edit', 'Keep at least one full measure.')
  if (range && measures[first].label === '0') complex()
  if (block && range) checkLyrics(source, model, parsed?.locations, plan)
  const form = parsed && model.tail.some(row => row.value?.items?.some(item => item.type === 'repeat'))
    ? repeatLocations({ source, ...parsed }) : null
  if (before && selected === 0) plan.leading = beginning({ source, ...parsed }, form)
  const assembly = readAssembly(model, plan, form)
  if (!plan.leading && (!append || block)) checkSpans(model, plan, form)
  const { text, tail, newline } = definitions(input, slices, model, plan, assembly.rest)
  const start = remove || plan.leading ? first : target + 1
  const firstLabel = remove || plan.leading ? measures[first].label : String(+label + 1)
  const next = remove && target === measures.length - 1 ? measures[first - 1].label : firstLabel
  const candidate = text + references(tail, model, plan, newline, assembly, source.length - tail.length)
  if (form) checkRepeatMusic({ source: candidate, ...await require('./edit.cjs').parse(candidate, signal) })
  const result = { source: candidate, focus: { stream, bar: next, index: 0, head: 0 } }
  if (block) result.summary = { operation, start, first: firstLabel, before: measures.length,
    after: measures.length + delta, count, staves: streams.length }
  return result
}

async function editBarBlock(source, change, { signal } = {}) {
  const { operation, endBar, count } = change || {}
  const actions = { insert: 'insertBar', insertBefore: 'insertBar', append: 'append',
    duplicate: 'duplicateBar', remove: 'removeBar' }
  const range = operation === 'duplicate' || operation === 'remove'
  if (change?.action !== 'bars' || typeof operation !== 'string' || !Object.hasOwn(actions, operation) ||
      (range ? count !== undefined : endBar !== undefined))
    throw new EngineError('invalid_edit', 'Choose a block of consecutive bars.')
  if (count !== undefined && (!Number.isSafeInteger(count) || count < 1 || count > 128))
    throw new EngineError('invalid_edit', 'Choose between 1 and 128 bars.')
  return changeBars(source, { ...change, action: actions[operation], count: count ?? 1 }, signal, true)
}

async function appendBar(source, change, { signal } = {}) {
  if (change?.action !== 'append') throw new EngineError('invalid_edit', 'Expected an append action.')
  return changeBars(source, change, signal)
}

async function editBars(source, change, { signal } = {}) {
  if (!['insertBar', 'duplicateBar', 'removeBar'].includes(change?.action))
    throw new EngineError('invalid_edit', 'Expected a bar edit.')
  return changeBars(source, change, signal)
}

module.exports = { appendBar, editBars, editBarBlock, restFor }
