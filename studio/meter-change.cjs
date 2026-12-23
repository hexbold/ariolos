'use strict'

const { EngineError } = require('./engine-process.cjs')
const { focusAt } = require('./assembly.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')
const { repeatLocations } = require('./repeats.cjs')
const { restFor } = require('./append-bar.cjs')
const { padding, ticks, writtenDuration, eventTicks } = require('./rhythm.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported(message = 'Edit this meter change in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}

function valid(meter) {
  return typeof meter === 'string' && /^[1-9]\d{0,2}\/(?:1|2|4|8|16|32|64|128)$/.test(meter) &&
    parseInt(meter, 10) <= 256
}
function length(meter) {
  const [beats, unit] = meter.split('/').map(Number)
  return 512 * beats / unit
}

function fitsMeter(groups, meter) {
  const beats = parseInt(meter, 10)
  if (!Array.isArray(groups) || groups.length > beats) return false
  let total = 0
  for (const n of groups) {
    if (!Number.isSafeInteger(n) || n < 1 || n > beats) return false
    total += n
  }
  return total === beats
}

// The parser reports grouped signatures as verbatim commands. Confirm the
// two arguments separately so editing groups keeps the original spacing.
function readTime(source, row, command) {
  const { at } = command
  if (!Number.isSafeInteger(at) || at < row.start || at >= row.end) return
  const token = /\\time\s+(?:(\d+(?:,\d+)*)\s+)?(\d+\/\d+)(?=\s|\\|%|$)/dy
  token.lastIndex = at
  const m = token.exec(source)
  if (!m || token.lastIndex > row.end || !valid(m[2])) return
  const [, groups, meter] = m
  if (groups ? command.lily !== '\\time ' + groups + ' ' + meter : command.value !== meter) return
  return { at, end: token.lastIndex, meter, groups, groupSpan: m.indices[1] }
}

// All staves, percussion too, change meter at the same bar. One row per measure
// keeps the inherited meter; an explicit repetition ends the preceding scope.
function locate(context) {
  // Structural callers pass an explicit null when their linear assembly
  // check fails. Never promote that failure into a writable repeat.
  const { source, model, assemblies = writtenAssemblies(context) } = context
  if (!assemblies) return
  const rows = new Map()
  let active, groups
  for (const [i, measure] of model.measures.entries()) {
    const points = [], signatures = []
    let pickup
    for (const stream of model.streams) {
      const row = assemblies.get(stream)?.[i]
      if (!row || !source.startsWith('\\' + stream + '.' + measure.label, row.end)) return
      points.push(row.end)
      const times = row.items.filter(m => m.type === 'time' || m.kind === 'time')
      if (times.length > 1) return
      if (times.length) {
        const time = readTime(source, row, times[0])
        if (!time || (signatures.length && (signatures[0].meter !== time.meter ||
            signatures[0].groups !== time.groups))) return
        signatures.push(time)
      }
      const partial = row.items.filter(m => m.type === 'partial')
      if (partial.length !== Number(measure.label === '0')) return
      if (partial.length) {
        const { base, dots = 0, scale } = partial[0].dur
        if (i || scale || !Number.isInteger(base) || dots > 2) return
        const duration = 512 / base * (2 - 2 ** -dots)
        if (pickup && pickup !== duration) return
        pickup = duration
      }
    }
    if ((!i || signatures.length) && signatures.length !== model.streams.length) return
    const previous = active
    if (signatures.length) {
      active = signatures[0].meter
      groups = signatures[0].groups?.split(',').map(Number)
      if (groups && !fitsMeter(groups, active)) return
    }
    rows.set(measure.label, { i, previous, pickup, points, signatures,
      info: { meter: active, explicit: signatures.length > 0, ...(groups && { groups }) } })
  }
  return rows
}

function meterChanges(context) {
  const result = new Map()
  for (const [bar, { info }] of locate(context) || []) result.set(bar, info)
  return result
}

// Confirm each original rest against its native parser position, including
// the optional scale of a full-measure rest. Never consume a trailing sign.
function readRest(source, at, item) {
  if (!Number.isSafeInteger(at) || at < 0 || !['mrest', 'rest'].includes(item.type) ||
      item.position || item.post?.length) return
  const written = writtenDuration(item)
  if (!written || source[at] !== (item.type === 'mrest' ? 'R' : 'r')) return
  let start = at + 1
  while (source[start] === ' ' || source[start] === '\t') start++
  let { duration } = written
  if (duration.endsWith('/1') && !source.startsWith(duration, start)) duration = duration.slice(0, -2)
  const end = start + duration.length
  if (!source.startsWith(duration, start) || !/[\sr}%]/.test(source[end] || ' ')) return
  return { at, end, duration: eventTicks(written), gap: source.slice(at + 1, start) }
}

function refill({ source, model, locations }, row, meter, focus, patches) {
  const measure = model.measures[row.i]
  const full = restFor(meter)
  for (const stream of model.streams) {
    const fail = () => unsupported(stream + '.' + measure.label + ' needs an unmarked full-measure rest to change its length.')
    const { items } = measure.bars[stream]
    const path = '/measures/' + row.i + '/bars/' + stream
    const sim = items.length === 1 && items[0].type === 'sim' ? items[0].items : null
    if (sim && (![3, 5, 7].includes(sim.length) ||
        sim.some((item, k) => item.type !== (k % 2 ? 'voice_sep' : 'seq')))) fail()
    const original = focus.bar === measure.label && focus.stream === stream ? focus.index : -1
    let oldCount = 0, newCount = 0
    for (const [k, seq] of (sim || [{ items }]).entries()) {
      if (k % 2) continue
      const branch = seq.items
      if (!branch?.length || (branch.length > 1 && branch.some(item => item.type === 'mrest'))) fail()
      const prefix = sim ? path + '/items/0/items/' + k : path
      let first, end, total = 0, selectedOnset
      for (const [j, item] of branch.entries()) {
        const at = locations.get(prefix + '/items/' + j)?.at
        const rest = readRest(source, at, item)
        if (!rest || (first && (at < end || !/^[ \t]*$/.test(source.slice(end, at))))) fail()
        first ??= rest
        end = rest.end
        if (oldCount++ === original) selectedOnset = total
        total += rest.duration
      }
      if (total !== length(row.info.meter)) fail()
      // Secondary voices need ordinary, directly editable values. In an
      // irregular meter split every branch at the same written beats.
      let replacement = full
      if (!sim) {
        // A cleared monophonic bar can still consist of several plain
        // rests. Its replacement has exactly one full-measure anchor.
        if (selectedOnset !== undefined) focus.index = 0
      } else {
        if (full.includes('*') || full === 'R\\breve') replacement = padding(0, length(meter)).trim()
        else if (branch[0].type === 'rest') replacement = 'r' + full.slice(1)
        const values = replacement.split(' ')
        if (selectedOnset !== undefined) {
          let start = 0
          for (const [j, value] of values.entries()) {
            if (start > selectedOnset) break
            focus.index = newCount + j
            start += ticks(value.slice(1))
          }
        }
        newCount += values.length
      }
      patches.push([first.at, end, replacement[0] + first.gap + replacement.slice(1)])
    }
  }
}

function beatPattern({ groups, meter }, info) {
  if (groups !== undefined) {
    // A single group parses, but the native engraver then uses its default
    // beams. Offer only effective groupings or [] to restore automatic beams.
    if (!Array.isArray(groups) || groups.length === 1 || (groups.length && !fitsMeter(groups, meter)))
      invalid('Choose at least two positive beat groups adding up to the numerator.')
    return groups.join(',')
  }
  if (!info.groups) return ''
  if (fitsMeter(info.groups, meter)) return info.groups.join(',')
  // Never discard an existing pattern by accident. A new signature in a
  // later bar leaves the preceding grouped time command intact.
  if (info.explicit) unsupported()
  return ''
}

// The engine replays each written bar's meter on every pass and prints a change
// only where it differs from the preceding *written* bar, even for a repeated
// signature. An ending reached from the common music must not get another meter
// or beam pattern without that printed change.
function checkEndings(context, rows, row, meter, pattern) {
  const { repeats } = repeatLocations(context)
  const signatures = []
  let affected = false
  for (const { i, info } of rows.values()) {
    if (i === row.i) affected = true
    else if (info.explicit) affected = false
    if (affected && context.change.remove) {
      signatures.push(signatures.at(-1))
      continue
    }
    const time = affected ? meter : info.meter
    // At these two limits the native MIDI writer omits the time event.
    if (parseInt(time, 10) > 255 || time.endsWith('/128'))
      unsupported('Use a numerator up to 255 and a denominator up to 64 for repeated music.')
    signatures.push(time + ' ' + (affected ? pattern : info.groups?.join(',') || ''))
  }
  for (const { endings } of repeats) {
    if (endings.length < 2) continue
    const common = signatures[endings[0] - 1]
    for (const start of endings.slice(1)) {
      if (signatures[start] !== common && signatures[start] === signatures[start - 1])
        unsupported('Set the time signature at the next ending first.')
    }
  }
}

// A rebar operation can use these same validated assembly changes while
// computing its own music patches against the unmodified source.
function signaturePatches(context) {
  const { source, model, change } = context
  if (change?.action !== 'meterChange' || ![undefined, true, false].includes(change.remove) ||
      (change.remove ? change.meter !== undefined || change.groups !== undefined : !valid(change.meter)))
    invalid('Choose a supported time signature.')
  const focus = focusAt(model, change)
  const repeated = model.tail.some(node => node.value?.items?.some(item => item.type === 'repeat'))
  // Reflow can move music or add references across jumps. Its assembly
  // writer is deliberately restricted to linear passages.
  if (repeated && change.rebar) unsupported()
  const rows = locate(context)
  const row = rows?.get(change.bar)
  if (!row) unsupported()
  const patches = []
  const meter = change.remove ? row.previous : change.meter
  const pattern = change.remove ? '' : beatPattern(change, row.info)
  if (change.remove) {
    if (!row.i) invalid('The initial time signature cannot be removed.')
    if (!row.info.explicit) invalid('This measure has no meter change.')
    for (const { at, end } of row.signatures) patches.push([at, end + Number(source[end] === ' '), ''])
  } else {
    const previous = row.info.groups?.join(',') || ''
    if (!row.info.explicit) {
      const value = (pattern ? pattern + ' ' : '') + meter
      for (const at of row.points) patches.push([at, at, '\\time ' + value + ' '])
    }
    for (const { groupSpan, end } of row.signatures) {
      const start = end - row.info.meter.length
      if (pattern !== previous) {
        if (!groupSpan) patches.push([start, start, pattern + ' '])
        else if (pattern) patches.push([...groupSpan, pattern])
        else patches.push([groupSpan[0], groupSpan[1] + Number(source[groupSpan[1]] === ' '), ''])
      }
      if (meter !== row.info.meter) patches.push([start, end, meter])
    }
  }
  if (row.pickup > length(meter)) invalid('The pickup is longer than the new measure.')
  if (repeated && patches.length) checkEndings(context, rows, row, meter, pattern)
  return { patches, rows, row, meter, focus }
}

function editMeterChange(context) {
  const { source } = context
  const { patches, rows, row, meter, focus } = signaturePatches(context)
  if (length(meter) !== length(row.info.meter)) {
    for (const current of rows.values()) {
      if (current.i < row.i || current.pickup) continue
      if (current.i > row.i && current.info.explicit) break
      refill(context, current, meter, focus, patches)
    }
  }
  const chunks = []
  let pos = 0
  for (const [start, end, text] of patches.sort((a, b) => a[0] - b[0])) {
    if (start < pos) unsupported()
    chunks.push(source.slice(pos, start), text)
    pos = end
  }
  return { source: chunks.join('') + source.slice(pos), focus }
}

module.exports = { meterChanges, editMeterChange, meterRows: locate, meterLength: length, signaturePatches }
