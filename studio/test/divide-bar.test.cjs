'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, playback, engrave } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { previewEdit } = require('../session.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

function piano(upper, lower = []) {
  const defs = upper.map((music, i) => 'upper.' + (i + 1) + ' = { ' + music + ' } % 🎵 upper.1\n' +
    'lower.' + (i + 1) + ' = { ' + (lower[i] || 'R1') + ' }').join('\n')
  let score = emptyScore('piano', 'Étude 🎼').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score.replaceAll('\n', '\r\n')
}

const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const split = { action: 'splitBar', stream: 'upper', bar: '1', index: 1 }
const join = { ...split, action: 'joinBars', index: 0 }
const unsupported = { code: 'unsupported_edit' }
const invalid = { code: 'invalid_edit' }
const comments = source => source.match(/%[^\r\n]*/g)

async function verify(source, expected) {
  assert.deepEqual((await check(source)).errors, [])
  const [layout, { midi, bar_map }, events] = await Promise.all([engrave(source), playback(source), listEvents(source)])
  assert.deepEqual(bar_map.measures.map(m => m.time), expected)
  assert.equal(layout.pages.flatMap(p => p.measures).length, expected.length)
  const audio = parseMidi(midi, bar_map)
  const sound = { ticks: bar_map.duration_ticks, seconds: bar_map.duration_seconds,
    notes: audio.notes.map(n => [n.channel, n.program, n.key, n.velocity, n.time, n.end]) }
  return { events, sound, svg: layout.pages.map(p => p.svg).join(''), anchors: layout.pages.flatMap(p => p.anchors) }
}

test('one quarter plus three quarters keeps the selected chord head, both hands and the following meter', async () => {
  const source = piano(["c'4 <d' f'>4 e'4 f'4", "g'1"], ['<c!-1 e-2 g-3>1\\p', 'R1'])
  const original = await verify(source, ['4/4', '4/4'])
  const result = await previewEdit(source, { ...split, head: 1 })
  assert.deepEqual(result.focus, { stream: 'upper', bar: '2', index: 0, head: 1 })
  assert.deepEqual(result.summary, {
    start: 0, first: '1', before: 1, after: 2, from: '4/4', to: '1/4 + 3/4',
    beforeMeters: ['4/4'], afterMeters: ['1/4', '3/4'], ties: 1, staves: 2,
  })
  assert.ok(result.source.includes("upper.2 = { <d' f'>4 e'4 f'4 }"))
  assert.ok(result.source.includes('lower.1 = { <c!-1 e-2 g-3>4\\p~ }'))
  assert.ok(result.source.includes('lower.2 = { <c e g>2. }'))
  assert.doesNotMatch(result.source, /(?<!\r)\n/)
  assert.deepEqual(comments(result.source), comments(source))
  const after = await verify(result.source, ['1/4', '3/4', '4/4'])
  assert.deepEqual(after.sound, original.sound)
  assert.ok(after.anchors.some(a => a.a === 'n:upper.2:0/h1'))
  assert.equal(after.events.find(e => e.stream === 'lower').tied, true)
  for (const i of [1, 2, 3]) assert.match(after.svg, new RegExp('data-a="m:' + i + '/time"'))
  const united = await editScore(result.source, join)
  assert.deepEqual(united.summary.afterMeters, ['4/4'])
  assert.equal(united.summary.from, '1/4 + 3/4')
  const restored = await verify(united.source, ['4/4', '4/4'])
  assert.deepEqual(restored.sound, original.sound)
  assert.deepEqual(comments(united.source), comments(source))
  assert.ok(united.source.includes("upper.1 = { c'4 <d' f'>4 e'4 f'4 }"))
  assert.ok(united.source.includes('lower.1 = { <c!-1 e-2 g-3>4\\p~ <c e g>2. }'))
  assert.doesNotMatch(restored.svg, /data-a="m:2\/time"/)
})

test('an interior cut renumbers later definitions and commands without rewriting text, barlines or comments', async () => {
  const source = piano(["c'1", "d'4(\\< e'4 f'4 g'4)\\f", "a'2.^\"upper.3\"", "b'2."], ['R1', 'R1', 'R2.', 'R2.'])
    .replace('upper.3 =', '% 🎻 \\upper.3 | \\tempo 4 = 120\r\nupper.3 =')
    .replace('\\upper.3 | \\upper.4 |', '\\bar "||" \\time 6/8 \\sectionLabel "B" \\tempo 4 = 120 \\upper.3 | \\upper.4 |')
    .replace('\\lower.3 |', '\\bar "||" \\time 6/8 \\lower.3 |')
  const original = await verify(source, ['4/4', '4/4', '6/8', '6/8'])
  const result = await editScore(source, { ...split, bar: '2', index: 2 })
  assert.deepEqual(result.summary.afterMeters, ['2/4', '2/4'])
  assert.deepEqual(comments(result.source), comments(source))
  assert.ok(result.source.includes("upper.4 = { a'2.^\"upper.3\" }"))
  assert.ok(result.source.includes('\\time 2/4 \\upper.2 | \\upper.3 | \\bar "||" \\time 6/8 \\sectionLabel "B" \\tempo 4 = 120 \\upper.4 |'))
  const after = await verify(result.source, ['4/4', '2/4', '2/4', '6/8', '6/8'])
  assert.deepEqual(after.sound, original.sound)
  const attack = after.events.find(e => e.bar === '2' && e.stream === 'upper')
  assert.deepEqual(attack.slurEnd, { bar: '3', index: 1 })
  assert.deepEqual(attack.hairpinEnd, { bar: '3', index: 1 })
  assert.match(after.svg, /data-a="m:4\/mark"/)
  assert.equal((await editScore(result.source, { ...join, bar: '2' })).source, source)
})

test('several full bars join inclusively and turn interior full rests into ordinary rests', async () => {
  const source = piano(["c'2 d'2", "e'1", "f'1", "a'1"], ['R1', 'e1', 'R1', 'R1'])
  const original = await verify(source, ['4/4', '4/4', '4/4', '4/4'])
  const result = await editScore(source, { ...join, endBar: '3', index: 1 })
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 1, head: 0 })
  assert.equal(result.summary.before, 3)
  assert.equal(result.summary.to, '12/4')
  assert.ok(result.source.includes("upper.1 = { c'2 d'2 e'1 f'1 }"))
  assert.ok(result.source.includes('lower.1 = { r1 e1 r1 }'))
  assert.deepEqual(comments(result.source), comments(source))
  assert.deepEqual((await verify(result.source, ['12/4', '4/4'])).sound, original.sound)
})

test('a later voice determines the cut while the new flattened focus counts all earlier fragments', async () => {
  const source = piano([voices("a'2 b'2", "c'4 <d' f'>4 e'4 g'4")], ['s1'])
  const original = await verify(source, ['4/4'])
  const result = await editScore(source, { ...split, index: 3, head: 1 })
  assert.deepEqual(result.focus, { stream: 'upper', bar: '2', index: 2, head: 1 })
  assert.ok(result.source.includes(voices("a'4~", "c'4")))
  assert.ok(result.source.includes(voices("a'4 b'2", "<d' f'>4 e'4 g'4")))
  assert.ok(result.source.includes('lower.1 = { s4 }'))
  assert.ok(result.source.includes('lower.2 = { s2. }'))
  const after = await verify(result.source, ['1/4', '3/4'])
  assert.deepEqual(after.sound, original.sound)
  assert.ok(after.anchors.some(a => a.a === 'n:upper.2:2/h1'))
  const united = await editScore(result.source, { ...join, index: 1 })
  assert.deepEqual(united.focus, { stream: 'upper', bar: '1', index: 3, head: 0 })
  const restored = await verify(united.source, ['4/4'])
  assert.deepEqual(restored.sound, original.sound)
  assert.deepEqual(restored.events.find(e => e.index === 3).pitches, ["c'"])
})

test('grouped signatures are split at the beat and restored in both staves', async () => {
  const source = piano(["c'4 d'4 e'4.", "f'2.."], ['R2..', 'R2..']).replaceAll('\\time 4/4', '\\time 2,2,3 7/8')
  const original = await verify(source, ['7/8', '7/8'])
  const result = await editScore(source, split)
  assert.equal(result.source.match(/\\time 2,3 5\/8/g).length, 2)
  assert.equal(result.source.match(/\\time 2,2,3 7\/8/g).length, 2)
  assert.ok(result.source.includes('lower.2 = { R1*5/8 }'))
  assert.deepEqual((await verify(result.source, ['2/8', '5/8', '7/8'])).sound, original.sound)
  const united = await editScore(result.source, join)
  assert.ok(united.source.includes('lower.1 = { R2.. }'))
  const restored = await verify(united.source, ['7/8', '7/8'])
  assert.deepEqual(restored.events[0].meter.groups, [2, 2, 3])
  assert.deepEqual(restored.sound, original.sound)
})

test('intact grace groups, beams, tuplets and ties remain on their musical attacks', async () => {
  const source = piano(["c'8[ d'8] \\grace { f'16 } e'4 \\tuplet 3/2 { f'4 g'4 a'4 }"], ['c2.~ c4'])
  const original = await verify(source, ['4/4'])
  const result = await editScore(source, { ...split, index: 2 })
  assert.ok(result.source.includes("upper.2 = { \\grace { f'16 } e'4 \\tuplet 3/2 { f'4 g'4 a'4 } }"))
  assert.ok(result.source.includes('lower.2 = { c2~ c4 }'))
  assert.deepEqual((await verify(result.source, ['1/4', '3/4'])).sound, original.sound)
  await assert.rejects(editScore(source, split), unsupported)
  await assert.rejects(editScore(source, { ...split, index: 4 }), unsupported)
})

test('the first full bar after a pickup changes independently of its initial time signature', async () => {
  const base = piano(["c'4 d'4 e'4 f'4", "g'1"])
  const { source } = await editScore(base, { ...join, action: 'pickup', value: '4.' })
  const result = await editScore(source, split)
  assert.equal(result.summary.start, 1)
  assert.ok(result.source.includes('\\partial 4. \\upper.0 | \\time 1/4 \\upper.1 |'))
  assert.deepEqual((await playback(result.source)).bar_map.bars.map(b => b.tick), [0, 1440, 2400, 5280])
  await assert.rejects(editScore(source, { ...join, bar: '0' }), unsupported)
})

test('no partial edit when another staff has a cut group, duration-sensitive sign or protected instruction', async () => {
  for (const lower of ['c1-.', 'c1:32', '<c~ e g>2 <c f a>2', '\\tuplet 3/2 { c4 d4 e4 } f2']) {
    const source = piano(["c'4 d'4 e'4 f'4"], [lower])
    assert.deepEqual((await check(source)).errors, [], lower)
    await assert.rejects(editScore(source, split), unsupported, lower)
  }
  const base = piano(["c'1", "d'1"])
  for (const command of ['\\tempo 4 = 72', '\\key g \\major', '\\clef alto', '\\sectionLabel "B"', '\\bar "||"']) {
    let source = base.replace('\\upper.2 |', command + ' \\upper.2 |')
    if (/^\\(key|bar)/.test(command)) source = source.replace('\\lower.2 |', command + ' \\lower.2 |')
    assert.deepEqual((await check(source)).errors, [], command)
    await assert.rejects(editScore(source, join), unsupported, command)
  }
  await assert.rejects(editScore(piano([voices("a'1", "c'1"), "d'1"]), join), unsupported)
})

test('only starts strictly inside a bar and existing later end bars are valid', async () => {
  const source = piano(["c'4 d'4 e'4 f'4", "a'1"])
  for (const change of [{ ...split, index: 0 }, { ...split, index: 4 }, { ...join, bar: '2' },
    { ...join, endBar: '1' }, { ...join, endBar: '3' }, { ...join, endBar: '2 | \\time 1/4' }])
    await assert.rejects(editScore(source, change), invalid)
})
