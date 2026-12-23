'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { previewEdit } = require('../session.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

function piano(upper, lower = []) {
  const defs = upper.map((music, i) => 'upper.' + (i + 1) + ' = { ' + music + ' } % 🎶 { upper.1 }\n' +
    'lower.' + (i + 1) + ' = { ' + (lower[i] ?? 'R1') + ' } % Hände').join('\n')
  let score = emptyScore('piano', 'Stimmen 🎼').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score.replaceAll('\n', '\r\n')
}

const sim = (...rows) => '<< ' + rows.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
const pair = (from, to) => ({ from, to })
const request = { action: 'staffRange', operation: 'place', streams: ['upper'], bar: '1',
  to: { streams: ['lower'], bar: '1' }, voices: [pair(1, 2)] }
const apply = (source, fields) => editScore(source, { ...request, ...fields })
const point = (index, bar = '1', stream = 'lower') => ({ stream, index, bar, head: 0 })

async function rendered(result, expected, focus, end = '1') {
  assert.equal(result.source, expected)
  assert.deepEqual(result.focus, focus)
  assert.deepEqual(result.summary, { destinationEnd: end })
  assert.deepEqual((await check(expected)).errors, [])
  const events = await listEvents(expected)
  const first = events.find(e => e.stream === focus.stream && e.bar === focus.bar && e.index === focus.index)
  assert.ok(first)
  const { pages } = await engrave(expected)
  assert.ok(pages.some(p => p.anchors.some(a => a.line === first.line && a.col === first.col)))
  const { midi, bar_map } = await playback(expected)
  return { events, first, notes: parseMidi(midi, bar_map).notes, midi }
}

test('create an adjacent voice without changing the existing one, including multibyte text, skips and ornaments', async () => {
  const melody = "s4 \\tuplet 3/2 { a8[ b8 c'8] } \\grace { d'16 } <e'-1 g'-3>2"
  const keep = 'c2^"Süß {% 🎵}"  d2'
  const source = piano([melody], [keep])
  const out = await apply(source)
  const { first, notes } = await rendered(out, piano([melody], [sim(keep, melody)]), point(3))
  assert.equal(first.voice, 2)
  assert.equal(first.voiceIndex, 1)
  assert.equal(first.onset, 128)
  assert.equal(first.tuplet.index, 0)
  // Both piano staves share one MIDI channel and play this unison once.
  assert.equal(notes.filter(n => n.key === 64).length, 1)
  assert.deepEqual(out.voiceRanges, [{ stream: 'lower', bar: '1', before: [], after: [[2, 8]] }])
  const preview = await previewEdit(source, request, { pages: true })
  assert.deepEqual(preview.voiceRanges, out.voiceRanges)
  const anchors = new Set(preview.pages.flatMap(p => p.anchors.map(a => a.a)))
  for (const name of ['n:upper.1:5/h0', 'n:lower.1:3/h0', 'n:lower.1:6/h0', 'n:lower.1:7/h1'])
    assert.ok(anchors.has(name), name)
})

test('several pairs in arbitrary order use original branches, preserve framing and compute final offsets', async () => {
  const one = "c'4 d'4 e'2", two = 'f2 g2', three = 's4 a2.'
  const source = sim(one, two, three)
  const frame = value => '<<\n\t{   ' + value + '  }\t \\\\  { b4   c4 d2 }\n   >>'
  const before = piano([source], [frame('r1')])
  const opts = { voices: [pair(3, 4), pair(1, 1), pair(2, 3)] }
  const expected = frame(one).replace('d2 }\n', 'd2 } \\\\ { ' + two + ' } \\\\ { ' + three + ' }\n')
  const result = await apply(before, opts)
  const { first } = await rendered(result, piano([source], [expected]), point(3 + 3 + 2 + 1))
  assert.equal(first.voice, 4)
  assert.equal(first.voiceIndex, 1)
  assert.deepEqual(result.voiceRanges, [{ stream: 'lower', bar: '1',
    before: [[0, 1]], after: [[0, 3], [6, 8], [8, 10]] }])
  const moved = await apply(before, { ...opts, operation: 'move' })
  await rendered(moved, piano([sim('r1', 'r1', 'r1')], [expected]), point(9))
})

test('in-place move or exchange rewrites one cell once, preserving other branches and sounding MIDI', async () => {
  const melody = "s4 <c'~ e'>4 <c' f'>2"
  const bass = 'g8 a8 b4 d2'
  const untouched = "e''1^\"Üben { }\""
  const result = await apply(piano([sim(melody, bass, untouched)]), { operation: 'exchange', to: { bar: '1' } })
  const { midi } = await rendered(result, piano([sim(bass, melody, untouched)]), point(5, '1', 'upper'))
  assert.deepEqual(result.voiceRanges, [{ stream: 'upper', bar: '1',
    before: [[0, 3], [3, 7]], after: [[0, 4], [4, 7]] }])
  assert.deepEqual(midi, (await playback(piano([sim(melody, bass, untouched)]))).midi)
  const solo = piano([melody])
  const moved = await apply(solo, { operation: 'move', to: { bar: '1' } })
  const after = await rendered(moved, piano([sim('r1', melody)]), point(2, '1', 'upper'))
  assert.deepEqual(moved.voiceRanges, [{ stream: 'upper', bar: '1', before: [[0, 3]], after: [[0, 1], [1, 4]] }])
  assert.deepEqual(after.midi, (await playback(solo)).midi)
})

test('overlapping bars on disjoint voices read both original bodies before any move', async () => {
  const before = piano([sim("c'4 d'4 e'2", 'a1'), sim("f'2 g'2", 'r1'), 'R1'])
  const result = await apply(before, { operation: 'move', endBar: '2', to: { bar: '2' } })
  const expected = piano([sim('r1', 'a1'), sim('r1', "c'4 d'4 e'2"), sim('R1', "f'2 g'2")])
  await rendered(result, expected, point(1, '2', 'upper'), '3')
  await assert.rejects(apply(before, { operation: 'move', endBar: '2', to: { bar: '2' },
    voices: [pair(1, 1)] }), /overlap/)
})

test('two staves share one mapping and each first branch retains its own original bytes', async () => {
  const upper = [sim("g''1", "c'4 d'4 r2"), 'R1']
  const lower = [sim('g1', 'd2 e2'), sim('c1', 'r1')]
  const change = { operation: 'move', streams: ['upper', 'lower'], voices: [pair(2, 2)],
    to: { streams: ['lower', 'upper'], bar: '2' } }
  const moved = await apply(piano(upper, lower), change)
  await rendered(moved, piano([sim("g''1", 'r1'), sim('R1', 'd2 e2')],
    [sim('g1', 'r1'), sim('c1', "c'4 d'4 r2")]), point(1, '2'), '2')
})

test('preserve closed cross-bar lines when a new voice is created in consecutive measures', async () => {
  const melody = ["<c'~ e'>1(", "<c' f'>2 g'2)"]
  const backing = ['f1', 'd2 a2']
  const result = await apply(piano(melody, backing), { endBar: '2', operation: 'move' })
  const { notes } = await rendered(result, piano(['R1', 'R1'], backing.map((b, i) => sim(b, melody[i]))), point(1), '2')
  assert.equal(notes.filter(n => n.key === 60).length, 1)
  assert.ok(notes.find(n => n.key === 60).end > 4 * 60 / 96)
  const grow = await apply(piano(['d1', 'e1'], [sim("c'1~", 'r1'), sim("c'1", 'g1')]),
    { endBar: '2', voices: [pair(1, 3)] })
  const three = await rendered(grow, piano(['d1', 'e1'], [sim("c'1~", 'r1', 'd1'), sim("c'1", 'g1', 'e1')]), point(2), '2')
  assert.equal(three.notes.filter(n => n.key === 60).length, 1)
})

test('prevent ties, slurs and shared controls from crossing a new solo/parallel boundary', async () => {
  for (const [a, b] of [["c'1~", "c'1"], ["<c'~ e'>1", "<c' f'>1"], ["c'1(", "d'1)"],
    ["c'1\\(", "d'1\\)"], ["c'1\\<", "d'1\\f"], ["c'1\\sustainOn", "d'1\\sustainOff"]]) {
    const solo = piano([a, b], ['d1', 'e1'])
    const split = piano([a, b], ['d1', sim('e1', 'g1')])
    await assert.rejects(apply(solo, { streams: ['lower'], to: { streams: ['upper'], bar: '1' } }), /selection boundary/)
    await assert.rejects(apply(split, { endBar: '2', voices: [pair(1, 1)], replace: true }), /selection boundary/)
    const inverse = piano(['d1', sim('e1', 'g1')], [a, b])
    await assert.rejects(apply(inverse, { endBar: '2', voices: [pair(1, 1)], operation: 'exchange' }), /selection boundary/)
  }
})

test('preserve outside ties and slurs of an untouched first branch while filling just the second', async () => {
  const phrase = "e'4 f'4 g'2"
  const change = { bar: '2', to: { streams: ['lower'], bar: '2' } }
  const music = (line, middle) => piano(['R1', phrase, 'R1'],
    line.map((note, i) => sim(note, i === 1 ? middle : 'r1')))
  for (const line of [['c1~', 'c1~', 'c1'], ['c1(', 'd1)', 'f1'], ['c1', 'd1(', 'f1)']]) {
    const source = music(line, 'r1')
    const result = await apply(source, change)
    const { notes } = await rendered(result, music(line, phrase), point(1, '2'), '2')
    if (line[0] === 'c1~') {
      const held = notes.filter(n => n.key === 48)
      assert.equal(held.length, 1)
      assert.ok(held[0].end > 8 * 60 / 96)
    }
    await assert.rejects(apply(source, { ...change, voices: [pair(1, 1)], replace: true }), /selection boundary/)
  }
  for (const line of [['c1\\<', 'd1', 'e1\\f'], ['c1\\sustainOn', 'd1', 'e1\\sustainOff']])
    await assert.rejects(apply(music(line, 'r1'), change), /selection boundary/)
})

test('a 5/4 move leaves exact ordinary rest values in its branch, preserving the other bar rest scale', async () => {
  const long = (a, b) => piano([sim('d1 e4', a)], [b]).replaceAll('\\time 4/4', '\\time 5/4')
  const result = await apply(long('f2. g2', 'R1*5/4'), { operation: 'move', voices: [pair(2, 2)] })
  await rendered(result, long('r1 r4', sim('R1*5/4', 'f2. g2')), point(1))
})

test('staff dynamics and pedal cannot collide with another voice or carry into a later parallel bar', async () => {
  const loud = "c'2\\p\\< d'2\\f"
  const phrase = "c'2\\sustainOn d'2\\sustainOff"
  for (const [music, error] of [[loud, /Dynamics would affect/], [phrase, /controls the pedal/]]) {
    await assert.rejects(apply(piano([music], ['f1'])), error)
    await assert.rejects(apply(piano([music], [sim('f1\\ff', 'r1')])), error)
    await assert.rejects(apply(piano([sim(music, 'f1')]), { operation: 'move' }), error)
    const result = await apply(piano([music]))
    await rendered(result, piano([music], [sim('R1', music)]), point(1))
    const relocated = await apply(piano([sim(music, 'r1')]), { operation: 'move', to: { bar: '1' } })
    await rendered(relocated, piano([sim('r1', music)]), point(1, '1', 'upper'))
  }
  const line = [loud, 'R1', 'R1']
  const ending = sim('g1', 'b1')
  await assert.rejects(apply(piano(line, ['R1', 'a1', ending])), /Dynamics would affect/)
  const reset = ['R1', 'a1\\mf', ending]
  await rendered(await apply(piano(line, reset)), piano(line, [sim('R1', loud), ...reset.slice(1)]), point(1))
  const late = ["d'1", loud]
  const safe = await apply(piano(late, ['f1', 'R1']), { endBar: '2' })
  await rendered(safe, piano(late, [sim('f1', late[0]), sim('R1', loud)]), point(1), '2')
})

test('skip-only beginnings use the first printed event of the chosen voice, never a sibling', async () => {
  const source = piano(['s1', 's2 g2'])
  const result = await apply(source, { endBar: '2' })
  await rendered(result, piano(['s1', 's2 g2'], [sim('R1', 's1'), sim('R1', 's2 g2')]), point(2, '2'), '2')
  await assert.rejects(apply(source), /visible note or rest/)
})

test('validate every source, occupied destination, missing branch, protected group and assignment before transfer', async () => {
  const source = piano([sim('c1', 'd1'), 'r1'], [sim('e1', 'r1'), 's1'])
  for (const voices of [[], [pair(0, 1)], [pair(1, '2')], [pair(1, 5)], [pair(1, 2), pair(1, 3)],
    [pair(2, 2), pair(1, 2)]]) await assert.rejects(apply(source, { voices }), { code: 'invalid_edit' })
  for (const fields of [{ voices: [pair(3, 1)] }, { voices: [pair(1, 4)] },
    { voices: [pair(1, 3)], operation: 'exchange' }, { voices: [pair(2, 2)], endBar: '2' }])
    await assert.rejects(apply(source, fields), /existing source voices/)
  const overwrite = { voices: [pair(1, 1)] }
  await assert.rejects(apply(source, overwrite), /contains music or markings/)
  await assert.rejects(apply(source, { ...overwrite, to: { streams: ['lower'], bar: '2' } }), /contains music or markings/)
  const result = await apply(source, { ...overwrite, replace: true })
  await rendered(result, piano([sim('c1', 'd1'), 'r1'], [sim('c1', 'r1'), 's1']), point(0))
  await assert.rejects(apply(piano([sim('c1', 'r2')])), /voices in score.ly/)
  for (const music of ["c2 % preserve\n g2", 'c2 \\clef bass g2', 'c2 \\tempo 4 = 60 g2'])
    await assert.rejects(apply(piano([music])), /comments and changes/)
})
