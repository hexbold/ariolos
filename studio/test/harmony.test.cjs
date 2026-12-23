'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { parseHarmony, transposeHarmony } = require('../renderer/harmony.js')
const { emptyScore } = require('../templates.cjs')
const { engrave } = require('../engine.cjs')

test('the renderer and CLI share printable root, extension and slash bass spellings', async () => {
  const renderer = await import('../renderer/harmony.js')
  assert.equal(renderer.parseHarmony, parseHarmony)
  assert.equal(renderer.transposeHarmony, transposeHarmony)
  for (const [text, root, quality, bass = ''] of [
    ['Cmaj7/E', 'C', 'maj7', 'E'], ['Dm7', 'D', 'm7'],
    ['f♯7(♭9)', 'F#', '7(b9)'], ['B♭13', 'Bb', '13'],
    [' c♯maj7 / e♭ ', 'C#', 'maj7', 'Eb'], ['h7/f#', 'B', '7', 'F#'],
    ['B/h', 'B', '', 'B'], ['bb', 'Bb', ''], ['G7sus4', 'G', '7sus4'],
    ['C6/9', 'C', '6/9'], ['Cm6/9/Bb', 'C', 'm6/9', 'Bb'],
    ['Aø7', 'A', 'ø7'], ['Em7b5', 'E', 'm7b5'], ['Cm(maj7)', 'C', 'm(maj7)'],
    ['G7(♭9, ♯11)/a♭', 'G', '7(b9,#11)', 'Ab'],
  ]) {
    const value = root + quality + (bass ? '/' + bass : '')
    const parsed = parseHarmony(text)
    assert.deepEqual(parsed, { root, quality, bass, value }, text)
    assert.deepEqual(parseHarmony(value), parsed)
  }
})

test('the common minor, major, suspended, augmented, diminished and altered forms round trip', () => {
  for (const quality of ['', '5', '6', '7', '9', '11', '13', '69', 'm6', 'min7', '-7', 'mM7', 'mMaj7',
    'maj7', 'M9', 'Δ', 'Δ7', 'mΔ7', 'dim', 'dim7', '°7', 'o7', 'ø', 'aug', '+', '+7', '7+',
    'sus', 'sus2', 'sus4', '9sus4', 'add9', 'add#11', '7alt', '7#9b13', '7(b9#11)',
    '7(b9)(#11)', 'maj7(#11)', '7(no3)', 'm9omit5']) {
    const value = 'D' + quality + '/F#'
    assert.deepEqual(parseHarmony(value), { root: 'D', quality, bass: 'F#', value })
    assert.equal(transposeHarmony(value, 3, true), 'F' + quality + '/A')
  }
})

test('no-chord is distinct from an empty field and stays fixed under transposition', () => {
  for (const text of ['NC', 'N.C.', 'n.c', ' nc ']) {
    assert.deepEqual(parseHarmony(text), { root: '', quality: '', bass: '', value: 'N.C.' })
    assert.equal(transposeHarmony(text, -5), 'N.C.')
  }
})

test('signed intervals move both pitch classes while preserving the original extension', () => {
  assert.equal(transposeHarmony('Cmaj7/E', 1), 'C#maj7/F')
  assert.equal(transposeHarmony('Cmaj7/E', 1, true), 'Dbmaj7/F')
  assert.equal(transposeHarmony('f♯7(♭9)/h', 2, true), 'Ab7(b9)/Db')
  assert.equal(transposeHarmony('Bb13/F', -1), 'A13/E')
  assert.equal(transposeHarmony('hø7', 1), 'Cø7')
  assert.equal(transposeHarmony('C6/9/E', -14, true), 'Bb6/9/D')
  assert.equal(transposeHarmony('c♭m7♭5/e♯', 12), 'Cbm7b5/E#')
  assert.equal(transposeHarmony('B#7/Cb', -1), 'B7/A#')
  for (const root of 'C C# D D# E F F# G G# A A# B'.split(' ')) {
    const original = root + '7(b9,#11)/A'
    for (let n = -24; n <= 24; n++)
      assert.equal(transposeHarmony(transposeHarmony(original, n, true), -n), original)
  }
})

test('arbitrary text, incomplete alterations, invalid basses and notation commands are rejected', () => {
  for (const text of [
    null, undefined, {}, 1, [], '', ' ', 'Harmonie', 'Coda', 'C major', 'Adagio', 'C D', 'NC/B',
    'm7b5', 'Cmaj0', 'C99', 'C##5', 'Bbb', 'C/', 'C/G7', 'Dm7/A/H', 'C6/8', 'G7/Bb9',
    'C7(', 'C7()', 'C7((b9))', 'C7(#5,)', 'C7(b9,b9)', 'C7(b9)#', 'C7b9b9', 'C7(add)',
    'D\n', '\tDm', 'C\u2028', 'C\u202e', 'F\u0000', 'C\ud800', 'C' + ' '.repeat(64),
    'C7 %', 'C7" } \\bar "|.', 'C7\\markup', 'G7#(display 1)', 'B<script>', 'C|D',
  ]) {
    assert.equal(parseHarmony(text), null, String(text))
    assert.equal(transposeHarmony(text, 1), null)
  }
  for (const shift of [null, 1.5, '2', NaN, Infinity, Number.MAX_SAFE_INTEGER + 1])
    assert.equal(transposeHarmony('Dm7', shift), null)
  assert.equal(transposeHarmony('Dm7', 1, 'b'), null)
  const long = 'C7add2add4add6add9add11add13add#2add#4add#6add#9add#11add#13#9/E'
  assert.equal(parseHarmony(long).value.length, 64)
  assert.equal(transposeHarmony(long, 1), null)
})

test('native bold text prints the canonical accidentals as glyphs rather than gaps', async () => {
  const typed = 'C♯maj7/E♭'
  const printed = parseHarmony(typed).value
  assert.equal(printed, 'C#maj7/Eb')
  const bold = value => '^\\markup { \\bold "' + value + '" }'
  const score = emptyScore('empty', 'Chords').replace('R1', "c'2" + bold(printed) + " d'2" + bold(typed))
  const { pages, warnings } = await engrave(score)
  const groups = [...pages[0].svg.matchAll(/<g data-role="text"[^>]+aria-label="([^"]+)"[^>]*>(.*?)<\/g>/g)]
  assert.deepEqual(groups.map(g => g[1]), [printed, typed])
  const counts = groups.map(g => g[2].match(/<use href="#tb\w+"/g).length)
  assert.equal(counts[0], printed.length)
  // Allow future fonts that support the two Unicode signs as well.
  if (warnings.some(w => w.code === 'text.missing')) assert.equal(counts[1], typed.length - 2)
  else assert.equal(counts[1], typed.length)
})
