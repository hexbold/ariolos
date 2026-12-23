'use strict'

const { EngineError } = require('./engine-process.cjs')

function plain(value) {
  // Count code points, bounding the work before allocating the array.
  return typeof value === 'string' && value.length <= 320 && value.isWellFormed() &&
    !/[\p{Cc}\p{Bidi_Control}\u2028\u2029\u200b\ufeff]/u.test(value) &&
    /[^\s\p{Default_Ignorable_Code_Point}]/u.test(value) && Array.from(value).length <= 160
}

// Both quoted text and \markup use SVG role="text". Only the parser's
// decoded plain text is editable. The neutral -"..." is printed above.
function textSlot(mark) {
  if (mark?.kind !== 'text' || !plain(mark.text) || ![undefined, 'up', 'down'].includes(mark.dir)) return null
  return { kind: 'text', value: mark.text, direction: mark.dir || 'up' }
}

function editText({ source, event, change, marks, focus, separateCommand }) {
  const { action, value, direction, markIndex } = change
  if (action !== 'text' || change.to !== undefined || ![undefined, 'up', 'down'].includes(direction))
    throw new EngineError('invalid_edit', 'Choose text above or below the note.')
  if (!plain(value) && !(value === '' && markIndex !== undefined))
    throw new EngineError('invalid_edit', 'Enter one line of plain text, up to 160 characters.')

  // No slot means insert. Several instructions may share one note, even
  // on the same side. Never replace a different one by its text alone.
  let start = event.end, end = start
  let prefix = direction === 'down' ? '_' : '^'
  // With controls excluded, JSON quoting escapes only " and \. Ariolos
  // reads both escapes literally, including inside code-like user text.
  let quoted = JSON.stringify(value)
  if (markIndex !== undefined) {
    const mark = Number.isSafeInteger(markIndex) && event.slots[markIndex]
    const slot = textSlot(mark)
    if (!slot || !event.post.includes(mark))
      throw new EngineError('invalid_edit', 'Choose a single printed text instruction.')
    const span = marks(source, event, mark)
    start = span.start
    end = span.end
    const parts = /^([-_^])([ \t]*)("(?:[^"\\\r\n]|\\.)*")$/.exec(span.token)
    const sign = mark.dir === 'up' ? '^' : mark.dir === 'down' ? '_' : '-'
    if (!parts || start < event.end || source.slice(start, end) !== span.token || parts[1] !== sign ||
        parts[3].slice(1, -1).replace(/\\(["\\])/g, '$1') !== slot.value)
      throw new EngineError('unsupported_edit', 'Edit this combined text in score.ly.')
    // Keep neutral placement, noncanonical escapes and the user's spacing
    // when changing only the content or only the placement.
    prefix = (!direction || direction === slot.direction ? sign : prefix) + parts[2]
    if (value === slot.value) quoted = parts[3]
  }
  // In compact input removing text must not turn \p^"dolce"d4 into \pd4.
  const replacement = separateCommand(source, start, end, value ? prefix + quoted : '')
  return { source: source.slice(0, start) + replacement + source.slice(end), focus }
}

module.exports = { textSlot, editText }
