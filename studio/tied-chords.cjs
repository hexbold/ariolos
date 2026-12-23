'use strict'

const { EngineError } = require('./engine-process.cjs')
const { partialPatches, tieHeads, wholeTie } = require('./common-ties.cjs')
const { separate } = require('./chord-heads.cjs')
const { hiddenTie, sound } = require('./tie-chain.cjs')

function ambiguous() {
  throw new EngineError('unsupported_edit', 'Each tie needs one matching pitch in the next note or chord.')
}
function incomplete() {
  throw new EngineError('unsupported_edit', 'Select a whole tie with the same pitches at both ends.')
}

const linked = event => event && (event.data.tied || event.tokens.some(t => t.tied))

function editTiedChord(context) {
  const { source, model, staffModel, locations, i, events, change, focus, eventsInBar,
    marks, separateCommand, patchRange, changeHead } = context
  const { stream, index, action, scope = 'local' } = change
  const selected = events[index]
  const pitch = selected.data.pitches[focus.head]
  const chain = scope === 'chain'
  if (!pitch) {
    if (chain) incomplete()
    return null
  }
  const simultaneous = n => staffModel.measures[n].bars[stream]?.items[0]?.type === 'sim'
  const cache = new Map([[i, events]])
  function adjacent(point, step) {
    let { bar, row, j } = point
    j += step
    if (j < 0 || j === row.length) {
      bar += step
      if (!model.measures[bar]) return
      if (!cache.has(bar)) cache.set(bar, eventsInBar(source, locations, model.measures[bar], stream, bar, {}))
      row = cache.get(bar)
      j = step > 0 ? 0 : row.length - 1
    }
    const event = row[j]
    if (!event) {
      if (step < 0 && hiddenTie(model.measures[bar].bars[stream]?.items, j)) ambiguous()
      return
    }
    return { bar, row, j, event }
  }
  function check(left, right) {
    if (!right || right.event.grace || left.event.end > right.event.start ||
        simultaneous(left.bar) !== simultaneous(right.bar)) ambiguous()
    const from = left.event, to = right.event
    const whole = wholeTie(from)
    const a = tieHeads(from), b = tieHeads(to)
    if ([...a.values(), ...b.values()].includes(null)) ambiguous()
    for (const [name, h] of a) if ((whole || from.tokens[h].tied) && !b.has(name)) ambiguous()
    if (chain && (!whole || a.size !== b.size)) incomplete()
  }

  const here = { bar: i, row: events, j: index, event: selected }
  const previous = adjacent(here, -1)
  if (!linked(previous?.event) && !linked(selected)) {
    if (chain) incomplete()
    return null
  }
  const patches = []
  function unlink(event) {
    const { start, end } = marks(source, event, wholeTie(event))
    patches.push({ start, end, text: separateCommand(source, start, end, '') })
  }

  // Local deletion cuts only the arcs that lose their destination. The other ties
  // of the preceding chord keep their directions.
  if (!chain && linked(previous?.event)) {
    check(previous, here)
    const from = previous.event
    if (action !== 'add') {
      const h = from.data.pitches.indexOf(pitch)
      if (from.data.tied) {
        if (action === 'rest') unlink(from)
        else if (h >= 0) patches.push(...partialPatches({ ...context, event: from, head: h }))
      } else {
        for (const [n, token] of from.tokens.entries()) {
          if (!token.tie || (action !== 'rest' && n !== h)) continue
          const { start, end } = token.tie
          patches.push({ start, end, text: separate(source, start, end, '') })
        }
      }
    }
  }

  const points = [here]
  if (chain) {
    let current = here, before = previous
    while (linked(before?.event)) {
      check(before, current)
      points.push(before)
      current = before
      before = adjacent(before, -1)
    }
  }
  for (let point = here; linked(point.event);) {
    const next = adjacent(point, 1)
    check(point, next)
    if (!chain) break
    points.push(next)
    point = next
  }

  for (const { event, row } of points) {
    const at = event === selected ? focus : { head: event.data.pitches.indexOf(pitch) }
    const text = changeHead(source, event, change, at, row.length === 1, event.data.duration)
    if (action === 'add' && event.data.pitches.some(p => sound(p) === sound(change.pitch))) ambiguous()
    if (!chain && action === 'add' && event.data.tied) {
      // The new head is a fresh attack. Move the old global sign inside
      // the chord, respecting existing fingers, forced accidentals and spaces.
      if (event.data.chord) {
        patches.push(...partialPatches({ ...context, event, head: -1 }))
        const start = event.headEnd - 1
        patches.push({ start, end: start, text: ' ' + change.pitch })
      } else {
        const { token } = marks(source, event, wholeTie(event))
        unlink(event)
        patches.push({ start: event.start, end: event.headEnd,
          text: '<' + event.tokens[0].text + token + ' ' + change.pitch + '>' })
      }
      continue
    }
    if (event.data.tied && (action === 'rest' || (action === 'delete' && event.tokens.length === 1))) unlink(event)
    patches.push({ start: event.start, end: event.headEnd, text })
  }
  // Both the preceding ~ and the destination's < may disappear. Look at
  // the final boundaries, including when walking backwards from the last note.
  const removed = new Set(patches.filter(p => !p.text && /[a-zA-Z]/.test(source[p.start - 1] || '')).map(p => p.end))
  for (const p of patches) if (removed.has(p.start) && /^[a-zA-Z]/.test(p.text)) p.text = ' ' + p.text
  return { source: patchRange(source, patches), focus }
}

module.exports = { editTiedChord }
