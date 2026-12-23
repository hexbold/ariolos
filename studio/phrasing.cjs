'use strict'

const { EngineError } = require('./engine-process.cjs')
const { flatten, timed } = require('./rhythm.cjs')
const { linearAssemblies } = require('./assembly.cjs')

const invalid = message => { throw new EngineError('invalid_edit', message) }
const unsupported = () => { throw new EngineError('unsupported_edit', 'Edit these combined markings in score.ly.') }
const breaths = new Set(['breathe', 'caesura'])

// The endpoint is implicit: never skip a spacer, rest or missing voice, or assume
// source order across a repeat. eventsInBar uses the caller's voice projection.
function following({ source, model, locations, i, events, focus, eventsInBar }) {
  const { stream, index } = focus
  if (index + 1 < events.length) return events[index + 1]
  const next = model.measures[i + 1]
  if (!next) return
  if (!linearAssemblies({ source, model, locations })?.has(stream)) unsupported()
  return eventsInBar(source, locations, next, stream, i + 1, {})[0]
}

function glissando(context) {
  const { source, event, change, marks } = context
  const matches = event.post.filter(mark => mark.kind === 'command' && mark.name === 'glissando')
  if (matches.length > 1) unsupported()
  const mark = matches[0]
  if (change.markIndex !== undefined && (!mark || event.slots[change.markIndex] !== mark)) unsupported()
  if (!!mark === !!change.value) return
  if (mark) {
    const { start, end, token } = marks(source, event, mark)
    if (mark.dir || !/^(?:-[ \t]*)?\\glissando$/.test(token) || start < event.end ||
        source.slice(start, end) !== token) unsupported()
    return { start, end, token: '' }
  }
  const target = following(context)
  if (event.tokens.length !== 1 || target?.tokens?.length !== 1 || target.grace)
    invalid('Choose two consecutive single notes for a glissando.')
  return { start: event.end, end: event.end, token: '\\glissando' }
}

// A breath is a separate command without a location, but the engraver gives it
// the preceding event's last /mN. Verify adjacency in the parse and the source.
function breath({ source, model, i, event, change, focus, marks }) {
  if (event.item.type === 'mrest') invalid('Choose a note, chord or ordinary rest for a breath mark.')
  const rows = flatten(model.measures[i].bars[focus.stream].items)
  const n = rows?.findIndex(row => row.item === event.item)
  if (!(n >= 0)) unsupported()
  let command
  for (let k = n + 1; k < rows.length && !timed.has(rows[k].item.type); k++) {
    if (rows[k].item.type !== 'command' || !breaths.has(rows[k].item.name)) continue
    if (k !== n + 1) unsupported()
    command = rows[k]
  }
  const current = command?.item.name
  if (current !== (breaths.has(event.trailingCommand) ? event.trailingCommand : undefined) ||
      (change.markIndex !== undefined && (!current || event.data.postMarks[change.markIndex].value !== current)))
    unsupported()
  if ((current || '') === change.value) return
  const last = event.post.at(-1)
  const at = last ? marks(source, event, last).end : event.end
  if (!current) return { start: at, end: at, token: ' \\' + change.value }

  // The final note of a tuplet may own a command just outside its
  // closing brace. Do not consume the brace or any unrelated spacing.
  const outside = rows[n].tuplet && !command.tuplet
  const pattern = /[ \t]*(\}[ \t]*)?\\(breathe|caesura)(?![A-Za-z_]|-_)/y
  pattern.lastIndex = at
  const match = pattern.exec(source)
  if (!match || !!match[1] !== !!outside || match[2] !== current) unsupported()
  const end = pattern.lastIndex
  const start = end - current.length - 1
  if (change.value) return { start, end, token: '\\' + change.value }
  const gap = outside ? match[1].slice(1) : source.slice(at, start)
  return { start: gap === ' ' ? start - 1 : start, end, token: '' }
}

function editPhrasing(context) {
  const { source, event, change, focus, separateCommand } = context
  const { action, value, markIndex } = change
  if (!['glissando', 'breath'].includes(action) ||
      (value !== '' && (action === 'glissando' ? value !== action : !breaths.has(value))) ||
      change.to !== undefined || change.direction !== undefined ||
      (markIndex !== undefined && (!Number.isSafeInteger(markIndex) || event.data.postMarks[markIndex]?.kind !== action)))
    invalid('Choose a single existing marking.')
  const edit = action === 'glissando' ? glissando(context) : breath(context)
  if (!edit) return { source, focus }
  const { start, end, token } = edit
  const replacement = separateCommand(source, start, end, token)
  return { source: source.slice(0, start) + replacement + source.slice(end), focus }
}

module.exports = { editPhrasing }
