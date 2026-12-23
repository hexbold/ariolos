'use strict'

const { EngineError } = require('./engine-process.cjs')
const { editBeams } = require('./beams.cjs')
const { ticks } = require('./rhythm.cjs')

const divisions = new Set(['8', '16', '32', '64', '128'])
function invalid(message = 'Select two adjacent notes or chords of equal length in one bar.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message = 'Edit this alternating tremolo in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}

// Attacks are undotted. The pairs must fill exactly the written length, within
// the MIDI renderer's 256 attacks per tremolo.
function repeats(duration, value) {
  const count = divisions.has(value) && ticks(duration) / ticks(value)
  if (!Number.isSafeInteger(count) || count < 1 || count > 128)
    invalid('Choose a subdivision that divides each note exactly.')
  return count
}

// Only the two children have parser positions. Verify the complete syntax
// adjoining them before removing any braces or rewriting the repeat count.
function bounds(source, first, after, count) {
  const start = source.lastIndexOf('\\repeat', first.start)
  const prefix = /^\\repeat[ \t]+tremolo[ \t]+(\d+)[ \t]*\{[ \t]*$/d.exec(source.slice(start, first.start))
  const close = /^[ \t]*\}/.exec(source.slice(after))
  if (start < 0 || !prefix || Number(prefix[1]) !== count || !close) unsupported()
  const [a, b] = prefix.indices[1]
  return { start, end: after + close[0].length, number: { start: start + a, end: start + b } }
}

function editAlternating({ source, model, event, events, change, focus, marks, patchRange,
  separateCommand, priorSpan }) {
  const { value, end, markIndex } = change
  const current = event.data.alternating
  const start = current?.start ?? focus.index
  const first = events[start], second = events[start + 1]
  if (change.action !== 'alternating' || change.to !== undefined || change.direction !== undefined ||
      (markIndex !== undefined && (!current || markIndex !== 0)) || (!current && value === ''))
    invalid('Choose a single existing marking.')
  if (!first?.tokens.length || !second?.tokens.length || first.data.duration !== second.data.duration ||
      (end !== undefined && (end?.index !== start + 1 || end.bar !== focus.bar ||
        (end.stream !== undefined && end.stream !== focus.stream) ||
        (end.head !== undefined && (!Number.isSafeInteger(end.head) || !second.tokens[end.head]))))) invalid()
  const pair = [first, second]
  if (pair.some((e, j) => e.data.index !== start + j || e.data.bar !== focus.bar ||
      e.data.stream !== focus.stream || e.grace || e.data.tuplet || (current
        ? e.data.alternating?.start !== start || e.data.alternating.index !== j
        : e.data.alternating))) invalid()
  const duration = current?.duration ?? first.data.duration
  const count = value === '' ? 0 : repeats(duration, value)
  if (pair.some(e => e.data.tremolo || e.data.tied || e.tokens.some(t => t.tied)) ||
      priorSpan(model, first.data, 'tie') || (events.some(e => e?.data.beam) &&
        editBeams({ source, events, selected: pair, change: { operation: 'unbeam' }, marks }).length))
    unsupported('Remove ties, beams and other tremolos first.')
  // Rolling the chord or letting it ring changes the timing of the attacks.
  if (count && pair.some(e => e.post.some(m => ['arpeggio', 'laissezVibrer'].includes(m.name))))
    unsupported('Edit these combined markings in score.ly.')
  const gap = source.slice(marks(source, first).end, second.start)
  if (!/^[ \t]*$/.test(gap) || first.trailingCommand) unsupported()
  const after = marks(source, second).end
  const patches = []
  if (current) {
    const wrapper = bounds(source, first, after, current.count)
    if (value === current.value) return { source, focus }
    if (count) patches.push({ ...wrapper.number, text: String(count) })
    else {
      for (const [a, b] of [[wrapper.start, first.start], [after, wrapper.end]])
        patches.push({ start: a, end: b, text: separateCommand(source, a, b, '') })
    }
  } else {
    patches.push({ start: first.start, end: first.start, text: '\\repeat tremolo ' + count + ' { ' })
    patches.push({ start: after, end: after, text: ' }' })
  }
  for (const e of pair) {
    const start = e.durationAt
    const literal = e.data.duration
    if (!source.startsWith(literal, start)) unsupported()
    patches.push({ start, end: start + literal.length, text: value || duration })
  }
  return { source: patchRange(source, patches), focus }
}

module.exports = { editAlternating }
