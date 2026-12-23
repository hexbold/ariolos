'use strict'

const { EngineError } = require('./engine-process.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported(message) { throw new EngineError('unsupported_edit', message) }
function malformed() { unsupported('Check the manual beam instructions in score.ly.') }
function regroup() { unsupported('Restore automatic beaming before regrouping these notes.') }

// Beaming uses the written value even for dotted notes and tuplets.
function beamable(event) { return event.tokens.length > 0 && event.item.dur.base >= 8 }
function insert({ end }, text) { return { start: end, end, text } }

// Use parser post-events, not the engraved polygons. Automatic groups have
// the same SVG role, and a single beam can have several visible segments.
function instructions(events) {
  const groups = []
  let open
  for (const [index, event] of events.entries()) {
    const signs = event.post.filter(m => m.kind === 'beam' || (m.kind === 'command' && m.name === 'noBeam'))
    if (!signs.length) continue
    const [mark] = signs
    if (signs.length !== 1 || mark.dir) malformed()
    const sign = { index, event, mark }
    if (mark.kind === 'command') {
      if (open) malformed()
      groups.push([sign])
    } else if (mark.value === '[') {
      if (open) malformed()
      open = sign
    } else if (mark.value === ']') {
      if (!open) malformed()
      groups.push([open, sign])
      open = undefined
    } else malformed()
  }
  if (open) malformed()
  return groups
}

function editBeams({ source, events, selected, change, marks }) {
  const { operation } = change
  if (!['beam', 'unbeam', 'noBeam'].includes(operation)) invalid('Unknown range operation.')
  const start = selected[0]?.data.index
  const end = start + selected.length - 1
  const first = events[start]
  // rangeEdit can read the same bar twice. Compare source anchors, not
  // object identity. Indices are local to the already projected voice.
  if (!first || events.some(e => !e) || selected.some((e, n) =>
    !e || e.start !== events[start + n]?.start || e.data.index !== start + n ||
    e.data.stream !== first.data.stream || e.data.bar !== first.data.bar || e.data.voice !== first.data.voice))
    unsupported('Keep the beam within one bar and voice.')

  const groups = instructions(events).filter(g => g[0].index <= end && g.at(-1).index >= start)
  if (operation === 'noBeam') {
    if (groups.some(g => g.length === 2)) regroup()
    const notes = selected.filter(beamable)
    if (!notes.length) invalid('Select a note or chord of an eighth or shorter.')
    const separate = new Set(groups.map(g => g[0].index))
    // Keep an immediately following pitch separate from the command name.
    return notes.filter(e => !separate.has(e.data.index)).map(e =>
      insert(e, /^(?:[a-zA-Z_]|-_)/.test(source.slice(e.end, e.end + 2)) ? '\\noBeam ' : '\\noBeam'))
  }
  if (groups.some(g => g[0].index < start || g.at(-1).index > end))
    unsupported('Select the entire manual beam.')
  if (operation === 'unbeam') {
    return groups.flat().map(({ event, mark }) => {
      const { start, end, token } = marks(source, event, mark)
      if (token !== (mark.kind === 'beam' ? mark.value : '\\noBeam')) malformed()
      // In compact music, removing the bracket in \p[d8 must not produce \pd8.
      const separate = /[a-zA-Z]/.test(source[start - 1] || '') && /^(?:[a-zA-Z_]|-_)/.test(source.slice(end, end + 2))
      return { start, end, text: separate ? ' ' : '' }
    })
  }

  if (selected.length < 2 || !selected.every(beamable))
    invalid('Select at least two adjacent notes or chords of an eighth or shorter.')
  if (groups.length === 1 && groups[0][0].index === start && groups[0].at(-1).index === end) return []
  if (groups.length) regroup()
  // Brackets immediately after the duration leave ties, slurs, digits and
  // other marks in the original order and are unambiguous to remove again.
  return [insert(first, '['), insert(events[end], ']')]
}

module.exports = { editBeams }
