'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { emptyScore } = require('../templates.cjs')

const score = (...bars) => emptyScore('empty', 'Einsetzen 🎼')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' } % r1').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = (bar = '1', index = 0) => ({ stream: 'melody', bar, index, head: 0 })
const insert = (source, extra) => editScore(source, { ...point(), action: 'input', mode: 'insert',
  duration: '4', pitch: "g'", ...extra })
const full = "c'4 d'4 e'4 f'4"
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'

async function rendered({ source, focus }) {
  assert.deepEqual((await check(source)).errors, [])
  const [events, { pages }, { midi, bar_map }] = await Promise.all([listEvents(source), engrave(source), playback(source)])
  const event = events.find(e => e.stream === focus.stream && e.bar === focus.bar && e.index === focus.index)
  assert.ok(event)
  assert.ok(pages.some(page => page.anchors.some(a => a.line === event.line && a.col === event.col)))
  const { parseMidi } = await import('../renderer/player-midi.js')
  return parseMidi(midi, bar_map).notes
}

test('insert shifts the selected notes and interior rests, leaving the following bar alone', async () => {
  const phrase = '<c\'!-1 e\'?-3>8\\p(\\< d\'8^"Zart 100%" e\'4)\\f \\breathe'
  const result = await insert(score('r4 ' + phrase + ' r4', full), { index: 1, head: 1 })
  assert.equal(result.source, score("r4 g'4 " + phrase, full))
  assert.deepEqual(result.focus, point('1', 1))
  assert.deepEqual(result.summary, { destinationEnd: '1' })
  await rendered(result)

  const rest = await insert(score("c'4 r8 d'8 r2"), { pitch: 'r', index: 1 })
  assert.equal(rest.source, score("c'4 r4 r8 d'8 r4"))
  assert.deepEqual(rest.focus, point('1', 1))
  assert.deepEqual((await rendered(rest)).map(n => n.key), [60, 62])
  const original = score("c'4 d'4 e'4 r4")
  assert.equal((await insert(original, { mode: 'replace' })).source, score("g'4 d'4 e'4 r4"))
  assert.equal((await insert(original)).source, score("g'4 c'4 d'4 e'4"))
})

test('an offset splits only free silence and the cursor follows the last written fragment', async () => {
  const result = await insert(score("r2 e'4 r4"), { offset: 128 })
  assert.equal(result.source, score("r4 g'4 r4 e'4"))
  assert.deepEqual(result.focus, point('1', 1))
  await rendered(result)
  const free = await insert(score('R1', full), { offset: 384, acrossBars: true })
  assert.equal(free.source, score("r2 r4 g'4", full))
  assert.deepEqual(free.focus, point('1', 2))
  const long = await insert(score('R1', 'R1', "r4 a'2."), { offset: 384, duration: '1.' })
  assert.equal(long.source, score("r2 r4 g'4~", "g'1~", "g'4 a'2."))
  assert.deepEqual(long.focus, point('3'))
  const sounds = await rendered(long)
  assert.deepEqual(sounds.map(n => n.key), [67, 69])
  assert.equal(sounds[0].end, sounds[1].time)
  const silence = await insert(score('R1', 'R1', full), { pitch: 'r', offset: 384, duration: '2' })
  assert.equal(silence.source, score('r2 r4 r4', 'r4 r4 r2', full))
  assert.deepEqual(silence.focus, point('2'))
  assert.deepEqual((await rendered(silence)).map(n => n.key), [60, 62, 64, 65])
})

test('an inserted half at the last beat ties forward and advances to the displaced onset', async () => {
  const before = score(full, "g'4 a'4 r2")
  const result = await insert(before, { index: 3, duration: '2', acrossBars: true })
  assert.equal(result.source, score("c'4 d'4 e'4 g'4~", "g'4 f'4 g'4 a'4"))
  assert.deepEqual(result.focus, point('2'))
  assert.deepEqual(result.summary, { destinationEnd: '2' })
  const sounds = await rendered(result)
  assert.deepEqual(sounds.map(n => n.key), [60, 62, 64, 67, 65, 67, 69])
  assert.equal(sounds[3].end - sounds[3].time, 2 * sounds[1].time)
  const next = await editScore(result.source, { ...result.focus, action: 'transpose', semitones: 1 })
  assert.equal(next.source, score("c'4 d'4 e'4 gs'4~", "gs'4 f'4 g'4 a'4"))
  await assert.rejects(insert(before, { index: 3, duration: '2', acrossBars: false }), /enough unmarked rests/)
})

test('a displaced chord keeps one attack, signs and full length even across several measures', async () => {
  const chord = '<e\'!-1 g\'?-3>2\\p^"dolce"'
  const result = await insert(score("c'4 d'4 " + chord, full, 'R1', full))
  assert.equal(result.source, score('g\'4 c\'4 d\'4 <e\'!-1 g\'?-3>4\\p^"dolce"~',
    "<e' g'>4 c'4 d'4 e'4", "f'4 r4 r2", full))
  assert.deepEqual(result.summary, { destinationEnd: '3' })
  const notes = await rendered(result)
  assert.deepEqual(notes.map(n => n.key), [67, 60, 62, 64, 67, 60, 62, 64, 65, 60, 62, 64, 65])
  assert.equal(notes[3].end - notes[3].time, 2 * notes[1].time)
  assert.equal(notes[4].end, notes[3].end)
})

test('one projected branch shifts and the focus resolves to its global engraving index', async () => {
  const upper = "a''2 b''2"
  const result = await insert(score(voices("c''1", full), voices(upper, 'r1')), { index: 4, duration: '2' })
  assert.equal(result.source, score(voices("c''1", "c'4 d'4 e'4 g'4~"), voices(upper, "g'4 f'4 r2")))
  assert.deepEqual(result.focus, point('2', 2))
  await rendered(result)
  await assert.rejects(insert(score(voices("c''1", full), 'R1'), { index: 1 }), /same voice/)
  await assert.rejects(insert(score(voices("c''1", "c'4\\p d'4 r2")), { index: 1 }), /Dynamics/)
})

test('whole grace, tuplet and beam groups move together, partial and split groups stay protected', async () => {
  const group = "\\tuplet 3/2 { c'8 d'8 e'8 } f'8[ g'8]"
  const result = await insert(score(group + ' r2'))
  assert.equal(result.source, score("g'4 " + group + ' r4'))
  await rendered(result)
  const grace = "\\acciaccatura { d'8 } c'4-. d'4"
  const ornamented = await insert(score(grace + ' r2'))
  assert.equal(ornamented.source, score("g'4 " + grace + ' r4'))
  await rendered(ornamented)
  await assert.rejects(insert(score(group + ' r2'), { index: 1 }), /entire tuplet|rhythmic group/)
  await assert.rejects(insert(score(group + ' r2'), { index: 4 }), /manual beam/)
  for (const tail of ["c'8[ d'8]", "\\tuplet 3/2 { c'8 d'8 e'8 }", "c'4-.", "r4\\p"]) {
    await assert.rejects(insert(score("c'2. " + tail, 'R1'), { duration: '8' }), /protected note or group/, tail)
  }
})

test('no music, lyrics, structural instructions or source comments disappear to obtain extra time', async () => {
  for (const initial of [score(full), score("c'2. r4\\p"), score("c'2. r4 \\breathe"),
    score("c'2. s4"), score("c'4 % Keep 🎼\n d'4 r2"), score("c'4 \\clef bass d'4 r2"),
    score(full, '\\clef bass R1'), score(full, 'R1').replace('\\melody.2 |', '\\tempo 4 = 90 \\melody.2 |')])
    await assert.rejects(insert(initial), { code: 'unsupported_edit' }, initial)
  const repeat = await editScore(score(full, 'R1'), { ...point(), action: 'repeat', end: '1', count: 2 })
  await assert.rejects(insert(repeat.source), /change or repeat/)
  const song = await editScore(score("c'4 d'4 r2"), { ...point(), action: 'lyrics', verse: 1, text: 'Gu-ten' })
  await assert.rejects(insert(song.source), /shift the lyrics/)
  const ending = await insert(song.source, { index: 2 })
  await rendered(ending)
  for (const text of ["c'4~ c'4 r2", "c'4( d'4) r2", "c'4\\glissando e'4 r2"])
    await assert.rejects(insert(score(text), { index: 1 }), { code: 'unsupported_edit' })
  for (const parameters of [{ duration: '4 e4' }, { pitch: "c'4 d'" }, { pitch: 'R' }, { offset: 0 },
    { offset: -1 }, { offset: 512 }, { offset: 1.5 }, { mode: 'typo' }, { acrossBars: 'yes' }])
    await assert.rejects(insert(score('R1'), parameters), { code: 'invalid_edit' })
})
