'use strict'

const { EngineError } = require('./engine-process.cjs')

// Only note-level post events with kind "articulation". Some other signs
// (e.g. a trill span or a breath) share their SVG role but use other syntax.
const articulations = new Map([
  ['staccato', '-.'], ['accent', '->'], ['tenuto', '--'], ['marcato', '-^'],
  ['staccatissimo', '-!'], ['portato', '-_'], ['stopped', '-+'],
])
for (const name of [
  'espressivo',
  'veryshortfermata', 'shortfermata', 'fermata', 'longfermata', 'verylongfermata',
  'henzeshortfermata', 'henzelongfermata',
  'trill', 'mordent', 'turn', 'reverseturn', 'haydnturn', 'slashturn',
  'prall', 'prallprall', 'prallmordent', 'upprall', 'downprall',
  'upmordent', 'downmordent', 'prallup', 'pralldown', 'lineprall',
  'upbow', 'downbow', 'flageolet', 'open', 'halfopen', 'snappizzicato', 'thumb',
  'segno', 'coda', 'varcoda',
]) articulations.set(name, '\\' + name)

const values = new Set(articulations.values())
// The parser reads a following pitch letter, underscore or portato (-_)
// as part of a named command. Keep those tokens separate in compact bars.
const joinsName = /^(?:[a-zA-Z_]|-_)/

function articulationToken(value, prefix = '', next = '') {
  if (!values.has(value) || !['', '-', '^', '_'].includes(prefix))
    throw new EngineError('invalid_edit', 'Choose a supported articulation and direction.')
  if (value.startsWith('-')) return (prefix || '-') + value[1]
  return prefix + value + (joinsName.test(next) ? ' ' : '')
}

// Verify the exact spelling at a known post-event position. Explicit '-'
// and an omitted prefix both have no dir in the native parser.
function readArticulation(source, start, mark) {
  const value = mark?.kind === 'articulation' && articulations.get(mark.name)
  if (!value || ![undefined, 'up', 'down'].includes(mark.dir)) return
  const prefix = mark.dir === 'up' ? '^' : mark.dir === 'down' ? '_' : '-'
  let at = start
  if (source[at] === prefix) {
    at++
    while (source[at] === ' ' || source[at] === '\t') at++
    if (value.startsWith('-') && source[at] === value[1]) return source.slice(start, at + 1)
  } else if (mark.dir) return
  // A directed long spelling such as ^\staccato is also valid. Preserve
  // its source when moving the mark, while always emitting -. for new ones.
  const command = '\\' + mark.name
  const end = at + command.length
  if (!source.startsWith(command, at) || joinsName.test(source.slice(end, end + 2))) return
  return source.slice(start, end)
}

// A mixed selection gains only the missing marks. Resolve deletion spans
// only for a fully marked selection so existing directions and text survive.
function toggleArticulations({ source, selected, value, marks, separateCommand }) {
  if (!values.has(value)) throw new EngineError('invalid_edit', 'Choose a supported dynamic or articulation.')
  const missing = [], present = []
  for (const event of selected) {
    if (!event.tokens.length && selected.length !== 1) continue
    const matches = event.post.filter(m => m.kind === 'articulation' && articulations.get(m.name) === value)
    if (matches.length > 1)
      throw new EngineError('unsupported_edit', 'There is more than one such marking. Edit them in score.ly.')
    if (matches.length) present.push({ event, mark: matches[0] })
    else missing.push(event.end)
  }
  if (missing.length) return missing.map(at => ({
    start: at, end: at, text: separateCommand(source, at, at, value),
  }))
  if (!present.length) throw new EngineError('invalid_edit', 'Select at least one pitched note.')
  return present.map(({ event, mark }) => {
    const { start, end } = marks(source, event, mark)
    return { start, end, text: separateCommand(source, start, end, '') }
  })
}

module.exports = { articulations, articulationToken, readArticulation, toggleArticulations }
