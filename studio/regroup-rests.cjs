'use strict'

const { EngineError } = require('./engine-process.cjs')
const { meterRows, meterLength } = require('./meter-change.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')
const { restFor } = require('./append-bar.cjs')
const { freeRest } = require('./rest-input.cjs')
const { durations, ticks, padding } = require('./rhythm.cjs')

function unclear() {
  throw new EngineError('unsupported_edit', 'Cannot determine the meter for these rests.')
}

// Keep the middle of common time visible. In compound and additive meters
// a complete group of three is a dotted rest, even after an odd-sized group.
function beatGroups({ meter, groups }) {
  const [count, denominator] = meter.split('/').map(Number)
  const unit = 512 / denominator
  let pattern = groups
  if (!pattern) {
    if (denominator === 4 && count === 4) pattern = [2, 2]
    else if (denominator >= 4 && count % 3 === 0 && (denominator >= 8 || count >= 6))
      pattern = Array(count / 3).fill(3)
    else if (denominator >= 8 && count === 5) pattern = [3, 2]
    else if (denominator >= 8 && count === 8) pattern = [3, 3, 2]
    else if (denominator >= 8 && count >= 2) {
      pattern = Array(Math.floor(count / 2)).fill(2)
      if (count % 2) pattern[pattern.length - 1] = 3
    } else pattern = Array(count).fill(1)
  }
  return pattern.map(n => n * unit)
}

const dotted = new Map(durations.map(base => [ticks(base + '.'), 'r' + base + '.']))

function groupedRests(lengths, start, end) {
  // An unusual value such as a dotted 128th can fall between ordinary
  // subdivisions. Preserve the original spelling if either end is off-grid.
  if (start % 4 || end % 4) return
  const result = []
  let left = 0
  for (const length of lengths) {
    const right = left + length
    if (start < right) {
      const span = Math.min(end, right) - start
      if (span === length && dotted.has(span)) result.push(dotted.get(span))
      else result.push(...padding(start - left, span).trim().split(' '))
      start += span
      if (start === end) return result
    }
    left = right
  }
  unclear()
}

function editRestGroups({ source, model, staffModel = model, locations, staffLocations = locations,
  i, groups, focus, readBar, patchRange }) {
  const snapshot = { source, model: staffModel, locations: staffLocations }
  const rows = meterRows({ ...snapshot, assemblies: writtenAssemblies(snapshot) })
  const patches = []
  let selectionEnd
  for (const [j, events] of groups.entries()) {
    const { stream, bar } = events[0].data
    const row = rows?.get(bar)
    if (!row || row.i !== i + j) unclear()
    const length = meterLength(row.info.meter), total = row.pickup ?? length
    const all = readBar(i + j, stream)
    if (total > length || all.at(-1).finish !== total) unclear()
    const parallel = staffModel.measures[i + j].bars[stream].items[0].type === 'sim'
    const lengths = beatGroups(row.info)
    // A pickup occupies the *end* of its notional full measure.
    const offset = length - total
    let delta = 0
    const plain = e => e?.item.type === 'rest' && freeRest(source, e)
    for (let k = 0; k < events.length;) {
      const from = k, first = events[k++]
      if (!plain(first)) continue
      let last = first
      while (plain(events[k]) && last.finish === events[k].onset && last.end <= events[k].start &&
          /^[ \t]*$/.test(source.slice(last.end, events[k].start))) last = events[k++]
      const count = k - from
      const full = !row.pickup && count === all.length &&
        count === model.measures[i + j].bars[stream].items.length
      let parts
      if (full) {
        const rest = restFor(row.info.meter)
        // Keep parallel voices editable with ordinary rests. Only introduce
        // scaled measure rests and breves in a silent monophonic bar.
        if (!parallel) parts = [rest]
        else if (!rest.includes('*') && !rest.includes('\\')) parts = ['r' + rest.slice(1)]
      }
      if (!parts && count < 2) continue
      parts ??= groupedRests(lengths, first.onset + offset, last.finish + offset)
      if (!parts || parts.length > count || (parts.length === count &&
          parts.every((word, n) => word === 'r' + events[from + n].data.duration))) continue
      patches.push({ start: first.start, end: last.end, text: parts.join(' ') })
      delta += parts.length - count
    }
    selectionEnd = { stream, bar, index: events.at(-1).data.index + delta, head: 0 }
  }
  return { source: patchRange(source, patches), focus, selectionEnd }
}

module.exports = { editRestGroups }
