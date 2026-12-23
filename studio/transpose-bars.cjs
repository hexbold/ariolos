'use strict'

const { EngineError } = require('./engine-process.cjs')
const { fixedPitch, toKey } = require('./interval.cjs')
const { transposeKeyPatches } = require('./key-change.cjs')
const { transposeMusicPatches } = require('./transpose-music.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported() { throw new EngineError('unsupported_edit', 'Edit this key change in score.ly.') }

const allowed = new Set(['action', 'bar', 'endBar', 'targetKey', 'direction', 'includeHarmony', 'steps', 'semitones'])
const unison = { steps: 0, semitones: 0 }

async function transposeBars(snapshot, change, signal) {
  const { model, source, contexts, patchRange, parse } = snapshot
  const { bar, endBar = bar, includeHarmony = true } = change
  const first = model.measures.findIndex(m => m.label === bar)
  const last = model.measures.findIndex(m => m.label === endBar)
  if (first < 0 || last < first || Object.keys(change).some(field => !allowed.has(field)))
    invalid('Choose whole measures on all staves to transpose with key signatures.')
  if (typeof includeHarmony !== 'boolean') invalid('Choose whether to transpose chord symbols.')
  const streams = model.streams.filter(id => model.measures[first].bars[id].mode !== 'drum')
  if (!streams.length) unsupported()
  const stream = streams[0]
  const before = contexts(model)
  const fixed = change.steps !== undefined || change.semitones !== undefined
  const distance = !fixed
    ? toKey(before.get(stream + '.' + bar), change)
    : { steps: change.steps, semitones: change.semitones }
  if (fixed && (change.targetKey !== undefined || change.direction !== undefined))
    invalid('Choose a target key and direction instead of an interval.')
  if (distance.steps === 0 && distance.semitones === 0) invalid('Choose a different target key or direction.')
  const interval = { ...distance, includeHarmony }
  const keys = transposeKeyPatches(snapshot, first, last, interval)
  // A spacer consumes a logical index but has no selectable head. Prefer
  // an address in the opening bar, including in another voice or staff.
  let focus = null
  function visitEvent(data, offset) {
    if (!focus || (data.bar === bar && focus.bar !== bar))
      focus = { stream: data.stream, bar: data.bar, index: data.index + offset, head: 0 }
  }
  const music = transposeMusicPatches({ ...snapshot, visitEvent }, first, last, interval)
  const result = patchRange(source, keys.concat(music))
  if (source === result) invalid('Choose a passage with pitched notes.')

  // Verify inherited signatures on both sides too. A missing restoration
  // would otherwise leave a perfectly engravable but incorrect next bar.
  const after = contexts((await parse(result, signal)).model)
  const changes = []
  let previous
  for (const [i, { label }] of model.measures.entries()) {
    const inside = first <= i && i <= last
    for (const id of streams) {
      const ref = id + '.' + label
      const a = before.get(ref)?.key, b = after.get(ref)?.key
      if (!a || !b || a.mode !== b.mode) unsupported()
      const key = fixedPitch(b.tonic, unison)
      if (key !== fixedPitch(a.tonic, inside ? interval : unison)) unsupported()
      if (id !== stream) continue
      if (i === first || (i > first && i <= last + 1 && (previous.key !== key || previous.mode !== b.mode)))
        changes.push({ bar: label, from: fixedPitch(a.tonic, unison), key, mode: b.mode, outside: !inside })
      previous = { key, mode: b.mode }
    }
  }
  return { source: result, focus, summary: { ...interval, changes } }
}

module.exports = { transposeBars }
