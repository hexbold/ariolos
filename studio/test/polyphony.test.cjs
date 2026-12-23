'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const notation = import('../renderer/notation.js')

const sim = (...voices) => '<< ' + voices.map(v => '{ ' + v + ' }').join(' \\\\ ') + ' >>'
const address = (index, bar = '1') => ({ stream: 'melody', bar, index })
const score = (...music) => emptyScore('empty', 'Voices · 🎵')
  .replace('melody.1 = { R1 }', music.map((notes, i) => 'melody.' + (i + 1) + ' = { ' + notes + ' }').join('\n'))
  .replace('\\melody.1 |', music.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))

async function preview(source) {
  const [events, summary, render, { makeIndex }, validation] = await Promise.all([
    listEvents(source), inspect(source), engrave(source), notation, check(source),
  ])
  assert.deepEqual(validation.errors, [])
  const index = makeIndex({ ...render, summary }, events)
  assert.equal(index.ordered.length, events.length)
  return index
}

test('switching voice on a shared head selects the correct source location, including input and arrow navigation', async () => {
  const { hitObject, voiceAt, phraseBetween } = await notation
  const notes = "c'4 d'4 e'4 f'4"
  const source = score(sim(notes, notes), sim("g'1", "c'1"), "a'1")
  const index = await preview(source)
  const [one, , , final, two, , , lowerFinal, top, lower, last] = index.ordered
  assert.ok(final.next === top && lowerFinal.next === lower && top.next === last && !lower.next)
  assert.equal(last.clef, 'treble')
  assert.ok(voiceAt(index, one, 2) === two)
  assert.ok(voiceAt(index, lowerFinal, 1) === final)
  assert.deepEqual(phraseBetween(one, two), [])
  const a = one.heads[0]
  for (const w of [430, 940, 2048]) for (const preferred of [one, two]) {
    for (const input of [true, false]) {
      const hit = hitObject(index, 0, a.left + a.width / 2, a.top + a.height / 2, w, w * 297 / 210, input, preferred)
      assert.equal(hit?.event.id, preferred.id)
    }
  }
  const result = await editScore(source, { ...address(4), action: 'pitch', pitch: "b" })
  assert.equal(result.source, score(sim(notes, "b4 d'4 e'4 f'4"), sim("g'1", "c'1"), "a'1"))
  assert.equal(result.focus.index, 4)
})

test('new voice starts at the selected beat, splits rests and leaves the original voice untouched', async () => {
  const upper = "c'4 d'8 e'8 f'2"
  const added = await editScore(score(upper), { ...address(2), action: 'addVoice' })
  assert.equal(added.source, score(sim(upper, 'r4 r8 r8 r2')))
  const note = (await listEvents(added.source))[added.focus.index]
  assert.equal(note.voice, 2)
  assert.equal(note.onset, 192)
  const written = await editScore(added.source, { ...added.focus, action: 'input', pitch: 'g', duration: '8' })
  assert.equal(written.source, score(sim(upper, 'r4 r8 g8 r2')))
  const idx = await preview(written.source)
  assert.ok((await notation).voiceAt(idx, idx.ordered[6], 1) === idx.ordered[2])
  await assert.rejects(editScore(written.source, { ...written.focus, action: 'removeVoice' }), /empty voice/)
  const original = await editScore(added.source, { ...added.focus, action: 'removeVoice' })
  assert.equal(original.source, score(upper))
})

test('local rhythm, range edits and markings cannot cross into a different simultaneous voice', async () => {
  const upper = "c''2 d''2"
  const source = score(sim(upper, "c'4\\p d'4 e'4 f'4"))
  const slur = await editScore(source, { ...address(2), action: 'range', operation: 'slur', end: address(5) })
  const moved = await editScore(slur.source, {
    ...address(2), action: 'range', operation: 'slur', end: address(5), moveStart: address(3),
  })
  assert.equal(moved.focus.index, 3)
  const dynamic = await editScore(moved.source, { ...address(2), action: 'dynamic', to: address(5) })
  assert.equal(dynamic.focus.index, 5)
  assert.equal(dynamic.source, score(sim(upper, "c'4 d'4( e'4 f'4\\p)")))
  const idx = await preview(dynamic.source)
  const mark = idx.marks[0].find(m => m.role === 'slur')
  assert.equal(mark.event.index, 3)
  assert.equal(mark.last.index, 5)
  assert.ok(!(await notation).acceptsMark(mark, idx.ordered[0], 'start'))
  for (const change of [
    { ...address(0), action: 'range', operation: 'clear', end: address(2) },
    { ...address(2), action: 'dynamic', to: address(1) },
    { ...address(2), action: 'range', operation: 'slur', end: address(5), moveStart: address(1) },
  ]) await assert.rejects(editScore(source, change), /same voice/)
  await assert.rejects(editScore(source, { ...address(1), action: 'duration', duration: '1' }), /rests/)
})

test('a tuplet in the second voice keeps its own onset map, focus and sounding length', async () => {
  const upper = "e''1"
  const start = score(sim(upper, 'r1'))
  const created = await editScore(start, { ...address(1), action: 'tuplet', duration: '4' })
  const dissolved = await editScore(created.source, { ...address(3), action: 'untuplet' })
  assert.equal(dissolved.focus.index, 1)
  assert.equal(dissolved.source, score(sim(upper, 'r4 r4 r2')))
  let source = created.source
  for (const [i, pitch] of ['c', 'd', 'e'].entries()) {
    const result = await editScore(source, { ...address(i + 1), action: 'input', pitch, duration: '8' })
    assert.equal(result.focus.index, i + 1)
    source = result.source
  }
  const result = await editScore(source, { ...address(2), action: 'transpose', semitones: 1 })
  assert.equal(result.source, score(sim(upper, '\\tuplet 3/2 { c8 ds8 e8 } r4 r2')))
  const idx = await preview(result.source)
  assert.equal(idx.ordered[3].tuplet.start, 1)
  assert.equal(idx.ordered[4].onset, 128)
  assert.equal(idx.marks[0].find(m => m.role === 'tuplet')?.event.voice, 2)
  const { bar_map } = await playback(result.source)
  assert.equal(bar_map.duration_ticks, bar_map.ppq * 4)
})
