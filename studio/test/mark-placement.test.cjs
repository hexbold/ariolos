'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { emptyScore } = require('../templates.cjs')

const score = (...bars) => emptyScore('empty', 'Etüde 🎼')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % _3~ -. ^5 🎵').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const point = (index = 0, head = 0, bar = '1') => ({ stream: 'melody', bar, index, head })
const edit = (source, extra) => editScore(source, { ...point(), action: 'fingering', markIndex: 0, ...extra })

async function rendered(before, source) {
  const [gate, layout, original, result, events] = await Promise.all([
    check(source), engrave(source), playback(before), playback(source), listEvents(source),
  ])
  assert.deepEqual(gate.errors, [])
  assert.deepEqual(result.midi, original.midi)
  const anchors = layout.pages.flatMap(p => p.anchors)
  function glyph(name, text, index = 0, bar = '1') {
    const id = 'n:melody.' + bar + ':' + index + '/' + name
    const a = anchors.find(a => a.a === id)
    assert.ok(a?.width > 0 && a.height > 0, id)
    const token = Array.from(source.split('\n')[a.line - 1]).slice(a.col).join('')
    assert.ok(token.startsWith(text), id + ' should point to ' + text)
    return a
  }
  return { glyph, events }
}

test('flip the 5 on G5 and the following staccato independently, then restore both automatic positions', async () => {
  const source = score("g''4-5-. e''4-3 c''4-1 r4")
  const lower = await edit(source, { direction: 'down' })
  assert.deepEqual(lower, { source: score("g''4_5-. e''4-3 c''4-1 r4"), focus: point() })
  const mark = { action: 'articulation', markIndex: 1 }
  for (const [direction, sign] of [['up', '^.'], ['down', '_.']]) {
    const result = await edit(lower.source, { ...mark, direction })
    assert.equal(result.source, score("g''4_5" + sign + " e''4-3 c''4-1 r4"))
    const { glyph, events } = await rendered(source, result.source)
    const digit = glyph('m0', '_5'), dot = glyph('m1', sign), head = glyph('h0', "g''")
    assert.ok(digit.top > head.top)
    assert.equal(dot.top < head.top, direction === 'up')
    assert.deepEqual(events[0].markDirections, ['down', direction])
    assert.equal((await edit(result.source, { ...mark, direction: 'auto' })).source, lower.source)
  }
  assert.equal((await edit(lower.source, { direction: 'auto' })).source, source)
})

test('explicit placement preserves long names, compact commands, simultaneous signs and quoted text', async () => {
  const music = 'c\'4\\p- 0^"^5 -."^ \\staccato-^ d\'2.'
  const source = score(music)
  const first = await edit(source, { direction: 'down', markIndex: 1 })
  assert.equal(first.source, score(music.replace('- 0', ' _ 0')))
  const second = await edit(first.source, { action: 'articulation', markIndex: 3, direction: 'down' })
  assert.equal(second.source, score(music.replace('- 0', ' _ 0').replace('^ \\staccato', '_ \\staccato')))
  const { glyph } = await rendered(source, second.source)
  glyph('m0', '\\p')
  glyph('m1', '_ 0')
  glyph('m2', '^"^5 -."')
  glyph('m3', '_ \\staccato')
  glyph('m4', '-^')
  for (const [before, after] of [['r1\\fermata', 'r1_\\fermata'], ["c'1\\trill", "c'1_\\trill"],
    ["c'1-_", "c'1__"], ["c'1-\\staccato", "c'1_\\staccato"]]) {
    const shifted = await edit(score(before), { action: 'articulation', direction: 'down' })
    assert.equal(shifted.source, score(after))
    await rendered(score(before), shifted.source)
    assert.equal((await edit(shifted.source, { action: 'articulation', direction: 'auto' })).source, score(before))
  }
})

test('select the actual chord head after a tremolo, preserving its accidental, spacing and outgoing tie', async () => {
  const music = "<g''^5 e''? \t^ 3_~ c''-1>2:32-0-.\\p <e'' g''>2"
  const source = score(music)
  const result = await edit(source, { markIndex: 2, direction: 'down' })
  assert.deepEqual(result, { source: score(music.replace('^ 3', '_ 3')), focus: point(0, 1) })
  const { glyph, events } = await rendered(source, result.source)
  assert.deepEqual(events[0].postMarks[2], { kind: 'fingering', value: '3', head: 1 })
  assert.deepEqual(events[0].headMarks[1], { fingering: '3', tied: true, suffix: '?' })
  assert.equal(events[0].markDirections[2], 'down')
  assert.ok(glyph('m2', '_ 3').top > glyph('h1', "e''?").top)
  glyph('m1', '^5')
  glyph('m3', '-1')
  glyph('m4', '-0')
  glyph('t1', '_~')
})

test('move a digit within a compact chord, then to another chord across a barline and partial tie', async () => {
  const source = score('<c-1f>1')
  const moved = await edit(source, { to: point(0, 1) })
  assert.deepEqual(moved, { source: score('<c f-1>1'), focus: point(0, 1) })
  const compact = await rendered(source, moved.source)
  assert.deepEqual(compact.events[0].pitches, ['c', 'f'])
  assert.equal(compact.events[0].postMarks[0].head, 1)

  const start = score("<g'!-5 e'?_ 3~ c'>1-2\\p", "<a'~ e' c'>2-. <a' b'>2")
  const to = point(0, 0, '2')
  const result = await edit(start, { markIndex: 1, to })
  assert.deepEqual(result, { source: score("<g'!-5 e'?~ c'>1-2\\p", "<a'~_ 3 e' c'>2-. <a' b'>2"), focus: to })
  const { glyph, events } = await rendered(start, result.source)
  glyph('t1', '~')
  glyph('m1', '-2')
  glyph('t0', '~', 0, '2')
  glyph('m0', '_ 3', 0, '2')
  assert.deepEqual(events[1].headMarks[0], { fingering: '3', tied: true, suffix: '' })
  assert.equal(events[1].markDirections[0], 'down')
})

test('only an explicit swap exchanges occupied heads, with each direction travelling with its digit', async () => {
  const source = score("<c'!_1~ e' g'^ 5>2-. <g' c'?-3>2")
  for (const [to, expected] of [
    [point(0, 2), "<c'!^ 5~ e' g'_1>2-. <g' c'?-3>2"],
    [point(1, 1), "<c'!-3~ e' g'^ 5>2-. <g' c'?_1>2"],
  ]) {
    await assert.rejects(edit(source, { to }), /already has/)
    await assert.rejects(edit(source, { to, swap: false }), /already has/)
    const result = await edit(source, { to, swap: true })
    assert.deepEqual(result, { source: score(expected), focus: to })
    const { glyph } = await rendered(source, result.source)
    glyph('t0', '~')
    assert.equal((await edit(result.source, { to, swap: true })).source, source)
  }
  assert.deepEqual(await edit(source, { to: point() }), { source, focus: point() })
})

test('a head digit becomes a single-note marking and can return without touching an independent chord digit', async () => {
  const source = score("<c'_1 e'>4-4\\p r4 c'2-.")
  const result = await edit(source, { to: point(2) })
  assert.deepEqual(result, { source: score("<c' e'>4-4\\p r4 c'2_1-."), focus: point(2) })
  const { glyph, events } = await rendered(source, result.source)
  glyph('m0', '-4')
  glyph('m0', '_1', 2)
  assert.equal(events[2].markDirections[0], 'down')
  assert.equal((await edit(result.source, { index: 2, to: point() })).source, source)
  const occupied = score("<c'_1 e'>4-4\\p r4 c'2-.^0")
  await assert.rejects(edit(occupied, { to: point(2) }), /already has/)
  const swapped = await edit(occupied, { to: point(2), swap: true })
  assert.equal(swapped.source, score("<c'^0 e'>4-4\\p r4 c'2-._1"))
  await rendered(occupied, swapped.source)
  await assert.rejects(edit(score("<c'_1 e'>2 c'2-3-4"), { to: point(1), swap: true }), /already has/)
})

test('the projected voice determines the global target head and cannot cross a missing branch', async () => {
  const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
  const original = score(voices("c''1", "<c'-1 g'>1"), voices("d''2 e''2", "<e' a'>1"))
  const to = point(2, 1, '2')
  const result = await edit(original, { index: 1, to })
  assert.deepEqual(result, { source: score(voices("c''1", "<c' g'>1"), voices("d''2 e''2", "<e' a'-1>1")), focus: to })
  await rendered(original, result.source)
  await assert.rejects(edit(original, { index: 1, to: point(0, 0, '2') }), /same voice/)
  const gap = score(voices("c''1", "<c'-1 g'>1"), 'R1', voices("c''1", "<c' g'>1"))
  await assert.rejects(edit(gap, { index: 1, to: point(1, 1, '3') }), /same voice/)
})

test('refuse stale mark slots, wrong roles, occupied or missing targets and unsupported dynamic placement', async () => {
  const source = score("<c'-1 e'>4-.\\p r4 <a c'>2")
  for (const bad of [{ direction: 'left' }, { direction: 'up', value: '4' }, { direction: 'down', swap: true },
    { direction: 'down', markIndex: 1 }, { direction: 'down', markIndex: '0' }, { direction: 'down', markIndex: -1 },
    { direction: 'down', markIndex: undefined }, { direction: 'up', to: point(2) }, { to: point(2), swap: 'yes' },
    { to: { ...point(2), stream: 'other' } }, { to: point(2, 2) }, { to: point(2, -1) }, { to: point(2), value: '0' }])
    await assert.rejects(edit(source, bad), { code: 'invalid_edit' })
  await assert.rejects(edit(source, { to: point(1) }), { code: 'unsupported_edit' })
  await assert.rejects(edit(source, { action: 'dynamic', markIndex: 2, direction: 'up' }), /Dynamics/)
  assert.ok((await check(score("c'1^\\p"))).errors.some(e => e.code === 'music.side'))
})
