'use strict'

const { EngineError } = require('./engine-process.cjs')

const divisions = new Set(['8', '16', '32', '64', '128', '256', '512', '1024', '2048'])
const invalid = message => { throw new EngineError('invalid_edit', message) }
const unsupported = message => { throw new EngineError('unsupported_edit', message) }

// :32 follows the written duration, but occupies /m0 *before* any chord
// fingerings. A bare colon (tremolo: 0) has no explicit subdivision.
function ornamentAt({ source, at, item }) {
  if (item.tremolo === undefined) return source[at] === ':' ? null : { end: at, tremolo: '' }
  const tremolo = String(item.tremolo)
  if (!['note', 'chord'].includes(item.type) || !divisions.has(tremolo) ||
      !source.startsWith(':' + tremolo, at)) return null
  const end = at + tremolo.length + 1
  return /[\d.:]/.test(source[end]) ? null : { end, tremolo }
}

function editOrnament({ source, event, change, focus, marks, separateCommand }) {
  const { action, value, markIndex } = change
  const { data, item, post, tokens } = event
  if (!tokens.length) invalid('Select at least one pitched note.')
  if (change.to !== undefined || change.direction !== undefined || (markIndex !== undefined &&
      (!Number.isSafeInteger(markIndex) || data.postMarks[markIndex]?.kind !== action)))
    invalid('Choose a single existing marking.')

  if (action === 'tremolo') {
    const start = event.durationAt + data.duration.length
    const current = ornamentAt({ source, at: start, item })
    if (!current || current.end !== event.end) unsupported('Edit these combined markings in score.ly.')
    if (value !== '' && (!divisions.has(value) || Number(value) <= item.dur.base))
      invalid('Choose a shorter tremolo subdivision.')
    const replacement = value ? ':' + value : ''
    return { source: source.slice(0, start) + replacement + source.slice(current.end), focus }
  }

  if (!['arpeggio', 'laissezVibrer'].includes(action) || (value !== '' && value !== action))
    invalid('Choose a single existing marking.')
  const matches = post.filter(mark => mark.kind === 'command' && mark.name === action)
  if (matches.length > 1) unsupported('There is more than one such marking. Edit them in score.ly.')
  if (Boolean(matches.length) === Boolean(value)) return { source, focus }
  if (value === 'arpeggio' && tokens.length < 2) invalid('Choose a chord with at least two notes.')
  if (value === 'laissezVibrer' && (data.tied || tokens.some(note => note.tied)))
    unsupported('Remove the outgoing tie first.')
  const { start, end } = matches.length ? marks(source, event, matches[0]) : { start: event.end, end: event.end }
  const replacement = separateCommand(source, start, end, value ? '\\' + value : '')
  return { source: source.slice(0, start) + replacement + source.slice(end), focus }
}

module.exports = { ornamentAt, editOrnament }
