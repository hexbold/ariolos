'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const one = "c''2 \\grace { d''16 e''16 } f''4~ f''4"
const two = "s4 <a c'>4 \\tempo \"Andante\" 4=60 <b d'>4-1-.^\"dolce\"\\p g4"
const piece = (upper = one, lower = two) => emptyScore('empty', 'Stimmen 🎵')
  .replace('melody.1 = { R1 }', [
    "% 🎻 f''4~ f''4 <b d'>4-1-.^\"dolce\"\\p",
    'melody.1 = { << { ' + upper + ' } \\\\ { ' + lower + ' } >> }',
    "melody.2 = { g'1 }",
  ].join('\n'))
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |').replaceAll('\n', '\r\n')
const point = (index, head = 0) => ({ stream: 'melody', bar: '1', index, head })
const here = point(5, 1)

async function apply(source, address, change, expected) {
  const result = await editScore(source, { ...address, ...change })
  assert.deepEqual(result.focus, address)
  assert.equal(result.source, expected)
  assert.deepEqual((await check(result.source)).errors, [])
  return result.source
}

async function inspect(source) {
  const [events, { pages }, { midi, bar_map }] = await Promise.all([
    listEvents(source, { sourceSpans: true }), engrave(source), playback(source),
  ])
  const { notes, timeline } = parseMidi(midi, bar_map)
  const anchors = new Map(pages[0].anchors.map(a => [a.a, a]))
  const glyph = (slot, token) => {
    const id = 'n:melody.1:' + slot
    const a = anchors.get(id)
    assert.ok(a, id)
    assert.ok(source.split('\n')[a.line - 1].startsWith(token, a.col), id + ' → ' + token)
  }
  const bar = events.filter(e => e.bar === '1')
  assert.ok(bar.every(e => e.voiceLimited))
  assert.deepEqual(bar.map(e => [e.voice, e.voiceIndex, e.index, e.engravingIndex ?? e.index, e.onset]), [
    [1, 0, 0, 0, 0], [1, 1, 1, 3, 256], [1, 2, 2, 4, 384],
    [2, 1, 4, 6, 128], [2, 2, 5, 7, 256], [2, 3, 6, 8, 384],
  ])
  assert.match(pages[0].svg, /data-role="tempo" data-a="m:1\/tempo\.0"/)
  assert.deepEqual(timeline.tempos.slice(1).map(t => [t.tick, Math.round(60 / t.secondsPerTick / timeline.ppq)]),
    [[0, 96], [1920, 60]])
  assert.equal(bar_map.bars[1].seconds, 3.25)
  glyph('1/h0', "d''16")
  glyph('2/h0', "e''16")
  glyph('3/t0', '~')
  glyph('6/h0', 'a')
  glyph('8/h0', 'g4')
  return { bar, notes, glyph }
}

test('a second-voice chord uses its global logical index after two graces and a spacer', async () => {
  const initial = piece()
  const before = await inspect(initial)
  const pitched = two.replace("<b d'>", "<b ef'>")
  const corrected = await apply(initial, here, { action: 'pitch', pitch: "ef'" }, piece(one, pitched))
  const forced = pitched.replace("<b ef'>", "<b ef'!>")
  const marked = await apply(corrected, here, { action: 'accidental', value: 'force' }, piece(one, forced))
  const raised = forced.replace("ef'!", "e'!")
  const result = await apply(marked, here, { action: 'transpose', semitones: 1 }, piece(one, raised))
  const { notes, glyph, bar } = await inspect(result)
  glyph('7/h1', "e'!")
  const chord = bar.find(e => e.index === here.index)
  assert.deepEqual(chord.pitches, ['b', "e'"])
  assert.equal(chord.headMarks[1].suffix, '!')
  assert.equal(result.slice(...chord.sourceSpan.heads[1]), "e'")
  assert.equal(before.notes.filter(n => n.key === 62).length, 1)
  assert.deepEqual(notes, before.notes.map(n => n.key === 62 ? { ...n, key: 64 } : n))
})

test('head and chord fingerings, articulation, staff text and dynamics stay attached to the same onset', async () => {
  const target = point(5)
  let lower = two, source = piece()
  for (const [address, change, from, to] of [
    [here, { action: 'headFingering', value: '3' }, "d'>", "d'-3>"],
    [target, { action: 'fingering', markIndex: 1, value: '2' }, '4-1-.', '4-2-.'],
    [target, { action: 'articulation', markIndex: 2, value: '->' }, '4-2-.', '4-2->'],
    [target, { action: 'text', markIndex: 3, value: 'Più dolce' }, '"dolce"', '"Più dolce"'],
    [target, { action: 'dynamic', markIndex: 4, value: 'mf' }, '\\p', '\\mf'],
  ]) {
    lower = lower.replace(from, to)
    source = await apply(source, address, change, piece(one, lower))
  }
  const { bar, glyph } = await inspect(source)
  assert.deepEqual(bar.find(e => e.index === 5).postMarks, [
    { kind: 'fingering', value: '3', head: 1 }, { kind: 'fingering', value: '2' },
    { kind: 'articulation', value: '->' }, { kind: 'text', value: 'Più dolce', direction: 'up' },
    { kind: 'dynamic', value: 'mf' },
  ])
  for (const [i, token] of ['-3', '-2', '->', '^"Più dolce"', '\\mf'].entries()) glyph('7/m' + i, token)
})

test('correcting either end of the tied principal note preserves its grace group and the other voice', async () => {
  const initial = piece()
  const before = await inspect(initial)
  const raised = piece(one.replace("f''4~ f''4", "fs''4~ fs''4"))
  const source = await apply(initial, point(2), { action: 'transpose', semitones: 1 }, raised)
  const { notes, glyph, bar } = await inspect(source)
  glyph('3/h0', "fs''4")
  glyph('4/h0', "fs''4")
  assert.deepEqual(bar[1].grace, before.bar[1].grace)
  assert.ok(bar[1].tied)
  assert.equal(notes.filter(n => n.key === 78).length, 1)
  assert.deepEqual(notes, before.notes.map(n => n.key === 77 ? { ...n, key: 78 } : n))
  await apply(source, point(1), { action: 'pitch', pitch: "f''" }, initial)
})

test('a tied second-voice head after its own grace follows a reordered chord across changing offsets', async () => {
  const music = pitch => piece(one, "s2 \\tempo 4=60 \\grace { d'16 } <" + pitch + "~ a'>2")
    .replace("melody.2 = { g'1 }", "melody.2 = { << { g''1 } \\\\ { <a " + pitch + '>1 } >> }')
  const initial = music("f'")
  const target = { ...point(1, 1), bar: '2' }
  const raised = await apply(initial, target, { action: 'pitch', pitch: "fs'" }, music("fs'"))
  const events = await listEvents(raised)
  const principal = events.find(e => e.bar === '1' && e.index === 4)
  assert.equal(principal.engravingIndex, 7)
  assert.deepEqual(principal.grace.notes, [{ pitch: "d'", duration: '16' }])
  assert.equal(principal.headMarks[0].tied, true)
  assert.deepEqual(events.at(-1).pitches, ['a', "fs'"])
  const anchors = (await engrave(raised)).pages[0].anchors
  for (const id of ['n:melody.1:6/h0', 'n:melody.1:7/t0', 'n:melody.2:1/h1'])
    assert.ok(anchors.some(a => a.a === id), id)
  const { midi, bar_map } = await playback(raised)
  const sustained = parseMidi(midi, bar_map).notes.filter(note => note.key === 66)
  assert.equal(sustained.length, 1)
  assert.ok(sustained[0].time < bar_map.bars[1].seconds && sustained[0].end > bar_map.bars[1].seconds)
  await apply(raised, point(4), { action: 'pitch', pitch: "f'" }, initial)
})

test('a chord symbol can be written and removed in place without splitting the beat', async () => {
  const target = point(4)
  const initial = piece()
  const source = await apply(initial, target, { action: 'harmony', value: 'Fmaj7/A' },
    piece(one, two.replace("<a c'>4", "<a c'>4^\\markup { \\bold \"Fmaj7/A\" }")))
  const { bar, glyph } = await inspect(source)
  assert.equal(bar.find(e => e.index === 4).postMarks[0].value, 'Fmaj7/A')
  glyph('6/m0', '^\\markup')
  await apply(source, target, { action: 'harmony', markIndex: 0, value: '' }, initial)
  await assert.rejects(editScore(initial, { ...target, action: 'harmony', value: 'D7', offset: 64, split: true }),
    { code: 'unsupported_edit' })
})

test('local editing does not authorize moving signs, a dynamic collision or a stale address', async () => {
  const source = piece()
  const target = point(5)
  const blocked = err => ['unsupported_edit', 'invalid_edit'].includes(err.code)
  for (const [markIndex, action] of ['fingering', 'articulation', 'text', 'dynamic'].entries()) {
    for (const index of [1, 6]) await assert.rejects(editScore(source, {
      ...target, action, markIndex, to: point(index),
    }), blocked)
  }
  for (const address of [point(3), point(7), point(5, 2)]) {
    await assert.rejects(editScore(source, { ...address, action: 'pitch', pitch: 'f' }), blocked)
  }
  const collision = piece(one.replace("f''4~", "f''4\\f~"))
  await assert.rejects(editScore(collision, { ...target, action: 'dynamic', markIndex: 3, value: 'mf' }),
    { code: 'unsupported_edit' })
})
