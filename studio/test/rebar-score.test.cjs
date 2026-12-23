'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')

function melody(meter, ...bars) {
  return emptyScore('empty', 'Étude 🎵').replace('\\time 4/4', '\\time ' + meter)
    .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
    .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
}

const request = { action: 'meterChange', stream: 'melody', bar: '1', index: 0, meter: '3/4', rebar: true }
const rebar = (source, fields) => editScore(source, { ...request, ...fields })
const refusal = { code: 'unsupported_edit' }

async function verify(source, expected) {
  assert.deepEqual((await check(source)).errors, [])
  const [layout, played, events] = await Promise.all([engrave(source), playback(source), listEvents(source)])
  assert.deepEqual(played.bar_map.measures.map(m => m.time), expected)
  assert.equal(layout.pages.flatMap(p => p.measures).length, expected.length)
  return { events, anchors: layout.pages.flatMap(p => p.anchors), midi: played.midi }
}

async function sounds(midi) {
  const { parseMidi } = await import('../renderer/player-midi.js')
  // The fixtures using this comparison keep the same quarter-note tempo.
  const time = seconds => Math.round(seconds * 960 * 96 / 60)
  return parseMidi(midi).notes.map(n => [n.key, time(n.time), time(n.end)])
}

test('explicit rebarring follows the selected fifth beat into the second bar without changing its sound', async () => {
  const source = melody('5/4', "c'4 d'4 e'4 f'4 g'4")
  const before = await verify(source, ['5/4'])
  await assert.rejects(rebar(source, { index: 4, rebar: false }), refusal)
  const result = await rebar(source, { index: 4 })
  assert.deepEqual(result.focus, { stream: 'melody', bar: '2', index: 1, head: 0 })
  assert.deepEqual(result.summary, {
    start: 0, first: '1', before: 1, after: 2, from: '5/4', to: '3/4', ties: 0, staves: 1,
  })
  const after = await verify(result.source, ['3/4', '3/4'])
  assert.deepEqual(after.events.map(e => [e.bar, e.index, e.pitches[0] || 'r', e.duration]), [
    ['1', 0, "c'", '4'], ['1', 1, "d'", '4'], ['1', 2, "e'", '4'],
    ['2', 0, "f'", '4'], ['2', 1, "g'", '4'], ['2', 2, 'r', '4'],
  ])
  assert.ok(after.anchors.some(a => a.a === 'n:melody.2:1/h0'))
  assert.deepEqual(await sounds(after.midi), await sounds(before.midi))
  const pitch = await editScore(result.source, { ...result.focus, action: 'pitch', pitch: "af'" })
  assert.equal(pitch.source, result.source.replace("g'4", "af'4"))
})

test('the longer piano hand determines the final bar count, preserving the selected bass chord head', async () => {
  const source = emptyScore('piano', 'Duo').replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
    "upper.1 = { c'4 d'4 e'4 f'4 }", 'lower.1 = { <c e g>1 }',
    "upper.2 = { g'4 a'4 b'4 c''4 }", 'lower.2 = { R1 }',
  ].join('\n')).replaceAll(/\\(upper|lower)\.1 \|/g, '\\$1.1 | \\$1.2 |')
  const before = await verify(source, ['4/4', '4/4'])
  const result = await rebar(source, { stream: 'lower', head: 2 })
  assert.deepEqual(result.focus, { stream: 'lower', bar: '1', index: 0, head: 2 })
  assert.deepEqual(result.summary, {
    start: 0, first: '1', before: 2, after: 3, from: '4/4', to: '3/4', ties: 1, staves: 2,
  })
  const after = await verify(result.source, ['3/4', '3/4', '3/4'])
  assert.deepEqual(await sounds(after.midi), await sounds(before.midi))
  for (const stream of ['upper', 'lower']) {
    const notes = after.events.filter(e => e.stream === stream)
    assert.deepEqual([...new Set(notes.map(e => e.bar))], ['1', '2', '3'])
    assert.ok(notes.every(e => e.meter.meter === '3/4'))
  }
  const bass = after.events.filter(e => e.stream === 'lower')
  assert.deepEqual(bass[0].pitches, ['c', 'e', 'g'])
  assert.equal(bass[0].tied, true)
  assert.deepEqual(bass[1].pitches, bass[0].pitches)
  assert.equal(bass[1].bar, '2')
  assert.equal(bass.at(-1).fullRest, true)
  assert.equal(bass.at(-1).duration, '2.')
  assert.ok(after.anchors.some(a => a.a === 'n:lower.1:0/h2'))
})

test('new bars before a later explicit meter renumber definitions and references, never labels in comments or text', async () => {
  const source = melody('4/4', "c'1", "d'1", "g'2.^\"melody.3\"", "f'2.")
    .replace('melody.1 =', '% 🎵 \\melody.3 | \\time 6/8\nmelody.1 =')
    .replace('melody.3 =', '% Refrain · melody.3 = { R2. }\nmelody.3 =')
    .replace("f'2. }", "f'2. } % \\melody.4 |")
    .replace('\\melody.2 | \\melody.3 |', '\\melody.2 | \\time 6/8 \\tempo "Lento" 4 = 72 \\melody.3 |')
    .replaceAll('\n', '\r\n')
  await verify(source, ['4/4', '4/4', '6/8', '6/8'])
  const result = await rebar(source, { bar: '2' })
  assert.deepEqual(result.summary, {
    start: 1, first: '2', before: 1, after: 2, from: '4/4', to: '3/4', ties: 1, staves: 1,
  })
  assert.deepEqual(result.focus, { stream: 'melody', bar: '2', index: 0, head: 0 })
  const after = await verify(result.source, ['4/4', '3/4', '3/4', '6/8', '6/8'])
  assert.doesNotMatch(result.source, /(?<!\r)\n/)
  assert.deepEqual(result.source.match(/%[^\r\n]*/g), source.match(/%[^\r\n]*/g))
  assert.ok(result.source.includes("melody.1 = { c'1 }"))
  assert.ok(result.source.includes("melody.4 = { g'2.^\"melody.3\" }"))
  assert.ok(result.source.includes("melody.5 = { f'2. }"))
  assert.match(result.source, /\\time 6\/8\s+\\tempo "Lento" 4 = 72\s+\\melody\.4 \|\s+\\melody\.5 \|/)
  const chorus = after.events.find(e => e.bar === '4')
  assert.deepEqual(chorus.meter, { meter: '6/8', explicit: true })
  assert.equal(chorus.tempo.bpm, 72)
  assert.ok(chorus.tempo.explicit)
  assert.ok(after.anchors.some(a => a.a === 'n:melody.4:0/m0' && a.role === 'text'))
})

test('longer measures do not silently delete existing bars before the next change', async () => {
  const source = melody('3/4', "c'4 r2", 'R2.', "d'2")
    .replace('\\melody.3 |', '\\time 2/4 \\melody.3 |')
  const result = await rebar(source, { meter: '4/4' })
  assert.equal(result.summary.before, 2)
  assert.equal(result.summary.after, 2)
  const { events } = await verify(result.source, ['4/4', '4/4', '2/4'])
  const second = events.filter(e => e.bar === '2')
  assert.equal(second.length, 1)
  assert.ok(second[0].fullRest)
  assert.equal(second[0].duration, '1')
  assert.equal(events.at(-1).pitches[0], "d'")
  assert.equal(events.at(-1).bar, '3')
})

test('an interior tempo, clef or key change cannot silently move with the old barline', async () => {
  const base = melody('4/4', "c'1", "d'1")
  for (const command of ['\\tempo 4 = 84', '\\clef alto', '\\key g \\major']) {
    const source = base.replace('\\melody.2 |', command + ' \\melody.2 |')
    assert.deepEqual((await check(source)).errors, [])
    await assert.rejects(rebar(source), refusal, command)
  }
})

test('a slur, crescendo, staccato and text follow their individual attacks across a new barline', async () => {
  const source = melody('5/4', "c'4\\p-1 d'4(\\< e'4^\"dolce\" f'4-. g'4)\\f")
  const before = await verify(source, ['5/4'])
  const result = await rebar(source, { index: 3 })
  const after = await verify(result.source, ['3/4', '3/4'])
  assert.deepEqual(result.focus, { stream: 'melody', bar: '2', index: 0, head: 0 })
  assert.equal(after.events[0].dynamic, 'p')
  assert.equal(after.events[0].fingering, '1')
  assert.deepEqual(after.events[1].slurEnd, { bar: '2', index: 1 })
  assert.deepEqual(after.events[1].hairpinEnd, { bar: '2', index: 1 })
  assert.equal(after.events[2].postMarks[0].value, 'dolce')
  assert.equal(after.events[3].articulation, '-.')
  assert.equal(after.events[4].dynamic, 'f')
  assert.deepEqual(await sounds(after.midi), await sounds(before.midi))
  const { parseMidi } = await import('../renderer/player-midi.js')
  const dynamics = m => parseMidi(m.midi).notes.map(n => n.velocity)
  assert.deepEqual(dynamics(after), dynamics(before))
})

test('refuse lyrics, multiple voices, manual beams, and ties or slurs across a passage boundary', async () => {
  const { source: song } = await editScore(melody('4/4', "c'2 d'2"), {
    action: 'lyrics', stream: 'melody', bar: '1', index: 0, verse: 1, text: 'Hal-lo',
  })
  await assert.rejects(rebar(song), refusal)
  for (const music of ["<< { c'1 } \\\\ { b2 a2 } >>", "c'1-.", "c'8[ d'8] e'2.",
    "\\grace { d'8 } c'1", "\\tuplet 3/2 { c'8 d'8 e'8 } f'2."]) {
    const source = melody('4/4', music)
    assert.deepEqual((await check(source)).errors, [])
    await assert.rejects(rebar(source), refusal, music)
  }
  for (const bars of [["c'1~", "c'1", "d'1"], ["c'1", "d'1~", "d'1"], ["c'1(", "d'1", "e'1)"]]) {
    const source = melody('4/4', ...bars).replace('\\melody.3 |', '\\time 4/4 \\melody.3 |')
    assert.deepEqual((await check(source)).errors, [])
    await assert.rejects(rebar(source, { bar: '2' }), refusal, bars.join(' | '))
  }
})
