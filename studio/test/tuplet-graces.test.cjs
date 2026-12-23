'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect, playback } = require('../engine.cjs')
const { parse, eventsInBar, listEvents, editScore } = require('../edit.cjs')
const { editGrace, editVoiceGrace } = require('../graces.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')

const score = (...bars) => emptyScore('empty', 'Triolen')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + " } % 🎶 \\grace { b16 }").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const triplet = music => '\\tuplet 3/2 { ' + music + ' }'
const parallel = (...voices) => '<< ' + voices.map(notes => '{ ' + notes + ' }').join(' \\\\ ') + ' >>'
const upper = triplet("\\grace { d''16 } c''8 d''8 e''8") + " f''2."
const piece = music => score(triplet(music) + " f'2.")
const at = (index, head = 0, bar = '1') => ({ stream: 'melody', bar, index, head })
const note = (pitch, duration = '16') => ({ pitch, duration })
const single = { kind: 'grace', notes: [note('b')] }
const remove = { remove: true }
const blocked = { code: 'unsupported_edit' }, invalid = { code: 'invalid_edit' }

async function grace(source, focus, change = single) {
  const result = await editScore(source, { ...focus, action: 'grace', ...change })
  assert.deepEqual(result.focus, focus)
  return result.source
}

async function music(source) {
  const { midi, bar_map } = await playback(source)
  const { notes, timeline } = parseMidi(midi, bar_map)
  return { notes, timeline, ppq: midi.readUInt16BE(12) }
}

async function indexFor(source) {
  const [layout, summary, events] = await Promise.all([engrave(source), inspect(source), listEvents(source, { sourceSpans: true })])
  const index = makeIndex({ ...layout, summary }, events)
  assert.equal(index.ordered.length, events.length)
  assert.ok([...index.barCells.values()].every(cell => !cell.partial))
  return index
}

test('each triplet attack can take a grace without moving the next principal, beat or bar', async () => {
  const notes = ["c'8", "d'8", "e'8"]
  const source = piece(notes.join(' '))
  const before = await music(source)
  for (const [index, token] of notes.entries()) {
    const result = await grace(source, at(index))
    assert.equal(result, source.replace(token, '\\grace { b16 } ' + token))
    const events = await listEvents(result)
    assert.deepEqual(events.map(e => e.index), [0, 1, 2, 3])
    assert.deepEqual(events.map(e => e.onset), [0, 128 / 3, 256 / 3, 128])
    assert.ok(events.every(e => e.tupletGraces))
    assert.deepEqual(events[index].tuplet, { actual: 3, normal: 2, count: 3, index, start: 0 })
    assert.deepEqual(events[index].grace, single)
    const after = await music(result)
    assert.deepEqual(after.timeline, before.timeline)
    assert.equal(after.notes.length, before.notes.length + 1)
    const close = (x, y) => assert.ok(Math.abs(x - y) < 1e-8, x + ' versus ' + y)
    const extra = after.notes.splice(index, 1)[0]
    assert.equal(extra.key, 59)
    close(extra.time, before.notes[index].time)
    assert.ok(extra.end > extra.time)
    for (const [j, main] of after.notes.entries()) {
      assert.equal(main.key, before.notes[j].key)
      close(main.time, j === index ? extra.end : before.notes[j].time)
      close(main.end, before.notes[j].end)
    }
    assert.equal(await grace(result, at(index), remove), source)
  }
})

test('a bracket starting on a grace belongs to the first principal, even after an earlier grace in the same bar', async () => {
  const scoreWith = (first, last) => score("\\grace { g16 } c'4 " +
    triplet(first + "<e'-1 g'-3>8-. d'8 " + last + "e'8") + " f'2")
  const start = scoreWith('', '')
  const chord = at(1, 1)
  const one = await grace(start, chord)
  const two = await grace(one, chord, { kind: 'acciaccatura', notes: [note('b'), note("c'", '32')] })
  const all = await grace(two, at(3), { kind: 'appoggiatura', notes: [note("fs'")] })
  assert.equal(all, scoreWith("\\acciaccatura { b16 c'32 } ", "\\appoggiatura { fs'16 } "))
  const { ordered, marks } = await indexFor(all)
  assert.deepEqual(ordered.map(e => e.engravingIndex), [1, 4, 5, 7, 8])
  const bracket = marks.flat().find(m => m.role === 'tuplet')
  assert.equal(bracket.anchor.a, 'n:melody.1:2/tuplet')
  assert.equal(bracket.event, ordered[1])
  assert.equal(ordered[1].heads[1].a, 'n:melody.1:4/h1')
  const signs = marks.flat().filter(m => m.role === 'grace')
  assert.deepEqual(signs.map(m => [m.event.index, m.markIndex, m.value, m.anchor.a]), [
    [0, 0, 'g', 'n:melody.1:0/h0'], [1, 0, 'b', 'n:melody.1:2/h0'],
    [1, 1, "c'", 'n:melody.1:3/h0'], [3, 0, "fs'", 'n:melody.1:6/h0'],
  ])
  for (const { event, anchor, markIndex } of signs) {
    const span = event.sourceSpan.marks.find(m => m.role === 'grace' && m.markIndex === markIndex)
    const { pitch, duration } = event.grace.notes[markIndex]
    assert.equal(all.slice(span.start, span.end), pitch + duration)
    assert.ok(all.split('\n')[anchor.line - 1].startsWith(pitch + duration, anchor.col))
  }
  const revised = await editScore(all, { ...chord, action: 'pitch', pitch: "a'" })
  assert.equal(revised.source, all.replace("g'-3", "a'-3"))
  assert.equal(await grace(all, at(3), remove), two)
  assert.equal(await grace(two, chord, remove), start)
  assert.equal(await grace(all, chord, remove), scoreWith('', "\\appoggiatura { fs'16 } "))
})

test('a manually beamed quintuplet preserves custom grace spacing, marks and the following half note', async () => {
  const scoreWith = group => score("\\tuplet 5/4 { c'8[ d'8 " + group + "e'8\\p f'8 g'8] } c'2")
  const original = scoreWith("\\slashedGrace\t{  f' 16  fs'16} ")
  const edited = await grace(original, at(2), { kind: 'grace', notes: [note("ds'", '8.')] })
  assert.equal(edited, scoreWith("\\grace\t{  ds' 8.} "))
  const { ordered } = await indexFor(edited)
  assert.equal(ordered[2].dynamic, 'p')
  assert.deepEqual(ordered[2].tuplet, { actual: 5, normal: 4, count: 5, start: 0, index: 2 })
  assert.equal(ordered.at(-1).onset, 256)
  assert.equal((await music(edited)).notes.at(-1).time, 1.25)
  assert.equal(await grace(edited, at(2), remove), scoreWith(''))
})

test('the 960 PPQ playback budget keeps every repeated grace audible on a 128th triplet', async () => {
  const source = score(triplet('c128 d128 e128') + ' r64 r32 r16 r8 r4 r2')
  const repeated = count => ({ kind: 'grace', notes: Array(count).fill(note('f')) })
  const result = await grace(source, at(0), repeated(10))
  const { ppq, notes } = await music(result)
  assert.equal(ppq, 960)
  assert.deepEqual(notes.map(n => n.key), [...Array(10).fill(53), 48, 50, 52])
  assert.equal(new Set(notes.map(n => n.time)).size, notes.length)
  assert.equal((await indexFor(result)).ordered[0].graceHeads.length, 10)
  await assert.rejects(grace(result, at(0), repeated(11)), /fewer grace notes/)
  await assert.rejects(grace(source, at(0), repeated(16)), /fewer grace notes/)
  assert.equal(await grace(result, at(0), remove), source)
})

test('incoming ties and glissandi are checked within, before and across ornamented tuplets', async () => {
  const incoming = /incoming tie or glissando/
  for (const first of ["c'8~ c'8", "<c'~ g'>8 <c' f'>8", "b8\\glissando c'8"])
    await assert.rejects(grace(piece(first + " e'8"), at(1)), incoming)
  const group = triplet("c'8 d'8 e'8")
  await assert.rejects(grace(score("c'4~ " + group + ' r2'), at(1)), incoming)
  const linked = piece("c'8\\glissando \\grace { b16 } d'8 e'8")
  for (const change of [remove, { kind: 'grace', notes: [note("a'")] }])
    await assert.rejects(grace(linked, at(1), change), incoming)
  const across = tail => score('r2. ' + triplet("\\grace { g16 } e'8 d'8 " + tail), group + ' r2.')
  for (const previous of ["c'8~", "a8\\glissando"])
    await assert.rejects(grace(across(previous), at(0, 0, '2')), incoming)
  const source = across("a8")
  const result = await grace(source, at(0, 0, '2'))
  assert.equal(result, source.replace(group, triplet("\\grace { b16 } c'8 d'8 e'8")))
  assert.equal(await grace(result, at(0, 0, '2'), remove), source)
})

test('the grace reader does not enable structural rewrites, nested or partial tuplets, or stale edits', async () => {
  const source = piece("c'8 \\grace { b16 } d'8 e'8")
  const { model, locations } = await parse(source)
  const read = enabled => eventsInBar(source, locations, model.measures[0], 'melody', 0, {}, false, enabled)
  assert.deepEqual(read(false), [])
  const events = read(true)
  assert.equal(events.length, 4)
  const focus = at(1)
  const edit = changes => editGrace({ source, model, locations, i: 0, focus, events, event: events[1],
    change: { ...focus, action: 'grace', remove: true }, eventsInBar, ...changes })
  assert.throws(() => edit({ focus: at(0) }), blocked)
  assert.ok(locations.delete('/measures/0/bars/melody/items/0/items/1/items/0'))
  assert.throws(() => edit({}), blocked)
  for (const action of ['untuplet', 'addVoice', 'rest', 'delete', 'duration'])
    await assert.rejects(editScore(source, { ...focus, action, duration: '4' }), blocked)
  const voices = score("<< { " + triplet("c'8 d'8 e'8") + " r2 } \\\\ { g1 } >>")
  await assert.rejects(grace(voices, focus), blocked)
  await assert.rejects(grace(piece("c'8 r8 e'8"), focus), invalid)
  for (const unsafe of ["\\grace { b16-. }", "\\grace { <a b>16 }", "\\grace { b16 } \\grace { c'8 }"])
    await assert.rejects(grace(piece("c'8 " + unsafe + " d'8 e'8"), focus, remove), blocked)
  const nested = score(triplet(triplet("c'8 d'8 e'8") + " g'8") + ' r2.')
  await assert.rejects(grace(nested, at(0)), blocked)
  const repeated = piece("c'8 d'8 e'8").replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | }')
  await assert.rejects(grace(repeated, focus), blocked)
})

test('voice two after a hidden half rest · edit one chord grace while both triplet brackets and the other voice stay intact', async () => {
  const withGroup = group => score(parallel(upper, 's2 ' + triplet(group + '<e-1 g-3>8\\p f8 a8') + ' b4'))
  const start = withGroup('')
  const target = at(5, 1)
  const first = await grace(start, target, { kind: 'acciaccatura', notes: [note('c')] })
  assert.equal(first, withGroup('\\acciaccatura { c16 } '))
  const pair = { kind: 'appoggiatura', notes: [note('cs'), note('d', '32')] }
  const result = await grace(first, target, pair)
  assert.equal(result, withGroup('\\appoggiatura { cs16 d32 } '))
  const { ordered, byID, marks } = await indexFor(result)
  const chord = byID.get('n:melody.1:5')
  assert.deepEqual([chord.voice, chord.voiceIndex, chord.onset, chord.tuplet.start], [2, 1, 256, 5])
  assert.deepEqual(chord.grace, pair)
  assert.deepEqual(chord.graceHeads.map(a => a.a), ['n:melody.1:6/h0', 'n:melody.1:7/h0'])
  assert.equal(chord.heads[1].a, 'n:melody.1:8/h1')
  assert.equal(ordered.at(-1).engravingIndex, 11)
  assert.deepEqual(marks.flat().filter(m => m.role === 'tuplet').map(m => [m.event.index, m.anchor.a]),
    [[0, 'n:melody.1:0/tuplet'], [5, 'n:melody.1:6/tuplet']])
  const before = await music(start), after = await music(result)
  const attacks = (song, high) => song.notes.filter(n => (n.key >= 72) === high)
    .map(n => [n.key, Math.round(n.time * 1e6), Math.round(n.end * 1e6), n.velocity])
  assert.deepEqual(attacks(after, true), attacks(before, true))
  const lower = attacks(after, false)
  assert.deepEqual(lower.map(n => n[0]), [49, 50, 52, 55, 53, 57, 59])
  assert.equal(lower[0][1], 1250000)
  assert.equal(lower[0][2], lower[1][1])
  assert.equal(lower[1][2], lower[2][1])
  assert.equal(lower[2][1], lower[3][1])
  assert.deepEqual(lower.slice(4), attacks(before, false).slice(2))
  assert.equal(await grace(result, target, remove), start)
  await assert.rejects(grace(start, at(4)), blocked)
})

test('voices three and four · a spacer inside a triplet takes one slot but makes no attack or target', async () => {
  for (const voices of [[upper, "c'1"], [upper, "c'1", 'g,1']]) {
    const pieceWith = group => score(parallel(...voices, triplet('s8 ' + group + 'e8 f8') + ' g2.'))
    const target = at(4 + voices.length)
    const start = pieceWith('')
    const result = await grace(start, target, { kind: 'slashedGrace', notes: [note('d')] })
    assert.equal(result, pieceWith('\\slashedGrace { d16 } '))
    const { byID, marks } = await indexFor(result)
    assert.ok(!byID.has('n:melody.1:' + (target.index - 1)))
    const event = byID.get('n:melody.1:' + target.index)
    assert.deepEqual([event.voice, event.voiceIndex, event.tuplet.index, event.tuplet.start],
      [voices.length + 1, 1, 1, target.index - 1])
    assert.equal(event.onset, 128 / 3)
    assert.equal(event.graceHeads[0].a, 'n:melody.1:' + (target.index + 1) + '/h0')
    assert.equal(event.engravingIndex, target.index + 2)
    assert.equal(event.tupletFromSpacer, true)
    const bracket = marks.flat().find(m => m.role === 'tuplet' && m.event === event)
    assert.equal(bracket.anchor.a, 'n:melody.1:' + target.index + '/tuplet')
    assert.equal(bracket.editable, false)
    const { notes } = await music(result)
    assert.ok(Math.abs(notes.find(n => n.key === 50).time - 0.625 / 3) < 1e-8)
    assert.equal(notes.find(n => n.key === 50).end, notes.find(n => n.key === 52).time)
    assert.equal(await grace(result, target, remove), start)
  }
})

test('parallel triplets guard overlapping grace and principal pitches, not an earlier released pitch', async () => {
  const conflict = /same pitch in another voice/
  const insert = (source, index, pitch) => grace(source, at(index), { kind: 'grace', notes: [note(pitch)] })
  const lower = triplet('c8 e8 f8') + ' g2.'
  const source = score(parallel(upper, lower))
  await assert.rejects(insert(source, 4, "d''"), conflict)
  await assert.rejects(insert(source, 5, "css''"), conflict)
  await assert.rejects(insert(score(parallel("d''1", lower)), 3, "d''"), conflict)
  // Half of the second triplet slot ends precisely at the straight eighth.
  const midpoint = score(parallel("s8 f'8 r2.", triplet("s8 f'8 e'8") + " g'2."))
  await assert.rejects(insert(midpoint, 4, 'b'), conflict)
  const safe = await insert(source, 5, "c''")
  assert.equal(safe, source.replace('c8 e8', "c8 \\grace { c''16 } e8"))
  const attacks = (await music(safe)).notes.filter(n => n.key === 72)
  assert.equal(attacks.length, 2)
  assert.ok(Math.abs(attacks[0].end - attacks[1].time) < 1e-8)
})

test('a changing voice offset does not bypass an incoming tie or glissando at a triplet entrance', async () => {
  const lower = triplet('f8 g8 a8') + ' b2.'
  for (const last of ['f8~', 'd8\\glissando']) {
    const previous = 'r2. ' + triplet('\\grace { c16 } d8 e8 ' + last)
    const source = score(parallel("b'1", previous), parallel(upper, lower))
    await assert.rejects(grace(source, at(4, 0, '2')), /incoming tie or glissando/)
  }
  const marked = score(parallel(upper, triplet('c8 \\grace { d16 } e8 f8') + ' g2.'))
  const snapshot = await parse(marked)
  assert.ok(snapshot.locations.delete('/measures/0/bars/melody/items/0/items/2/items/0/items/1/items/0'))
  assert.throws(() => editVoiceGrace({ ...snapshot, source: marked, i: 0, eventsInBar,
    change: { ...at(5), action: 'grace', remove: true } }), blocked)
  const repeated = marked.replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | }')
  await assert.rejects(grace(repeated, at(5), remove), blocked)
})
