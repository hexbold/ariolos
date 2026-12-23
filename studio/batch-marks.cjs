'use strict'

const { EngineError } = require('./engine-process.cjs')
const { articulations, articulationToken } = require('./expressions.cjs')
const { separate } = require('./chord-heads.cjs')
const { branch, voicesInBar } = require('./voices.cjs')
const { sharedStaff } = require('./dynamic-voices.cjs')
const { sameBeat } = require('./renderer/selection-context.js')
const { flatten, timed } = require('./rhythm.cjs')

const expressions = new Set(articulations.values())
function invalid(message = 'Select matching markings in the current score.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message) { throw new EngineError('unsupported_edit', message) }

function protectBeat(signs, open, selected, deleting) {
  const levels = signs.filter(entry => entry.sign.kind === 'dynamic')
  const chosen = levels.filter(entry => selected.has(entry.sign))
  if (chosen.some(s => levels.some(t => !selected.has(t.sign) && t.voice !== s.voice)))
    unsupported('Another voice has a dynamic at this position.')
  if (!deleting) return
  // Playback is shared by the staff. A dynamic can also end a swell in
  // another voice. An explicit stop at this beat keeps that endpoint.
  if (chosen.some(s => open.some((active, voice) => active && voice !== s.voice &&
      !signs.some(t => t.voice === voice && t.sign.kind === 'hairpin' && t.sign.value === '!'))))
    unsupported('Removing this dynamic would change a hairpin.')
  for (const { voice, sign } of signs) {
    if (sign.kind === 'hairpin') open[voice] = sign.value !== '!'
    else {
      if (open[voice] && selected.has(sign)) unsupported('Removing this dynamic would change a hairpin.')
      open[voice] = false
    }
  }
}

// One printed dynamic can stand for marks in several voices. Never change or
// orphan another voice's mark; on deletion also protect implicit hairpin ends.
function protectDynamics(model, affected, selected, deleting, cache) {
  for (const [stream, last] of affected) {
    if (sharedStaff(model, stream)) unsupported('Check the preceding voices in score.ly.')
    const open = []
    for (let i = 0; i <= last; i++) {
      const measure = model.measures[i]
      const targeted = cache.has(stream + '.' + measure.label)
      const items = measure.bars[stream]?.items
      if (!items) unsupported('Check the preceding voices in score.ly.')
      const voices = items.length === 1 && items[0].type === 'sim'
        ? items[0].items.filter(v => v.type === 'seq').map(v => v.items) : [items]
      const parallel = targeted && voices.length > 1
      if (!parallel && !deleting) continue
      const signs = []
      for (const [voice, music] of voices.entries()) {
        const info = parallel && branch(music)
        const rows = parallel ? info?.rows : flatten(music)
        if (!rows) unsupported('Check the preceding voices in score.ly.')
        let index = 0
        for (const { item } of rows) {
          if (!timed.has(item.type)) continue
          const onset = parallel ? info.events[index].onset : index
          index++
          for (const sign of item.post || []) {
            if (sign.kind === 'dynamic' || (deleting && sign.kind === 'hairpin'))
              signs.push({ onset, voice, sign })
          }
        }
      }
      if (parallel) signs.sort((a, b) => a.onset - b.onset)
      for (let start = 0; start < signs.length;) {
        let end = start + 1
        while (end < signs.length && sameBeat(signs[start].onset, signs[end].onset)) end++
        protectBeat(signs.slice(start, end), open, selected, deleting)
        start = end
      }
    }
  }
}

// Resolve global event numbers directly on one native snapshot. A skipped
// or unreadable event still occupies its position in the engraved voice.
function barEvents({ source, model, locations, eventsInBar }, i, stream) {
  const measure = model.measures[i]
  const voices = voicesInBar(model, locations, i, stream) || [{ measure, locations, offset: 0 }]
  const events = []
  for (const voice of voices) {
    const row = eventsInBar(source, voice.locations, voice.measure, stream, i, {})
    for (const [j, event] of row.entries()) events[voice.offset + j] = event
  }
  return events
}

function patch({ source, marks, separateCommand, change }, { event, sign, head, from }) {
  const { role, value } = change
  if (head != null) {
    const token = event.tokens[head]
    if (role !== 'fingering' || token?.fingering !== from || !token.finger ||
        !source.startsWith(token.text, token.at)) invalid()
    const { start, end } = token.finger
    // Keep an individual head's direction, spacing and order with ties.
    return value ? { start: end - 1, end, text: value } : { start, end, text: separate(source, start, end, '') }
  }
  const { start, end, token } = marks(source, event, sign)
  if (!value) return { start, end }
  let text = token.slice(0, -from.length) + value
  if (role === 'articulation') {
    const prefix = /^[-^_][ \t]*/.exec(token)?.[0] || ''
    const replacement = articulationToken(value, prefix[0], source.slice(end, end + 2))
    text = prefix ? prefix + replacement.slice(1) : replacement
  }
  return { start, end, text: separateCommand(source, start, end, text) }
}

function editBatchMarks(context) {
  const { source, model, change, dynamics, fingerings, patchRange, separateCommand } = context
  const { role, value, targets } = change
  const uniform = Object.hasOwn(change, 'from')
  const allowed = role === 'dynamic' ? dynamics : role === 'fingering' ? fingerings
    : role === 'articulation' ? expressions : null
  if (change.action !== 'batchMarks' || !allowed || (value !== '' && !allowed.has(value)) ||
      (uniform && !allowed.has(change.from)) || !Array.isArray(targets) || !targets.length) invalid()

  const bars = new Map(model.measures.map((m, i) => [m.label, i]))
  const streams = new Set(model.streams), cache = new Map(), seen = new Set()
  const selected = []
  // Each target needs its expected current value, one for the query or one per
  // address. A target already at the desired value can still be stale.
  for (const point of targets) {
    if (!point || typeof point !== 'object' || Array.isArray(point) || Object.hasOwn(point, 'from') === uniform)
      invalid()
    const from = uniform ? change.from : point.from
    const { stream, bar, index, markIndex } = point
    const i = bars.get(bar)
    if (!allowed.has(from) || !streams.has(stream) || i === undefined || !Number.isSafeInteger(index) || index < 0 ||
        !Number.isSafeInteger(markIndex) || markIndex < 0) invalid()
    const id = stream + '.' + bar
    if (!cache.has(id)) cache.set(id, barEvents(context, i, stream))
    const event = cache.get(id)[index]
    const slot = event && event.data.postMarks[markIndex]
    if (slot?.kind !== role || slot.value !== from) invalid()
    const sign = event.slots[markIndex]
    if (seen.has(sign)) invalid('Select each marking only once.')
    seen.add(sign)
    selected.push({ event, sign, head: slot.head, from, stream, i })
  }
  const { stream, bar, index } = targets[0]
  const focus = { stream, bar, index, head: selected[0].head ?? 0 }
  const affected = new Map(), changed = new Set()
  const changes = selected.filter(item => item.from !== value)
  for (const { event, head, stream, i } of changes) {
    if (value && head == null) {
      if (changed.has(event) || event.data.postMarks.some(m =>
        m?.kind === role && m.head == null && m.value === value)) unsupported('This marking already exists here.')
      changed.add(event)
    }
    if (role === 'dynamic') affected.set(stream, Math.max(i, affected.get(stream) ?? 0))
  }
  protectDynamics(model, affected, seen, value === '', cache)

  // Two neighbouring deletions can expose a new command boundary. Resolve
  // it against the surviving text only, e.g. \p-.-.d4 must become \p d4.
  const edits = changes.map(item => patch(context, item))
  const patches = []
  for (const edit of edits.sort((a, b) => a.start - b.start)) {
    const previous = patches.at(-1)
    if (edit.text == null && previous?.text == null && previous?.end === edit.start) previous.end = edit.end
    else patches.push(edit)
  }
  for (const p of patches) p.text ??= separateCommand(source, p.start, p.end, '')
  return { source: patchRange(source, patches), focus }
}

module.exports = { editBatchMarks }
