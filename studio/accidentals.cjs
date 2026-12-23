'use strict'

const { EngineError } = require('./engine-process.cjs')

const steps = 'cdefgab'
const semitones = [0, 2, 4, 5, 7, 9, 11]
const fifths = [0, 2, 4, -1, 1, 3, 5]
const signs = ['ff', 'f', '', 's', 'ss']

function respell(step, sign, octave, key) {
  const alter = signs.indexOf(sign) - 2
  const pitch = semitones[steps.indexOf(step)] + alter
  // Prefer the simplest spelling. In a tie, follow the key signature,
  // then the current accidental (e.g. B-double-sharp becomes C-sharp).
  const tonic = key?.tonic
  const letter = tonic ? steps.indexOf(tonic.step) : -1
  const signature = letter < 0 ? 0 : fifths[letter] + 7 * (tonic.alter ?? 0) - (key.mode === 'minor' ? 3 : 0)
  const preference = Math.sign(signature) || Math.sign(alter) || 1
  let best, cost = Infinity
  for (let i = 0; i < steps.length; i++) {
    if (steps[i] === step) continue
    // The nearest octave of each letter may be on either side of middle C.
    const shift = Math.round((pitch - semitones[i]) / 12)
    const offset = pitch - semitones[i] - shift * 12
    if (Math.abs(offset) > 2) continue
    const weight = 2 * Math.abs(offset) + (preference * offset < 0 ? 1 : 0)
    if (weight >= cost) continue
    cost = weight
    const n = octave + shift
    best = steps[i] + signs[offset + 2] + (n < 0 ? ','.repeat(-n) : "'".repeat(n))
  }
  return best
}

// One parser-confirmed head. The suffix (! or ?) sets only the printed sign.
function accidental(head, change) {
  const { pitch, suffix = '', key } = head || {}
  const match = typeof pitch === 'string' && /^([a-g])(ff?|ss?)?('+|,+)?$/.exec(pitch)
  if (!match || !['', '!', '?'].includes(suffix))
    throw new EngineError('invalid_edit', 'Choose a pitched note for the accidental.')
  const [, step, sign = '', marks = ''] = match
  const value = change?.value
  if (change?.action !== 'accidental' ||
      !['ff', 'f', 'natural', 's', 'ss', 'enharmonic', 'force', 'cautionary', 'auto'].includes(value))
    throw new EngineError('invalid_edit', 'Choose a supported accidental.')
  if (value === 'force') return { pitch, suffix: '!' }
  if (value === 'cautionary') return { pitch, suffix: '?' }
  if (value === 'auto') return { pitch, suffix: '' }
  if (value === 'enharmonic') {
    const octave = marks.startsWith(',') ? -marks.length : marks.length
    return { pitch: respell(step, sign, octave, key), suffix }
  }
  return { pitch: step + (value === 'natural' ? '' : value) + marks, suffix }
}

module.exports = { accidental }
