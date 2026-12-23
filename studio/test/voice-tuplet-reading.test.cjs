'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { parse, editScore, eventsInBar, listEvents } = require('../edit.cjs')
const { readVoicesInBar, voicesInBar, projectVoice } = require('../voices.cjs')
const { check, inspect, engrave, playback } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')

const piece = (...voices) => emptyScore('empty', 'Trio 🎵')
  .replace('melody.1 = { R1 }', 'melody.1 = { << ' + voices.map(notes => '{ ' + notes + ' }').join(' \\\\ ') +
    " >> } % 🎻 \\tempo 4=89 c16\nmelody.2 = { g'1 }")
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |').replaceAll('\n', '\r\n')
const upper = "\\tuplet 3/2 { \\grace { b'16 } c''8 d''8 \\appoggiatura { f''16 g''32 } e''8 } f''2."
const middle = "s4 \\tuplet 3/2 { d'8 \\acciaccatura { e'32 } <f'-2 a'-4>8-. g'8 } \\tempo 4=110 a'2"
const lower = '\\slashedGrace { c16 } d2 e2'
const bass = 'r4 \\tuplet 5/4 { c,16 d,16 \\grace { e,16 } f,16 g,16 a,16 } b,2'
const source = piece(upper, middle, lower, bass)
const stream = 'melody', target = { stream, bar: '1', index: 6 }
const prefix = '/measures/0/bars/melody/items/0/items/'
const blocked = { code: 'unsupported_edit' }
const read = snapshot => readVoicesInBar({ source, ...snapshot, eventsInBar }, 0, stream)

async function printed(text) {
  const [layout, summary, events, verdict] = await Promise.all([
    engrave(text), inspect(text), listEvents(text, { sourceSpans: true }), check(text),
  ])
  assert.deepEqual(verdict.errors, [])
  const index = makeIndex({ ...layout, summary }, events)
  assert.equal(index.ordered.length, events.length)
  const marks = index.marks.flat()
  assert.deepEqual(marks.filter(m => m.role === 'tuplet').map(m => [m.event.index, m.anchor.a]),
    [[0, 'n:melody.1:0/tuplet'], [5, 'n:melody.1:8/tuplet'], [12, 'n:melody.1:17/tuplet']])
  const notes = new Map(layout.pages[0].anchors.filter(a => a.role === 'note_head' && a.a.startsWith('n:melody.1:'))
    .map(a => [a.a, a]))
  const verify = (id, start) => {
    const anchor = notes.get(id)
    assert.ok(anchor, id)
    const lines = text.slice(0, start).split('\n')
    assert.deepEqual([anchor.line, anchor.col], [lines.length, Array.from(lines.at(-1)).length])
    notes.delete(id)
  }
  for (const e of events.filter(e => e.bar === '1')) {
    const span = e.sourceSpan
    for (const [head, [start, end]] of span.heads.entries()) {
      assert.equal(text.slice(start, end), e.pitches[head])
      verify('n:melody.1:' + e.engravingIndex + '/h' + head, start)
    }
    for (const [j, note] of (e.grace?.notes || []).entries()) {
      const { start, end } = span.marks.find(m => m.role === 'grace' && m.markIndex === j)
      const grace = marks.find(m => m.role === 'grace' && m.event.index === e.index && m.markIndex === j)
      assert.equal(text.slice(start, end), note.pitch + note.duration)
      assert.equal(grace.value, note.pitch)
      verify(grace.anchor.a, start)
    }
  }
  assert.equal(notes.size, 0)
  return { events, marks }
}

test('graces in three tuplets and another voice use the full staff order without moving any beat', async () => {
  const snapshot = await parse(source)
  const parts = read(snapshot)
  assert.ok(parts.every(p => p.readOnly))
  assert.deepEqual(parts.map(p => [p.voice, p.offset, p.count]), [[1, 0, 4], [2, 4, 5], [3, 9, 2], [4, 11, 7]])
  assert.deepEqual(parts.map(p => p.events.at(-1).finish), [512, 512, 512, 512])
  const { events } = await printed(source)
  const next = events.pop()
  assert.deepEqual([next.bar, next.clef, next.index, next.engravingIndex], ['2', 'treble', 0, undefined])
  assert.ok(events.every(e => e.voiceLimited))
  assert.deepEqual(events.map(e => [e.voice, e.voiceIndex, e.index, e.engravingIndex, e.onset]), [
    [1, 0, 0, 1, 0], [1, 1, 1, 2, 128 / 3], [1, 2, 2, 5, 256 / 3], [1, 3, 3, 6, 128],
    [2, 1, 5, 8, 128], [2, 2, 6, 10, 128 + 128 / 3], [2, 3, 7, 11, 128 + 256 / 3], [2, 4, 8, 12, 256],
    [3, 0, 9, 14, 0], [3, 1, 10, 15, 256], [4, 0, 11, 16, 0], [4, 1, 12, 17, 128],
    [4, 2, 13, 18, 153.6], [4, 3, 14, 20, 179.2], [4, 4, 15, 21, 204.8], [4, 5, 16, 22, 230.4], [4, 6, 17, 23, 256],
  ])
  for (const [start, actual] of [[0, 3], [5, 3], [12, 5]]) {
    for (let index = 0; index < actual; index++) {
      const e = events.find(e => e.index === start + index)
      assert.deepEqual(e.tuplet, { actual, normal: actual - 1, start, count: actual, index })
      assert.equal(e.tupletGraces, true)
    }
  }
})

test('a marked chord in voice two keeps the logical focus and every source and engraving address', async () => {
  let text = source
  for (const change of [
    { action: 'headFingering', head: 1, value: '5' },
    { action: 'articulation', markIndex: 2, value: '->' },
    { action: 'text', value: 'dolce' },
    { action: 'pitch', head: 1, pitch: "b'" },
  ]) {
    const result = await editScore(text, { ...target, ...change })
    assert.deepEqual(result.focus, { ...target, head: change.head ?? 0 })
    text = result.source
  }
  assert.equal(text, source.replace("a'-4>8-.", "b'-5>8^\"dolce\"->"))
  const { events, marks } = await printed(text)
  const chord = events.find(e => e.index === 6)
  assert.deepEqual(chord.sourceSpan.marks.map(m => [m.role, m.markIndex, text.slice(m.start, m.end)]), [
    ['grace', 0, "e'32"], ['fingering', 0, '-2'], ['fingering', 1, '-5'], ['text', 2, '^"dolce"'], ['articulation', 3, '->'],
  ])
  for (const [j, role] of ['fingering', 'fingering', 'text', 'articulation'].entries()) {
    const mark = marks.find(m => m.role === role && m.event.index === 6 && m.markIndex === j)
    assert.equal(mark?.anchor.a, 'n:melody.1:10/m' + j)
  }
})

test('a dynamic belongs to the delayed principal and respects simultaneous signs on other voices', async () => {
  const place = { ...target, action: 'dynamic', value: 'p' }
  const first = await editScore(source, place)
  assert.equal(first.source, source.replace('>8-.', '>8\\p-.'))
  const { events, marks } = await printed(first.source)
  const dynamic = marks.find(m => m.role === 'dynamic')
  assert.deepEqual([dynamic.event.index, dynamic.anchor.a, dynamic.markIndex], [6, 'n:melody.1:10/m2', 2])
  const span = events.find(e => e.index === 6).sourceSpan.marks.find(m => m.role === 'dynamic')
  assert.equal(first.source.slice(span.start, span.end), '\\p')
  const updated = await editScore(first.source, { ...place, markIndex: 2, value: 'mf' })
  assert.equal(updated.source, source.replace('>8-.', '>8\\mf-.'))
  assert.equal((await editScore(updated.source, { ...place, markIndex: 2, value: '' })).source, source)
  const occupied = piece(upper, middle, 's4 \\tuplet 3/2 { c8 \\grace { d16 } e8\\f f8 } g2')
  await assert.rejects(editScore(occupied, place), /Another voice has a dynamic/)
})

test('transposing a whole bar includes every ornament once and keeps MIDI timing, tempo and the next bar', async () => {
  const result = await editScore(source, { action: 'transposeBars', bar: '1', endBar: '1', targetKey: 'd' })
  const expected = piece(
    "\\tuplet 3/2 { \\grace { cs''16 } d''8 e''8 \\appoggiatura { g''16 a''32 } fs''8 } g''2.",
    "s4 \\tuplet 3/2 { e'8 \\acciaccatura { fs'32 } <g'-2 b'-4>8-. a'8 } \\tempo 4=110 b'2",
    '\\slashedGrace { d16 } e2 fs2',
    'r4 \\tuplet 5/4 { d,16 e,16 \\grace { fs,16 } g,16 a,16 b,16 } cs2')
  assert.equal(result.source, expected.replace('\\key c ', '\\key d ').replace('\\melody.2 |', '\\key c \\major \\melody.2 |'))
  await printed(result.source)
  const music = async text => {
    const { midi, bar_map } = await playback(text)
    return parseMidi(midi, bar_map)
  }
  const before = await music(source), after = await music(result.source)
  assert.equal(before.notes.length, 24)
  assert.deepEqual(after.timeline, before.timeline)
  assert.deepEqual(after.notes, before.notes.map(n => n.time < before.bars[1].time - 1e-6 ? { ...n, key: n.key + 2 } : n))
})

test('missing nested positions, crossed voices and structural changes cannot reuse the read projection', async () => {
  const { model, locations } = await parse(source)
  assert.equal(voicesInBar(model, locations, 0, stream), null)
  for (const path of ['0/items/0/items/3/items/1', '2/items/1/items/1/items/0',
    '2/items/1/items/2/notes/1', '6/items/1/items/2/items/0']) {
    const missing = new Map(locations)
    assert.ok(missing.delete(prefix + path))
    assert.equal(read({ model, locations: missing }), null)
  }
  for (const change of [
    { action: 'duration', duration: '4' }, { action: 'untuplet' }, { action: 'removeVoice', voice: 4 },
    { action: 'input', mode: 'insert', duration: '8', pitch: "f'" },
    { action: 'articulation', markIndex: 2, to: { ...target, index: 14 } },
    { action: 'range', operation: 'clear', end: { ...target, index: 7 } },
  ]) {
    const request = { ...target, ...change }
    assert.throws(() => projectVoice(model, locations, request, { source, eventsInBar }), blocked)
    await assert.rejects(editScore(source, request), blocked)
  }
  await assert.rejects(editScore(source, { ...target, action: 'pitch', pitch: "f''" }), /same pitch in another voice/)
})
