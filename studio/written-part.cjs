'use strict'

const { EngineError, check } = require('./engine.cjs')
const { parse, eventsInBar, checkPitch, marks, patchRange } = require('./edit.cjs')
const { transposeMusicPatches } = require('./transpose-music.cjs')
const { fixedPitch } = require('./interval.cjs')
const { validKey } = require('./score-settings.cjs')
const { keySignatures } = require('./key-change.cjs')
const { writtenInterval } = require('./renderer/written.js')

function interval(written, inverse) {
  const value = writtenInterval(written)
  if (!value || typeof inverse !== 'boolean')
    throw new EngineError('invalid_edit', 'Choose a written part transposition.')
  return inverse ? { steps: -value.steps, semitones: -value.semitones } : value
}

function unsupported() {
  throw new EngineError('unsupported_edit', 'Edit this passage in score.ly before transposing the part.')
}

function concertPitch(pitch, written) {
  checkPitch(pitch)
  const [, step, sign, marks] = /^([a-g])([sf]*)([',]*)$/.exec(pitch)
  const alter = sign[0] === 'f' ? -sign.length : sign.length
  const octave = 3 + (marks[0] === ',' ? -marks.length : marks.length)
  return fixedPitch({ step, alter, octave }, interval(written, true))
}

function tonic(key, shift, mode) {
  const valid = value => mode ? validKey(value, mode) : validKey(value, 'major') || validKey(value, 'minor')
  if (valid(key)) {
    const alter = key[1] === 's' ? 1 : key[1] === 'f' ? -1 : 0
    const target = fixedPitch({ step: key[0], alter }, shift)
    if (valid(target)) return target
  }
  throw new EngineError('invalid_edit', 'Choose a major or minor key with up to seven accidentals.')
}

function concertKey(key, written) {
  return tonic(key, interval(written, true))
}

// Work on the already isolated staff. One snapshot supplies all locations,
// so changing the first key never invalidates a later note or chord symbol.
async function writtenPart(source, written, { signal, inverse = false } = {}) {
  const shift = interval(written, inverse)
  const { model, locations } = await parse(source, signal)
  const keys = model.streams.length === 1 && keySignatures({ source, model, locations })
  if (!keys?.length)
    throw new EngineError('unsupported_edit', 'Choose one pitched staff with explicit major or minor keys.')
  const patches = keys.map(({ key, mode, keySpan: [start, end] }) =>
    ({ start, end, text: tonic(key, shift, mode) }))

  const music = transposeMusicPatches({ source, model, locations, eventsInBar, checkPitch, marks, isolatedPart: true },
    0, model.measures.length - 1, { ...shift, includeHarmony: true })
  const result = patchRange(source, patches.concat(music))
  const verdict = await check(result, { signal })
  if (!verdict.parsed || !verdict.engravable || verdict.errors.length) unsupported()
  return result
}

module.exports = { writtenPart, concertPitch, concertKey }
