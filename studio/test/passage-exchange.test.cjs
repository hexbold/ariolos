'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const { join } = require('node:path')
const { tmpdir } = require('node:os')
const project = require('../project.cjs')
const { applyEdit, previewEdit } = require('../session.cjs')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

function piano(upper, lower = ['R1'], meter = '4/4') {
  const defs = upper.map((music, i) => 'upper.' + (i + 1) + ' = { ' + music + ' } % 🎶\n' +
    'lower.' + (i + 1) + ' = { ' + lower[i] + ' } % Hände').join('\n')
  let score = emptyScore('piano', 'Tausch').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    upper.map((_, i) => (i === 1 && meter !== '4/4' ? '\\time ' + meter + ' ' : '') +
      '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score.replaceAll('\n', '\r\n')
}

const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const upper = (index = 0, bar = '1') => ({ stream: 'upper', bar, index })
const lower = (index = 0, bar = '1') => ({ stream: 'lower', bar, index })
const exchange = (source, extra = {}) => editScore(source, {
  action: 'range', operation: 'exchange', ...upper(), end: upper(), to: lower(), ...extra,
})

async function verify(result, expected, first, last = first) {
  assert.equal(result.source, expected)
  assert.deepEqual(result.focus, { ...first, head: 0 })
  assert.deepEqual(result.selectionEnd, { ...last, head: 0 })
  assert.deepEqual(result.summary, { destinationEnd: last.bar })
  assert.equal(result.clipboard, undefined)
  assert.deepEqual((await check(result.source)).errors, [])
  const events = await listEvents(result.source)
  const { pages } = await engrave(result.source)
  for (const { stream, bar, index } of [first, last]) {
    const event = events.find(e => e.stream === stream && e.bar === bar && e.index === index)
    assert.ok(event)
    assert.ok(pages.some(p => p.anchors.some(a => a.line === event.line && a.col === event.col)))
  }
  const { midi, bar_map } = await playback(result.source)
  return parseMidi(midi, bar_map).notes
}

test('exchange tracks the new selection in both directions when one event trades places with four', async () => {
  const source = piano(["c'2 d'8 e'8 f'8 g'8"])
  const expected = piano(["d'8 e'8 f'8 g'8 c'2"])
  const forward = await exchange(source, { to: upper(1) })
  const notes = await verify(forward, expected, upper(4))
  assert.deepEqual(notes.map(n => n.key), [62, 64, 65, 67, 60])
  const backward = await exchange(source, { index: 1, end: upper(4), to: upper() })
  await verify(backward, expected, upper(), upper(3))
  const compact = await exchange(piano(["r4<c' e'>4\\p r2"]), { to: upper(1) })
  await verify(compact, piano(["<c' e'>4\\p r4 r2"]), upper(1))
})

test('only the exchanged portion of an unmarked rest travels, including an interior offset', async () => {
  const result = await exchange(piano(["r2 c'8 d'8 r4"]),
    { index: 1, end: upper(2), to: { ...upper(), offset: 64 } })
  await verify(result, piano(["r8 c'8 d'8 r8 r4 r4"]), upper(1), upper(2))
  const whole = await exchange(piano(["c'4 d'4 r2"]), { end: upper(1), to: { ...lower(), offset: 128 } })
  await verify(whole, piano(['r2 r2'], ["r4 c'4 d'4 r4"]), lower(1), lower(2))
  const mixed = await exchange(piano(["c'2 r2"], ['r4 d4 r2']), { to: { ...lower(), offset: 64 } })
  await verify(mixed, piano(['r8 d4 r8 r2'], ["r8 c'2 r8 r4"]), lower(1))
  const scaled = await exchange(piano(["c'4 r2.", 'R1*5/4'], ['R1', 'R1*5/4'], '5/4'),
    { to: { ...lower(0, '2'), offset: 512 } })
  await verify(scaled, piano(['r4 r2.', 'R1*5/4'], ['R1', "r1 c'4"], '5/4'), lower(1, '2'))
})

test('closed slurs and hairpins swap with an intact triplet, grace and chord, then swap back byte for byte', async () => {
  const phrase = "c'4\\p(\\< d'4)\\f^\"Zart 100%\""
  const group = "\\tuplet 3/2 { g8[ a8 b8] } \\grace { c'16 } <d' f'>4"
  const music = (a, b) => piano([a + '\n r2'], [b + '\n g2'])
  const source = music(phrase, group)
  const result = await exchange(source, { end: upper(1) })
  await verify(result, music(group, phrase), lower(), lower(1))
  const back = await exchange(result.source, { end: upper(3) })
  await verify(back, source, lower(), lower(3))
})

test('rebar either direction at a meter change with a single MIDI attack across the tie', async () => {
  const source = piano(["c'2 r2", 'R2.'], ['r2. g4', 'a4 r2'], '3/4')
  const expected = piano(['g4 a4 r2', 'R2.'], ["r2. c'4~", "c'4 r2"], '3/4')
  const result = await exchange(source, { to: lower(1) })
  const notes = await verify(result, expected, lower(1), lower(0, '2'))
  assert.deepEqual(notes.map(n => n.key), [55, 57, 60])
  assert.equal(notes.at(-1).time, 3 * 60 / 96)
  assert.ok(notes.at(-1).end - notes.at(-1).time > 60 / 96)
  const reverse = await exchange(source, { ...lower(1), end: lower(0, '2'), to: upper() })
  await verify(reverse, expected, upper(), upper(1))
})

test('two independently projected voices preserve all other branches and restore global indices', async () => {
  const music = (a, b) => piano([voices("g''1", a + ' r2')], [voices('e2 f2', b + ' r2')])
  const chord = "<c'~ e'>4 <c' f'>4"
  const result = await exchange(music(chord, 'g2'), { index: 1, end: upper(2), to: lower(2) })
  const notes = await verify(result, music('g2', chord), lower(2), lower(3))
  assert.equal(notes.filter(n => n.key === 60).length, 1)
  const same = await exchange(piano([voices("g''1", 'c2 e4 f4')]), { index: 1, end: upper(1), to: upper(2) })
  await verify(same, piano([voices("g''1", 'e4 f4 c2')]), upper(3))
})

test('protect incomplete events, overlaps, absent bars and incompatible paste flags before either write', async () => {
  const score = piano(['c4 d4 r2'], ['b2 r2'])
  for (const args of [{ scale: 'double' }, { replace: true }, { replace: false }, { retainEnd: false },
    { retainEnd: true }, { to: { ...lower(), offset: 64 } }, { to: { ...lower(1), offset: 256 } }])
    await assert.rejects(exchange(score, args), { code: 'invalid_edit' })
  await assert.rejects(exchange(score), /complete events/)
  await assert.rejects(exchange(score, { end: upper(1), to: upper(1) }), /overlap/)
  await assert.rejects(exchange(score, { ...upper(1), end: upper(2), to: upper() }), /overlap/)
  await assert.rejects(exchange(score, { end: upper(1), to: { ...lower(1), offset: 64 } }), /Add bars/)
  await assert.rejects(exchange(piano(['c4 r2.'], ['r2\\p r2'])), /complete events/)
  await assert.rejects(exchange(piano(['c4 r2.'], ['s4 r2.'])), /continuous passage/)
  await assert.rejects(exchange(piano([voices('c1', 'e1')]), { to: upper(1) }), /same voice/)
})

test('check both sides for incoming and outgoing spans, commands, comments and incomplete rhythmic groups', async () => {
  for (const [music, point, error] of [
    ['c4~ c4 r2', 0, /entire/], ['c4~ c4 r2', 1, /entire/], ['c4( d4 e4) r4', 1, /entire/],
    ['c4\\< d4 e4\\! r4', 1, /entire/], ['c4\\glissando e4 r2', 1, /entire/],
    ['c8[ d8 e8 f8] r2', 0, /entire/], ['\\tuplet 3/2 { d4 e4 f4 } r2', 0, /complete events|entire/],
  ]) {
    await assert.rejects(exchange(piano(['g4 r2.'], [music]), { to: lower(point) }), error)
    await assert.rejects(exchange(piano([music], ['g4 r2.']), { index: point, end: upper(point) }), error)
  }
  for (const command of ['% bleibt\n', '\\clef bass']) {
    const music = 'c4 ' + command + ' d4 r2'
    await assert.rejects(exchange(piano([music], ['b2 r2']), { end: upper(1) }), /comments|cannot be edited directly/)
    await assert.rejects(exchange(piano(['b2 r2'], [music])), /comments|continuous passage/)
  }
})

test('reject staff-wide changes to dynamics, pedals or lyric alignment on either side', async () => {
  const two = voices('c1', 'd4 e4 r2')
  const loud = 'g2\\ff r2'
  await assert.rejects(exchange(piano([two], [loud]), { index: 1, end: upper(2) }), /Dynamics would affect/)
  await assert.rejects(exchange(piano([loud], [two]), { to: lower(1) }), /Dynamics would affect/)
  const pedal = 'g4\\sustainOn a4\\sustainOff r2'
  await assert.rejects(exchange(piano([two], [pedal]), { index: 1, end: upper(2) }), /same voice/)
  await assert.rejects(exchange(piano([pedal], [two]), { end: upper(1), to: lower(1) }), /same voice/)
  const source = emptyScore('empty', 'Lied').replace('{ R1 }', "{ c'4 d'4 r2 }")
  const point = { stream: 'melody', bar: '1', index: 0 }
  const song = await editScore(source, { ...point, action: 'lyrics', verse: 1, text: 'Gu-ten' })
  await assert.rejects(exchange(song.source, { ...point, end: point, to: { ...point, index: 1 } }), /lyrics/)
})

test('a protected reverse split leaves the original and history intact, a successful exchange stores one change', async t => {
  const root = await fs.mkdtemp(join(tmpdir(), 'ariolos-exchange-'))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const source = piano(['r2. g4', 'a4 r2.'], ['b2-. r2', 'R1'])
  const dir = join(root, 'Project')
  const { hash } = await project.createProject(dir, source)
  const change = { action: 'range', operation: 'exchange', ...upper(1), end: upper(0, '2'), to: lower() }
  await assert.rejects(applyEdit(dir, hash, change), /barline/)
  const allowed = { ...change, to: lower(1) }
  const preview = await previewEdit(source, allowed, { pages: true })
  assert.deepEqual(preview.focus, { ...lower(1), head: 0 })
  assert.deepEqual(preview.selectionEnd, { ...lower(2), head: 0 })
  assert.deepEqual(preview.summary, { destinationEnd: '1' })
  assert.equal((await project.readScore(dir)).source, source)
  assert.deepEqual(await project.listHistory(dir), [])
  const saved = await applyEdit(dir, hash, allowed)
  assert.deepEqual(saved.focus, preview.focus)
  assert.deepEqual(saved.selectionEnd, preview.selectionEnd)
  await assert.rejects(applyEdit(dir, hash, allowed), /changed/)
  const history = await project.listHistory(dir)
  assert.equal(history.length, 2)
  assert.equal(await project.readSnapshot(dir, history[1].id), source)
  assert.equal((await project.readScore(dir)).source, piano(['r2. r4', 'r4 r2.'], ['b2-. g4 a4', 'R1']))
})
