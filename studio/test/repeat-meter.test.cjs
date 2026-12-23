'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { parse, editScore, listEvents } = require('../edit.cjs')
const { meterChanges } = require('../meter-change.cjs')
const { check, inspect, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { makeIndex, hitObject } = require('../renderer/notation.js')

const bars = Array.from({ length: 10 }, (_, i) => i + 1)
const performed = [1, 2, 3, 4, 5, 6, 3, 4, 7, 8, 9, 10]
const focus = (bar, index = 0) => ({ stream: 'lower', bar: String(bar), index, head: 0 })
const meter = (source, bar, value, fields = {}) =>
  editScore(source, { ...focus(bar), action: 'meterChange', ...(value ? { meter: value } : { remove: true }), ...fields })
const snapshot = async source => ({ source, ...await parse(source) })
const time = (source, bar, value) => source.replaceAll(new RegExp('\\\\(upper|lower)\\.' + bar + ' \\|', 'g'),
  '\\time ' + value + ' $&')
const fill = (source, first, last, value = 'R2.') => source.replaceAll(/^((?:upper|lower)\.(\d+) = \{ )R1/gm,
  (text, prefix, n) => +n >= first && +n <= last ? prefix + value : text)
const unsupported = { code: 'unsupported_edit' }
const unsafeEnding = /time signature at the next ending/

async function piano(upper = 'R1', lower = 'R1', endings = ['5', '7']) {
  const defs = bars.flatMap(n => ['upper.' + n + ' = { ' + upper + ' }', 'lower.' + n + ' = { ' + lower + ' }'])
  const source = emptyScore('piano', 'Metrum 🎼')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs.join('\n'))
    .replaceAll(/\\(upper|lower)\.1 \|/g, (_, stream) => bars.map(n => '\\' + stream + '.' + n + ' |').join(' '))
    .replaceAll('\n', '\r\n')
  return (await editScore(source, { ...focus('3'), action: 'repeat', end: '8', count: Math.max(2, endings.length), endings })).source
}

// Check the actual MIDI signature events, including the return to the
// common music. A correct written bar map alone does not guarantee them.
function timeEvents(midi) {
  assert.equal(midi.toString('ascii', 14, 18), 'MTrk')
  const end = 22 + midi.readUInt32BE(18)
  let at = 22, tick = 0
  const changes = []
  function number() {
    let n = 0
    do {
      assert.ok(at < end)
      n = n * 128 + (midi[at] & 127)
    } while (midi[at++] & 128)
    return n
  }
  while (at < end) {
    tick += number()
    assert.equal(midi[at++], 0xff)
    const type = midi[at++], length = number()
    if (type === 0x58) changes.push([tick, midi[at] + '/' + 2 ** midi[at + 1]])
    at += length
  }
  return changes
}

async function verify(source, written, printed, order = performed) {
  const [status, summary, { pages }, audio, events, ctx] = await Promise.all([
    check(source), inspect(source), engrave(source), playback(source), listEvents(source), snapshot(source),
  ])
  assert.deepEqual(status.errors, [])
  const { midi, bar_map: map } = audio
  assert.deepEqual(map.measures.map(m => m.time), written)
  assert.deepEqual(map.bars.map(b => b.n), order)
  let tick = 0
  const expected = []
  for (const bar of map.bars) {
    const signature = written[bar.n - 1]
    if (expected.at(-1)?.[1] !== signature) expected.push([tick, signature])
    assert.equal(bar.tick, tick)
    const [n, d] = signature.split('/').map(Number)
    tick += map.ppq * 4 * n / d
    assert.equal(bar.end_tick, tick)
  }
  assert.deepEqual(timeEvents(midi), expected)
  const rows = meterChanges(ctx)
  assert.deepEqual([...rows.values()].map(row => row.meter), written)
  for (const event of events) assert.deepEqual(event.meter, rows.get(event.bar))
  const index = makeIndex({ pages, summary }, events)
  const marks = index.marks.flat().filter(m => m.role === 'meterChange')
  assert.equal(marks.length, 2 * printed.length)
  for (const bar of printed) {
    const pair = marks.filter(m => m.anchor.a === 'm:' + bar + '/time')
    assert.deepEqual(pair.map(m => m.event.stream), ['upper', 'lower'])
    for (const m of pair) {
      const a = m.anchor
      assert.ok(m.event.meter.explicit && m.editable && m.signature)
      assert.equal(m.removable, bar !== 1)
      assert.equal(hitObject(index, m.page, a.left + a.width / 2, a.top + a.height / 2, 960, 1358)?.mark, m)
    }
  }
  return { audio, rows, svg: pages.map(p => p.svg).join('\n') }
}

test('a change before, within or after the common music follows the written bars on every pass', async () => {
  const source = time(await piano(), 10, '4/4').replace('upper.10 = { R1 }', "upper.10 = { c'1 }")
    .replace('\\upper.4 |', '% \\time 6/8 } \\upper.4  | 🎵\r\n   \\upper.4 |')
  for (const n of [1, 2, 3, 4, 7, 8, 9]) {
    const changed = await meter(source, n, '3/4')
    const marked = n === 1 ? source.replaceAll('\\key c \\major \\time 4/4', '\\key c \\major \\time 3/4')
      : time(source, n, '3/4')
    assert.deepEqual(changed, { source: fill(marked, n, 9), focus: focus(n) })
    const active = bars.map(i => i < n || i === 10 ? '4/4' : '3/4')
    const { audio } = await verify(changed.source, active, n === 1 ? [1, 10] : [1, n, 10])
    assert.deepEqual(parseMidi(audio.midi).notes.map(note => note.key), [60])
    assert.equal((await meter(changed.source, n, n === 1 ? '4/4' : null)).source, source)
  }
})

test('an explicit second ending bounds the first and remains protected until both agree with the common meter', async () => {
  const source = await piano()
  for (const n of [5, 6]) await assert.rejects(meter(source, n, '3/4'), unsafeEnding)
  const boundary = await meter(source, 7, '4/4')
  assert.equal(boundary.source, time(source, 7, '4/4'))
  const same = await verify(boundary.source, bars.map(() => '4/4'), [1])
  assert.deepEqual(same.rows.get('7'), { meter: '4/4', explicit: true })
  const first = await meter(boundary.source, 5, '3/4')
  assert.equal(first.source, fill(time(boundary.source, 5, '3/4'), 5, 6))
  const expected = bars.map(n => n === 5 || n === 6 ? '3/4' : '4/4')
  await verify(first.source, expected, [1, 5, 7])
  await assert.rejects(meter(first.source, 7, null), unsafeEnding)
  await assert.rejects(meter(first.source, 7, '3/4'), unsafeEnding)
  const both = await meter(first.source, 7, '6/8')
  await verify(both.source, expected.map((m, i) => i >= 6 ? '6/8' : m), [1, 5, 7])
  const noFirst = await meter(first.source, 5, null)
  assert.equal(noFirst.source, boundary.source)
  assert.equal((await meter(noFirst.source, 7, null)).source, source)
})

test('a grouped change in each ending moves native beams on both staves without changing MIDI', async () => {
  const source = (await piano("c'8 d'8 e'8 f'8 g'8 a'8 b'8", 'c8 d8 e8 f8 g8 a8 b8'))
    .replaceAll('\\time 4/4', '\\time 7/8')
  const grouped = (s, n, groups) => meter(s, n, '7/8', { index: 4, groups })
  await assert.rejects(grouped(source, 5, [3, 2, 2]), unsafeEnding)
  const second = await grouped(source, 7, [2, 3, 2])
  const first = await grouped(second.source, 5, [3, 2, 2])
  assert.deepEqual(first.focus, focus(5, 4))
  assert.equal(first.source, time(time(source, 7, '2,3,2 7/8'), 5, '3,2,2 7/8'))
  const { audio, svg, rows } = await verify(first.source, bars.map(() => '7/8'), [1, 5, 7])
  assert.deepEqual(audio.midi, (await playback(source)).midi)
  assert.deepEqual(rows.get('6'), { meter: '7/8', groups: [3, 2, 2], explicit: false })
  assert.deepEqual(rows.get('9'), { meter: '7/8', groups: [2, 3, 2], explicit: false })
  const beams = [...svg.matchAll(/data-role="beam" data-a="n:([^:]+):(\d+)\/beam"/g)]
  for (const stream of ['upper', 'lower']) for (const n of [4, 5, 6, 7, 8, 9]) {
    const starts = beams.filter(m => m[1] === stream + '.' + n).map(m => Number(m[2]))
    assert.deepEqual(starts, n < 5 ? [0, 2, 4] : n < 7 ? [0, 3, 5] : [0, 2, 5])
  }
  await assert.rejects(grouped(first.source, 7, [3, 2, 2]), unsafeEnding)
  const reset = await meter(first.source, 5, null)
  assert.equal((await meter(reset.source, 7, null)).source, source)
})

test('a simple repeat can change meter on sounding music of equal length, but never reflow its notes', async () => {
  const source = await piano("c'4\\p d'4 e'4-. f'4", '<< { g2 b2 } \\\\ { c1 } >>', [])
  const changed = await meter(source, 4, '2/2', { index: 2 })
  assert.equal(changed.source, time(source, 4, '2/2'))
  assert.deepEqual(changed.focus, focus(4, 2))
  const order = [1, 2, 3, 4, 5, 6, 7, 8, 3, 4, 5, 6, 7, 8, 9, 10]
  const { audio } = await verify(changed.source, bars.map(n => n < 4 ? '4/4' : '2/2'), [1, 4], order)
  assert.deepEqual(parseMidi(audio.midi).notes, parseMidi((await playback(source)).midi).notes)
  assert.equal((await meter(changed.source, 4, null)).source, source)
  await assert.rejects(meter(source, 4, '3/4'), /unmarked full-measure rest/)
  await assert.rejects(meter(source, 4, '3/4', { rebar: true }), unsupported)
  await assert.rejects(editScore(source, { ...focus(4, 1), action: 'splitBar' }), unsupported)
  await assert.rejects(editScore(source, { ...focus(4), action: 'joinBars' }), unsupported)
})

test('protect inherited divergences, mismatched staves, missing MIDI signatures and multiple return points', async () => {
  const source = await piano()
  const legacy = fill(time(source, 5, '3/4'), 5, 10)
  // The engine plays 3/4 after jumping from common 4/4 into the second
  // ending, but it prints no time glyph there. A 4/4 reset repairs it.
  const implicit = await verify(legacy, bars.map(n => n < 5 ? '4/4' : '3/4'), [1, 5])
  assert.deepEqual(implicit.rows.get('7'), { meter: '3/4', explicit: false })
  const fixed = await meter(legacy, 7, '4/4')
  assert.equal(fixed.source, fill(time(time(source, 5, '3/4'), 7, '4/4'), 5, 6))
  for (const value of ['1/128', '256/8']) await assert.rejects(meter(source, 7, value), /numerator up to 255/)
  for (const malformed of [source.replace('volta 2', 'volta 3'), source.replace('\\lower.7 |', '\\time 2/2 \\lower.7 |'),
    time(source, 7, '2/2').replace('\\time 2/2', '\\time 4/4')]) {
    assert.equal(meterChanges(await snapshot(malformed)).size, 0)
    await assert.rejects(meter(malformed, 7, '3/4'), unsupported)
  }
  const three = await piano('R1', 'R1', ['5', '6', '7'])
  await assert.rejects(meter(three, 6, '3/4'), unsafeEnding)
  const bounded = await meter(three, 7, '4/4')
  const middle = await meter(bounded.source, 6, '3/4')
  await verify(middle.source, bars.map(n => n === 6 ? '3/4' : '4/4'), [1, 6, 7],
    [1, 2, 3, 4, 5, 3, 4, 6, 3, 4, 7, 8, 9, 10])
})
