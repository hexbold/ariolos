'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parse, eventsInBar, listEvents, editScore, marks, checkPitch, patchRange } = require('../edit.cjs')
const { readVoicesInBar, readableVoiceItems, voicesInBar, projectVoice } = require('../voices.cjs')
const { transposeMusicPatches } = require('../transpose-music.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const sim = (...voices) => '<< ' + voices.map(notes => '{ ' + notes + ' }').join(' \\\\ ') + ' >>'
const piece = (...voices) => emptyScore('empty', 'Stimmen 🎵')
  .replace('melody.1 = { R1 }', "melody.1 = { " + sim(...voices) + " } % 🎻 \\tempo 4=89 c16\nmelody.2 = { g'1 }")
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |').replaceAll('\n', '\r\n')
const four = piece("c''2 \\grace { d''16 } <e'' g''>2", "s4 d'4 \\tempo 4=89 e'2",
  's2 \\grace { c16 } d2', 'r2 f,2')
const stream = 'melody', prefix = '/measures/0/bars/melody/items/0/items/'
const up = { steps: 1, semitones: 2, includeHarmony: false }
const blocked = { code: 'unsupported_edit' }
const snapshot = async source => ({ source, ...await parse(source), eventsInBar, marks, checkPitch })
const view = data => readVoicesInBar(data, 0, stream, { clef: 'treble' })

test('four voices · logical addresses include spacers, engraved addresses also include every preceding grace', async () => {
  const data = await snapshot(four)
  const { model, locations } = data
  const original = structuredClone(model)
  assert.equal(voicesInBar(model, locations, 0, stream), null)
  const branches = view(data)
  assert.ok(branches.every(branch => branch.readOnly))
  assert.deepEqual(branches.map(b => [b.voice, b.offset, b.count]), [[1, 0, 2], [2, 2, 3], [3, 5, 2], [4, 7, 2]])
  const local = '/measures/0/bars/melody/items/'
  for (const [voice, path] of [[0, '1/items/0'], [0, '2/notes/1'], [1, '3'], [2, '1/items/0'], [3, '1']])
    assert.equal(branches[voice].locations.get(local + path), locations.get(prefix + voice * 2 + '/items/' + path))
  assert.deepEqual(model, original)
  assert.equal(voicesInBar(model, locations, 0, stream), null)
  const [events, { pages }, verdict] = await Promise.all([listEvents(four, { sourceSpans: true }), engrave(four), check(four)])
  assert.deepEqual(verdict.errors, [])
  const last = events.pop()
  assert.equal(last.bar, '2')
  assert.equal(last.clef, 'treble')
  assert.ok(!last.voiceLimited)
  assert.deepEqual(events.map(e => [e.voice, e.voiceIndex, e.index, e.engravingIndex ?? e.index, e.onset]), [
    [1, 0, 0, 0, 0], [1, 1, 1, 2, 256], [2, 1, 3, 4, 128], [2, 2, 4, 5, 256],
    [3, 1, 6, 8, 256], [4, 0, 7, 9, 0], [4, 1, 8, 10, 256],
  ])
  const slice = ({ start, end }) => four.slice(start, end)
  assert.deepEqual(events.map(e => slice(e.sourceSpan)), ["c''2", "<e'' g''>2", "d'4", "e'2", 'd2', 'r2', 'f,2'])
  const anchors = new Map(pages[0].anchors.map(a => [a.a, a]))
  const printed = n => 'n:melody.1:' + n
  for (const e of events) {
    assert.equal(e.voiceLimited, true)
    const k = e.engravingIndex ?? e.index
    const main = anchors.get(printed(k) + (e.pitches.length ? '/h0' : ''))
    assert.deepEqual([main.line, main.col], [e.line, e.col])
    for (const [j, note] of (e.grace?.notes || []).entries()) {
      const grace = anchors.get(printed(k - e.grace.notes.length + j) + '/h0')
      const span = e.sourceSpan.marks.find(m => m.role === 'grace' && m.markIndex === j)
      assert.equal(slice(span), note.pitch + note.duration)
      assert.equal(grace.line, e.line)
      assert.equal(grace.col, Array.from(four.slice(four.lastIndexOf('\n', span.start) + 1, span.start)).length)
    }
  }
  assert.ok(anchors.has(printed(2) + '/h1'))
  assert.match(pages[0].svg, /data-role="tempo" data-a="m:1\/tempo\.0"/)
})

test('transposition visits each real attack once using logical offsets and preserves simultaneous MIDI and tempo', async () => {
  const data = await snapshot(four)
  const visited = []
  data.visitEvent = (e, offset) => visited.push([e.index + offset, e.engravingIndex ?? e.index + offset])
  const moved = patchRange(four, transposeMusicPatches(data, 0, 0, up))
  assert.deepEqual(visited, [[0, 0], [1, 2], [3, 4], [4, 5], [6, 8], [7, 9], [8, 10]])
  assert.equal(moved, piece("d''2 \\grace { e''16 } <fs'' a''>2", "s4 e'4 \\tempo 4=89 fs'2",
    's2 \\grace { d16 } e2', 'r2 g,2'))
  async function song(source) {
    const { midi, bar_map } = await playback(source)
    return parseMidi(midi, bar_map)
  }
  const before = await song(four), after = await song(moved)
  assert.deepEqual(after.timeline, before.timeline)
  assert.deepEqual(after.notes, before.notes.map(n => n.time < before.bars[1].time - 1e-6 ? { ...n, key: n.key + 2 } : n))
})

test('branch-local tempo and graces do not enable rewriting, consuming or transferring a voice', async () => {
  for (const source of [piece("c''2 \\tempo 4=112 d''2", 'r1'), piece("c''2 \\grace { d''16 } e''2", 'r1')]) {
    const data = await snapshot(source)
    const { model, locations } = data
    assert.equal(voicesInBar(model, locations, 0, stream), null)
    assert.equal(view(data).length, 2)
    const at = { stream, bar: '1', index: 0 }
    const target = { stream, bar: '1', index: 2 }
    assert.throws(() => projectVoice(model, locations,
      { stream, bar: '2', index: 0, action: 'range', operation: 'copy', to: target }), blocked)
    for (const change of [
      { action: 'addVoice' }, { action: 'removeVoice', voice: 2 },
      { action: 'input', mode: 'insert', duration: '4', pitch: "f'" },
      { action: 'swapVoices', voice: 2 }, { action: 'moveToVoice', voice: 2 },
      { action: 'tempo', atBeat: true, index: 1, unit: '4', bpm: 104 },
      { ...target, action: 'restVisibility', visible: false },
    ]) await assert.rejects(editScore(source, { ...at, ...change }), blocked)
    assert.equal((await editScore(source, { ...at, bar: '2', action: 'pitch', pitch: "a'" })).source,
      source.replace("melody.2 = { g'1", "melody.2 = { a'1"))
  }
})

test('corrections cannot bring back a grace unison through the other voice or the delayed principal', async () => {
  const source = piece("c''1", "f2 \\grace { d''16 } g2")
  const move = (index, pitch) => editScore(source, { stream, bar: '1', index, action: 'pitch', pitch })
  for (const [index, pitch] of [[0, "d''"], [0, "css''"], [0, 'g'], [2, "c''"]])
    await assert.rejects(move(index, pitch), /same pitch in another voice/)
  const boundary = piece("r8 c''8 r2.", "\\grace { f8 } g1")
  for (const [index, pitch] of [[1, 'g'], [3, "c''"]])
    await assert.rejects(editScore(boundary, { stream, bar: '1', index, action: 'pitch', pitch }), /same pitch in another voice/)
  assert.equal((await move(0, "b'")).source, source.replace("c''1", "b'1"))
  assert.equal((await move(2, 'a')).source, source.replace('g2 }', 'a2 }'))
})

test('complete tuplets and graces retain their local offsets and exact native times', async () => {
  const source = piece("\\grace { d''16 e''16 } f''1", "\\tuplet 3/2 { c'8 d'8 e'8 } \\tempo 4=100 g'2.")
  const data = await snapshot(source)
  const branches = view(data)
  assert.deepEqual(branches[1].events.map(e => e.onset), [0, 128 / 3, 256 / 3, 128])
  const events = (await listEvents(source)).filter(e => e.bar === '1')
  assert.deepEqual(events.map(e => e.engravingIndex), [2, 3, 4, 5, 6])
  assert.deepEqual(events.map(e => e.tuplet?.start), [undefined, 1, 1, 1, undefined])
  const anchors = (await engrave(source)).pages[0].anchors
  for (const event of events)
    assert.equal(anchors.find(a => a.a === 'n:melody.1:' + event.engravingIndex + '/h0').col, event.col)
})

test('reject stale grace and head locations, unequal lengths, ambiguous groups and incomplete source tokens', async () => {
  for (const path of ['0/items/1/items/0', '0/items/2/notes/1', '2/items/3', '4/items/1/items/0']) {
    const data = await snapshot(four)
    assert.ok(data.locations.delete(prefix + path))
    assert.equal(view(data), null)
    assert.throws(() => transposeMusicPatches(data, 0, 0, up), blocked)
  }
  for (const source of [
    piece("c''2 \\grace { d''16 } e''2", "g'2"),
    piece("\\grace { d''16-. } e''1", 'r1'),
    piece("c''2 \\tempo 4=96 d''", 'r1'),
    piece("c''2 \\grace { d''16 } \\grace { e''16 } f''2", 'r1'),
  ]) assert.equal(view(await snapshot(source)), null)
  assert.equal(readableVoiceItems([{ type: 'clef', value: 'bass' }]), false)
  const ordinary = await snapshot(piece("c''2 d''2", "g'1"))
  assert.ok(view(ordinary).every(b => !b.readOnly && b.events.every(e => !e.data.voiceLimited)))
  assert.equal(voicesInBar(ordinary.model, ordinary.locations, 0, stream).length, 2)
})
