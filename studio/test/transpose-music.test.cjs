'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { parse, eventsInBar, marks, checkPitch, contexts, patchRange, editScore } = require('../edit.cjs')
const { transposeMusicPatches } = require('../transpose-music.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const up = { steps: 1, semitones: 2, includeHarmony: false }
const invalid = { code: 'invalid_edit' }, unsupported = { code: 'unsupported_edit' }
const voices = (...parts) => '<< ' + parts.map(part => '{ ' + part + ' }').join(' \\\\ ') + ' >>'
const piece = (...bars) => emptyScore('empty', 'Töne 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + " } % 🎶 c'4 d'4 <e' g'>2~").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')

async function snapshot(source) {
  return { source, ...await parse(source), eventsInBar, marks, checkPitch, contexts }
}
async function transpose(source, interval = up, first = 0, last) {
  const context = await snapshot(source)
  const patches = transposeMusicPatches(context, first, last ?? context.model.measures.length - 1, interval)
  return patchRange(source, patches)
}
async function render(source) {
  const [verdict, { pages }, { midi, bar_map }] = await Promise.all([check(source), engrave(source), playback(source)])
  assert.deepEqual(verdict.errors, [])
  const { notes } = parseMidi(midi, bar_map)
  return { notes, bars: bar_map.bars, anchors: pages.flatMap(p => p.anchors), svg: pages.map(p => p.svg).join('') }
}
async function verify(source, expected, interval = up, first = 0, last) {
  const result = await transpose(source, interval, first, last)
  assert.equal(result, expected)
  const [before, after] = await Promise.all([render(source), render(result)])
  assert.deepEqual(after.bars, before.bars)
  const moved = before.bars.filter(b => b.measure >= first && (last == null || b.measure <= last))
  assert.deepEqual(after.notes, before.notes.map(n => !n.drum &&
    moved.some(b => n.time >= b.seconds - 1e-6 && n.time < b.end_seconds - 1e-6)
    ? { ...n, key: n.key + interval.semitones } : n))
  return after
}

test('all pitched parts move together while percussion, assembly commands and comments remain literal', async () => {
  const jazz = notes => emptyScore('jazz', 'Band 🎷')
    .replace(/(trumpetPart|tenorSax|upper|lower|bassPart)\.1 = \{ R1 \}/g,
      (_, name) => name + '.1 = { ' + notes[name] + " } % c'4 🎺")
    .replace('\\drummode { R1 }', '\\drummode { <bd hh>4 hh4 <sn hh>4 hho4 }')
  const original = jazz({ trumpetPart: "c''2 d''2", tenorSax: "bf'1", upper: "<g' b'>2 r2",
    lower: 'c2 g2', bassPart: 'c4 d4 e4 f4' })
  const expected = jazz({ trumpetPart: "d''2 e''2", tenorSax: "c''1", upper: "<a' cs''>2 r2",
    lower: 'd2 a2', bassPart: 'd4 e4 fs4 g4' })
  const { notes } = await verify(original, expected)
  assert.equal(notes.filter(n => n.channel === 9 && n.drum).length, 6)
})

test('only the chosen bars move, with a reordered partial tie, another tied voice and a spacer', async () => {
  const range = (x, y) => piece("g'2~ g'2", x, y, "e'1").replace('\\melody.3 |', '\\key g \\major \\melody.3 |')
  const from = range(voices("c''2 <e''~ g''>2", "g'1~"), voices("<b' e''>2 g''2", "g'2 s2"))
  const to = range(voices("d''2 <fs''~ a''>2", "a'1~"), voices("<cs'' fs''>2 a''2", "a'2 s2"))
  const { anchors } = await verify(from, to, up, 1, 2)
  assert.deepEqual(anchors.filter(a => a.role === 'tie').map(a => a.a).sort(),
    ['n:melody.1:0/t0', 'n:melody.2:1/t0', 'n:melody.2:2/t0'])
  assert.equal(await transpose(to, { ...up, steps: -1, semitones: -2 }, 1, 2), from)
})

test('graces, chord digits, tuplet members, alternate tremolo and clef changes keep their source paths around a tempo', async () => {
  const from = piece("c'4 \\tempo \"Andante\" 4=89 \\grace { b16 c'16 } <e'!-1 g'?-3>4-.\\p \\tuplet 3/2 { d'4 e'4 f'4 }",
    "\\repeat tremolo 8 { c'16 e'16 }", "c'2 \\clef alto e'2")
  const to = piece("d'4 \\tempo \"Andante\" 4=89 \\grace { cs'16 d'16 } <fs'!-1 a'?-3>4-.\\p \\tuplet 3/2 { e'4 fs'4 g'4 }",
    "\\repeat tremolo 8 { d'16 fs'16 }", "d'2 \\clef alto fs'2")
  const { anchors, svg } = await verify(from, to)
  assert.match(svg, /data-role="tempo" data-a="m:1\/tempo\.0"/)
  assert.ok(anchors.some(a => a.a === 'n:melody.1:3/h1'))
})

test('a grace in voice two and a tempo in voice one use their own native child positions', async () => {
  const from = piece(voices("c''2 \\tempo 4=89 <e'' g''>2", "b2 \\grace { c'16 d'16 } e'2"))
  const to = piece(voices("d''2 \\tempo 4=89 <fs'' a''>2", "cs'2 \\grace { d'16 e'16 } fs'2"))
  const { svg } = await verify(from, to)
  assert.match(svg, /data-role="tempo" data-a="m:1\/tempo\.0"/)
  const short = piece(voices("c''2 \\tempo 4=89 e''2", "b2"))
  await assert.rejects(transpose(short), unsupported)
})

test('optional harmonies include slash bass and rests while labels, N.C. and foreign markup stay untouched', async () => {
  const bar = (note, name) => note + '2^"Cmaj7/E"^\\markup { \\bold "Solo" } r2^\\markup { \\bold "' + name + '" }'
  const rest = name => 'R1^\\markup { \\bold "' + name + '" }'
  const from = piece(bar("c'", 'Cmaj7/E'), rest('Bb7/D'), rest('N.C.'))
  await verify(from, piece(bar("d'", 'Cmaj7/E'), rest('Bb7/D'), rest('N.C.')))
  await verify(from, piece(bar("d'", 'Dmaj7/F#'), rest('C7/E'), rest('N.C.')), { ...up, includeHarmony: true })
  const context = await snapshot(from)
  assert.deepEqual(transposeMusicPatches(context, 1, 2, up), [])
  await assert.rejects(transpose(piece(rest('E#')), { ...up, includeHarmony: true }), /chord symbol/)
})

test('lyric syllables and their printed anchors remain on the same attacks', async () => {
  const { source } = await editScore(piece("a4 b4 c'4 d'4"), {
    action: 'lyrics', stream: 'melody', bar: '1', index: 0, verse: 1, text: 'Gu-ten Mor-gen',
  })
  const expected = source.replace("a4 b4 c'4 d'4", "b4 cs'4 d'4 e'4")
  const { anchors } = await verify(source, expected)
  assert.deepEqual(anchors.filter(a => a.role === 'lyric').map(a => a.a),
    ['l:0:0', 'l:0:1', 'l:0:2', 'l:0:3', 'l:0:0/hyphen', 'l:0:2/hyphen'])
})

test('written measures are patched once even when their performed order contains both endings', async () => {
  const volta = (...bars) => piece(...bars).replace('\\melody.1 | \\melody.2 | \\melody.3 |',
    '\\repeat volta 2 { \\melody.1 | } \\alternative { { \\melody.2 | } { \\melody.3 | } }')
  const original = volta("c'1", "g'1", "bf'1")
  const { bars } = await verify(original, volta("d'1", "a'1", "c''1"))
  assert.deepEqual(bars.map(b => b.n), [1, 2, 1, 3])
  await verify(piece("<c'f'>1"), piece('<c f>1'), { steps: -7, semitones: -12, includeHarmony: false })
})

test('the first or last selected bar cannot cut a tie or glissando in any voice', async () => {
  for (const source of [
    piece("c'1~", "c'1"),
    piece("<c'~ g'>1", "<e' c'>1"),
    piece("c'2 \\tempo 4=112 d'2~", "d'1"),
    piece("c'1\\glissando", "e'1"),
    piece("\\tuplet 3/2 { d'2 e'2 f'2~ }", "f'1"),
    piece(voices("c''1", "g'1~"), voices("e''1", "g'1")),
  ]) {
    await assert.rejects(transpose(source, up, 0, 0), /selection boundary/)
    await assert.rejects(transpose(source, up, 1, 1), /selection boundary/)
  }
})

test('no partially transposed score on unsupported syntax, stale locations or an unreachable pitch', async () => {
  for (const source of [
    piece("c'1", "d'4 e' f' g'"),
    piece("c'1~", 's1', "c'1"),
    piece("c'1~", voices("c'1", 'r1')),
    piece(voices("c''1", "d'2")),
    piece("c''1", 's1^\\markup { \\bold "D" }'),
  ]) await assert.rejects(transpose(source), unsupported)
  await assert.rejects(transpose(piece("c'1", "ess'1")), /double accidental/)
  await assert.rejects(transpose(piece("g''''''1")), /out of range/)
  const context = await snapshot(piece("<c' e'>1"))
  for (const [first, last] of [[-1, 0], [1, 0], [0, 1], [0, .5]])
    assert.throws(() => transposeMusicPatches(context, first, last, up), invalid)
  for (const interval of [{ steps: 1 }, { ...up, steps: 2.5 }, { ...up, includeHarmony: 'no' }])
    assert.throws(() => transposeMusicPatches(context, 0, 0, interval), invalid)
  context.locations.delete('/measures/0/bars/melody/items/0/notes/1')
  assert.throws(() => transposeMusicPatches(context, 0, 0, up), unsupported)
})
