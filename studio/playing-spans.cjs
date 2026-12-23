'use strict'

const { EngineError } = require('./engine-process.cjs')
const { flatten, timed } = require('./rhythm.cjs')
const { musicForReading } = require('./voices.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported(message) { throw new EngineError('unsupported_edit', message) }
function overlap() { unsupported('This span would overlap another marking.') }
function pedalConflict() { unsupported('Another voice controls the pedal here.') }

// Trill lines are per voice, sustain is per staff. The projected voice alone can
// hide a pedal start or release, also one held from an earlier bar.
function checkBoundary(model, staffModel, passage, pedal, signs, opening) {
  const { stream, bar, index } = passage[0].data
  const first = model.measures.findIndex(m => m.label === bar)
  const last = model.measures.findIndex(m => m.label === passage.at(-1).data.bar)
  if (first < 0 || last < first) invalid('Unknown range endpoint.')
  function latest(items, before) {
    const rows = items && flatten(musicForReading(items), { tupletGraces: true })
    if (!rows) unsupported('Check the preceding voices in score.ly.')
    const notes = rows.filter(r => timed.has(r.item.type))
    for (let j = (before ?? notes.length) - 1; j >= 0; j--) {
      const sign = signs(notes[j].item).at(-1)
      if (sign) return sign
    }
  }
  // Only an actual release at the left boundary permits a prior sustain.
  const joins = pedal && signs(passage[0])[0]?.name === 'sustainOff'
  for (let i = last; i >= 0; i--) {
    const items = model.measures[i].bars[stream]?.items
    const whole = staffModel.measures[i].bars[stream]?.items
    let otherRelease = false
    if (pedal && whole !== items) {
      // A projected sequence can hold placeholders for inline tempos. Other items
      // keep their parser branch, so another voice's release never counts here.
      const branches = whole?.length === 1 && whole[0].type === 'sim'
        ? whole[0].items.filter(seq => seq.type === 'seq').map(seq => seq.items) : [whole]
      const original = items?.findIndex(item => !(item.type === 'command' && item.name === 'tempo'))
      for (const branch of branches) {
        if (branch === items || (original >= 0 && branch[original] === items[original])) continue
        const sign = latest(branch)
        if (!sign) continue
        if (i >= first || sign.name === opening) pedalConflict()
        otherRelease = true
      }
    }
    if (i > first) continue
    const prior = latest(items, i === first ? index : undefined)
    if (prior || otherRelease) {
      if ((prior?.name === opening) !== joins) overlap()
      return
    }
  }
  if (joins) overlap()
}

function playingSpanEdits({ source, model, staffModel = model, selected, operation, moving, marks, separateCommand }) {
  if (operation !== 'pedal' && operation !== 'trillSpan') invalid('Unknown range operation.')
  const pedal = operation === 'pedal'
  const [opening, closing] = pedal ? ['sustainOn', 'sustainOff'] : ['startTrillSpan', 'stopTrillSpan']
  const matches = m => m.kind === 'command' && (m.name === opening || m.name === closing)
  function signs(event) {
    const list = event.post?.filter(matches) || []
    if (list.length > 1 && !(pedal && list.length === 2 &&
      list[0].name === closing && list[1].name === opening)) overlap()
    return list
  }
  const first = pedal ? 0 : selected.findIndex(e => e.tokens.length)
  const last = pedal ? selected.length - 1 : selected.findLastIndex(e => e.tokens.length)
  if (first < 0 || first >= last) invalid(pedal ? 'Select at least two events for the pedal.' : 'Select at least two pitched events.')
  const a = selected[first], b = selected[last]
  const left = signs(a).at(-1), right = signs(b)[0]
  const existing = left?.name === opening && right?.name === closing
  if (moving && (!existing || first !== 0 || last !== selected.length - 1))
    invalid('Select the existing span with its exact endpoints.')
  if (!existing && (left?.name === opening || right?.name === closing)) overlap()

  const original = selected.slice(first, last + 1)
  let passage = original, target
  if (moving) {
    const { events, fromStart } = moving
    target = fromStart ? events[0] : events.at(-1)
    if (events.length < 2 || (!pedal && !target.tokens.length)) {
      if (pedal) invalid('Select at least two events for the pedal.')
      invalid(fromStart ? 'Choose a pitched note before the end of the span.' : 'Choose a pitched note after the start of the span.')
    }
    // Both ranges share the fixed endpoint. Check the larger one for
    // crossings, even when the new endpoint lies beyond the old range.
    if (events.length > passage.length) passage = events
  }
  // Ignore only the two edited commands. At a pedal change the other command
  // belongs to the neighbouring line and stays outside the moved span.
  for (const e of passage) {
    for (const sign of signs(e)) {
      if (existing && (sign.name === opening ? e.start === a.start : e.start === b.start)) continue
      if (pedal && (sign.name === closing ? e === passage[0] : e === passage.at(-1))) continue
      overlap()
    }
  }
  checkBoundary(model, staffModel, passage, pedal, signs, opening)

  // Insert before other post-events. This preserves arbitrary staff text,
  // dynamics and the other type of line, even at shared endpoints.
  function insert(event, token, start) {
    if (start && !pedal && event.post.some(m => m.kind === 'articulation' && m.name === 'trill'))
      unsupported('Remove the single trill sign before starting a trill line here.')
    // At a shared beat, release before pressing the pedal again. Preserve
    // all existing post-events and any direction prefix on the old sign.
    const neighbour = pedal && signs(event)[0]
    const at = neighbour ? marks(source, event, neighbour)[start ? 'end' : 'start'] : event.end
    return { start: at, end: at, text: separateCommand(source, at, at, token) }
  }
  function remove({ start, end }) {
    return { start, end, text: separateCommand(source, start, end, '') }
  }
  if (!existing) return [insert(a, '\\' + opening, true), insert(b, '\\' + closing, false)]
  if (!moving) return [remove(marks(source, a, left)), remove(marks(source, b, right))]
  const old = moving.fromStart ? a : b
  if (target.start === old.start) return []
  const sign = marks(source, old, moving.fromStart ? left : right)
  return [remove(sign), insert(target, sign.token, moving.fromStart)]
}

module.exports = { playingSpanEdits }
