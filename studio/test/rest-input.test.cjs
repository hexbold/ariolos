'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { ticks } = require('../rhythm.cjs')

const score = (music, meter = '4/4') => emptyScore('empty', 'Etüde 🎼')
  .replace('{ R1 }', '{ ' + music + ' } % 🎵 R1 r2')
  .replace('4/4', meter).replaceAll('\n', '\r\n')
const selection = { stream: 'melody', bar: '1', index: 0 }
const input = (source, fields) => editScore(source, {
  ...selection, action: 'input', pitch: "fs'", duration: '8', offset: 64, ...fields,
})

test('all seven interior eighth-note positions in a whole-bar rest keep the inserted note in focus', async () => {
  for (let offset = 64; offset < 512; offset += 64) {
    const { source, focus } = await input(score('R1'), { offset })
    assert.deepEqual((await check(source)).errors, [])
    const events = await listEvents(source)
    const note = events[focus.index]
    assert.deepEqual(note.pitches, ["fs'"])
    assert.equal(note.duration, '8')
    assert.equal(events.slice(0, focus.index).reduce((sum, e) => sum + ticks(e.duration), 0), offset)
    assert.equal(events.reduce((sum, e) => sum + ticks(e.duration), 0), 512)
    const { pages } = await engrave(source)
    const head = pages[0].anchors.find(a => a.a === 'n:melody.1:' + focus.index + '/h0')
    assert.equal(head?.line, note.line)
    assert.equal(head?.col, note.col)
  }
  const first = await input(score('R1'), { offset: 192 })
  assert.equal(first.source, score("r4 r8 fs'8 r2"))
  assert.deepEqual(first.focus, { ...selection, index: 2, head: 0 })
  const next = await editScore(first.source, { ...first.focus, index: first.focus.index + 1,
    action: 'input', pitch: "bf'", duration: '4' })
  assert.equal(next.source, score("r4 r8 fs'8 bf'4 r4"))
})

test('offset is local to the selected rest while padding follows the actual beats of the voice', async () => {
  for (const [music, fields, expected, index, meter] of [
    ['r2.', { offset: 128, duration: '4.' }, "r4 fs'4. r8", 1, '3/4'],
    ['R2..', { duration: '8.' }, "r8 fs'8. r16 r8 r4 r8", 1, '7/8'],
    ["c'8 r2 r8 r4", { index: 1, offset: 192 }, "c'8 r8 r4 fs'8 r8 r4", 3],
    ['s4 r2 r4', { index: 1 }, "s4 r8 fs'8 r4 r4", 2],
    ["\\tuplet 3/2 { c'4 d'4 e'4 } r2", { index: 3 }, "\\tuplet 3/2 { c'4 d'4 e'4 } r8 fs'8 r4", 4],
  ]) {
    const { source, focus } = await input(score(music, meter), fields)
    assert.equal(source, score(expected, meter))
    assert.deepEqual(focus, { ...selection, index, head: 0 })
    assert.deepEqual((await check(source)).errors, [])
  }
})

test('consume only adjacent ordinary rests as needed, preserving later music, text and compact notation', async () => {
  const cases = [
    ['r4 r8\tr8 r4 c4-.', '4.', "r8 fs'4. r4 c4-."],
    ['r 4 r2 d4^"r2"', '2', "r8 fs'2 r8 d4^\"r2\""],
    ['r4r2r4', '2', "r8 fs'2 r8r4"],
    ['r4 r4\\p r2', '8', "r8 fs'8 r4\\p r2"],
  ]
  for (const [before, duration, after] of cases) {
    const { source } = await input(score(before), { duration })
    assert.equal(source, score(after))
    assert.deepEqual((await check(source)).errors, [])
  }
})

test('global focus follows the inserted note in voice two without changing the first voice', async () => {
  const original = score("<< { c'1 } \\\\ { r1 } >>")
  const { source, focus } = await input(original, { index: 1, offset: 192 })
  assert.equal(source, score("<< { c'1 } \\\\ { r4 r8 fs'8 r2 } >>"))
  assert.deepEqual(focus, { ...selection, index: 3, head: 0 })
  const note = (await listEvents(source))[focus.index]
  assert.equal(note.voice, 2)
  assert.equal(note.voiceIndex, 2)
  assert.equal(note.onset, 192)
  assert.ok((await engrave(source)).pages[0].anchors.some(a => a.a === 'n:melody.1:3/h0'))
})

test('an explicit interior rest keeps its own duration, printed anchor and next input position', async () => {
  for (const [music, offset, duration, expected, index, meter] of [
    ['R1', 128, '4', 'r4 r4 r2', 1],
    ['R1', 192, '8', 'r4 r8 r8 r2', 2],
    ['R1*5/4', 512, '4', 'r1 r4', 1, '5/4'],
    ["r4 r2 c'4-.", 64, '2', "r8 r2 r8 c'4-.", 1],
  ]) {
    const original = score(music, meter)
    const { source, focus } = await input(original, { pitch: 'r', offset, duration, acrossBars: true })
    assert.equal(source, score(expected, meter))
    assert.deepEqual(focus, { ...selection, index, head: 0 })
    const events = await listEvents(source)
    const rest = events[index]
    assert.deepEqual(rest.pitches, [])
    assert.equal(rest.onset, offset)
    assert.equal(rest.duration, duration)
    if (events[index + 1]) assert.equal(events[index + 1].onset, offset + ticks(duration))
    const { pages } = await engrave(source)
    assert.ok(pages[0].anchors.some(a => a.role === 'rest' && a.a === 'n:melody.1:' + index &&
      a.line === rest.line && a.col === rest.col))
    if (music.includes("c'")) assert.deepEqual((await playback(source)).midi, (await playback(original)).midi)
  }
})

test('rest offsets are local to the selected voice, with no change on re-entering the same value', async () => {
  const original = score("<< { c'1 } \\\\ { d4 r2. } >>")
  const { source, focus } = await input(original, { index: 2, pitch: 'r', offset: 128, duration: '4' })
  assert.equal(source, score("<< { c'1 } \\\\ { d4 r4 r4 r4 } >>"))
  assert.deepEqual(focus, { ...selection, index: 3, head: 0 })
  const rest = (await listEvents(source))[focus.index]
  assert.deepEqual([rest.voice, rest.voiceIndex, rest.onset], [2, 2, 256])
  for (const [before, index, duration] of [[source, 3, '4'], [score('R1'), 0, '1'], [score('r4\\fermata r2.'), 0, '4']]) {
    const repeat = await input(before, { index, pitch: 'r', duration, offset: undefined, acrossBars: true })
    assert.equal(repeat.source, before)
    assert.deepEqual(repeat.focus, { ...selection, index, head: 0 })
  }
})

test('a rest offset cannot move a marking, replace a note or carry into another bar', async () => {
  const fields = { pitch: 'r', duration: '2', offset: 128, acrossBars: true }
  for (const music of ['r2\\fermata r2', 'r2 r2\\f', "r2 c'2", 'r2 s2', 'r2 \\clef bass r2', 'R1\\p'])
    await assert.rejects(input(score(music), fields), { code: 'unsupported_edit' })
  await assert.rejects(input(score("c'2 r2"), fields), { code: 'invalid_edit' })
  await assert.rejects(input(score('R1'), { ...fields, offset: 1 }), { code: 'unsupported_edit' })
  const pair = score('R1').replace('melody = {', 'melody.2 = { R1 }\r\nmelody = {')
    .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
  await assert.rejects(input(pair, { ...fields, offset: 384 }), { code: 'unsupported_edit' })
})

test('never split or consume marked rests, tuplets, commands, spacers, sounding notes or the next bar', async () => {
  for (const music of [
    'r2\\f r2', 'r2^"x" r2', 'r2\\fermata r2', 'r2 \\caesura r2', 'r2\\sustainOn r2\\sustainOff',
    "\\tuplet 3/2 { r4 c'4 d'4 } r2", 'r2 r2\\f', 'r2 r2^"x"', 'r2 r2 \\breathe',
    'r2 \\clef bass r2', 'r2 \\ottava #1 r2 \\ottava #0', "r2 c'2", "r2 <c' e'>2", 'r2 s2',
    'r2 R2', 'r2 \\tuplet 3/2 { r4 c4 e4 }',
  ]) await assert.rejects(input(score(music), { duration: '2' }), { code: 'unsupported_edit' }, music)
  for (const music of ["c'2 d'2", "<c' e'>2 r2"])
    await assert.rejects(input(score(music)), { code: 'invalid_edit' }, music)
  const source = score('R1').replace('melody = {', 'melody.2 = { R1 }\r\nmelody = {')
    .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
  assert.deepEqual((await check(source)).errors, [])
  await assert.rejects(input(source, { duration: '1' }), { code: 'unsupported_edit' })
})

test('invalid offsets, unsafe source values and unrepresentable remaining time are rejected', async () => {
  for (const offset of [-1, 0, '64', 1.5, 256, 511, NaN, Infinity, null, true])
    await assert.rejects(input(score('r2 r2'), { offset }), { code: 'invalid_edit' })
  for (const fields of [{ pitch: "c'4 d'" }, { pitch: 'r4' }, { pitch: 'R' }, { duration: '4\\p' }, { duration: 4 }])
    await assert.rejects(input(score('R1'), fields), { code: 'invalid_edit' })
  for (const fields of [{ offset: 1 }, { offset: 4, duration: '128.' }])
    await assert.rejects(input(score('R1'), fields), { code: 'unsupported_edit' })
})
