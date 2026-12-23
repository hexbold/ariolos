'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect, playback } = require('../engine.cjs')
const { editScore, listEvents, eventsInBar, parse } = require('../edit.cjs')
const { editVoiceGrace } = require('../graces.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { makeIndex } = require('../renderer/notation.js')

const sim = (...voices) => '<< ' + voices.map(notes => '{ ' + notes + ' }').join(' \\\\ ') + ' >>'
const piece = (...bars) => emptyScore('empty', 'Vorschläge')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + " } % 🎶 \\grace { d'16 }").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = (index, bar = '1', head = 0) => ({ stream: 'melody', bar, index, head })
const note = (pitch, duration = '16') => ({ pitch, duration })
const add = (pitch, kind = 'grace') => ({ kind, notes: [note(pitch)] })
const remove = { remove: true }
const invalid = { code: 'invalid_edit' }, blocked = { code: 'unsupported_edit' }

async function grace(source, address, change) {
  const { source: result, focus } = await editScore(source, { action: 'grace', ...address, ...change })
  assert.deepEqual(focus, address)
  return result
}

async function music(source) {
  const { midi, bar_map } = await playback(source)
  const { notes, timeline } = parseMidi(midi, bar_map)
  return { notes: notes.map(n => [n.key, n.time, n.end, n.velocity]), timeline }
}

async function printed(source) {
  const [layout, summary, events] = await Promise.all([engrave(source), inspect(source), listEvents(source, { sourceSpans: true })])
  const index = makeIndex({ ...layout, summary }, events)
  assert.equal(index.ordered.length, events.length)
  assert.ok([...index.barCells.values()].every(cell => !cell.partial))
  return index
}

test('voice two · edit a grace on a fingered chord after a spacer and a preceding voice with its own grace', async () => {
  const pieceWith = group => piece(sim("\\grace { d''16 } c''2 g''2", 's2 ' + group + '<f-1 g-3>2\\p'))
  const source = pieceWith('')
  const target = point(3, '1', 1)
  const one = await grace(source, target, add('df', 'appoggiatura'))
  assert.equal(one, pieceWith('\\appoggiatura { df16 } '))
  const pair = { kind: 'acciaccatura', notes: [note('d'), note('e', '32')] }
  const two = await grace(one, target, pair)
  assert.equal(two, pieceWith('\\acciaccatura { d16 e32 } '))
  const index = await printed(two)
  assert.deepEqual(index.ordered.map(e => [e.voice, e.voiceIndex, e.index, e.engravingIndex, e.onset]),
    [[1, 0, 0, 1, 0], [1, 1, 1, 2, 256], [2, 1, 3, 6, 256]])
  const chord = index.byID.get('n:melody.1:3')
  assert.deepEqual(chord.grace, pair)
  assert.deepEqual(chord.heads.map(h => h.a), ['n:melody.1:6/h0', 'n:melody.1:6/h1'])
  const signs = index.marks.flat().filter(m => m.event === chord)
  assert.deepEqual(signs.filter(m => m.role === 'grace').map(m => [m.markIndex, m.value, m.anchor.a]),
    [[0, 'd', 'n:melody.1:4/h0'], [1, 'e', 'n:melody.1:5/h0']])
  assert.deepEqual(signs.filter(m => m.role === 'fingering').map(m => m.value).sort(), ['1', '3'])
  assert.equal(signs.find(m => m.role === 'dynamic').anchor.a, 'n:melody.1:6/m2')
  assert.deepEqual(chord.sourceSpan.marks.filter(m => m.role === 'grace').map(m => two.slice(m.start, m.end)), ['d16', 'e32'])
  const before = await music(source), after = await music(two)
  assert.deepEqual(after.timeline, before.timeline)
  const high = ([key]) => key >= 72
  assert.deepEqual(after.notes.filter(high), before.notes.filter(high))
  const low = after.notes.filter(n => !high(n))
  assert.deepEqual(low.map(n => n[0]), [50, 52, 53, 55])
  assert.equal(low[0][1], 1.25)
  assert.equal(low[0][2], low[1][1])
  assert.equal(low[1][2], low[2][1])
  assert.deepEqual(low[2].slice(1, 3), low[3].slice(1, 3))
  assert.equal(low[3][2], 2.5)
  assert.equal(await grace(two, target, remove), source)
})

test('all four voices can have simultaneous graces, retaining the principal addresses at one onset', async () => {
  const original = ["c''1", 'c1', "c'1", "g'1"]
  const voices = original.slice()
  const additions = [add("d''"), add('d', 'acciaccatura'), add("d'", 'appoggiatura'), add("a'", 'slashedGrace')]
  let source = piece(sim(...voices))
  for (const index of [3, 0, 2, 1]) {
    const change = additions[index]
    source = await grace(source, point(index), change)
    voices[index] = '\\' + change.kind + ' { ' + change.notes[0].pitch + '16 } ' + voices[index]
    assert.equal(source, piece(sim(...voices)))
  }
  const { ordered } = await printed(source)
  for (const [j, e] of ordered.entries()) {
    assert.deepEqual([e.index, e.voice, e.voiceIndex, e.onset], [j, j + 1, 0, 0])
    assert.equal(e.graceHeads[0].a, 'n:melody.1:' + j * 2 + '/h0')
    assert.equal(e.heads[0].a, 'n:melody.1:' + (j * 2 + 1) + '/h0')
  }
  const { notes } = await music(source)
  assert.equal(notes.length, 8)
  for (const [graceKey, mainKey] of [[74, 72], [50, 48], [62, 60], [69, 67]]) {
    const ornament = notes.find(n => n[0] === graceKey), principal = notes.find(n => n[0] === mainKey)
    assert.equal(ornament[1], 0)
    assert.ok(ornament[2] > 0)
    assert.equal(principal[1], ornament[2])
    assert.ok(Math.abs(principal[2] - 2.5) < 1e-8)
  }
  for (const index of [1, 3, 2, 0]) source = await grace(source, point(index), remove)
  assert.equal(source, piece(sim(...original)))
})

test('a beat tempo and compact spacing in a parallel voice survive exact group replacement', async () => {
  const source = piece("b'1", sim("c''1", 'c2 \\tempo 4=89 \\grace\t{  d 16}\te2\\p'))
  const target = point(2, '2')
  const result = await grace(source, target, { kind: 'slashedGrace', notes: [note('ds', '32'), note('f')] })
  assert.equal(result, source.replace('\\grace\t{  d 16}', '\\slashedGrace\t{  ds 32 f16}'))
  assert.deepEqual((await music(result)).timeline, (await music(source)).timeline)
  assert.equal(await grace(result, target, add('d')), source)
  assert.equal(await grace(source, target, remove), source.replace('\\grace\t{  d 16}', ''))
  await printed(result)
})

test('ties, partial ties and glissandi guard only their own voice including across the barline', async () => {
  const incoming = /incoming tie or glissando/
  for (const [left, right] of [['c2~', 'c2'], ['<c~ e>2', '<c f>2'], ['c2\\glissando', 'g2']]) {
    const same = piece(sim("b'1", left + ' ' + right))
    await assert.rejects(grace(same, point(2), add('d')), incoming)
    const across = piece(sim("c''2 d''2", 'r2 ' + left), sim("e''1", right + ' r2'))
    await assert.rejects(grace(across, point(1, '2'), add('d')), incoming)
    const changed = await grace(across, point(0, '2'), add("f''"))
    assert.equal(changed, across.replace("e''1", "\\grace { f''16 } e''1"))
    const lower = result => result.notes.filter(([k]) => k < 60)
    assert.deepEqual(lower(await music(changed)), lower(await music(across)))
    assert.equal(await grace(changed, point(0, '2'), remove), across)
  }
  const existing = piece(sim("b'1", 'd1\\glissando'), sim("c''1", '\\grace { e16 } g1'))
  for (const change of [add('f'), remove]) await assert.rejects(grace(existing, point(1, '2'), change), incoming)
})

test('a new grace or delayed principal cannot reattack a concurrent MIDI pitch in another voice', async () => {
  const overlap = /same pitch in another voice/
  for (const pitch of ["c''", "bs'"]) {
    const held = piece(sim("c''1", 'f2 g2'))
    await assert.rejects(grace(held, point(2), add(pitch)), overlap)
    const tied = piece(sim("c''1~", 'b1'), sim("c''1", 'g1'))
    await assert.rejects(grace(tied, point(1, '2'), add(pitch)), overlap)
    const simultaneous = piece(sim("\\grace { c''8 } d''1", 'g1'))
    await assert.rejects(grace(simultaneous, point(1), add(pitch)), overlap)
    const unison = piece(sim("c''1", pitch + '1'))
    await assert.rejects(grace(unison, point(1), add('g')), overlap)
  }
  const released = piece(sim("c''2 d''2", 'g2 f2'))
  const result = await grace(released, point(3), add("c''"))
  assert.equal(result, released.replace('g2 f2', "g2 \\grace { c''16 } f2"))
  assert.deepEqual((await music(result)).notes.filter(n => n[0] === 72).map(n => n[1]), [0, 1.25])

  // Even a long written grace group finishes by the midpoint of the
  // principal. The same key on beat four in another voice is a separate note.
  const delayed = piece(sim("b'2. c''4", 'f1'))
  const group = { kind: 'appoggiatura', notes: Array.from('cdefcdefcdef', p => note(p + "''", '1')) }
  const extended = await grace(delayed, point(2), group)
  const play = await music(extended)
  assert.ok(Math.abs(play.notes.find(n => n[0] === 53)[1] - 1.25) < 1e-8)
  assert.ok(Math.abs(play.notes.filter(n => n[0] === 72).at(-1)[1] - 1.875) < 1e-8)
  await assert.rejects(grace(piece(sim("b'2 g'2", "g'1")), point(2), group), overlap)
})

test('ambiguous positions, unsupported groups and unsafe note requests stay protected', async () => {
  const source = piece(sim("c''1", 's2 <e g>2'))
  for (const change of [remove, { ...add('f'), remove: true }, add('a\\p'), add("b''''''"), add('e', 'afterGrace')])
    await assert.rejects(grace(source, point(2), change), invalid)
  for (const bad of [point(2, '1', 2), point(3), point(-1), point(1.5)])
    await assert.rejects(grace(source, bad, add('f')), invalid)
  await assert.rejects(grace(source, point(1), add('f')), blocked)
  await assert.rejects(grace(piece(sim("c''1", 'r1')), point(1), add('f')), invalid)
  for (const voice of ['g2', '\\grace { f16-. } g1', '\\grace { f16 } \\grace { e16 } g1',
    '\\tuplet 3/2 { c8 d8 e8 } f2', '\\repeat tremolo 8 { c16 d16 }'])
    await assert.rejects(grace(piece(sim("c''1", voice)), point(1), add('f')), blocked)
  await assert.rejects(grace(source.replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | }'), point(2), add('f')), blocked)
  const marked = piece(sim("c''1", '\\grace { f16 } g1'))
  const snapshot = await parse(marked)
  assert.ok(snapshot.locations.delete('/measures/0/bars/melody/items/0/items/2/items/0/items/0'))
  assert.throws(() => editVoiceGrace({ source: marked, ...snapshot, eventsInBar, i: 0,
    change: { action: 'grace', ...point(1), ...remove } }), blocked)
})
