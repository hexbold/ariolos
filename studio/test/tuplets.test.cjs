'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')

const first = { stream: 'upper', bar: '1', index: 0 }
const edit = (source, action, change) => editScore(source, { ...first, action, ...change })
const score = (upper, lower = 'R1') => emptyScore('piano', 'Étude 🎶')
  .replace('upper.1 = { R1 }', 'upper.1 = { ' + upper + ' } % \\tuplet 3/2 { c8 e8 g8 }')
  .replace('lower.1 = { R1 }', 'lower.1 = { ' + lower + ' }')
  .replaceAll('\n', '\r\n')
const triplet = music => '\\tuplet 3/2 { ' + music + ' }'
const range = (operation, index, stop, extra) => ({ operation, index, end: { bar: '1', index: stop }, ...extra })

async function rendered(source) {
  const result = await check(source)
  assert.deepEqual(result.errors, [])
  assert.equal(result.engravable, true)
  const { bar_map } = await playback(source)
  assert.equal(bar_map.duration_ticks, bar_map.ppq * 4)
  return (await engrave(source)).pages[0]
}

test('flat note and chord indices agree with Ariolos before, between and after different tuplets', async () => {
  const source = score("r4 " + triplet("<e' g'>8-. r8 d'16 e'16") + " \\tuplet 5/4 { a'16 b'16 c''16 r16 c''16 } f'4")
  const { anchors } = await rendered(source)
  assert.deepEqual(anchors.filter(a => a.role === 'tuplet').map(a => a.a), ['n:upper.1:1/tuplet', 'n:upper.1:5/tuplet'])
  const events = (await listEvents(source)).filter(e => e.stream === 'upper')
  assert.equal(events.length, 11)
  for (const [index, e] of events.entries()) {
    assert.equal(e.index, index)
    if (index === 0 || index === 10) assert.equal(e.tuplet, undefined)
    else if (index < 5) assert.deepEqual(e.tuplet, { actual: 3, normal: 2, start: 1, count: 4, index: index - 1 })
    else assert.deepEqual(e.tuplet, { actual: 5, normal: 4, start: 5, count: 5, index: index - 5 })
    const id = 'n:upper.1:' + index + (e.pitches.length ? '/h0' : '')
    const anchor = anchors.find(a => a.a === id)
    assert.equal(anchor.line, e.line)
    assert.equal(anchor.col, e.col)
  }
})

test('a quarter of a whole-bar rest accepts three eighths, chord heads, expression and ordinary input afterwards', async () => {
  const created = await edit(score('R1'), 'tuplet', { actual: 3, normal: 2, duration: '4' })
  assert.deepEqual(created.focus, { ...first, head: 0 })
  assert.equal(created.source, score(triplet('r8 r8 r8') + ' r4 r2'))
  await rendered(created.source)
  let source = created.source
  for (const [index, pitch] of ["c'", "d'", "e'", "f'"].entries()) {
    const next = await edit(source, 'input', { index, pitch, duration: index === 3 ? '4' : '8' })
    assert.equal(next.focus.index, index)
    source = next.source
  }
  source = (await edit(source, 'add', { pitch: "g'" })).source
  source = (await edit(source, 'pitch', { head: 1, pitch: "gs'" })).source
  source = (await edit(source, 'articulation', { index: 1, value: '-.' })).source
  source = (await edit(source, 'fingering', { index: 1, value: '2' })).source
  source = (await edit(source, 'dynamic', { index: 2, value: 'mf' })).source
  assert.equal(source, score(triplet("<c' gs'>8 d'8-2-. e'8\\mf") + " f'4 r2"))
  assert.match((await rendered(source)).svg, /data-role="tuplet"/)
  assert.equal((await edit(source, 'delete', { head: 1 })).source, source.replace("<c' gs'>", "c'"))
})

test('dissolve from any member preserves the first chord, forced accidentals, markings and neighbouring source', async () => {
  const source = score("c'4 <d'! f'>4-.\\p^\"soave\" e'2", 'c4 d4 e2')
  const created = await edit(source, 'tuplet', { index: 1, head: 1 })
  assert.equal(created.source, score("c'4 " + triplet("<d'! f'>8-.\\p^\"soave\" r8 r8") + " e'2", 'c4 d4 e2'))
  assert.equal(created.focus.head, 1)
  await rendered(created.source)
  for (const index of [1, 2, 3]) {
    const result = await edit(created.source, 'untuplet', { index })
    assert.deepEqual(result.focus, { ...first, index: 1, head: 0 })
    assert.equal(result.source, source)
  }
  const silent = await edit(score('R1'), 'tuplet')
  assert.equal((await edit(silent.source, 'untuplet', { index: 2 })).source, score('R1'))
})

test('2–9 divisions use the specified total duration and preserve all four performed beats', async () => {
  for (const [actual, normal, duration, unit] of [
    [2, 3, '4.', '8'], [3, 2, '4', '8'], [4, 3, '4.', '8'], [5, 4, '4', '16'],
    [6, 4, '4', '16'], [7, 4, '4', '16'], [8, 6, '4.', '16'], [9, 8, '4', '32'], [3, 2, '4.', '8.'],
  ]) {
    const source = score(duration === '4' ? 'c4 r4 r2' : 'c4. r8 r2')
    const result = await edit(source, 'tuplet', { actual, normal, duration })
    const events = (await listEvents(result.source)).filter(e => e.tuplet)
    assert.equal(events.length, actual)
    assert.ok(events.every(e => e.duration === unit && e.tuplet.actual === actual && e.tuplet.normal === normal))
    assert.match((await rendered(result.source)).svg, /data-role="tuplet"/)
    assert.equal((await edit(result.source, 'untuplet', { index: actual - 1 })).source, source)
  }
})

test('resizing consumes only free rests in the same written rhythm and returns to performed time outside', async () => {
  const source = score(triplet('c8-. r8 r8') + ' r4 r2')
  const shorter = await edit(source, 'duration', { duration: '16' })
  assert.equal(shorter.source, score(triplet('c16-. r16 r8 r8') + ' r4 r2'))
  assert.equal((await listEvents(shorter.source))[0].tuplet.count, 4)
  const longer = await edit(shorter.source, 'duration', { duration: '4' })
  assert.equal(longer.source, score(triplet('c4-. r8') + ' r4 r2'))
  assert.equal((await edit(longer.source, 'untuplet', { index: 1 })).source, score('c4-. r4 r2'))
  await rendered(longer.source)
  const outside = await edit(source, 'input', { index: 3, pitch: 'e', duration: '2' })
  assert.equal(outside.source, score(triplet('c8-. r8 r8') + ' e2 r4'))
  await rendered(outside.source)
  for (const [music, index] of [
    [triplet('c8 r8 r8') + ' r4 r2', 2], ['c8 ' + triplet('r8 r8 r8') + ' r8 r2', 0],
    [triplet('r8 r8 c8') + ' ' + triplet('r8 r8 r8') + ' r2', 2],
  ]) await assert.rejects(edit(score(music), 'duration', { index, duration: '4' }), /unmarked rests/)
})

test('ties, range edits, span lookup and complete copies use native flat indices and scaled group time', async () => {
  let source = score(triplet('c8 r8 d8') + ' r4 r2')
  source = (await edit(source, 'tie', { duration: '8' })).source
  source = (await edit(source, 'tie', { index: 2, duration: '4' })).source
  assert.equal(source, score(triplet('c8~ c8 d8~') + ' d4 r2'))
  await rendered(source)
  await assert.rejects(edit(source, 'range', range('transpose', 1, 3, { semitones: 12 })), /entire tie/)
  source = (await edit(source, 'range', range('transpose', 0, 3, { semitones: 12 }))).source
  source = (await edit(source, 'range', range('slur', 0, 3))).source
  assert.equal(source, score(triplet("c'8~( c'8 d'8~") + " d'4) r2"))
  assert.deepEqual((await listEvents(source))[0].slurEnd, { bar: '1', index: 3 })
  const to = { ...first, stream: 'lower' }
  const copied = await edit(source, 'range', range('copy', 0, 3, { to }))
  const music = triplet("c'8~( c'8 d'8~") + " d'4) r2"
  assert.equal(copied.source, score(music, music))
  await rendered(copied.source)
  const cleared = await edit(source, 'range', range('clear', 0, 3))
  assert.equal(cleared.source, score(triplet('r8 r8 r8') + ' r4 r2'))
  const plain = score(triplet('c8 d8 e8') + ' f4 r2')
  await assert.rejects(edit(plain, 'range', range('copy', 0, 1, { to })), /entire tuplet/)
  const entire = await edit(plain, 'range', range('copy', 0, 2, { to }))
  assert.equal(entire.source, score(triplet('c8 d8 e8') + ' f4 r2', triplet('c8 d8 e8') + ' r4 r2'))
  await rendered(entire.source)
})

test('reject unsafe replacement, invalid ratios, nested creation and loss of notes or marks on collapse', async () => {
  for (const args of [{ actual: 0 }, { actual: 2.5 }, { actual: '3' }, { actual: 1e9 },
    { normal: -1 }, { normal: 3 }, { normal: '2' }, { duration: '3' }]) {
    await assert.rejects(edit(score('c4 d4 e2'), 'tuplet', args), { code: 'invalid_edit' })
  }
  await assert.rejects(edit(score('c4 d4 e2'), 'tuplet', { duration: '2' }), /unmarked rests/)
  await assert.rejects(edit(score('c4~ c4 e2'), 'tuplet'), /outgoing tie/)
  await assert.rejects(edit(score('R1'), 'tuplet', { duration: '128' }), /compatible/)
  await assert.rejects(edit(score('c4 d4 e2'), 'untuplet'), /inside a tuplet/)
  await assert.rejects(edit(score(triplet('c8 r8 r8') + ' r4 r2'), 'tuplet'), /Nested/)
  for (const body of ['c8 d8 r8', 'c8 r8 r8\\p', 'c8 r8-. r8', 'c8 \\clef bass r8 r8']) {
    await assert.rejects(edit(score(triplet(body) + ' r4 r2'), 'untuplet'), { code: 'unsupported_edit' })
  }
})
