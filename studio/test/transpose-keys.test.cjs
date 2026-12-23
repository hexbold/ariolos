'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { parse, patchRange, editScore } = require('../edit.cjs')
const { starter } = require('../operations.cjs')
const { emptyScore } = require('../templates.cjs')
const { editBarBlock } = require('../append-bar.cjs')
const { engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { keyChanges, transposeKeyPatches } = require('../key-change.cjs')

const tone = { steps: 1, semitones: 2 }
const invalid = { code: 'invalid_edit' }
const unsupported = { code: 'unsupported_edit' }
const snapshot = async source => ({ source, ...await parse(source) })
const example = () => starter('Etüde 🎹', 'example')
const keys = async source => [...keyChanges(await snapshot(source))].map(([bar, key]) => [bar, key.key, key.mode])

async function apply(source, first, last, interval = tone) {
  const before = await snapshot(source)
  const patches = transposeKeyPatches(before, first, last, interval)
  const result = patchRange(source, patches)
  assert.deepEqual((await parse(result)).model.measures, before.model.measures)
  return result
}

test('piano · insert the inherited key, transpose a modulation, then restore the last original key', async () => {
  const source = (await example())
    .replaceAll(/\\(upper|lower)\.3/g, '\\key\tfs  \\minor $&')
    .replace('\\upper.2 |', '% 🎹 \\key c \\major \\upper.2 |\n  \\tempo "poco \\\\key c \\\\major" 4=92 \\upper.2 |')
    .replaceAll('\n', '\r\n')
  const result = await apply(source, 1, 2)
  assert.equal(result, source.replaceAll(/\\(upper|lower)\.2 \| \\/g, '\\key d \\major $&')
    .replaceAll('\\key\tfs  \\minor', '\\key\tgs  \\minor')
    .replaceAll(/\\(upper|lower)\.4/g, '\\key fs \\minor $&'))
  assert.deepEqual(await keys(result), [['1', 'c', 'major'], ['2', 'd', 'major'],
    ['3', 'gs', 'minor'], ['4', 'fs', 'minor']])
  const svg = (await engrave(result)).pages.map(p => p.svg).join('')
  for (const bar of ['2', '3', '4']) for (const staff of [0, 1])
    assert.ok(svg.includes('data-role="key_signature" data-a="m:' + bar + '/key@' + staff + '"'))
  const notes = async text => parseMidi((await playback(text)).midi).notes.map(n => [n.key, n.time, n.end])
  assert.deepEqual(await notes(result), await notes(source))
})

test('an explicit signature just after the range survives even if identical to the new key', async () => {
  const source = (await example())
    .replaceAll(/\\(upper|lower)\.2/g, '\\key f \\major $&')
    .replaceAll(/\\(upper|lower)\.3/g, '\\key  g\\major $&')
    .replaceAll(/\\(upper|lower)\.4/g, '\\key cs \\major $&')
  assert.equal(await apply(source, 1, 1), source.replaceAll('\\key f ', '\\key g '))
  assert.equal(await apply(source, 0, 1), source.replaceAll('\\key c ', '\\key d ').replaceAll('\\key f ', '\\key g '))
  // The key outside the range would require nine sharps if also moved.
  await assert.rejects(apply(source, 1, 3), /seven accidentals/)
})

test('a pickup uses the first measure index, and a range through the final bar needs no closing patch', async () => {
  const source = emptyScore('empty', 'Auftakt')
    .replace('melody.1 = { R1 }', "melody.0 = { c'4 }\nmelody.1 = { R1 }\nmelody.2 = { R2. }")
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 | \\time 3/4 \\tempo 4 = 88 \\melody.2 |')
  const down = { steps: -1, semitones: -2 }
  const pickup = await apply(source, 0, 0, down)
  assert.equal(pickup, source.replace('\\key c', '\\key bf').replace('\\melody.1', '\\key c \\major \\melody.1'))
  assert.equal(await apply(source, 1, 2, down), source.replace('\\melody.1', '\\key bf \\major \\melody.1'))
  assert.equal(await apply(source, 0, 2, down), source.replace('\\key c', '\\key bf'))
  await engrave(pickup)
})

test('a pure octave needs no edits, enharmonic intervals preserve spelling and seven signs are allowed', async () => {
  const source = (await example()).replaceAll('\\key c ', '\\key fs ')
  const before = await snapshot(source)
  for (const octaves of [-2, -1, 0, 1, 2])
    assert.deepEqual(transposeKeyPatches(before, 1, 2, { steps: 7 * octaves, semitones: 12 * octaves }), [])
  const enharmonic = await apply(source, 0, 3, { steps: 1, semitones: 0 })
  assert.equal(enharmonic, source.replaceAll('\\key fs ', '\\key gf '))
  assert.equal(await apply(source, 0, 3, { steps: 4, semitones: 7 }), source.replaceAll('\\key fs ', '\\key cs '))
  const flat = source.replaceAll('\\key fs ', '\\key gf ')
  assert.equal(await apply(flat, 0, 3, { steps: -4, semitones: -7 }), flat.replaceAll('\\key gf ', '\\key cf '))
  assert.throws(() => transposeKeyPatches(before, 0, 1, tone), /seven accidentals/)
})

test('jazz · five tonal staves move in sync and percussion remains byte-identical', async () => {
  const band = emptyScore('jazz', 'Night').replace('\\drummode { R1 }', '\\drummode { bd4 sn4 bd4 sn4 }')
  const { source } = await editBarBlock(band, { action: 'bars', operation: 'append', count: 2 })
  const result = await apply(source, 1, 1)
  assert.equal(result, source.replaceAll(/\\(?!drumPart)[A-Za-z]+\.2/g, '\\key d \\major $&')
    .replaceAll(/\\(?!drumPart)[A-Za-z]+\.3/g, '\\key c \\major $&'))
  assert.equal(result.match(/\\key d \\major/g).length, 5)
  await engrave(result)
})

test('whole score · each written key moves once in a volta, including modulations in both endings', async () => {
  const source = (await example()).replace(/\\(upper|lower)\.2 \| \\\1\.3 \| \\\1\.4 \|/g,
    '\\repeat volta 2 { \\key f \\major \\$1.2 | } \\alternative { { \\key e \\minor \\$1.3 | } { \\key a \\major \\$1.4 | } }')
    .replace('\\upper.3 |', '% 🎹 } \\key g \\major \\upper.3 |\n    \\tempo 4=88 \\upper.3 |')
    .replaceAll('\n', '\r\n')
  const projected = await apply(source, 0, 3)
  assert.equal(projected, source.replaceAll('\\key c \\major', '\\key d \\major')
    .replaceAll('\\key f \\major', '\\key g \\major').replaceAll('\\key e \\minor', '\\key fs \\minor')
    .replaceAll('\\key a \\major', '\\key b \\major'))
  const result = await editScore(source, { action: 'transposeBars', bar: '1', endBar: '4', targetKey: 'd' })
  assert.equal(result.source.slice(result.source.indexOf('upper = {')), projected.slice(projected.indexOf('upper = {')))
  assert.deepEqual(await keys(result.source), [['1', 'd', 'major'], ['2', 'g', 'major'],
    ['3', 'fs', 'minor'], ['4', 'b', 'major']])
  const svg = (await engrave(result.source)).pages.map(p => p.svg).join('')
  assert.match(svg, /data-role="volta"/)
  for (const bar of ['2', '3', '4']) for (const staff of [0, 1])
    assert.ok(svg.includes('data-role="key_signature" data-a="m:' + bar + '/key@' + staff + '"'))
  const notes = async text => {
    const { midi, bar_map } = await playback(text)
    assert.deepEqual(bar_map.bars.map(b => b.n), [1, 2, 3, 2, 4])
    return parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
  }
  const before = await notes(source)
  assert.ok(before.length > 0)
  assert.deepEqual(await notes(result.source), before.map(([key, time, end]) => [key + 2, time, end]))
  await assert.rejects(apply(source.replaceAll('\\key a \\major', '\\key cs \\major'), 0, 3), /seven accidentals/)
})

test('repeated scores require the entire written range and matching non-nested wrappers on every staff', async () => {
  const source = (await example())
    .replace(/\\(upper|lower)\.1 \| \\\1\.2 \|/g, '\\repeat volta 3 { $& }')
    .replace(/\\(upper|lower)\.4 \|/g, '\\repeat volta 2 { \\key a \\minor $& }')
  const before = await snapshot(source)
  const patches = transposeKeyPatches(before, 0, 3, tone)
  assert.equal(patches.length, 4)
  assert.ok(patches.every(p => p.end > p.start))
  assert.equal(patchRange(source, patches), source.replaceAll('\\key c ', '\\key d ').replaceAll('\\key a ', '\\key b '))
  for (const [first, last] of [[0, 1], [1, 3], [2, 2], [3, 3]])
    assert.throws(() => transposeKeyPatches(before, first, last, tone), unsupported)
  for (const score of [
    source.replace('\\repeat volta 3', '\\repeat volta 2'),
    source.replace('\\key a \\minor', '\\key d \\minor'),
    source.replaceAll(/\\(upper|lower)\.2 \|/g, '\\repeat volta 2 { $& }'),
  ]) await assert.rejects(apply(score, 0, 3), unsupported)
})

test('reject independent, embedded, missing, ambiguous or non-linear signatures', async () => {
  const source = await example()
  for (const score of [
    source.replace('\\key c \\major', '\\key a \\minor'),
    source.replaceAll('\\key c \\major', '\\key d \\dorian'),
    source.replaceAll('\\key c \\major ', ''),
    source.replace('\\upper.3', '\\key a \\minor \\upper.3'),
    source.replaceAll(/\\(upper|lower)\.2/g, '\\key f \\major \\key c \\minor $&'),
    source.replace('upper.2 = { ', 'upper.2 = { \\key a \\minor '),
    source.replaceAll(/\\(upper|lower)\.3 \|/g, '\\repeat volta 2 { $& }'),
  ]) await assert.rejects(apply(score, 1, 2), unsupported)
  const current = await snapshot(source)
  for (const mismatch of [{ locations: new Map() }, { source: source.replace('\\upper.2', '\\upper.3') }])
    assert.throws(() => transposeKeyPatches({ ...current, ...mismatch }, 1, 2, tone), unsupported)
})

test('require an inclusive measure range and a fixed interval on both axes', async () => {
  const original = await snapshot(await example())
  for (const [first, last] of [[-1, 1], [1, 0], [1, 4], ['1', 2], [1, 2.5]])
    assert.throws(() => transposeKeyPatches(original, first, last, tone), invalid)
  for (const interval of [null, {}, { steps: 1 }, { steps: 1, semitones: -1 }, { steps: 0, semitones: '2' },
    { steps: 15, semitones: 24 }, { steps: 14, semitones: 25 }])
    assert.throws(() => transposeKeyPatches(original, 1, 2, interval), invalid)
})
