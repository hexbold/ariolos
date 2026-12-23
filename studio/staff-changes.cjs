'use strict'

const { EngineError } = require('./engine-process.cjs')

// Bars whose music moves to the other staff of its piano (\change Staff) are
// edited in the source: where a note is printed depends on the changes around
// it. The edits refuse such a bar because it is no plain row of notes and
// rests; this names the reason.

function changesStaff(item) {
  if (Array.isArray(item)) return item.some(changesStaff)
  return item?.type === 'change' || (item?.items ? changesStaff(item.items) : false)
}

// The first bar with a change among those the edit reads or writes.
function changedBar(model, change) {
  const at = label => model.measures.findIndex(m => m.label === label)
  const touches = (place, end) => {
    const streams = place.streams ?? (place.stream === undefined ? model.streams : [place.stream])
    const first = at(place.bar), last = Math.max(first, at(end))
    if (first < 0 || !Array.isArray(streams)) return
    return model.measures.slice(first, last + 1)
      .find(m => streams.some(stream => changesStaff(m.bars[stream]?.items)))
  }
  const { to, targets } = change
  // A second bar joins the first one without being named.
  const next = change.action === 'joinBars' ? model.measures[at(change.bar) + 1]?.label : undefined
  return touches(change, change.endBar ?? change.end?.bar ?? next) ??
    (to?.bar === undefined ? undefined : touches({ stream: change.stream, streams: change.streams, ...to })) ??
    (Array.isArray(targets) ? targets.map(t => touches(t)).find(Boolean) : undefined)
}

// The refusal of an edit, with the change of staff as its reason where that is one.
function explainRefusal(error, model, change) {
  if (error?.code !== 'unsupported_edit') return error
  const bar = changedBar(model, change)
  return bar ? new EngineError('unsupported_edit',
    `Bar ${bar.label} has notes on the other staff (\\change Staff). Edit it in score.ly.`) : error
}

module.exports = { explainRefusal }
