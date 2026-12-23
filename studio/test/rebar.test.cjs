'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { parse, eventsInBar } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { rebarVoice } = require('../rebar.cjs')

const point = (bar, index = 0) => ({ bar, index })
const refusal = { code: 'unsupported_edit', message: 'Edit this passage in score.ly before rebarring.' }
const score = (meter, bars) => emptyScore('empty', 'Étude 🎵').replace('4/4', meter)
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')

async function fixture(music, meter = '4/4', onsets = []) {
  const source = score(meter, music)
  const { model, locations } = await parse(source)
  const bars = model.measures.map((m, i) => eventsInBar(source, locations, m, 'melody', i, {}).map((e, j) => {
    if (!e) return e
    // Only the supplied source spans simulate the caller's verified marks.
    const onsetMarks = onsets[i]?.[j]
    const end = e.end + (onsetMarks?.length ?? 0)
    if (onsetMarks) assert.equal(source.slice(e.end, end), onsetMarks)
    const tail = e.data.tied ? /^[ \t]*-?~/.exec(source.slice(end))?.[0] : ''
    return { ...e, onsetMarks, markedEnd: end + tail.length }
  }))
  return { source, bars }
}

async function transform(music, meter, trimEnd = false, previous = '4/4', onsets) {
  const input = await fixture(music, previous, onsets)
  const [num, den] = meter.split('/').map(Number)
  const result = rebarVoice({ ...input, length: 512 * num / den, trimEnd })
  assert.deepEqual((await check(input.source)).errors, [])
  if (result.music.length) {
    const output = score(meter, result.music)
    assert.deepEqual((await check(output)).errors, [])
    const { pages } = await engrave(output)
    assert.ok(pages.length)
    const { parseMidi } = await import('../renderer/player-midi.js')
    async function sounds(text) {
      // Round the native floating-point seconds back to 960 PPQ at 96 bpm.
      const time = seconds => Math.round(seconds * 960 * 96 / 60)
      const notes = parseMidi((await playback(text)).midi).notes
      return notes.map(n => [n.key, time(n.time), time(n.end), n.velocity])
    }
    assert.deepEqual(await sounds(output), await sounds(input.source))
  }
  return result
}

test('new barlines can split several notes and put the following attack into a later bar', async () => {
  const result = await transform(["c'4. d'4. e'4", "f'2 g'2"], '5/8')
  assert.deepEqual(result, {
    music: ["c'4. d'4~", "d'8 e'4 f'4~", "f'4 g'4.~", "g'8 r2"],
    positions: [[point(0), point(0, 1), point(1, 1)], [point(1, 2), point(2, 1)]],
    ties: 3,
  })
  const one = await transform(["c'1"], '5/8')
  assert.deepEqual(one.music, ["c'2~ c'8~", "c'4. r4"])
  assert.equal(one.ties, 2)
  assert.deepEqual((await transform(["c'1"], '7/16')).music, ["c'4..~", "c'4..~", "c'8 r16 r4"])
})

test('existing ties retain their target, continuation chords do not repeat forced accidentals', async () => {
  const chord = await transform(["<c'! e'? g'>1~", "<c' e' g'>2 r2"], '3/4')
  assert.deepEqual(chord, {
    music: ["<c'! e'? g'>2.~", "<c' e' g'>4~ <c' e' g'>2", 'R2.'],
    positions: [[point(0)], [point(1, 1), point(2)]],
    ties: 1,
  })
  const neutral = await transform(["c'1 -~", "c'2 d'2"], '3/4')
  assert.deepEqual(neutral.music, ["c'2.~", "c'4 -~ c'2", "d'2 r4"])
  assert.equal(neutral.ties, 1)
  const unchanged = await transform(["<  ef'  g' > 2. r4"], '4/4')
  assert.equal(unchanged.music[0], "<  ef'  g' > 2. r4")
  assert.equal(unchanged.ties, 0)
})

test('keep checked post-events on the attack, including when a previous tie moves to the last fragment', async () => {
  const signs = '-1\\p->^  "doux 🎵 \\"poco\\"" '
  const next = '_"chanté"\\mf--'
  const result = await transform(["c'1" + signs + "-~", "c'4 <d' f'>2." + next],
    '5/8', true, '4/4', [[signs], ['', next]])
  assert.deepEqual(result, {
    music: ["c'2" + signs + "~ c'8~", "c'4.-~ c'4", "<d' f'>2" + next + "~ <d' f'>8~", "<d' f'>8 r2"],
    positions: [[point(0)], [point(1, 1), point(2)]], ties: 4,
  })
})

test('preserve shortening articulations on intact attacks, including notes in a later bar', async () => {
  const signs = ['-.', '-!', '-^', '-_']
  const music = ["c'4-. d'4-! e'4-^ f'4-_"]
  const result = await transform(music, '3/4', false, '4/4', [signs])
  assert.deepEqual(result.music, ["c'4-. d'4-! e'4-^", "f'4-_ r2"])
  assert.equal(result.ties, 0)
  for (const sign of signs) {
    const input = await fixture(["c'1" + sign], '4/4', [[sign]])
    assert.throws(() => rebarVoice({ ...input, length: 384 }), refusal, sign)
  }
})

test('keep verified slurs and dynamic spans on the original note onsets, never a continuation', async () => {
  const music = ["c'2\\p\\<( d'2\\f)", "e'2\\( f'2\\)"]
  const result = await transform(music, '3/4', false, '4/4', [['\\p\\<(', '\\f)'], ['\\(', '\\)']])
  assert.deepEqual(result.music, ["c'2\\p\\<( d'4\\f)~", "d'4 e'2\\(", "f'2\\) r4"])
  assert.equal(result.ties, 1)
  const ramp = await transform(["c'1\\p\\<", "d'4 e'4 f'2\\!"], '3/4', false, '4/4',
    [['\\p\\<'], ['', '', '\\!']])
  assert.deepEqual(ramp.music, ["c'2.\\p\\<~", "c'4 d'4 e'4", "f'2\\! r4"])
})

test('reject mismatched onset spans, marks on rests, chord fingering, playback instructions and special signs', async () => {
  const input = await fixture(["c'1\\p"], '4/4', [['\\p']])
  for (const onsetMarks of [undefined, '', '\\f', '\\p ', 4, null]) {
    const event = { ...input.bars[0][0], onsetMarks }
    assert.throws(() => rebarVoice({ ...input, bars: [[event]], length: 384 }), refusal)
  }
  for (const [head, sign] of [['r1', '\\p'], ['R1', '^"silence"'], ["<c' e'>1", '-1'],
    ...['\\trill', '\\fermata', '\\glissando', '^"poco rit."', '_"ACCEL."', '^"rallentando"',
      '^\\markup { dolce }'].map(sign => ["c'1", sign])]) {
    const marked = await fixture([head + sign], '4/4', [[sign]])
    assert.throws(() => rebarVoice({ ...marked, length: 384, trimEnd: true }), refusal, head + sign)
  }
})

test('trim only terminal silence and keep addresses for rests that still have time in the final bar', async () => {
  const original = ["c'4 r4 r2", 'R1']
  const trimmed = await transform(original, '3/4', true)
  assert.deepEqual(trimmed, {
    music: ["c'4 r4 r4"], positions: [[point(0), point(0, 1), point(0, 2)], [null]], ties: 0,
  })
  const kept = await transform(original, '3/4')
  assert.deepEqual(kept.music, ["c'4 r4 r4", 'R2.', 'R2.'])
  assert.deepEqual(kept.positions[1], [point(1)])
  const middle = await transform(["r4 r4 c'2", 'R1', "e'1"], '3/4', true)
  assert.deepEqual(middle.music, ["r4 r4 c'4~", "c'4 r2", "r2 e'4~", "e'2."])
  assert.deepEqual(middle.positions[1], [point(1, 1)])
  const short = await transform(["c'4 r4 r4 r4"], '2/4', true)
  assert.deepEqual(short.positions, [[point(0), point(0, 1), null, null]])
  assert.deepEqual((await transform(["c'1"], '5/4', true)).music, ["c'1 r4"])
})

test('scaled, double-whole and consecutive unmarked rests collapse to a single full-bar rest', async () => {
  const silent = ['r4 r2 r4', 'R1']
  assert.deepEqual(await transform(silent, '5/4', true), {
    music: [], positions: [[null, null, null], [null]], ties: 0,
  })
  const full = await transform(silent, '2/1')
  assert.deepEqual(full.music, ['R\\breve'])
  assert.deepEqual(full.positions, [[point(0), point(0), point(0)], [point(0)]])
  const mixed = await transform(['R1*5/4', "r4 f'1"], '3/4', false, '5/4')
  assert.deepEqual(mixed.music, ['R2.', 'R2.', "f'2.~", "f'4 r2"])
  const irregular = await transform(['R\\breve', "r1 c'1"], '5/4', true, '2/1')
  assert.deepEqual(irregular.music, ['R1*5/4', 'R1*5/4', "r2 c'2.~", "c'4 r1"])
})

test('a thirteen-tick fragment has an exact spelling even though greedy rounding leaves one tick', async () => {
  const source = ["c'128.. d'64 e'32. f'128 g'128.. a'128."]
  const result = await transform(source, '7/128', false, '7/64')
  assert.deepEqual(result.music, ["c'128.. d'64 e'128..~ e'128.~", "e'128..~ e'128 f'128 g'128.. a'128."])
  assert.equal(result.ties, 3)
  assert.deepEqual(result.positions[0][3], point(1, 2))
  const impossible = await fixture(["c'128.. d'128.. e'128."], '5/128')
  assert.throws(() => rebarVoice({ ...impossible, length: 4 }), refusal)
})

test('reject unsupported source rather than dropping signs, text, inline commands or ambiguous notes', async () => {
  for (const music of ["c'2-. d'2", "c'1\\p", "c'4 r2.\\fermata", "c'4 r2.^\"silence\"",
    "c'8[ d'8] e'2.", "c'8\\noBeam d'8 r2.", "c'2 \\clef bass d2", "c'2 \\breathe d'2",
    "c'2\\glissando e'2", "c'2( e'2)", "<c'-1 e'-3>1", "<c'~ e'>2 <c' f'>2",
    "c'1:32", "\\tuplet 3/2 { c'8 d'8 e'8 } g'2.", "\\grace { c'8 } d'1",
    "<< { c'1 } \\\\ { b2 a2 } >>", "s4 c'2.", "c'2~ e'2", "c'1~"]) {
    const input = await fixture([music])
    assert.throws(() => rebarVoice({ ...input, length: 384, trimEnd: true }), refusal, music)
  }
  const input = await fixture(["c'4 d'4 e'2"])
  for (const length of [0, -4, 3, 5, NaN, 384.5, '384'])
    assert.throws(() => rebarVoice({ ...input, length }), refusal)
  for (const change of ["d'4 % x", "d'8", "d'4\\p"])
    assert.throws(() => rebarVoice({ ...input, source: input.source.replace("d'4", change), length: 384 }), refusal)
  const between = await fixture(["c'4    d'4 e'2"])
  assert.throws(() => rebarVoice({ ...between, source: between.source.replace('    ', ' %x '), length: 384 }), refusal)
})
