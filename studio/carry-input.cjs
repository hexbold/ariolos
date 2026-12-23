'use strict'

const { EngineError } = require('./engine-process.cjs')
const { ticks, eventTicks, padding, speller } = require('./rhythm.cjs')
const { freeRest } = require('./rest-input.cjs')

function blocked() {
  throw new EngineError('unsupported_edit', 'Continue across the barline only through unmarked rests in the same voice.')
}

// Step input may run past a barline only through silence in the projected voice.
// Any note, hidden slot, annotation or missing bar cancels the edit.
function carryInput({ source, model, staffModel, locations, i, events, change, focus, checkPitch, eventsInBar, patchRange }) {
  const { stream, index, offset = 0, duration } = change
  const first = events[index]
  if (!first.data.freeRest || change.pitch === 'r') return
  const length = ticks(duration)
  if (change.offset !== undefined && (!Number.isSafeInteger(offset) || offset <= 0 ||
      offset >= eventTicks(first.data))) return // Let regular offset validation explain the error.
  if (!Number.isSafeInteger(events.at(-1)?.finish) ||
      first.onset + offset + length <= events.at(-1).finish) return
  const pitch = checkPitch(change.pitch)
  const spell = speller(length, blocked)
  const patches = []
  const simultaneous = n => staffModel.measures[n].bars[stream].items[0]?.type === 'sim'
  let remaining = length
  for (let k = i; remaining > 0; k++) {
    const measure = model.measures[k]
    if (!measure) throw new EngineError('unsupported_edit', 'Add a bar to finish this note.')
    // Voice one of a simultaneous group is a distinct tie channel in the
    // engraver, even when it shares its stem direction with the main voice.
    if (simultaneous(k) !== simultaneous(i)) blocked()
    const list = k === i ? events : eventsInBar(source, locations, measure, stream, k, {})
    const start = k === i ? index : 0
    const skip = k === i ? offset : 0
    const head = list[start]
    if (!head?.data?.freeRest || (k !== i && head.item !== measure.bars[stream].items[0])) blocked()
    const onset = head.onset + skip
    let end = head.start, available = -skip, j = start
    for (; j < list.length && available < remaining; j++) {
      const current = list[j]
      if (!current?.data?.freeRest || !freeRest(source, current) ||
          current.onset !== onset + available || current.start < end ||
          !/^\s*$/.test(source.slice(end, current.start))) blocked()
      available += eventTicks(current.data)
      end = current.end
    }
    const used = Math.min(available, remaining)
    remaining -= used
    if (remaining && list[j - 1].item !== measure.bars[stream].items.at(-1)) blocked()
    const prefix = padding(head.onset, skip).trimStart()
    const notes = spell(used, onset).map(value => pitch + value)
    const suffix = padding(onset + used, available - used)
    const text = (prefix ? prefix + ' ' : '') + notes.join('~ ') + (remaining ? '~' : '') + suffix
    patches.push({ start: head.start, end, text })
    focus = { stream, bar: measure.label, index: notes.length - 1, head: 0 }
  }
  return { source: patchRange(source, patches), focus }
}

module.exports = { carryInput }
