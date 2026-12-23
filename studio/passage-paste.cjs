'use strict'

const { EngineError } = require('./engine-process.cjs')
const { projectVoice } = require('./voices.cjs')
const { bounds, withBreath, timed, flatten, padding, speller } = require('./rhythm.cjs')
const { editBeams } = require('./beams.cjs')
const { freeRest } = require('./rest-input.cjs')
const { lyricMap } = require('./lyrics.cjs')
const { tieHeads, wholeTie } = require('./common-ties.cjs')

function invalid() { throw new EngineError('invalid_edit', 'Choose a valid paste destination.') }
function unsupported(message) { throw new EngineError('unsupported_edit', message) }
function blocked() { unsupported('A barline would split a protected note or group.') }
function incomplete() { unsupported('Select complete events at the destination.') }
function occupied() { unsupported('The destination contains music or markings.') }
function unscalable() { unsupported('This rhythm cannot be scaled safely.') }
function sharedDynamics() { unsupported('Dynamics would affect another voice on this staff.') }

const controlsVolume = e => e.post.some(m => m.kind === 'dynamic' || m.kind === 'hairpin')
const parallel = items => items?.some(item => item.type === 'sim')

// All voices of a staff share one volume curve, so an added or removed dynamic can
// affect the next polyphonic bar, up to a later untouched absolute level.
function guardVolume(model, stream, start, groups) {
  const { measures, tail } = model
  const items = n => measures[n].bars[stream]?.items
  const last = start + groups.length - 1
  if (!measures.some((_, n) => parallel(items(n)))) return
  // There may be another playback path around an apparent reset.
  if (tail.some(row => row.value?.items?.some(item => item.type === 'repeat'))) sharedDynamics()
  for (let n = start; n < measures.length; n++) {
    if (parallel(items(n))) sharedDynamics()
    if (n < last) continue
    const notes = flatten(items(n))?.filter(r => timed.has(r.item.type))
    const next = n === last ? groups.at(-1).at(-1).data.index + 1 : 0
    if (notes?.slice(next).some(({ item }) => item.post?.some(m =>
      m.kind === 'dynamic' && /^(?:p{1,5}|f{1,5}|mp|mf)$/.test(m.value)))) return
  }
}

// Spans with both ends outside a selection are invisible to checkPhrase.
// In particular, pasting a dynamic could terminate someone else's hairpin.
function closed({ checkPhrase, priorSpan }, model, events, reject = () => unsupported('Select the entire phrase including its end.')) {
  const first = events[0].data
  checkPhrase(events, true)
  if (['tie', 'slur', 'phrasing_slur', 'hairpin', 'trillSpan', 'pedal'].some(kind => priorSpan(model, first, kind))) reject()
  const start = model.measures.findIndex(m => m.label === first.bar)
  for (let i = start; i >= 0; i--) {
    const items = flatten(model.measures[i].bars[first.stream]?.items)
    if (!items) unsupported('Check the preceding voices in score.ly.')
    const notes = items.map(row => row.item).filter(item => timed.has(item.type))
    const previous = i === start ? notes[first.index - 1] : notes.at(-1)
    if (previous?.post?.some(m => m.name === 'glissando')) reject()
    if (previous) break
  }
}

// Never take clipboard text from a request. Recover each complete token from
// the same parser snapshot, keeping grace prefixes, tuplet braces and breaths.
function units({ source, marks }, events, selected, target) {
  editBeams({ source, events, selected, marks, change: { operation: 'unbeam' } })
  const result = []
  let beam = false
  for (let i = 0; i < selected.length;) {
    const event = selected[i]
    const count = event.data.tuplet?.count ?? 1
    const members = selected.slice(i, i + count)
    const range = event.data.tuplet ? bounds(source, members, marks)
      : { start: event.grace?.start ?? event.start, end: marks(source, event).end }
    const last = members.at(-1)
    const end = withBreath(source, last, range.end)
    const length = last.finish - event.onset
    if (!Number.isSafeInteger(length) || length <= 0) unsupported('Choose a complete rhythmic group.')
    if (i) {
      const gap = source.slice(result.at(-1).end, range.start)
      // The move leaves inter-event comments at their original positions.
      // A replacement consumes one contiguous interval, so do not span any.
      if (target && !/^\s*$/.test(gap)) unsupported('Keep comments and changes outside the destination.')
      if (!target && !/^(?:\s|%[^\r\n]*[\r\n])*$/.test(gap)) unsupported('Copy passages with commands in score.ly.')
    }
    const before = beam
    for (const e of members) {
      if (e.data.beam === '[') beam = true
      if (e.data.beam === ']') beam = false
    }
    result.push({ event, members, start: range.start, end, length, count, before, beam })
    i += count
  }
  return result
}

// Change only parser-confirmed durations; dots, tuplet ratios and grace values
// stay. A doubled whole note becomes a tied split, as at a bar crossing.
function scaled(source, unit, factor) {
  const length = unit.length * factor
  if (!Number.isSafeInteger(length) || length < 4) unscalable()
  let at = unit.start, text = '', beam = unit.before
  for (const event of unit.members) {
    const { data, durationAt } = event
    if (data.fullRest) {
      if (!freeRest(source, event)) unscalable()
      return { ...unit, length, respell: true }
    }
    const base = parseInt(data.duration, 10) / factor
    if (base > 128 || (base < 8 && (beam || data.beam)) ||
        (data.tremolo && Number(data.tremolo) <= base)) unscalable()
    if (base < 1) {
      if (data.tuplet) unscalable()
      return { ...unit, length, respell: true }
    }
    if (data.beam === '[') beam = true
    if (data.beam === ']') beam = false
    text += source.slice(at, durationAt) + data.duration.replace(/^\d+/, String(base))
    at = durationAt + data.duration.length
  }
  return { ...unit, length, text: text + source.slice(at, unit.end) }
}

function rests(at, length) {
  if (!length) return []
  if (length % 4 === 0 && at % 4 === 0) return padding(at, length).trim().split(' ')
  return speller(length, blocked)(length, at).map(d => 'r' + d)
}

// A retained tail starts an attack after the paste. Check the cut note: the
// overwritten music may hold the other end of a partial tie or glissando into it.
function retainedTail(ctx, model, event, stop) {
  if (!event.tokens.length || event.post.length || event.grace || event.trailingCommand ||
      event.data.tuplet || event.data.tremolo || event.tokens.some(t => t.tied || t.fingering || t.suffix) ||
      [...tieHeads(event).values()].includes(null)) incomplete()
  closed(ctx, model, [event], incomplete)
  const length = event.finish - stop
  const head = ctx.source.slice(event.start, event.durationAt)
  return speller(length, incomplete)(length, stop).map((value, j, parts) =>
    head + value + (j + 1 < parts.length ? '~' : ''))
}

// A tied continuation has no attack of its own. Preserve the original
// accidental signs, fingerings and dynamics exactly once on the attack.
// Duration-sensitive marks and partial ties require a different spelling.
function split({ source, marks }, unit, used, amount, at) {
  const { event, length, start, end } = unit
  if (unit.before || unit.beam || event.data.tuplet) blocked()
  if (freeRest(source, event)) return rests(at, amount)
  if (!event.tokens.length || event.trailingCommand || event.data.beam || event.data.tremolo ||
      event.tokens.some(t => t.tied) || [...tieHeads(event).values()].includes(null)) blocked()
  const tie = wholeTie(event)
  if (tie && tie !== event.post.at(-1)) blocked()
  for (const m of event.post) {
    if (['tie', 'fingering', 'text', 'dynamic', 'slur', 'phrasing_slur', 'hairpin'].includes(m.kind)) continue
    if (m.kind !== 'articulation' || !['accent', 'tenuto', 'espressivo'].includes(m.name)) blocked()
  }
  const finalTie = tie ? marks(source, event, tie).token : ''
  const attack = source.slice(start, event.durationAt)
  const signs = source.slice(event.end, end - finalTie.length)
  const continuation = event.data.chord ? '<' + event.data.pitches.join(' ') + '>' : event.data.pitches[0]
  return speller(length, blocked)(amount, at).map((value, j, parts) => {
    const first = !used && !j
    const last = used + amount === length && j === parts.length - 1
    return (first ? attack : continuation) + value + (first ? signs : '') + (last ? finalTie : '~')
  })
}

function destination(ctx, view, length) {
  const { source, selected, change, eventsInBar } = ctx
  const { model, locations, change: to } = view
  const exchange = change.operation === 'exchange'
  const originals = new Set(selected.map(e => e.start))
  const rows = []
  const start = model.measures.findIndex(m => m.label === to.bar)
  if (start < 0) invalid()
  let n = start
  while (length > 0) {
    const measure = model.measures[n]
    if (!measure) unsupported('Add bars to fit the entire passage.')
    const events = eventsInBar(source, locations, measure, to.stream, n, {})
    if (!events.length || events.some(e => !e)) unsupported('Select a continuous passage of simple notes and rests.')
    const index = rows.length ? 0 : to.index
    const offset = rows.length ? 0 : to.offset ?? 0
    const first = events[index]
    if (!first || (offset && (!freeRest(source, first) || offset >= first.finish - first.onset))) invalid()
    const at = first.onset + offset
    const total = events.at(-1).finish
    const stop = Math.min(total, at + length)
    if (![at, stop].every(Number.isSafeInteger) || stop <= at) incomplete()
    const until = events.findIndex(e => e.finish >= stop)
    const group = events.slice(index, until + 1)
    if (group.some(e => originals.has(e.start))) unsupported('Source and destination overlap.')
    const last = group.at(-1)
    if (!last) incomplete()
    const retained = last.finish > stop && !freeRest(source, last)
    if (retained && (exchange || (change.replace && !change.retainEnd))) incomplete()
    const suffix = retained ? retainedTail(ctx, model, last, stop) : rests(stop, last.finish - stop)
    const span = units(ctx, events, group, true)
    rows.push({ group, span, start: span[0].start, end: span.at(-1).end, at, stop, total,
      prefix: rests(first.onset, offset), suffix, retained,
      parallel: parallel(ctx.staffModel.measures[n].bars[to.stream].items) })
    length -= stop - at
    n++
  }
  const replaced = rows.flatMap(row => row.group)
  closed(ctx, model, replaced)
  if (selected.some(controlsVolume) || replaced.some(controlsVolume))
    guardVolume(ctx.staffModel, to.stream, start, rows.map(row => row.group))
  if (!exchange && !change.replace && !rows.at(-1).retained && replaced.some(e => !freeRest(source, e))) occupied()
  return rows
}

// A target may start or end inside a free rest. Its prefix and suffix
// remain in place. Only the time inside the exchanged interval travels.
function exchangedMusic({ span, at, stop }) {
  return span.map(unit => {
    const onset = unit.event.onset
    const length = Math.min(stop, onset + unit.length) - Math.max(at, onset)
    if (length === unit.length) return unit
    if (length <= 0 || !Number.isSafeInteger(length)) incomplete()
    return { ...unit, length, respell: true }
  })
}

// Each direction reads the same original events. Calculate source patches
// and address deltas before applying either half of an exchange.
function writePassage(ctx, rows, music, patch) {
  const { source } = ctx
  let cursor = 0, used = 0, voiceStart = 0, selectionEnd
  for (const [j, row] of rows.entries()) {
    const words = [...row.prefix]
    let count = row.prefix.length + row.suffix.length
    for (let at = row.at; at < row.stop;) {
      const unit = music[cursor]
      if (!unit) incomplete()
      const amount = Math.min(unit.length - used, row.stop - at)
      const complete = !used && amount === unit.length
      if (complete && !unit.respell && (!unit.event.data.fullRest || (!at && amount === row.total && !row.parallel))) {
        words.push(unit.text ?? source.slice(unit.start, unit.end))
        count += unit.count
      } else {
        const parts = split(ctx, unit, used, amount, at)
        words.push(...parts)
        count += parts.length
      }
      at += amount
      used += amount
      if (used === unit.length) { cursor++; used = 0 }
      if (at === row.total && j + 1 < rows.length) {
        if (unit.beam) blocked()
        // A monophonic bar and the first parallel voice are different
        // playback voices. No new span may connect them, even inside a tie.
        if (row.parallel !== rows[j + 1].parallel) {
          if (used && unit.event.tokens.length) blocked()
          if (cursor > voiceStart) ctx.checkPhrase(music.slice(voiceStart, cursor).flatMap(u => u.members), true)
          voiceStart = cursor
        }
      }
    }
    patch(row, words.concat(row.suffix).join(' '))
    const first = row.group[0].data
    selectionEnd = { stream: first.stream, bar: first.bar, index: first.index + count - row.suffix.length - 1, head: 0 }
    row.delta = count - row.group.length
  }
  if (used || cursor !== music.length) incomplete()
  return selectionEnd
}

// Use pre-edit addresses to decide which change comes first. The new
// selection may have more events than the entire original bar.
function adjust(point, rows, originalIndex = point.index) {
  for (const row of rows) {
    const first = row.group[0].data
    if (point.stream === first.stream && point.bar === first.bar && originalIndex > first.index)
      point.index += row.delta
  }
}

function editPassage(ctx) {
  const { source, model, staffModel, locations, staffLocations, i, groups, selected, change,
    readBar, patchRange, separateCommand } = ctx
  const { stream, to, end, operation, replace, retainEnd, scale } = change
  const move = operation === 'move'
  const exchange = operation === 'exchange'
  if (exchange && (scale !== undefined || replace !== undefined || retainEnd !== undefined)) invalid()
  if (scale !== undefined && !['half', 'double'].includes(scale))
    throw new EngineError('invalid_edit', 'Choose half or double duration.')
  if (!model.streams.includes(to?.stream) || !Number.isSafeInteger(to.index) || to.index < 0 ||
      (to.offset !== undefined && (!Number.isSafeInteger(to.offset) || to.offset < 0)) ||
      (retainEnd !== undefined && typeof retainEnd !== 'boolean') || (retainEnd && !replace) ||
      (replace !== undefined && typeof replace !== 'boolean')) invalid()
  // The source voice is already projected. A different staff needs its own
  // projection from the original addresses, including its own focus restore.
  const view = to.stream === stream ? { model, locations, change: to }
    : projectVoice(staffModel, staffLocations, to)
  if (staffModel.tail.some(row => row.value?.type === 'lyrics')) {
    const lyrics = lyricMap({ source, model: staffModel, locations: staffLocations })
    if (lyrics.get(to.stream)?.verses.length !== 0 || ((move || exchange) && lyrics.get(stream)?.verses.length !== 0))
      unsupported('Move or paste passages with lyrics in score.ly.')
  }
  closed(ctx, model, selected)
  if (move && selected.some(controlsVolume)) guardVolume(staffModel, stream, i, groups)
  const sourceRows = []
  const original = groups.flatMap((group, j) => {
    const events = readBar(i + j, stream)
    const span = units(ctx, events, group, exchange)
    if (exchange) sourceRows.push({ group, start: span[0].start, end: span.at(-1).end,
      at: group[0].onset, stop: group.at(-1).finish, total: events.at(-1).finish, prefix: [], suffix: [],
      parallel: parallel(staffModel.measures[i + j].bars[stream].items) })
    return span
  })
  const music = scale ? original.map(unit => scaled(source, unit, scale === 'half' ? 0.5 : 2)) : original
  const rows = destination(ctx, view, music.reduce((sum, unit) => sum + unit.length, 0))
  if (exchange && (selected.some(controlsVolume) || rows.some(row => row.group.some(controlsVolume))))
    guardVolume(staffModel, stream, i, groups)
  // Pedal instructions control a whole staff. The other branch must never
  // be silently overridden by a pasted pedal in a projected voice.
  const pedal = e => e.post.some(m => ['sustainOn', 'sustainOff'].includes(m.name))
  if (move && selected.some(pedal) && groups.some((_, j) => parallel(staffModel.measures[i + j].bars[stream].items)))
    unsupported('Another voice controls the pedal here.')
  if (rows.some(row => row.parallel) &&
      (selected.some(e => pedal(e) || e.grace) || rows.some(row => row.group.some(pedal))))
    unsupported('Choose a target in the same voice.')
  if (exchange && sourceRows.some(row => row.parallel) &&
      (selected.some(pedal) || rows.some(row => row.group.some(e => pedal(e) || e.grace))))
    unsupported('Choose a target in the same voice.')

  const focus = { stream: to.stream, bar: to.bar, index: view.change.index + rows[0].prefix.length, head: 0 }
  const from = { stream, bar: change.bar, index: change.index }
  const through = { stream, bar: end.bar, index: end.index }
  const patches = []
  function patch({ start, end }, text) {
    patches.push({ start, end, text: separateCommand(source, start, end, text) })
  }
  const selectionEnd = writePassage(ctx, rows, music, patch)
  if (exchange) {
    writePassage(ctx, sourceRows, rows.flatMap(exchangedMusic), patch)
    adjust(focus, sourceRows, view.change.index)
    adjust(selectionEnd, sourceRows, rows.at(-1).group[0].data.index)
  } else if (!move) {
    adjust(from, rows)
    adjust(through, rows)
  }
  if (move) for (const unit of original) {
    const { data, onset } = unit.event
    const silence = data.tuplet || data.fullRest ? rests(onset, unit.length) : ['r' + data.duration]
    patch(unit, silence.join(' '))
    if (stream === to.stream && data.bar === to.bar && data.index < view.change.index) {
      focus.index += silence.length - unit.count
      if (selectionEnd.bar === to.bar) selectionEnd.index += silence.length - unit.count
    }
  }
  // Only offer the extra confirmation after the phrase and every barline
  // have passed the same checks as a confirmed replacement.
  if (rows.at(-1).retained && !replace) unsupported('The destination ends inside a note.')
  // Two adjacent replacements can create a new command boundary that
  // neither original token had, e.g. r4<c e>4\p becomes <c e>4\p r4.
  patches.sort((a, b) => a.start - b.start)
  for (let j = 1; j < patches.length; j++) {
    const previous = patches[j - 1], current = patches[j]
    if (previous.end === current.start && /[a-zA-Z]$/.test(previous.text) && /^[a-zA-Z]/.test(current.text))
      previous.text += ' '
  }
  const result = { source: patchRange(source, patches), focus: view.restore ? view.restore(focus) : focus,
    selectionEnd: view.restore ? view.restore(selectionEnd) : selectionEnd,
    summary: { destinationEnd: rows.at(-1).group[0].data.bar } }
  if (!move && !exchange && (from.index !== change.index || through.index !== end.index))
    result.clipboard = { ...from, end: through }
  return result
}

module.exports = { editPassage, passageUnits: units, splitPassage: split, passageRests: rests, closedPassage: closed }
