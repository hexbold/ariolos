'use strict'

const { EngineError } = require('./engine-process.cjs')
const { flatten, timed } = require('./rhythm.cjs')
const { separate } = require('./chord-heads.cjs')

function ambiguous() {
  throw new EngineError('unsupported_edit', 'Each tie needs one matching pitch in the next note or chord.')
}

function tied(event, head) {
  return event.data.tied || event.tokens[head].tied
}

function holds(event, name) {
  return event?.data.pitches.some((p, h) => p === name && tied(event, h))
}

function collision() {
  throw new EngineError('invalid_edit', 'This pitch is already in the chord.')
}

// Written octaves are relative to c. Do not introduce a second spelling of
// the same sounding pitch into a tie. Playback cannot distinguish those heads.
function sound(name) {
  const [, step, sign = '', octave = ''] = /^([a-g])(ff?|ss?)?('+|,+)?$/.exec(name)
  return [0, 2, 4, 5, 7, 9, 11]['cdefgab'.indexOf(step)] +
    (sign[0] === 'f' ? -1 : 1) * sign.length + (octave[0] === ',' ? -12 : 12) * octave.length
}

// An unsupported event still occupies its own slot. Never jump over it.
// On the incoming side, distinguish a spacer from a possible hidden tie.
function hiddenTie(items, index) {
  const rows = flatten(items)
  const contains = item => item?.post?.some(m => m.kind === 'tie') ||
    item?.notes?.some(contains) || item?.items?.some(contains)
  return rows ? contains(rows.filter(r => timed.has(r.item.type))[index]?.item) : items?.some(contains)
}

// The caller has already projected a single voice and validated the new
// spelling. A tie uses the written pitch, never a chord's positional index.
function tieChain({ source, model, locations, i, stream, index, head, eventsInBar, events, pitch, patchRange }) {
  const origin = events[index]
  const old = origin?.data.pitches[head]
  if (!old || old === pitch) return null
  const patches = []
  const target = sound(pitch)
  const moves = sound(old) !== target
  let previous

  function replace(event, h) {
    const { pitches } = event.data
    if (h < 0 || h !== pitches.lastIndexOf(old) || h !== pitches.indexOf(old)) ambiguous()
    // Check just the moving head. Unrelated enharmonic pairs in a chord
    // need no change, and an existing unison can still be corrected.
    if (pitches.some(p => p === pitch || (moves && sound(p) === target))) collision()
    const start = event.tokens[h].at
    const end = start + old.length
    if (!source.startsWith(old, start)) ambiguous()
    patches.push({ start, end, text: separate(source, start, end, pitch) })
  }

  for (const step of [-1, 1]) {
    let bar = i, row = events, j = index, current = origin, h = head
    while (step < 0 || tied(current, h)) {
      j += step
      if (j < 0 || j === row.length) {
        bar += step
        if (bar < 0) break
        const measure = model.measures[bar]
        if (!measure) ambiguous()
        // A pitch edit can follow a tie into a bar that contains an
        // inline tempo or a grace on a different tuplet note.
        row = eventsInBar(source, locations, measure, stream, bar, {}, true, true)
        j = step < 0 ? row.length - 1 : 0
      }
      const next = row[j]
      if (!next) {
        if (step > 0 || hiddenTie(model.measures[bar].bars[stream]?.items, j)) ambiguous()
        break
      }
      if (step < 0) {
        if (current === origin) previous = next
        if (!holds(next, old)) break
      }
      const from = step < 0 ? next : current
      const to = step < 0 ? current : next
      if (to.grace || from.end > to.start || from.data.stream !== to.data.stream || from.data.voice !== to.data.voice ||
          (from.data.tied && from.tokens.some(t => t.tied)) ||
          from.post.filter(m => m.kind === 'tie').length > 1) ambiguous()
      h = next.data.pitches.indexOf(old)
      replace(next, h)
      current = next
    }
  }
  if (!patches.length) {
    // A free neighbour can also move onto the tied sound, including at the
    // end of the tie where the only explicit sign is on the previous event.
    if (moves && origin.data.pitches.some((p, h) =>
      sound(p) === target && (tied(origin, h) || holds(previous, p)))) collision()
    return null
  }
  replace(origin, head)
  return { source: patchRange(source, patches), focus: { stream, bar: origin.data.bar, index, head } }
}

module.exports = { tieChain, hiddenTie, sound }
