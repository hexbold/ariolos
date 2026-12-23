'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore } = require('../edit.cjs')
const { emptyScore } = require('../templates.cjs')

const score = (...bars) => emptyScore('empty', 'Über den Taktstrich 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' } % r1').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = (bar, index = 0) => ({ stream: 'melody', bar, index, head: 0 })
const write = (source, extra) => editScore(source, { action: 'input', ...point('1', 3),
  acrossBars: true, duration: '2', pitch: "f'", ...extra })
const start = "c'4 d'4 e'4 "
async function notes(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { parseMidi } = await import('../renderer/player-midi.js')
  const { midi, bar_map } = await playback(source)
  return parseMidi(midi, bar_map).notes
}

test('a half on beat four produces one sounding attack and ends at the first event of bar two', async () => {
  const initial = score(start + 'r4', 'R1')
  const result = await write(initial)
  assert.equal(result.source, score(start + "f'4~", "f'4 r4 r2"))
  assert.deepEqual(result.focus, point('2'))
  const [page] = (await engrave(result.source)).pages
  assert.deepEqual(page.anchors.filter(a => a.role === 'tie').map(a => a.a), ['n:melody.1:3/t0'])
  const next = await write(result.source, { ...point('2', 1), pitch: "g'" })
  assert.equal(next.source, score(start + "f'4~", "f'4 g'2 r4"))
  const sounds = await notes(next.source)
  assert.deepEqual(sounds.map(n => n.key), [60, 62, 64, 65, 67])
  assert.ok(Math.abs((sounds[4].time - sounds[3].time) - 2 * sounds[1].time) < .001)
  const fixed = await editScore(next.source, { ...result.focus, action: 'transpose', semitones: 1 })
  assert.equal(fixed.source, score(start + "fs'4~", "fs'4 g'2 r4"))
  await assert.rejects(write(initial, { acrossBars: false }), { code: 'unsupported_edit' })
})

test('interior position in a full rest, dotted lengths and several measures use one voice and exact durations', async () => {
  const result = await write(score('R1', 'R1', "r4 a'2."), { index: 0, duration: '2..', offset: 384 })
  assert.equal(result.source, score("r2 r4 f'4~", "f'2~ f'8 r8 r4", "r4 a'2."))
  assert.deepEqual(result.focus, point('2', 1))
  assert.deepEqual((await notes(result.source)).map(n => n.key), [65, 69])
  const long = await write(score('R1', 'R1', "r4 a'2."), { index: 0, duration: '1.', offset: 384 })
  assert.equal(long.source, score("r2 r4 f'4~", "f'1~", "f'4 a'2."))
  assert.deepEqual(long.focus, point('3'))
  assert.deepEqual((await notes(long.source)).map(n => n.key), [65, 69])
})

test('a projected second voice stays independent across both bars', async () => {
  const dual = below => "<< { c''1 } \\\\ { " + below + ' } >>'
  const result = await write(score(dual('r2 r4 r4'), dual('r1')), { index: 3 })
  assert.equal(result.source, score(dual("r2 r4 f'4~"), dual("f'4 r4 r2")))
  assert.deepEqual(result.focus, point('2', 1))
  assert.deepEqual((await notes(result.source)).map(n => n.key), [72, 65, 72])
  await assert.rejects(write(score(dual('r2 r4 r4'), 'R1')), { code: 'unsupported_edit' })
})

test('protected music or invalid input cannot be silently overwritten', async () => {
  for (const tail of ["g'1", "r8 c'8 r2.", 'r4\\p r2.', 'r4 \\breathe r2.', 's4 r2.',
    'r4^"Solo" r2.', '\\tuplet 3/2 { r8 r8 r8 } r2.', 'r8 \\clef bass r8 r2.', 'r8 % 🎵\n r8 r2.']) {
    await assert.rejects(write(score(start + 'r4', tail)), { code: 'unsupported_edit' }, tail)
  }
  await assert.rejects(write(score(start + 'r4')), /Add a bar/)
  const source = score(start + 'r4', 'R1')
  const repeat = await editScore(source, { ...point('1'), action: 'repeat', end: '1', count: 2 })
  await assert.rejects(write(repeat.source), { code: 'unsupported_edit' })
  for (const extra of [{ acrossBars: 'yes' }, { offset: 0 }, { offset: -1 }, { pitch: "f'4 g'" }])
    await assert.rejects(write(source, extra), { code: 'invalid_edit' })
})

test('the cursor and edit agree at voice boundaries, hidden skips, clefs and volta jumps', async () => {
  const { inspect } = require('../engine.cjs')
  const { listEvents } = require('../edit.cjs')
  const { makeIndex } = await import('../renderer/notation.js')
  const { carriedTo, restGrid } = await import('../renderer/entry-grid.js')
  async function rest(source, index) {
    const [events, summary, score] = await Promise.all([listEvents(source), inspect(source), engrave(source)])
    return makeIndex({ ...score, summary }, events).byID.get('n:melody.1:' + index)
  }
  const whole = await rest(score('R1', 'R1'), 0)
  assert.equal(carriedTo(whole, '2', 384), '2')
  assert.deepEqual(restGrid(whole, '2').map(p => p.offset), [0, 128, 256, 384])
  const voices = music => '<< { ' + music + ' } \\\\ { a1 } >>'
  const repeat = await editScore(score("c'2. r4", 'R1'), { ...point('1'), action: 'repeat', end: '1' })
  for (const source of [score("c'2. r4", voices('r1')), score(voices("c'2. r4"), 'R1'),
    score("c'2. r8 s8", 'R1'), score("c'2. r8 \\clef bass r8", 'R1'), score("c'2. r4", 'r8 \\clef bass r8 r2.'),
    repeat.source]) {
    const position = await rest(source, 1)
    assert.ok(position?.freeRest)
    assert.equal(carriedTo(position, '2'), undefined, source)
    await assert.rejects(write(source, { index: 1 }), { code: 'unsupported_edit' })
  }
})
