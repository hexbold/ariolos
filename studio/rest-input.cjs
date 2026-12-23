'use strict'

const { EngineError } = require('./engine-process.cjs')
const { padding, ticks, eventTicks } = require('./rhythm.cjs')

const invalid = () => { throw new EngineError('invalid_edit', 'Choose a position inside a rest.') }
const unsupported = message => { throw new EngineError('unsupported_edit', message) }

// Neither a marking on the rest nor a command following it may silently
// change its anchor when the rest is split into several events.
function freeRest(source, event) {
  const { item, data, start, end } = event
  const symbol = item.type === 'mrest' ? 'R' : 'r'
  return !event.tokens.length && !event.post.length && !event.trailingCommand && !data.tuplet &&
    !item.position && source.slice(start, end).replace(/[ \t]/g, '') === symbol + data.duration
}

// Offset is relative to the selected rest. Align the new rests to beats
// in this voice, and consume only the adjacent rests the new value needs.
function editRestInput({ source, event, events, change, focus, checkPitch }) {
  const { offset, duration } = change
  if (change.action !== 'input' || !Number.isSafeInteger(offset) || offset <= 0 ||
      !['rest', 'mrest'].includes(event?.item?.type)) invalid()
  const { index } = event.data
  let available = eventTicks(event.data)
  if (events[index] !== event || offset >= available) invalid()
  if (!freeRest(source, event)) unsupported('Choose an unmarked rest outside a tuplet.')
  const start = event.writtenOnset
  if (!Number.isSafeInteger(start) || start < 0) unsupported('Cannot determine the beat of this note.')
  // An explicit rest is a rhythmic input step of its own. Keep it separate
  // from the padding, so the caret advances from the requested beat.
  const pitch = change.pitch === 'r' ? 'r' : checkPitch(change.pitch)
  const needed = offset + ticks(duration)
  const before = padding(start, offset).trimStart()
  let end = event.end
  for (let i = index + 1; available < needed; i++) {
    const next = events[i]
    if (next?.item?.type !== 'rest' || !freeRest(source, next) || next.writtenOnset !== start + available ||
        next.start < end || !/^[ \t]*$/.test(source.slice(end, next.start)))
      unsupported('This note needs more free rests in the same bar.')
    available += ticks(next.data.duration)
    end = next.end
  }
  const after = padding(start + needed, available - needed)
  const music = before + ' ' + pitch + duration + after
  return {
    source: source.slice(0, event.start) + music + source.slice(end),
    focus: { ...focus, index: index + before.split(' ').length, head: 0 },
  }
}

module.exports = { editRestInput, freeRest }
