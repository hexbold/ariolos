'use strict'

const { EngineError } = require('./engine-process.cjs')
const { staffReference } = require('./assembly.cjs')
const { sameBeat } = require('./renderer/selection-context.js')
const { branchTiming, musicForReading } = require('./voices.cjs')
const { flatten, timed } = require('./rhythm.cjs')

function unsafe(message = 'Check the preceding voices in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}

// Two independently assembled streams can share one printed staff. Their
// event numbers are unrelated, unlike the branches of one << ... >> bar.
function sharedStaff(model, stream) {
  const contains = row => row.stream === stream || row.items?.some(contains) ||
    (row.music && contains(row.music)) || row.alternatives?.some(contains)
  const names = new Set(model.tail.filter(row => row.type === 'assign' &&
    row.value?.type === 'seq' && contains(row.value)).map(row => row.name))
  function visit(row, shared) {
    if (!row) return false
    if (row.context === 'Staff') shared = !staffReference(row.music)
    if (row.type === 'ref') return shared && names.has(row.name)
    return row.music ? visit(row.music, shared) : row.items?.some(item => visit(item, shared))
  }
  return visit(model.tail.find(row => row.type === 'score'), false)
}

// Retain the global index order used by projectVoice. A chord has one
// onset, and a spacer counts even though it has no editable notehead.
function positions(items, bar) {
  const parts = items.length === 1 && items[0].type === 'sim' ? items[0].items : null
  if (parts && (![3, 5, 7].includes(parts.length) ||
      parts.some((p, k) => p.type !== (k % 2 ? 'voice_sep' : 'seq')))) unsafe()
  const voices = parts ? parts.filter(p => p.type === 'seq').map(p => p.items) : [items]
  const points = []
  let length
  for (const [voice, music] of voices.entries()) {
    const info = parts && branchTiming(music)
    const rows = parts ? info?.rows : flatten(musicForReading(music), { tupletGraces: true })
    if (!rows || (length && info.length !== length)) unsafe()
    length = info?.length
    let index = 0
    for (const { item } of rows) {
      if (!timed.has(item.type)) continue
      // Only compare physical times inside parallel bars. In one voice,
      // the notation order is enough, even in a bar with grace notes.
      const onset = parts ? info.events[index].onset : index
      if (!Number.isFinite(onset) || (index && onset <= points.at(-1).onset)) unsafe()
      points.push({ bar, voice, onset, post: item.post || [] })
      index++
    }
  }
  return points
}

function compare(a, b) {
  if (a.bar !== b.bar) return a.bar - b.bar
  // The fifth triplet eighth and a quarter followed by two triplet
  // eighths reach the same beat, but can differ by one floating point bit.
  return sameBeat(a.onset, b.onset) ? 0 : a.onset - b.onset
}

const expression = sign => sign.kind === 'dynamic' || sign.kind === 'hairpin'
const hasSigns = item => item.post?.some(expression) || item.items?.some(hasSigns) || (item.music && hasSigns(item.music))

// Playback uses one velocity per staff, even for two printed signs. Check the
// other voices' open spans as well as signs inside the interval.
function protect(signs, start, end = start, erasing) {
  const open = new Set()
  for (const point of signs) {
    if (point.voice === start.voice || compare(point, end) > 0) continue
    for (const sign of point.post) {
      if (!expression(sign)) continue
      // Two different levels can be removed one at a time to resolve a collision.
      // Equal signs share one printed anchor and stay protected.
      if (erasing && sign.kind === 'dynamic' && sign.value !== erasing && compare(point, start) === 0)
        continue
      if (compare(point, start) >= 0)
        unsafe(sign.kind === 'dynamic' ? 'Another voice has a dynamic at this position.'
          : 'Another voice has a hairpin at this position.')
      if (sign.kind === 'hairpin' && sign.value !== '!') open.add(point.voice)
      else open.delete(point.voice)
    }
  }
  if (open.size) unsafe('Another voice has a hairpin at this position.')
}

function guardStaffDynamics(model, change) {
  const { action, operation, stream } = change
  const span = action === 'range' && ['crescendo', 'decrescendo'].includes(operation)
  if (!span && action !== 'dynamic') return
  if (sharedStaff(model, stream)) unsafe()
  const request = span ? [change, change.end, change.moveStart, change.moveEnd] : [change, change.to]
  const addresses = request.filter(Boolean)
  const bars = addresses.map(p => model.measures.findIndex(m => m.label === p.bar))
  if (bars.includes(-1)) return // The caller validates malformed addresses.
  const first = Math.min(...bars), last = Math.max(...bars)
  const music = model.measures.slice(0, last + 1).map(m => m.bars[stream]?.items)
  if (!music.some(items => items?.some(item => item.type === 'sim'))) return
  const signs = [], targets = []
  let commonVoices = Infinity
  for (const [i, items] of music.entries()) {
    if (!items) unsafe()
    // Unrelated earlier rhythms need no time mapping. Only a preceding
    // hairpin or a sign which closes it can affect the selected passage.
    if (i < first && !items.some(hasSigns)) continue
    const points = positions(items, i)
    if (i >= first) {
      commonVoices = Math.min(commonVoices, points.at(-1)?.voice ?? -1)
      for (const [n, bar] of bars.entries()) if (bar === i) {
        if (!Number.isSafeInteger(addresses[n].index)) unsafe()
        const point = points[addresses[n].index]
        if (!point) unsafe()
        targets.push(point)
      }
    }
    for (const point of points) if (point.post.some(expression)) signs.push(point)
  }
  if (targets.some(p => p.voice !== targets[0].voice || p.voice > commonVoices))
    unsafe('Choose a target in the same voice.')
  if (span) {
    // Both the old and new endpoints matter when extending or shortening.
    // A selected rest can start or terminate a hairpin.
    targets.sort(compare)
    protect(signs, targets[0], targets.at(-1))
  } else {
    for (const target of targets) {
      const levels = target.post.filter(sign => sign.kind === 'dynamic')
      const erasing = !change.to && change.value === '' && Number.isSafeInteger(change.markIndex) &&
        levels.length === 1 && levels[0].value
      protect(signs, target, target, erasing)
    }
  }
}

module.exports = { guardStaffDynamics, sharedStaff }
