'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')

const score = (...bars) => emptyScore('empty', 'Pedal')
  .replace('melody.1 = { R1 }', '% 🎵 \\startTrillSpan \\sustainOn\n' +
    bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const point = (index, bar = '1') => ({ bar, index })
const edit = (source, operation, start, end, extra) => editScore(source, {
  action: 'range', operation, stream: 'melody', ...start, end, ...extra,
})
const pedal = (s, i, j, extra) => edit(s, 'pedal', point(i), point(j), extra)
const trill = (s, i, j, extra) => edit(s, 'trillSpan', point(i), point(j), extra)
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'

async function anchors(source) {
  assert.deepEqual((await check(source)).errors, [])
  const layout = await engrave(source)
  assert.ok(!layout.warnings.some(w => w.code === 'layout.unterminated'))
  return layout.pages[0].anchors
}

test('pedal and trill can share endpoints with each other, dynamics and articulation without sharing slots', async () => {
  const original = score('c4\\p-. d4 e4\\mf f4')
  const held = await pedal(original, 0, 2)
  assert.equal(held.source, score('c4\\sustainOn\\p-. d4 e4\\sustainOff\\mf f4'))
  const both = await trill(held.source, 0, 2)
  assert.equal(both.source, score('c4\\startTrillSpan\\sustainOn\\p-. d4 e4\\stopTrillSpan\\sustainOff\\mf f4'))
  const [a, , b] = await listEvents(both.source)
  assert.deepEqual(a.pedalEnd, point(2))
  assert.deepEqual(b.pedalStart, point(0))
  assert.deepEqual(a.trillSpanEnd, point(2))
  assert.deepEqual(a.postMarks.map(m => m.kind), ['trillSpan', 'pedal', 'dynamic', 'articulation'])
  const printed = await anchors(both.source)
  const slot = (index, n) => printed.find(a => a.a === 'n:melody.1:' + index + '/m' + n)?.role
  assert.equal(slot(0, 0), 'articulation')
  assert.equal(slot(0, 1), 'other')
  assert.equal(slot(2, 0), undefined)
  assert.equal(slot(2, 1), 'other')
  assert.equal(slot(2, 2), 'dynamic')
  assert.equal((await trill(both.source, 0, 2)).source, held.source)
  const onlyTrill = (await pedal(both.source, 0, 2)).source
  assert.equal(onlyTrill, score('c4\\startTrillSpan\\p-. d4 e4\\stopTrillSpan\\mf f4'))
  assert.equal((await trill(onlyTrill, 0, 2)).source, original)
})

test('native playback holds notes with CC64 and performs a trill up to the exact release beat', async () => {
  const { parseMidi } = await import('../renderer/player-midi.js')
  const original = score('c4 d4 e4 f4')
  const base = parseMidi((await playback(original)).midi)
  const held = await playback((await pedal(original, 0, 2)).source)
  assert.deepEqual(held.midi.toString('hex').match(/b040../g), ['b0407f', 'b04000'])
  const sustained = parseMidi(held.midi)
  assert.equal(sustained.notes[0].end, base.notes[2].time)
  assert.equal(sustained.notes[0].end, sustained.notes[1].end)
  const played = parseMidi((await playback((await trill(original, 0, 2)).source)).midi)
  assert.deepEqual(played.notes.slice(0, 4).map(n => n.key), [48, 50, 48, 50])
  assert.equal(played.notes.at(-2).time, base.notes[2].time)
  assert.equal(played.duration, base.duration)
})

test('moving the pedal release from the third quarter to the rest sustains all three attacks until beat four', async () => {
  const { parseMidi } = await import('../renderer/player-midi.js')
  const source = score("d'4-.\\p a'4 f'4 r4")
  const original = await playback(source)
  const quarter = original.bar_map.bars[0].end_seconds / 4
  const attacks = parseMidi(original.midi).notes.map(n => [n.key, n.time, n.velocity])
  async function release(text, end, times) {
    const [events, { midi, bar_map }] = await Promise.all([listEvents(text), playback(text)])
    assert.deepEqual(events[0].pedalEnd, point(end))
    assert.deepEqual(events[end].pedalStart, point(0))
    assert.deepEqual(midi.toString('hex').match(/b040../g), ['b0407f', 'b04000'])
    assert.deepEqual(bar_map.bars, original.bar_map.bars)
    const { notes } = parseMidi(midi, bar_map)
    assert.deepEqual(notes.map(n => [n.key, n.time, n.velocity]), attacks)
    // The staccato D would otherwise stop halfway through the first beat.
    assert.deepEqual(notes.map(n => n.end), times.map(n => n * quarter))
  }
  const held = await pedal(source, 0, 2)
  await release(held.source, 2, [2, 2, 3])
  const moved = await pedal(held.source, 0, 2, { moveEnd: point(3) })
  assert.equal(moved.source, score("d'4\\sustainOn-.\\p a'4 f'4 r4\\sustainOff"))
  await release(moved.source, 3, [3, 3, 3])
  const cleared = await pedal(moved.source, 0, 3)
  assert.equal(cleared.source, source)
  assert.deepEqual((await playback(cleared.source)).midi, original.midi)
  assert.ok(!(await listEvents(cleared.source)).some(e => e.pedalStart || e.pedalEnd))
})

test('pedal accepts rests, moves either endpoint across a bar line and keeps adjacent text intact', async () => {
  const original = score('R1', 'r4 c4^"dolce" d4 r4', 'R1')
  const start = point(1, '2'), end = point(2, '2')
  const inner = await edit(original, 'pedal', start, end)
  const earlier = await edit(inner.source, 'pedal', start, end, { moveStart: point(0) })
  assert.equal(earlier.source, score('R1\\sustainOn', 'r4 c4^"dolce" d4\\sustainOff r4', 'R1'))
  assert.deepEqual(earlier.focus, { stream: 'melody', ...point(0), head: 0 })
  const later = await edit(earlier.source, 'pedal', point(0), end, { moveEnd: point(0, '3') })
  assert.equal(later.source, score('R1\\sustainOn', 'r4 c4^"dolce" d4 r4', 'R1\\sustainOff'))
  assert.deepEqual((await listEvents(later.source))[0].pedalEnd, point(0, '3'))
  await anchors(later.source)
  const shorter = await edit(later.source, 'pedal', point(0), point(0, '3'), { moveEnd: point(3, '2') })
  const moved = await edit(shorter.source, 'pedal', point(0), point(3, '2'), { moveStart: point(0, '2') })
  assert.equal(moved.source, score('R1', 'r4\\sustainOn c4^"dolce" d4 r4\\sustainOff', 'R1'))
  assert.equal((await edit(moved.source, 'pedal', point(0, '2'), point(3, '2'))).source, original)
})

test('trills trim outer rests, accept a whole chord and preserve direction when moved', async () => {
  const source = score('r4 <c-2 e-4>4 r8 d8 r4')
  const result = await trill(source, 0, 4)
  assert.equal(result.source, score('r4 <c-2 e-4>4\\startTrillSpan r8 d8\\stopTrillSpan r4'))
  assert.deepEqual((await listEvents(result.source))[1].trillSpanEnd, point(3))
  assert.ok((await anchors(result.source)).some(a => a.a === 'n:melody.1:1/m2' && a.role === 'articulation'))
  assert.equal((await trill(result.source, 0, 4)).source, source)
  await assert.rejects(trill(result.source, 1, 3, { moveStart: point(0) }), /pitched note/)
  await assert.rejects(trill(result.source, 1, 3, { moveEnd: point(4) }), /pitched note/)

  const directed = score('c4 d4\\p_  \\startTrillSpan^"dolce" e4-\\stopTrillSpan f4', 'g1')
  const moved = await trill(directed, 1, 2, { moveStart: point(0) })
  assert.equal(moved.source, score('c4_  \\startTrillSpan d4\\p^"dolce" e4-\\stopTrillSpan f4', 'g1'))
  const extended = await trill(moved.source, 0, 2, { moveEnd: point(0, '2') })
  assert.equal(extended.source, score('c4_  \\startTrillSpan d4\\p^"dolce" e4 f4', 'g1-\\stopTrillSpan'))
  await anchors(extended.source)
})

test('compact notation, tuplets and printed text cannot be swallowed by a name or mistaken for a span', async () => {
  const compact = await trill(score('c4_2d4 e4-_f4'), 0, 2)
  assert.equal(compact.source, score('c4\\startTrillSpan _2d4 e4\\stopTrillSpan -_f4'))
  await anchors(compact.source)
  const original = score('\\tuplet 3/2 { c8^"\\\\sustainOn" d8 e8 } f4 r2')
  const result = await pedal(original, 0, 3)
  assert.equal(result.source, score('\\tuplet 3/2 { c8\\sustainOn^"\\\\sustainOn" d8 e8 } f4\\sustainOff r2'))
  await anchors(result.source)
  assert.equal((await pedal(result.source, 0, 3)).source, original)
})

test('trill lines in different voices are independent, while a shared pedal must have one owner', async () => {
  const notes = 'c4 d4 e4 f4'
  const source = score(voices(notes, notes))
  const held = await pedal(source, 4, 6)
  assert.equal(held.source, score(voices(notes, 'c4\\sustainOn d4 e4\\sustainOff f4')))
  assert.deepEqual(held.focus, { stream: 'melody', ...point(4), head: 0 })
  assert.deepEqual((await listEvents(held.source))[4].pedalEnd, point(6))
  await assert.rejects(pedal(held.source, 0, 2), /Another voice/)
  await assert.rejects(pedal(source, 0, 5), /same voice/)
  assert.equal((await pedal(held.source, 4, 6)).source, source)
  const first = await trill(source, 0, 2)
  const both = await trill(first.source, 4, 6)
  assert.deepEqual((await listEvents(both.source)).filter(e => e.trillSpanEnd).map(e => e.trillSpanEnd),
    [point(2), point(6)])
  await anchors(both.source)
  const prior = score(voices(notes, 'c4\\sustainOn d4 e4 f4'), notes)
  await assert.rejects(edit(prior, 'pedal', point(0, '2'), point(2, '2')), /Another voice/)
})

test('never nest, cross, detach an endpoint, share a trill endpoint or conceal a single trill sign', async () => {
  for (const [operation, on, off] of [
    ['pedal', '\\sustainOn', '\\sustainOff'], ['trillSpan', '\\startTrillSpan', '\\stopTrillSpan'],
  ]) {
    const active = score('c1' + on, 'c4 d4 e4 f4', 'g1' + off)
    await assert.rejects(edit(active, operation, point(0, '2'), point(3, '2')), /overlap/)
    const notes = score('c8' + on + ' d8' + off + ' e8 f8' + on + ' g8 a8' + off + ' b8 c8')
    const apply = (i, j, extra) => edit(notes, operation, point(i), point(j), extra)
    if (operation === 'trillSpan') await assert.rejects(apply(1, 3), /overlap/)
    else {
      const bridged = await apply(1, 3)
      assert.equal(bridged.source, score('c8' + on + ' d8' + off + on + ' e8 f8' + off + on + ' g8 a8' + off + ' b8 c8'))
      assert.equal((await pedal(bridged.source, 1, 3)).source, notes)
    }
    await assert.rejects(apply(0, 5), /overlap/)
    await assert.rejects(apply(0, 1, { moveEnd: point(4) }), /overlap/)
    await assert.rejects(apply(3, 5, { moveStart: point(0) }), /overlap/)
    await assert.rejects(apply(2, 4, { moveEnd: point(5) }), /exact endpoints/)
    await assert.rejects(apply(3, 5, { moveEnd: point(3) }), { code: 'invalid_edit' })
    const shared = score('c4' + on + ' d4' + off + on + ' e4' + off + ' f4')
    if (operation === 'trillSpan') await assert.rejects(edit(shared, operation, point(0), point(1)), /overlap/)
    else {
      assert.equal((await pedal(shared, 0, 1)).source, score('c4 d4' + on + ' e4' + off + ' f4'))
      assert.equal((await pedal(shared, 1, 2)).source, score('c4' + on + ' d4' + off + ' e4 f4'))
    }
  }
  await assert.rejects(trill(score('c4\\trill d4 e4 f4'), 0, 2), /single trill sign/)
  await assert.rejects(trill(score('r4 c4 r2'), 0, 2), /two pitched/)
  await assert.rejects(pedal(score('R1'), 0, 0), /two events/)
})
