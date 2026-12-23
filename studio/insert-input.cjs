'use strict'

const { EngineError } = require('./engine-process.cjs')
const { ticks, speller } = require('./rhythm.cjs')
const { freeRest } = require('./rest-input.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')
const { repeatLocations } = require('./repeats.cjs')
const { lyricMap } = require('./lyrics.cjs')
const { passageUnits, splitPassage, passageRests, closedPassage } = require('./passage-paste.cjs')

function unsupported(message) { throw new EngineError('unsupported_edit', message) }
function space() { unsupported('Insert needs enough unmarked rests at the end of the passage.') }
function boundary() { unsupported('Insert cannot cross this change or repeat.') }
function blocked() { unsupported('A barline would split a protected note or group.') }

// Inserting a sung onset before an existing syllable can give the new
// note exactly the old address, even when every lyric slot still exists.
function checkLyrics({ source, staffModel: model, staffLocations: locations, i, change }) {
  if (change.pitch === 'r' || !model.tail.some(row => row.value?.type === 'lyrics')) return
  const voice = lyricMap({ source, model, locations }).get(change.stream)
  if (!voice) unsupported('Edit these lyrics in score.ly.')
  for (const verse of voice.verses) {
    const last = voice.slots[verse.items.findLastIndex(item => item.value)]
    if (last && (last.bar === change.bar ? last.index >= change.index :
      model.measures.findIndex(m => m.label === last.bar) > i)) unsupported('This change would shift the lyrics.')
  }
}

// Inspect the written score, not a projected voice, before changing which
// measure a note belongs to. No jump or new staff setting may intervene.
function boundaries({ source, staffModel: model, staffLocations: locations, change }) {
  const snapshot = { source, model, locations }
  const staves = writtenAssemblies(snapshot)
  if (!staves) boundary()
  const stops = new Set()
  for (const [stream, rows] of staves) {
    for (const [i, row] of rows.entries()) {
      if (row.items.some(item => item.type !== 'comment' &&
          (stream === change.stream || !['clef', 'ottava'].includes(item.type)))) stops.add(i)
    }
  }
  if (model.tail.some(row => row.value?.items?.some(item => item.type === 'repeat'))) {
    for (const { start, end, endings } of repeatLocations(snapshot).repeats) {
      stops.add(start).add(end + 1)
      for (const first of endings) stops.add(first)
    }
  }
  return stops
}

// Only trailing unmarked rests are expendable. A carry that fits in the next
// bar's leading silence stops there and leaves later attacks in place.
function passage(ctx, length) {
  const { source, model, staffModel, locations, i, change, eventsInBar } = ctx
  const { stream, index, offset = 0 } = change
  const parallel = n => staffModel.measures[n].bars[stream]?.items[0]?.type === 'sim'
  const rows = [], music = []
  let pending = length, stops
  for (let n = i; pending; n++) {
    const measure = model.measures[n]
    if (!measure || (n > i && change.acrossBars === false)) space()
    if (n > i) {
      if (parallel(n) !== parallel(i)) unsupported('Choose a target in the same voice.')
      stops ??= boundaries(ctx)
      if (stops.has(n)) boundary()
    }
    const events = n === i ? ctx.events : eventsInBar(source, locations, measure, stream, n, {})
    if (!events.length || events.some(e => !e)) unsupported('Select a continuous passage of simple notes and rests.')
    const start = n === i ? index : 0
    const skip = n === i ? offset : 0
    const first = events[start]
    const at = first.onset + skip
    if (!Number.isSafeInteger(at)) unsupported('Choose a complete rhythmic group.')
    let group = events.slice(start)
    if (n > i) {
      const initial = measure.bars[stream].items[0]
      if (initial !== first.item && !['tuplet', 'grace'].includes(initial.type)) boundary()
      for (const event of events) {
        if (!freeRest(source, event)) break
        if (event.finish >= pending) { group = events.slice(0, event.data.index + 1); break }
      }
    }
    if (parallel(n)) for (const event of group) {
      if (event.post.some(m => m.kind === 'dynamic' || m.kind === 'hairpin'))
        unsupported('Dynamics would affect another voice on this staff.')
      if (event.post.some(m => m.name === 'sustainOn' || m.name === 'sustainOff'))
        unsupported('Another voice controls the pedal here.')
    }
    const units = passageUnits(ctx, events, group, true)
    const stop = group.at(-1).finish
    if (!Number.isSafeInteger(stop) || stop <= at) blocked()
    rows.push({ group, start: units[0].start, end: units.at(-1).end, at, stop,
      prefix: passageRests(first.onset, skip) })
    if (skip) {
      units[0].length -= skip
      units[0].respell = true
    }
    let tail = 0, keep = units.length
    while (keep && freeRest(source, units[keep - 1].event)) tail += units[--keep].length
    for (let j = 0; j < keep; j++) {
      if (units[j].event.data.fullRest) blocked()
      music.push(units[j])
    }
    pending = Math.max(0, pending - tail)
    if (pending && ['clef', 'ottava'].includes(measure.bars[stream].items.at(-1).type)) boundary()
  }
  closedPassage(ctx, model, rows.flatMap(row => row.group))
  return { rows, music }
}

function insertInput(ctx) {
  const { source, change, checkPitch, patchRange, separateCommand } = ctx
  const { stream, index, duration, offset } = change
  const pitch = change.pitch === 'r' ? 'r' : checkPitch(change.pitch)
  const length = ticks(duration)
  if (offset !== undefined) {
    const event = ctx.events[index]
    if (!Number.isSafeInteger(offset) || offset <= 0 || offset >= event.finish - event.onset ||
        !['rest', 'mrest'].includes(event.item.type))
      throw new EngineError('invalid_edit', 'Choose a position inside a rest.')
    if (!freeRest(source, event)) unsupported('Choose an unmarked rest outside a tuplet.')
  }
  checkLyrics(ctx)
  const { rows, music } = passage(ctx, length)
  const spell = speller(length, blocked)
  const patches = []
  let cursor = 0, used = 0, remaining = length, focus
  for (const row of rows) {
    const { start, end, stop, group } = row
    const words = [...row.prefix]
    let at = row.at
    if (remaining) {
      const amount = Math.min(remaining, stop - at)
      remaining -= amount
      const values = amount === length ? [duration] : spell(amount, at)
      for (const [j, value] of values.entries()) {
        const tie = pitch !== 'r' && (remaining || j + 1 < values.length)
        words.push(pitch + value + (tie ? '~' : ''))
      }
      const first = group[0].data
      focus = { stream, bar: first.bar, index: first.index + words.length - 1, head: 0 }
      at += amount
    }
    while (at < stop && cursor < music.length) {
      const unit = music[cursor]
      const amount = Math.min(unit.length - used, stop - at)
      if (!used && amount === unit.length && !unit.respell)
        words.push(source.slice(unit.start, unit.end))
      else words.push(...splitPassage(ctx, unit, used, amount, at))
      at += amount
      used += amount
      if (used === unit.length) { cursor++; used = 0 }
      if (at === stop && unit.beam) blocked()
    }
    words.push(...passageRests(at, stop - at))
    patches.push({ start, end, text: separateCommand(source, start, end, words.join(' ')) })
  }
  if (remaining || used || cursor !== music.length) space()
  return { source: patchRange(source, patches), focus, summary: { destinationEnd: rows.at(-1).group[0].data.bar } }
}

module.exports = { insertInput }
