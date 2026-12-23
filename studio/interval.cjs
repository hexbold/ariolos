'use strict'

const { EngineError } = require('./engine-process.cjs')
const { validKey } = require('./score-settings.cjs')
const { harmonyIntervalPatch } = require('./harmony.cjs')

const letters = 'cdefgab'
const naturals = [0, 2, 4, 5, 7, 9, 11]
const fifths = [0, 2, 4, -1, 1, 3, 5]
const modes = { major: 0, ionian: 0, minor: -3, aeolian: -3, dorian: -2,
  phrygian: -4, lydian: 1, mixolydian: -1, locrian: -5 }
const signs = ['ff', 'f', '', 's', 'ss']

function invalid(message) { throw new EngineError('invalid_edit', message) }
function ambiguousTie() {
  throw new EngineError('unsupported_edit', 'Each tie needs one matching pitch in the next note or chord.')
}

function signature(context) {
  const key = context?.key
  if (context && !context.ambiguous) {
    if (!key) return 0
    const root = letters.indexOf(key.tonic.step)
    const count = fifths[root] + 7 * key.tonic.alter + modes[key.mode]
    if (Number.isInteger(count) && Math.abs(count) <= 7) return count
  }
  throw new EngineError('unsupported_edit', 'Cannot determine the local key for this passage.')
}

function inKey(step, count) {
  if (count > 0 && 'fcgdaeb'.indexOf(step) < count) return 1
  if (count < 0 && 'beadgcf'.indexOf(step) < -count) return -1
  return 0
}

// Take one written and sounding interval from the start of the selection, even a
// rest. Later modulations keep their distance; key commands stay unchanged.
function toKey(context, change) {
  const { targetKey, direction = 'closest' } = change
  if (change.steps !== undefined || change.semitones !== undefined ||
      !['closest', 'up', 'down'].includes(direction))
    invalid('Choose a target key and direction instead of an interval.')
  const { tonic, mode } = context?.key || {}
  if (context?.ambiguous || !tonic || !validKey(tonic.step + signs[tonic.alter + 2], mode))
    throw new EngineError('unsupported_edit', 'Choose a passage starting in a major or minor key.')
  if (!validKey(targetKey, mode)) invalid('Choose a major or minor key with up to seven accidentals.')

  const from = letters.indexOf(tonic.step), to = letters.indexOf(targetKey[0])
  const alter = targetKey[1] === 's' ? 1 : targetKey[1] === 'f' ? -1 : 0
  const distance = naturals[to] + alter - naturals[from] - tonic.alter
  let semitones = (distance + 12) % 12
  if (direction === 'down' || (direction === 'closest' && semitones > 6)) semitones -= 12
  if (direction === 'up' && !semitones) semitones = 12
  // Use the same octave correction for both axes. F sharp → G flat has
  // zero sounding distance but still advances one letter in closest mode.
  const steps = to - from + 7 * ((semitones - distance) / 12)
  if (!steps && !semitones) invalid('Choose a different target key or direction.')
  return { steps, semitones }
}

// The letter and octave follow the interval number, even for an augmented
// unison or a diminished second. Without a fixed sounding distance, carry
// the chromatic deviation from the local key onto the destination degree.
function spelling({ step, alter }, steps, semitones, key) {
  const from = letters.indexOf(step)
  const shift = Math.floor((from + steps) / 7)
  const to = from + steps - shift * 7
  const sign = semitones === undefined
    ? alter - inKey(step, key) + inKey(letters[to], key)
    : alter + naturals[from] + semitones - 12 * shift - naturals[to]
  return { step: letters[to], alter: sign, shift }
}

function transpose({ step, alter, octave }, spell) {
  const { step: letter, alter: sign, shift } = spell({ step, alter })
  const target = octave + shift
  if (Math.abs(sign) > 2) invalid('This interval requires more than a double accidental.')
  const midi = 12 * (target + 1) + naturals[letters.indexOf(letter)] + sign
  if (target < 0 || target > 9 || midi < 0 || midi > 127) invalid('The transposed pitch is out of range.')
  const text = letter + signs[sign + 2] + (target < 3 ? ','.repeat(3 - target) : "'".repeat(target - 3))
  return { text, midi, original: 12 * (octave + 1) + naturals[letters.indexOf(step)] + alter }
}

// A tonic has no octave. Use the same letter/accidental calculation as
// absolute notes, including when a step crosses from B to C or vice versa.
function fixedPitch(pitch, { steps, semitones }) {
  const spell = note => spelling(note, steps, semitones)
  if (pitch.octave !== undefined) return transpose(pitch, spell).text
  const { step, alter } = spell(pitch)
  if (Math.abs(alter) > 2) invalid('This interval requires more than a double accidental.')
  return step + signs[alter + 2]
}

function intervalEdits({ source, model, selected, change, contexts, checkPitch, marks, allowEmpty = false }) {
  if (change.includeHarmony !== undefined && typeof change.includeHarmony !== 'boolean')
    invalid('Choose whether to transpose chord symbols.')
  const { steps, semitones } = change.targetKey !== undefined || change.direction !== undefined
    ? toKey(contexts(model).get(change.stream + '.' + change.bar), change)
    : change
  if (!Number.isSafeInteger(steps) || Math.abs(steps) > 14 ||
      (semitones !== undefined && (!Number.isSafeInteger(semitones) || Math.abs(semitones) > 24 ||
        steps * semitones < 0))) invalid('Choose an interval of up to two octaves.')
  const settings = semitones === undefined && steps % 7 ? contexts(model) : null
  const patches = []
  function replace(start, old, text) {
    if (!source.startsWith(old, start)) throw new EngineError('unsupported_edit', 'Overlapping score edits.')
    patches.push({ start, end: start + old.length, text })
  }

  // Carry only the tied heads across a change of key. Chord order can vary
  // and a newly struck note in the same chord follows the new signature.
  let incoming = new Map()
  for (const event of selected) {
    const { data, item, tokens, grace, post } = event
    if ((incoming.size && (!tokens.length || grace)) || (data.tied && tokens.some(t => t.tied)) ||
        post.filter(mark => mark.kind === 'tie').length > 1) ambiguousTie()
    const markIndex = change.includeHarmony ? data.postMarks.findIndex(m => m?.kind === 'harmony') : -1
    if (!tokens.length && markIndex < 0) continue
    const key = settings && (tokens.length || data.postMarks[markIndex]?.root)
      ? signature(settings.get(data.stream + '.' + data.bar)) : 0
    const spell = pitch => spelling(pitch, steps, semitones, key)
    if (markIndex >= 0) {
      const patch = harmonyIntervalPatch({ source, event, marks, markIndex, spell })
      if (patch) patches.push(patch)
    }
    if (!tokens.length) continue
    const move = pitch => transpose(pitch, spell)
    for (const [j, { at, pitch }] of (grace?.tokens || []).entries())
      replace(at, grace.notes[j].pitch, checkPitch(move(pitch).text))

    const outgoing = new Map(), written = new Set(), sounding = new Map()
    if (new Set(data.pitches).size !== tokens.length) invalid('This pitch is already in the chord.')
    let adjacent = -1
    for (const [h, token] of tokens.entries()) {
      const old = data.pitches[h]
      const target = incoming.get(old) ?? move((item.notes?.[h] || item).pitch)
      incoming.delete(old)
      const pitch = checkPitch(target.text)
      // Never merge two sounding notes into one MIDI attack, whatever their names.
      if (written.has(pitch) || (sounding.has(target.midi) && sounding.get(target.midi) !== target.original))
        invalid('This pitch is already in the chord.')
      written.add(pitch)
      sounding.set(target.midi, target.original)
      if (data.tied || token.tied) outgoing.set(old, target)
      // Compact <c'f'> shifted down an octave must not turn into <cf>.
      replace(token.at, old, (adjacent === token.at ? ' ' : '') + pitch)
      adjacent = /[a-z]$/.test(pitch) && token.text === old ? token.at + old.length : -1
    }
    if (incoming.size) ambiguousTie()
    incoming = outgoing
  }
  if (incoming.size) ambiguousTie()
  if (!patches.length && !allowEmpty) invalid('Select a pitched note to transpose.')
  return patches
}

module.exports = { intervalEdits, signature, inKey, fixedPitch, toKey }
