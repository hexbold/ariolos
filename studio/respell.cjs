'use strict'

const { EngineError } = require('./engine-process.cjs')
const { signature, inKey } = require('./interval.cjs')
const { sound } = require('./tie-chain.cjs')
const { wholeTie } = require('./common-ties.cjs')
const { separate } = require('./chord-heads.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function ambiguousTie() {
  throw new EngineError('unsupported_edit', 'Each tie needs one matching pitch in the next note or chord.')
}

// The seven diatonic pitches take precedence over the usual chromatic
// spellings, including E sharp, B sharp, C flat and F flat. With an empty
// signature keep the sign of a chromatic note when simplifying its spelling.
function namesForKey(count, sharpNames, flatNames) {
  if (!count) return null
  const names = (count < 0 ? flatNames : sharpNames).slice()
  for (const step of 'cdefgab') {
    const name = step + ['f', '', 's'][inKey(step, count) + 1]
    names[(sound(name) + 12) % 12] = name
  }
  return names
}

function editSpelling({ source, model, staffModel = model, i, groups, change, focus,
  patchRange, priorSpan, checkPitch, contexts, sharpNames, flatNames, octaveMarks }) {
  const { spelling, stream } = change
  if (!['sharps', 'flats', 'key'].includes(spelling) || change.semitones !== undefined ||
      change.steps !== undefined || change.targetKey !== undefined)
    invalid('Choose sharps, flats or the local key.')
  const last = groups.at(-1).at(-1)
  if (last.data.tied || last.tokens.some(t => t.tied) || priorSpan(model, focus, 'tie'))
    throw new EngineError('unsupported_edit', 'Select the entire tie.')

  const settings = spelling === 'key' ? contexts(staffModel) : null
  const patches = []
  function replace(start, old, text) {
    if (text === old) return
    if (!source.startsWith(old, start)) throw new EngineError('unsupported_edit', 'Overlapping score edits.')
    const end = start + old.length
    patches.push({ start, end, text: separate(source, start, end, text) })
  }

  let incoming = new Map(), parallel, pitched = false
  for (const [j, group] of groups.entries()) {
    const measure = staffModel.measures[i + j]
    const simultaneous = measure.bars[stream].items[0]?.type === 'sim'
    if (incoming.size && parallel !== simultaneous) ambiguousTie()
    parallel = simultaneous
    const names = settings ? namesForKey(signature(settings.get(stream + '.' + measure.label)), sharpNames, flatNames)
      : spelling === 'flats' ? flatNames : sharpNames
    function spell(old) {
      // sound() counts semitones from c (MIDI 48). Subtract the actual
      // written base before computing octave marks for B sharp or C flat.
      const midi = sound(checkPitch(old)) + 48
      const name = (names || (old[1] === 'f' ? flatNames : sharpNames))[midi % 12]
      const octave = (midi - sound(name)) / 12 - 1
      if (midi < 0 || midi > 127 || octave < 0 || octave > 9) invalid('The transposed pitch is out of range.')
      return checkPitch(name + octaveMarks(octave))
    }

    for (const event of group) {
      const { data, tokens, grace } = event
      if (incoming.size && (!tokens.length || grace)) ambiguousTie()
      if (!tokens.length) continue
      pitched = true
      for (const [k, { at }] of (grace?.tokens || []).entries()) {
        const old = grace.notes[k].pitch
        replace(at, old, spell(old))
      }

      // Follow each tied head by its old name, even in a reordered chord.
      // An untied attack in the same chord follows the new key immediately.
      const whole = wholeTie(event), outgoing = new Map(), sounds = new Set()
      for (const [head, token] of tokens.entries()) {
        const old = data.pitches[head]
        const pitch = incoming.get(old) ?? spell(old)
        incoming.delete(old)
        const tone = sound(pitch)
        if (sounds.has(tone)) invalid('This pitch is already in the chord.')
        sounds.add(tone)
        if (whole || token.tied) outgoing.set(old, pitch)
        replace(token.at, old, pitch)
      }
      if (incoming.size) ambiguousTie()
      incoming = outgoing
    }
  }
  if (!pitched) invalid('Select a pitched note to respell.')
  return { source: patchRange(source, patches), focus }
}

module.exports = { editSpelling }
