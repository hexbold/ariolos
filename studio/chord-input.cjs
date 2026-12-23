'use strict'

const { EngineError } = require('./engine-process.cjs')
const { sound } = require('./tie-chain.cjs')
const { projectVoice } = require('./voices.cjs')

function invalid() {
  throw new EngineError('invalid_edit', 'Choose 1 to 12 different pitches for the chord.')
}

// Single-pitch input can intentionally repitch a sounding note. A MIDI
// chord is a fresh attack. Only insertion may displace existing music.
async function checkRest({ source, change, signal, parse, eventsInBar }) {
  const { stream, bar, index } = change
  if (typeof stream !== 'string' || typeof bar !== 'string' || !Number.isSafeInteger(index) || index < 0)
    throw new EngineError('invalid_edit', 'Choose an event in the current score.')
  const { model, locations } = await parse(source, signal)
  const i = model.measures.findIndex(m => m.label === bar)
  if (i < 0 || !model.streams.includes(stream)) throw new EngineError('invalid_edit', 'Unknown staff or bar.')
  const view = projectVoice(model, locations, change)
  const row = eventsInBar(source, view.locations, view.model.measures[i], stream, i, {})
  const event = row[view.change.index]
  const tupletRest = event?.data?.tuplet && event.item.type === 'rest' && !event.post.length && !event.trailingCommand
  if (!event?.data?.freeRest && !tupletRest)
    throw new EngineError('unsupported_edit', 'Choose an unmarked rest or insert the chord before existing notes.')
}

async function editChordInput(context) {
  const { source, change, signal, editScore, checkPitch } = context
  const { pitches, ...input } = change
  if (input.action !== 'input' || input.pitch !== undefined ||
      !Array.isArray(pitches) || !pitches.length || pitches.length > 12) invalid()
  const notes = new Set()
  for (const pitch of pitches) {
    const midi = 48 + sound(checkPitch(pitch))
    if (midi < 0 || midi > 127 || notes.has(midi)) invalid()
    notes.add(midi)
  }
  if (input.mode !== 'insert') await checkRest(context)

  // Intermediate scores stay in memory. Add the other pitches to the first note,
  // or its whole tie if it ended in another bar, as one preview, save and undo step.
  const first = await editScore(source, { ...input, pitch: pitches[0] }, { signal })
  const scope = first.focus.bar === input.bar ? 'local' : 'chain'
  let candidate = first.source
  for (const pitch of pitches.slice(1)) {
    const result = await editScore(candidate, { ...first.focus, action: 'add', pitch, scope }, { signal })
    candidate = result.source
  }
  return { ...first, source: candidate }
}

module.exports = { editChordInput }
