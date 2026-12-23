'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { writtenPart, concertPitch, concertKey } = require('../written-part.cjs')
const { projectPart } = require('../ensemble.cjs')
const { emptyScore } = require('../templates.cjs')
const { editScore } = require('../edit.cjs')
const { engrave, playback, exportScore } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const score = (...bars) => emptyScore('empty', 'Konzert 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + " } % c'4 🎶").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const moved = (key, ...bars) => score(...bars).replace('\\key c ', '\\key ' + key + ' ')
const reverse = (source, id) => writtenPart(source, id, { inverse: true })

async function music(source) {
  const { midi, bar_map } = await playback(source)
  return parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end, n.program, n.velocity])
}

async function roundTrip(source, id, expected, semitones) {
  const result = await writtenPart(source, id)
  assert.equal(result, expected)
  assert.equal(await reverse(result, id), source)
  const original = await music(source)
  assert.deepEqual(await music(result), original.map(([key, ...rest]) => [key + semitones, ...rest]))
  return result
}

test('all seven written intervals preserve spelling, register and sounding distances both ways', async () => {
  const source = score("c'4 d'4 ef'4 bf4")
  for (const [id, key, notes, shift] of [
    ['bb', 'd', "d'4 e'4 f'4 c'4", 2],
    ['a', 'ef', "ef'4 f'4 gf'4 df'4", 3],
    ['eb', 'a', "a'4 b'4 c''4 g'4", 9],
    ['f', 'g', "g'4 a'4 bf'4 f'4", 7],
    ['bb8', 'd', "d''4 e''4 f''4 c''4", 14],
    ['8va', 'c', "c''4 d''4 ef''4 bf'4", 12],
    ['8vb', 'c', 'c4 d4 ef4 bf,4', -12],
  ]) {
    await roundTrip(source, id, moved(key, notes), shift)
    assert.equal(concertKey(key, id), 'c')
    assert.deepEqual(notes.split(' ').map(pitch => concertPitch(pitch.slice(0, -1), id)), ["c'", "d'", "ef'", 'bf'])
  }
  assert.equal(concertKey('bf', 'a'), 'g')
  assert.equal(concertKey('fs', 'bb'), 'e')
  assert.equal(concertPitch("fss'", 'bb'), "es'")
  assert.equal(concertPitch('cf,', 'bb'), 'bff,,')
})

test('the second orchestral clarinet prints two sharps and a higher note on each original attack', async () => {
  const orchestra = emptyScore('orchestra', 'Clarinet').replace('clarinetTwo.1 = { R1 }',
    "clarinetTwo.1 = { c'4 d'4 ef'4 bf4 }")
  const { source } = await projectPart(orchestra, 'clarinetTwo')
  const result = await roundTrip(source, 'bb', source.replace('\\key c ', '\\key d ')
    .replace("c'4 d'4 ef'4 bf4", "d'4 e'4 f'4 c'4"), 2)
  const [{ pages: [before] }, { pages: [after] }] = await Promise.all([engrave(source), engrave(result)])
  const heads = page => Array.from(page.svg.matchAll(/ y="([\d.]+)" data-role="note_head" data-a="([^"]+)"/g),
    ([, y, a]) => [Number(y), a])
  assert.equal(heads(before).length, 4)
  assert.deepEqual(heads(after), heads(before).map(([y, a]) => [y - 0.5, a]))
  assert.doesNotMatch(before.svg, /data-role="key_signature"/)
  assert.equal(after.svg.match(/data-role="key_signature"/g).length, 2)
  assert.equal((await exportScore(result, 'pdf')).subarray(0, 5).toString(), '%PDF-')
  assert.deepEqual((await music(source)).map(n => [n[0], n[3]]), [[60, 71], [62, 71], [63, 71], [58, 71]])
})

test('graces, tuplets, accidentals, fingerings, tremolos and partial and whole ties survive', async () => {
  const from = score("r4 \\grace { b16 cs'16 } <d'!-1 fs'?-3>4-.\\p \\tuplet 3/2 { g'4 a'4 b'4 }",
    "<c'~ e'>4 <c' f'>4 <c' e'>2~", "<e' c'>2 s4 a'4", "\\repeat tremolo 8 { c'16 e'16 }")
  const to = moved('d', "r4 \\grace { cs'16 ds'16 } <e'!-1 gs'?-3>4-.\\p \\tuplet 3/2 { a'4 b'4 cs''4 }",
    "<d'~ fs'>4 <d' g'>4 <d' fs'>2~", "<fs' d'>2 s4 b'4", "\\repeat tremolo 8 { d'16 fs'16 }")
  const result = await roundTrip(from, 'bb', to, 2)
  const { pages } = await engrave(result)
  assert.equal(pages.flatMap(p => p.anchors).filter(a => a.role === 'tie').length, 3)
})

test('two tied voices retain their own attacks and gaps in a full staff', async () => {
  await roundTrip(score("<< { c'2 d'2~ } \\\\ { ef'1~ } >>", "<< { d'2 g'2 } \\\\ { ef'2 s2 } >>", 'R1'),
    'bb', moved('d', "<< { d'2 e'2~ } \\\\ { f'1~ } >>", "<< { e'2 a'2 } \\\\ { f'2 s2 } >>", 'R1'), 2)
})

test('compact heads stay distinct when the register mark separating them disappears', async () => {
  const result = await writtenPart(score("<c'f'>1"), '8vb')
  assert.equal(result, score('<c f>1'))
  assert.deepEqual((await music(result)).map(n => n[0]), [48, 53])
  assert.equal(await reverse(result, '8vb'), score("<c' f'>1"))
})

test('a named voice with lyrics keeps syllables and their original engraving anchors', async () => {
  const { source } = await editScore(score("a4 b4 c'4 d'4"), {
    stream: 'melody', bar: '1', index: 0, head: 0, action: 'lyrics', verse: 1, text: 'Gu-ten Mor-gen',
  })
  const expected = source.replace("a4 b4 c'4 d'4", "b4 cs'4 d'4 e'4").replace('\\key c ', '\\key d ')
  const result = await roundTrip(source, 'bb', expected, 2)
  const lyrics = async value => (await engrave(value)).pages.flatMap(page =>
    page.anchors.filter(a => a.role === 'lyric').map(a => a.a))
  assert.ok((await lyrics(result)).includes('l:0:3'))
  assert.deepEqual(await lyrics(result), await lyrics(source))
})

test('only canonical chord symbols move, even on rests, and edits convert back to concert pitch', async () => {
  const from = score('R1^\\markup { \\bold "Cmaj7/E" }',
    'c\'2^"Cmaj7/E"^\\markup { \\bold "Solo" } g\'2^\\markup { \\bold "N.C." }')
  const to = moved('d', 'R1^\\markup { \\bold "Dmaj7/F#" }',
    'd\'2^"Cmaj7/E"^\\markup { \\bold "Solo" } a\'2^\\markup { \\bold "N.C." }')
  await roundTrip(from, 'bb', to, 2)
  const edited = await editScore(to, { stream: 'melody', bar: '2', index: 0, head: 0, action: 'pitch', pitch: "ef'" })
  assert.equal(await reverse(edited.source, 'bb'), from.replace("c'2^", "df'2^"))
  assert.equal(await writtenPart(score('R1', 'R1'), 'f'), moved('g', 'R1', 'R1'))
})

test('pickup, grouped meter, tempo and two endings keep their literal structure and repeat order', async () => {
  const source = score("c'1", "g'2..", "bf'2..", "d'2..")
    .replace('melody.1 =', 'melody.0 = { b8. }\r\nmelody.1 =')
    .replace('\\melody.1 | \\melody.2 | \\melody.3 | \\melody.4 |',
      '\\partial 8. \\melody.0 | \\melody.1 | \\time 2,2,3 7/8 \\key g \\minor \\tempo "Poco più" 4. = 123 ' +
      '\\repeat volta 2 { \\melody.2 | } \\alternative { { \\melody.3 | } { \\melody.4 | } }')
  const expected = source.replace('\\key c ', '\\key ef ').replace('\\key g ', '\\key bf ')
    .replace('{ b8.', "{ d'8.").replace("{ c'1", "{ ef'1").replace("{ g'2..", "{ bf'2..")
    .replace("melody.3 = { bf'2..", "melody.3 = { df''2..").replace("{ d'2..", "{ f'2..")
  const result = await roundTrip(source, 'a', expected, 3)
  const { bar_map } = await playback(result)
  assert.deepEqual(bar_map.bars.map(b => b.n), [0, 1, 2, 3, 2, 4])
  assert.match((await engrave(result)).pages[0].svg, /data-role="volta"/)
})

test('invalid input, non-pitched staves and unsupported passages never produce a partial transposition', async () => {
  const source = score("c'1")
  for (const bad of [false, null, '', 'constructor', 'Bb', ['bb']]) {
    await assert.rejects(writtenPart(source, bad), { code: 'invalid_edit' })
    assert.throws(() => concertPitch("c'", bad), { code: 'invalid_edit' })
    assert.throws(() => concertKey('c', bad), { code: 'invalid_edit' })
  }
  for (const key of ["d'", 'dss', 'D', undefined]) assert.throws(() => concertKey(key, 'bb'), { code: 'invalid_edit' })
  for (const pitch of ['c4', "c,'", 'C', null, 'c,,,']) assert.throws(() => concertPitch(pitch, 'bb'), { code: 'invalid_edit' })
  await assert.rejects(writtenPart(source, 'bb', { inverse: 1 }), { code: 'invalid_edit' })
  const drum = (await projectPart(emptyScore('jazz', 'Jazz'), 'drumPart')).source
  for (const part of [emptyScore('piano', 'Piano'), drum, source.replace('\\key c \\major ', ''),
    source.replace('\\major', '\\dorian'), score("d'4 e' f' g'"), score('s1^\\markup { \\bold "C" }'),
    score("<< { c'1 } \\\\ { e'2 } >>"), score("c'1~", 's1', "c'1")])
    await assert.rejects(writtenPart(part, 'bb'), { code: 'unsupported_edit' })
  await assert.rejects(writtenPart(source.replace('\\key c ', '\\key cs '), 'bb'), /seven accidentals/)
  await assert.rejects(writtenPart(score("ess'1"), 'bb'), /double accidental/)
  await assert.rejects(writtenPart(score("c''''''1"), '8va'), /out of range/)
  await assert.rejects(writtenPart(score('R1^\\markup { \\bold "E#" }'), 'bb'), /chord symbol/)
  await assert.rejects(writtenPart(source, 'bb', { signal: AbortSignal.abort() }), { name: 'AbortError' })
})
