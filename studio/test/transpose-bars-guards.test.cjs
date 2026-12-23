'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { previewEdit } = require('../session.cjs')
const { engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const symbol = text => '^\\markup { \\bold "' + text + '" }'
const request = { action: 'transposeBars', bar: '1' }
const key = (bar, from, key, mode = 'major', outside = false) => ({ bar, from, key, mode, outside })

function score(bars, signatures = {}) {
  const command = name => '\\key ' + name + ' '
  const definitions = bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' } % 🎶 \\key c \\major')
  const order = bars.map((_, i) => {
    const change = i && signatures[i + 1] ? command(signatures[i + 1]) : ''
    return change + '\\melody.' + (i + 1) + ' |'
  })
  return emptyScore('empty', 'Passage')
    .replace('\\key c \\major ', command(signatures[1] || 'c \\major'))
    .replace('melody.1 = { R1 }', definitions.join('\n'))
    .replace('\\melody.1 |', order.join(' '))
    .replaceAll('\n', '\r\n')
}

test('leading invisible rests never become the new selection', async () => {
  for (const [music, index] of [["s2 c'2", 1], ["<< { s1 } \\\\ { s4 b2. } >>", 2]]) {
    const { focus } = await previewEdit(score([music]), { ...request, targetKey: 'd' })
    assert.deepEqual(focus, { stream: 'melody', bar: '1', index, head: 0 })
  }
})

async function preview(source, change, expected, summary) {
  const focus = { stream: 'melody', bar: change.bar, index: 0, head: 0 }
  assert.deepEqual(await previewEdit(source, change), { source: expected, focus, summary })
  const result = await previewEdit(source, change, { pages: true })
  assert.deepEqual(Object.keys(result).sort(), ['focus', 'pages', 'summary'])
  assert.deepEqual(result.focus, focus)
  assert.deepEqual(result.summary, summary)
  const { pages } = await engrave(expected)
  assert.ok(pages.length)
  assert.deepEqual(result.pages, pages.map(({ svg, measures, anchors }) => ({ svg, measures, anchors })))
  return result.pages.map(page => page.svg).join('')
}

async function notes(source) {
  const { midi, bar_map } = await playback(source)
  return parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
}

test('transposeBars preview rejects partial scope, ambiguous requests and invalid distances before rendering', async () => {
  const source = score(["c'1", "g'1"])
  const target = { ...request, targetKey: 'd' }
  const fixed = { ...request, steps: -2, semitones: -3 }
  const invalid = [
    { bar: 1 }, { bar: '0' }, { bar: undefined }, { endBar: null }, { endBar: 2 },
    { bar: '2', endBar: '1' }, { endBar: '3' }, { stream: 'melody' }, { streams: ['melody'] },
    { part: 'melody' }, { voice: 1 }, { index: 0 }, { head: 0 }, { end: { bar: '2', index: 0 } },
    { scope: 'staff' }, { written: 'bb', part: 'melody' }, { harmonies: true },
    { includeHarmony: null }, { includeHarmony: 1 }, { includeHarmony: 'false' },
    { direction: 'nearest' }, { direction: null }, { targetKey: 'c' }, { targetKey: 'D' },
    { targetKey: 'gs' }, { targetKey: null }, { targetKey: 'g \\major' },
    { steps: 1 }, { semitones: 2 }, { steps: 1, semitones: 2 },
  ].map(fields => ({ ...target, ...fields }))
  invalid.push(request, { ...request, steps: -2 }, { ...request, semitones: -3 },
    { ...fixed, direction: 'down' }, { ...fixed, steps: 0, semitones: 0 },
    { ...fixed, steps: -15 }, { ...fixed, semitones: -25 }, { ...fixed, semitones: 3 },
    { ...fixed, steps: -2.5 }, { ...fixed, semitones: '-3' })
  for (const change of invalid) {
    await assert.rejects(previewEdit(source, change, { pages: true }), { code: 'invalid_edit' }, JSON.stringify(change))
  }
})

test('an octave in the same key retains the signature and the sole selected bar when endBar is omitted', async () => {
  const piece = pitch => score(["g'1", pitch + '1' + symbol('G/B'), 'g1'], { 1: 'g \\major' })
  const source = piece("b'")
  for (const [direction, steps, semitones, pitch] of [['up', 7, 12, "b''"], ['down', -7, -12, 'b']]) {
    await preview(source, { ...request, bar: '2', targetKey: 'g', direction }, piece(pitch), {
      steps, semitones, includeHarmony: true, changes: [key('2', 'g', 'g')],
    })
  }
  await assert.rejects(previewEdit(source, { ...request, bar: '2', targetKey: 'g', direction: 'closest' }),
    { code: 'invalid_edit' })
})

test('a descending minor third rewrites the opening tonic and restores C at the first unselected bar', async () => {
  const source = score(["<c' e'>2" + symbol('C/E') + " g'2", "b'1", "c'1"])
  const expected = score(["<a cs'>2" + symbol('C/E') + " e'2", "gs'1", "c'1"],
    { 1: 'a \\major', 3: 'c \\major' })
  const change = { ...request, endBar: '2', steps: -2, semitones: -3, includeHarmony: false }
  const svg = await preview(source, change, expected, {
    steps: -2, semitones: -3, includeHarmony: false,
    changes: [key('1', 'c', 'a'), key('3', 'c', 'c', 'major', true)],
  })
  assert.match(svg, /aria-label="C\/E"/)
  assert.deepEqual(await notes(expected), (await notes(source)).map(([k, t, e]) => [t < 5 ? k - 3 : k, t, e]))
})

test('F sharp to G flat is a real spelling change at zero semitones, including slash bass', async () => {
  const source = score(["fs'4" + symbol('F#maj7/A#') + " as'4 cs''4 es''4", "fs'1"], { 1: 'fs \\major' })
  const expected = score(["gf'4" + symbol('Gbmaj7/Bb') + " bf'4 df''4 f''4", "fs'1"],
    { 1: 'gf \\major', 2: 'fs \\major' })
  const svg = await preview(source, { ...request, targetKey: 'gf' }, expected, {
    steps: 1, semitones: 0, includeHarmony: true,
    changes: [key('1', 'fs', 'gf'), key('2', 'fs', 'fs', 'major', true)],
  })
  assert.match(svg, /aria-label="Gbmaj7\/Bb"/)
  assert.deepEqual(await notes(expected), await notes(source))
})

test('preview reports a mode change on the same tonic, then restores the last inherited key', async () => {
  const source = score(["c'1", 'r1', "g'2 bf'2", "g'2 b'2", "g'1"],
    { 3: 'g \\minor', 4: 'g \\major' })
  const expected = score(["c'1", 'r1', "a'2 c''2", "a'2 cs''2", "g'1"],
    { 2: 'd \\major', 3: 'a \\minor', 4: 'a \\major', 5: 'g \\major' })
  await preview(source, { ...request, bar: '2', endBar: '4', targetKey: 'd' }, expected, {
    steps: 1, semitones: 2, includeHarmony: true,
    changes: [key('2', 'c', 'd'), key('3', 'g', 'a', 'minor'), key('4', 'g', 'a'),
      key('5', 'g', 'g', 'major', true)],
  })
})

test('an explicit following key remains in place and the final bar has no synthetic restoration', async () => {
  const source = score(["c'1", "e'1", "a'1"], { 3: 'a \\minor' })
  await preview(source, { ...request, bar: '2', targetKey: 'd' },
    score(["c'1", "fs'1", "a'1"], { 2: 'd \\major', 3: 'a \\minor' }), {
      steps: 1, semitones: 2, includeHarmony: true,
      changes: [key('2', 'c', 'd'), key('3', 'a', 'a', 'minor', true)],
    })
  await preview(source, { ...request, bar: '3', targetKey: 'b' },
    score(["c'1", "e'1", "b'1"], { 3: 'b \\minor' }), {
      steps: 1, semitones: 2, includeHarmony: true, changes: [key('3', 'a', 'b', 'minor')],
    })
})

test('a later unspellable modulation, non-major/minor mode or differing staff signatures blocks the preview', async () => {
  const change = { ...request, targetKey: 'd' }
  const sharp = score(["c'1", "fs'1"], { 2: 'fs \\major' })
  await assert.rejects(previewEdit(sharp, { ...change, endBar: '2' }), { code: 'invalid_edit' })
  await assert.rejects(previewEdit(score(["c'1"], { 1: 'c \\dorian' }), change), { code: 'unsupported_edit' })
  const piano = emptyScore('piano', 'Duo').replace('R1', "c'1").replace('\\key c', '\\key g')
  await assert.rejects(previewEdit(piano, change), { code: 'unsupported_edit' })
})
