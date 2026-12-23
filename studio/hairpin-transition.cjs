'use strict'

const { EngineError } = require('./engine-process.cjs')

function invalid(message = 'Select a single existing marking.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message = 'Select a dynamic shared by two hairpins.') {
  throw new EngineError('unsupported_edit', message)
}
const matches = (event, at) => event?.bar === at.bar && event.index === at.index
const address = ({ stream, bar, index }) => ({ stream, bar, index })
const valid = at => typeof at?.stream === 'string' && typeof at.bar === 'string' &&
  Number.isSafeInteger(at.index) && at.index >= 0 && (at.head === undefined || at.head === 0)

// A transition is an implicit stop and the level before the next opener. Use the
// printed score's spans and the global event and mark indices of all voices.
async function moveHairpinTransition(source, change, signal) {
  const { editScore, listEvents } = require('./edit.cjs')
  const { action, from, markIndex, stream, to } = change || {}
  if (action !== 'moveHairpinTransition' || !valid(change) || !valid(to) || to.stream !== stream ||
      typeof from !== 'string' || !from || !Number.isSafeInteger(markIndex) || markIndex < 0 ||
      change.value !== undefined || change.direction !== undefined || to.offset !== undefined) invalid()
  const events = (await listEvents(source, { signal })).filter(e => e.stream === stream)
  const pivot = events.find(e => matches(e, change))
  const target = events.find(e => matches(e, to))
  const slot = pivot?.postMarks[markIndex]
  if (!target || slot?.kind !== 'dynamic' || slot.value !== from || pivot.dynamic !== from ||
      (change.voice !== undefined && change.voice !== (pivot.voice ?? 1)) ||
      (to.voice !== undefined && to.voice !== (target.voice ?? 1))) invalid()
  if (pivot.voice !== target.voice) unsupported('Choose a target in the same voice.')
  if (!pivot.hairpinEnd) unsupported()

  const voice = events.filter(e => (e.voice ?? 1) === (pivot.voice ?? 1))
  const start = voice.findIndex(e => matches(e.hairpinEnd, pivot))
  const end = voice.findIndex(e => matches(e, pivot.hairpinEnd))
  const middle = voice.indexOf(pivot), next = voice.indexOf(target)
  if (start < 0 || start >= middle || middle >= end) unsupported()
  if (next <= start || next >= end || next === middle)
    invalid('Move the transition between the two outer endpoints.')
  if (target.dynamic) unsupported('The destination already has this kind of marking.')
  if (voice.slice(start, end + 1).some(e => e.voice !== pivot.voice || e.alternating))
    unsupported('Choose a target in the same voice.')
  if (voice.slice(start + 1, end).some(e => e !== pivot && (e.dynamic || e.hairpinEnd)))
    unsupported('This span would overlap another marking.')

  // Shorten the side receiving the level, move it, then rejoin the other side. The
  // temporary stop never reaches disk; only post-events change, so indices hold.
  const left = { action: 'range', ...address(voice[start]), operation: voice[start].hairpinDirection,
    end: address(pivot), moveEnd: address(target) }
  const right = { action: 'range', ...address(pivot), operation: pivot.hairpinDirection,
    end: address(voice[end]), moveStart: address(target) }
  const level = { action: 'dynamic', ...address(pivot), markIndex, to: address(target) }
  const steps = next < middle ? [left, level, right] : [right, level, left]
  for (const step of steps) source = (await editScore(source, step, { signal })).source
  return { source, focus: { ...address(target), head: 0 } }
}

module.exports = { moveHairpinTransition }
