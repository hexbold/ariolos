'use strict'

const { EngineError } = require('./engine-process.cjs')
const { playback } = require('./engine.cjs')
const { branch, delimiters, voicesInBar, projectVoice } = require('./voices.cjs')
const { bounds, withBreath, padding, speller, flatten, timed } = require('./rhythm.cjs')
const { editBeams } = require('./beams.cjs')
const { lyricMap } = require('./lyrics.cjs')

function invalid(message = 'Choose a different voice on the same staff.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message = 'Edit these voices in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}
function occupied() { unsupported('The destination voice needs unmarked rests at the same time.') }
function crossing() { unsupported('Select the entire phrase including its end.') }

// Keep two indices: the printed event number across all voices, and the
// local position in this particular bar. Neither is a time coordinate.
function readBar({ source, model, locations, eventsInBar, change: { stream } }, i) {
  const measure = model.measures[i]
  const bar = measure.bars[stream]
  if (!bar || bar.mode === 'drum') unsupported()
  const voices = voicesInBar(model, locations, i, stream) || [{ measure, locations, offset: 0, voice: 1 }]
  const rows = voices.map(row => {
    const info = branch(row.measure.bars[stream].items)
    if (!info) unsupported()
    const events = eventsInBar(source, row.locations, row.measure, stream, i, {})
    if (events.length !== info.events.length) unsupported()
    // A skip consumes time and a global index despite having no selectable
    // head. Retain it when swapping whole branches, never fill it as a rest.
    const leaves = info.rows.filter(r => timed.has(r.item.type))
    for (const [j, event] of events.entries()) {
      if (event) continue
      const { item, path } = leaves[j]
      const start = row.locations.get('/measures/' + i + '/bars/' + stream + path)?.at
      const timing = info.events[j]
      if (item.type !== 'skip' || item.post?.length || !Number.isSafeInteger(start) ||
          !source.startsWith('s' + timing.data.duration, start)) unsupported()
      events[j] = { ...timing, item, start, tokens: [], post: [],
        data: { ...timing.data, stream, bar: measure.label, index: j } }
    }
    return { ...row, events, length: info.length }
  })
  const frame = delimiters(source, rows.map(row => row.events[0].start), stream, measure.label)
  return { rows, frame }
}

// A selection inside an open span can have neither endpoint in it. Check
// the preceding music in the actual voice, even across a change of offsets.
function closed(context, row, selected) {
  const { model, locations, checkPhrase, priorSpan } = context
  const { stream, bar, index } = selected[0].data
  const view = projectVoice(model, locations, { stream, bar, index: row.offset + index })
  for (const kind of ['tie', 'slur', 'phrasing_slur', 'hairpin', 'trillSpan', 'pedal'])
    if (priorSpan(view.model, view.change, kind)) crossing()
  const start = model.measures.findIndex(m => m.label === bar)
  for (let n = start; n >= 0; n--) {
    const items = view.model.measures[n].bars[stream]?.items
    const notes = flatten(items)?.filter(r => timed.has(r.item.type))
    if (!notes) unsupported()
    const previous = notes[(n === start ? index : notes.length) - 1]
    if (!previous) continue
    if (previous.item.post?.some(m => m.name === 'glissando')) crossing()
    break
  }
  checkPhrase(selected, true)
}

// Only consume spans proven by consecutive parser leaves. Include tuplets
// and breaths in their entirety. A command in a gap is never moved by guess.
function span({ source, marks }, events, selected) {
  editBeams({ source, events, selected, marks, change: { operation: 'unbeam' } })
  let start, end
  for (let i = 0; i < selected.length;) {
    const event = selected[i], group = event.data.tuplet
    const token = group ? bounds(source, selected.slice(i, i + group.count), marks)
      : { start: event.start, end: marks(source, event).end }
    if (end != null && (token.start < end || !/^[ \t]*$/.test(source.slice(end, token.start)))) unsupported()
    start ??= token.start
    i += group?.count || 1
    end = withBreath(source, selected[i - 1], token.end)
  }
  return { start, end }
}

function appendBranch(frame, body, patches) {
  // The original single-voice braces become the first branch. Insert the
  // outer opening before any replacement starting at this same position.
  const single = frame.groups.length === 1
  const start = frame.groups.at(-1).end
  if (single) patches.push({ start: frame.start, end: frame.start, text: '{ << ' })
  patches.push({ start, end: start, text: ' \\\\ ' + body + (single ? ' >> }' : '') })
}

// Rests align to four ticks; a dotted 128th lasts six, a double-dotted seven.
// Keep those fragments at the edges so inner beats get aligned rests.
const shortest = [0, 6 + 7, 6, 7] // minimum spellable length for each remainder modulo four
const spellable = length => Number.isSafeInteger(length) && length >= shortest[length % 4]
function restPadding(start, length) {
  if (!length || !(start % 4 || length % 4)) return padding(start, length)
  const lead = shortest[(4 - start % 4) % 4]
  const tail = shortest[(start + length) % 4]
  const spell = speller(length, unsupported)
  const fragment = (at, amount) => spell(amount, at).map(value => ' r' + value).join('')
  if (lead + tail > length) return fragment(start, length)
  return fragment(start, lead) + padding(start + lead, length - lead - tail) +
    fragment(start + length - tail, tail)
}

function move(context, { frame, rows, from, to, selected }, patches) {
  const { source, separateCommand } = context
  const begin = selected[0].onset, finish = selected.at(-1).finish
  const origin = span(context, from.events, selected)
  if (![begin, finish].every(Number.isSafeInteger) || begin >= finish) unsupported()
  const music = source.slice(origin.start, origin.end)
  const rests = restPadding(begin, finish - begin).trim()
  patches.push({ ...origin, text: separateCommand(source, origin.start, origin.end, rests) })

  let left = 0, right = from.length, index = 0, target
  if (to) {
    // Both ends can fall inside larger rests. Leave all music before
    // and after those rests in place, including its original spelling.
    const events = to.events
    index = events.findIndex(e => e.finish > begin)
    let last = events.findIndex(e => e.finish >= finish)
    if (index < 0 || last < index) occupied()
    // A dotted 128th can leave only two ticks of a 64th. Borrow adjacent
    // empty rests only until the remainder has an exact spelling.
    while (!spellable(begin - events[index].onset) && events[index - 1]?.data.freeRest) index--
    while (!spellable(events[last].finish - finish) && events[last + 1]?.data.freeRest) last++
    const empty = events.slice(index, last + 1)
    if (empty.some(e => e.item.type === 'skip' || e.tokens.length || e.data.tuplet ||
        e.post.length || e.trailingCommand)) occupied()
    left = empty[0].onset
    right = empty.at(-1).finish
    target = span(context, events, empty)
  }
  const before = restPadding(left, begin - left).trim()
  const text = (before ? before + ' ' : '') + music + restPadding(finish, right - finish)
  if (target) {
    patches.push({ ...target, text: separateCommand(source, target.start, target.end, text) })
  } else appendBranch(frame, '{ ' + text + ' }', patches)
  const offset = to?.offset ?? rows.at(-1).offset + rows.at(-1).events.length
  const delta = !to || from.voice < to.voice ? rests.split(' ').length - selected.length : 0
  return offset + delta + index + (before ? before.split(' ').length : 0)
}

function swap(source, { frame, rows, from, to }, patches, local) {
  const a = frame.groups[from.voice - 1], music = source.slice(a.start, a.end)
  const counts = rows.map(r => r.events.length)
  if (to) {
    const b = frame.groups[to.voice - 1]
    patches.push({ ...a, text: source.slice(b.start, b.end) }, { ...b, text: music })
    counts[from.voice - 1] = to.events.length
  } else {
    const rests = speller(from.length, unsupported)(from.length, 0).map(duration => 'r' + duration)
    appendBranch(frame, music, patches)
    patches.push({ ...a, text: '{ ' + rests.join(' ') + ' }' })
    counts[from.voice - 1] = rests.length
  }
  return counts.slice(0, to ? to.voice - 1 : counts.length).reduce((sum, n) => sum + n, local)
}

async function editVoiceTransfer(context) {
  const { source, model, i, change, patchRange, signal } = context
  const { action, voice, stream, bar, index, head = 0, end = { bar, index } } = change
  const swapping = action === 'swapVoices'
  if ((!swapping && action !== 'moveToVoice') || !Number.isSafeInteger(voice) || voice < 1 || voice > 4) invalid()
  const last = model.measures.findIndex(m => m.label === end?.bar)
  if (last < i || (end.stream !== undefined && end.stream !== stream) ||
      !Number.isSafeInteger(end.index) || end.index < 0 || (last === i && end.index < index))
    invalid('Select a forward range on one staff.')
  if (model.tail.some(node => node.value?.type === 'lyrics') &&
      lyricMap(context).get(stream)?.verses.length !== 0) unsupported('Edit these lyrics in score.ly.')

  const bars = []
  let active, local
  for (let n = i; n <= last; n++) {
    const { frame, rows } = readBar(context, n)
    if (n === i) {
      active = rows.find(row => index >= row.offset && index < row.offset + row.events.length)?.voice
      if (!active) invalid('Unknown event in this measure.')
      if (voice === active) invalid()
      local = index - rows[active - 1].offset
      if (rows[active - 1].events[local].item.type === 'skip') unsupported()
      if (head >= Math.max(1, rows[active - 1].events[local].tokens.length)) invalid('Unknown note in this chord.')
    }
    const from = rows[active - 1], to = rows[voice - 1]
    if (!from || (!to && voice !== rows.length + 1)) unsupported('Choose a target in the same voice.')
    const stop = n === last ? end.index - from.offset : from.events.length - 1
    if (!from.events[stop] || (n === last && from.events[stop].item.type === 'skip')) invalid('Unknown range endpoint.')
    const selected = swapping ? from.events : from.events.slice(n === i ? local : 0, stop + 1)
    bars.push({ frame, rows, from, to, selected })
  }

  const selection = bars.flatMap(b => b.selected)
  if (!swapping && !selection.some(e => e.tokens.length)) invalid('Select a pitched note.')
  if (!swapping && selection.some(e => e.item.type === 'skip')) unsupported()
  closed(context, bars[0].from, selection)
  const existing = bars.find(b => b.to)
  if (swapping) {
    if (existing) closed(context, existing.to, bars.flatMap(b => b.to?.events || []))
  } else {
    // Creating a simultaneous bar changes the first voice's native
    // identity too. The unselected ends must not link to an outside bar.
    if (bars.some(b => b.rows.length === 1))
      closed(context, bars[0].from, bars.flatMap(b => b.from.events))
    if (existing) {
      const { to, selected } = existing
      const first = to.events.find(e => e.finish > selected[0].onset)
      if (!first) occupied()
      closed(context, to, [first])
    }
  }
  const patches = []
  const indices = bars.map(b => swapping ? swap(source, b, patches, local) : move(context, b, patches))
  const result = patchRange(source, patches)
  // Voices share some playback controls. Two simultaneous dynamics, for
  // example, can reverse precedence while both scores remain engravable.
  // The native renderer orders simultaneous pitches deterministically.
  let before, after
  try {
    [before, after] = await Promise.all([playback(source, { signal }), playback(result, { signal })])
  } catch (error) {
    if (error.code === 'invalid_score') unsupported()
    throw error
  }
  if (!before.midi.equals(after.midi)) unsupported('Changing voices would alter playback.')
  return { source: result, focus: { stream, bar, index: indices[0], head } }
}

module.exports = { editVoiceTransfer }
