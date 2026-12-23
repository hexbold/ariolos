'use strict'

const { EngineError } = require('./engine-process.cjs')
const { intervalEdits } = require('./interval.cjs')
const { flatten, timed } = require('./rhythm.cjs')
const { readVoicesInBar, musicForReading } = require('./voices.cjs')

function continues(item) {
  return item.post?.some(mark => mark.kind === 'tie' || mark.name === 'glissando') ||
    item.notes?.some(continues)
}

function containsLink(item) {
  return continues(item) || item.items?.some(containsLink) || (item.music && containsLink(item.music))
}

// Build all edits from one native snapshot. Each voice has its own chain
// of sounding attacks, even when two simultaneous notes are in unison.
function transposeMusicPatches(snapshot, first, last, interval) {
  function unsupported(message) {
    throw new EngineError('unsupported_edit', message || (snapshot.isolatedPart
      ? 'Edit this passage in score.ly before transposing the part.' : 'Edit this staff range in score.ly.'))
  }
  const { source, model, locations, eventsInBar, marks, checkPitch, contexts, visitEvent } = snapshot
  if (!Number.isSafeInteger(first) || !Number.isSafeInteger(last) ||
      first < 0 || last < first || last >= model.measures.length)
    throw new EngineError('invalid_edit', 'Choose a range of whole measures on one or more staves.')
  if (!Number.isSafeInteger(interval?.semitones))
    throw new EngineError('invalid_edit', 'Choose an interval of up to two octaves.')
  const { steps, semitones, includeHarmony } = interval
  const options = { source, model, marks, checkPitch, contexts, change: { steps, semitones, includeHarmony }, allowEmpty: true }
  const patches = []
  for (const stream of model.streams) {
    const drum = model.measures[first].bars[stream]?.mode === 'drum'
    const voices = new Map()
    function flush(voice) {
      const selected = voices.get(voice)
      if (!selected) return
      for (const patch of intervalEdits({ ...options, selected })) patches.push(patch)
      voices.delete(voice)
    }

    // An ordinary staff is separate from voice 1 of a simultaneous group.
    // Look one bar back for incoming partial ties, without transposing it.
    for (let i = Math.max(0, first - 1); i <= last; i++) {
      const measure = model.measures[i], bar = measure.bars[stream]
      if (!bar?.items?.length) unsupported()
      if ((bar.mode === 'drum') !== drum) unsupported()
      if (drum) continue
      if (i < first && !bar.items.some(containsLink)) continue
      // In an isolated part the single line is also its first voice.
      // Score edits keep ambiguous changes in voice count separate.
      const parts = readVoicesInBar(snapshot, i, stream) || [{ measure, voice: snapshot.isolatedPart ? 1 : 0 }]
      for (const voice of voices.keys()) if (!parts.some(part => part.voice === voice)) flush(voice)
      for (const part of parts) {
        const content = part.measure.bars[stream]
        const items = musicForReading(content.items)
        const rows = flatten(items, { tupletGraces: true })?.filter(row => timed.has(row.item.type))
        if (!rows?.length) unsupported()
        if ((i < first || i === last) && continues(rows.at(-1).item))
          unsupported('A line or tie crosses the selection boundary.')
        if (i < first) continue
        const events = part.events ?? eventsInBar(source, locations, {
          label: measure.label, bars: { [stream]: { ...content, items } },
        }, stream, i, {}, false, true)
        if (events.length !== rows.length) unsupported()
        for (const [j, event] of events.entries()) {
          if (!event) {
            const { item } = rows[j]
            if (item.type !== 'skip' || item.post?.length) unsupported()
            // A spacer is real silence. A tie cannot jump over it.
            flush(part.voice)
            continue
          }
          visitEvent?.(event.data, part.offset ?? 0)
          if (!voices.has(part.voice)) voices.set(part.voice, [])
          voices.get(part.voice).push(event)
        }
      }
    }
    for (const voice of voices.keys()) flush(voice)
  }
  return patches
}

module.exports = { transposeMusicPatches }
