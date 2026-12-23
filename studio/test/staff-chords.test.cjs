'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { previewEdit } = require('../session.cjs')
const { playback, check, engrave } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const piano = ['upper', 'lower']
const strings = ['violinOne', 'violinTwo', 'violaPart', 'celloPart']
const change = (operation, extra) => ({ action: 'staffRange', operation, streams: piano, bar: '1', ...extra })
const explode = (source, extra) => editScore(source, change('explode', extra))
const implode = (source, extra) => editScore(source, change('implode', extra))

function score(rows, names = piano) {
  const original = emptyScore(names === strings ? 'quartet' : 'piano', 'Akkorde 🎼')
  const definitions = rows.flatMap((row, i) => names.map((name, j) =>
    name + '.' + (i + 1) + ' = {\t' + (row[j] ?? 'R1') + '  } % Grüße 🎵 { ' + name + '.1 }'))
  return original.replace(names.map(name => name + '.1 = { R1 }').join('\n'), definitions.join('\n'))
    .replace(/\\([a-zA-Z]+)\.1 \|/g, (_, name) => rows.map((row, i) => '\\' + name + '.' + (i + 1) + ' |').join(' '))
    .replaceAll('\n', '\r\n')
}

async function performance(source) {
  const { midi, bar_map } = await playback(source)
  // The target instruments can change. Every pitch, attack, release,
  // velocity and played measure must still match in these examples.
  return {
    bars: bar_map.bars.map(b => b.n),
    notes: parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end, n.velocity])
      .sort((a, b) => a[1] - b[1] || a[0] - b[0]),
  }
}

async function verify(before, result, expected, fields = {}) {
  assert.equal(result.source, expected)
  const { streams = piano, bar = '1', endBar = bar } = fields
  assert.deepEqual(result.focus, { stream: streams[0], bar, index: 0, head: 0 })
  assert.deepEqual(result.summary, { destinationEnd: endBar })
  assert.deepEqual((await check(expected)).errors, [])
  const { pages } = await engrave(expected)
  const anchors = pages.flatMap(p => p.anchors)
  assert.ok(anchors.some(a => a.a.startsWith('n:' + streams[0] + '.' + bar + ':0')))
  assert.deepEqual(await performance(expected), await performance(before))
  return { anchors, events: await listEvents(expected) }
}

test('four lines follow sounding height, with directed fingerings, double accidentals and rests for absent heads', async () => {
  const fields = { streams: strings }
  const phrase = "<g'?-5 cf''^3 bss'!_2 e'!-1>4-. <a g'>4-^ r4 d''4"
  const source = score([[phrase]], strings)
  const expected = score([["bss'!4_2-. g'4-^ r4 d''4", "cf''4^3-. a4-^ r4 r4",
    "g'?4-5-. r4 r4 r4", "e'!4-1-. r4 r4 r4"]], strings)
  const out = await explode(source, fields)
  const { events, anchors } = await verify(source, out, expected, fields)
  assert.equal(events.filter(e => e.fingering).length, 4)
  assert.ok(anchors.some(a => a.a === 'n:violinOne.1:0/h0'))
  assert.ok(anchors.some(a => a.a === 'n:celloPart.1:1' && a.role === 'rest'))
  const sorted = score([["<e'!-1 g'?-5 cf''^3 bss'!_2>4-. <a g'>4-^ r4 d''4"]], strings)
  const merged = await implode(out.source, fields)
  await verify(out.source, merged, sorted, fields)
})

test('two selected bars keep complete and partial ties, directions, velocity and a single sounding attack', async () => {
  const fields = { bar: '2', endBar: '3' }
  const outer = ["g''1", 'f1']
  const before = score([outer, ["<c'!-1 e'?-3>2~ <c'_~ e'>2"], ["<c' f'>2-> <a d'>2-."], outer])
  const expected = score([outer, ["e'?2-3~ e'2", "c'!2-1~ c'2_~"],
    ["f'2-> d'2-.", "c'2-> a2-."], outer])
  const out = await previewEdit(before, change('explode', fields))
  const { anchors } = await verify(before, out, expected, fields)
  assert.ok(anchors.some(a => a.a === 'n:lower.2:1/t0'))
  assert.ok(anchors.some(a => a.a === 'n:upper.2:0/t0'))
  assert.equal((await performance(expected)).notes.filter(n => n[0] === 60).length, 1)
  const back = await implode(out.source, fields)
  await verify(out.source, back, before, fields)
})

test('opposite tie directions belong to individual chord heads even when both pitches continue', async () => {
  const before = score([["g'2^~ g'2", "c'2_~ c'2"]])
  const expected = score([["<c'_~ g'^~>2 <c' g'>2"]])
  const result = await implode(before)
  const { events } = await verify(before, result, expected)
  assert.equal(events[0].tied, false)
  assert.deepEqual(events[0].headMarks.map(h => h.tied), [true, true])
  await verify(expected, await explode(expected), before)
})

test('a directed tie retains the token boundary after a long articulation name', async () => {
  const before = score([["<c' e'>2\\espressivo _~ <c' e'>2"]])
  const expected = score([["e'2\\espressivo _~ e'2", "c'2\\espressivo _~ c'2"]])
  await verify(before, await explode(before), expected)
  await verify(expected, await implode(expected), before)
})

test('one verified tuplet skeleton retains beams, matching slurs and written durations in both directions', async () => {
  const before = score([["\\tuplet 3/2 { <c' g'>8[ <d' a'>8 <e' b'>8] }\n  <f' c''>4( <g' d''>4) r4"]])
  const expected = score([["\\tuplet 3/2 { g'8[ a'8 b'8] }\n  c''4( d''4) r4",
    "\\tuplet 3/2 { c'8[ d'8 e'8] }\n  f'4( g'4) r4"]])
  const result = await explode(before)
  const { events } = await verify(before, result, expected)
  assert.equal(events.filter(e => e.tuplet).length, 6)
  assert.equal(events.filter(e => e.slurEnd).length, 2)
  await verify(expected, await implode(expected), before)
})

test('implode crossed and alternating parts using the active lower grid when the top staff is silent', async () => {
  const fields = { streams: strings.slice(0, 3) }
  const last = 'g,1'
  const source = score([['R1', "a'4 r4 g'4 f'4", "r4 e'4 d'4 c''4", last]], strings)
  const expected = score([["a'4 e'4 <d' g'>4 <f' c''>4", 'R1', 'R1', last]], strings)
  await verify(source, await implode(source, fields), expected, fields)
  const single = score([['r2 r2', "a4 b4 c'2"]])
  await verify(single, await implode(single), score([["a4 b4 c'2"]]))
})

test('irregular measure rests, meter changes and written repeats keep their duration and playing order', async () => {
  const music = row => score([["d'1", 'e1'], row])
    .replaceAll(/\\(upper|lower)\.2 \|/g, '\\time 5/4 \\repeat volta 2 { \\$1.2 | }')
  const source = music(["<c' g'>1 <d' a'>4", 'R1*5/4'])
  const expected = music(["g'1 a'4", "c'1 d'4"])
  const fields = { bar: '2' }
  const out = await explode(source, fields)
  await verify(source, out, expected, fields)
  assert.deepEqual((await performance(out.source)).bars, [1, 2, 2])
  await verify(expected, await implode(expected, fields), source, fields)
})

test('only redistributed pitches flag distinct or uncertain inherited dynamics, without moving a dynamic', async () => {
  const fields = { bar: '2' }
  const music = (left, right) => score([[left, right], ["<c' e'>1"]])
  const source = music("c'1\\p", 'g1\\f')
  const out = await explode(source, fields)
  assert.equal(out.source, score([["c'1\\p", 'g1\\f'], ["e'1", "c'1"]]))
  assert.deepEqual(out.summary, { destinationEnd: '2', staffDynamics: true })
  const preview = await previewEdit(source, change('explode', fields), { pages: true })
  assert.deepEqual(preview.summary, out.summary)
  const finalLevel = async s => (await performance(s)).notes.filter(n => n[1] > 0).map(n => [n[0], n[3]])
  assert.deepEqual(await finalLevel(source), [[60, 49], [64, 49]])
  assert.deepEqual(await finalLevel(out.source), [[60, 95], [64, 49]])
  const merged = await implode(out.source, fields)
  assert.equal(merged.source, source)
  assert.deepEqual(merged.summary, out.summary)
  assert.equal((await explode(music("c'2\\< d'2\\!", 'g1'), fields)).summary.staffDynamics, true)
  assert.deepEqual((await explode(music("c'2\\< d'2\\f", 'g1\\f'), fields)).summary, { destinationEnd: '2' })
  const quiet = score([["c''1\\p", "e'1\\p", 'g1\\ff'], ["<c' e'>1"]], strings)
  const two = await explode(quiet, { bar: '2', streams: strings.slice(0, 3) })
  assert.deepEqual(two.summary, { destinationEnd: '2' })
  assert.deepEqual((await implode(two.source, { bar: '2', streams: strings.slice(0, 3) })).summary, two.summary)
})

test('avoid destroying data on occupied targets or ambiguous pitch identities and ties', async () => {
  for (const music of ['c1', 'r2 r2\\p', 's1'])
    await assert.rejects(explode(score([["<d' a'>1", music]])), /contains music or markings/)
  await assert.rejects(explode(score([["<c' e' g'>1"]])), /enough staves/)
  await assert.rejects(explode(score([["c'2 e'2"]])), /at least one chord/)
  await assert.rejects(implode(score([['R1']])), /pitched note/)
  await assert.rejects(explode(score([["<c'~ e'>2 c'2"]])), /change staves/)
  await assert.rejects(explode(score([["<c'~ e'>1"], ["c'1"]]), { endBar: '2' }), /change staves/)
  await assert.rejects(explode(score([["<c' e'>1~"], ["<c' e'>1"]])), /selection boundary/)
  await assert.rejects(explode(score([["<ds' ef'>1"]])), /distinct sounding pitch/)
  await assert.rejects(implode(score([["gs'1", "af'1"]])), /distinct sounding pitch/)
  await assert.rejects(implode(score([["c'1", "c'1"]])), /distinct sounding pitch/)
})

test('reject mismatched attack grids, competing signs and unsupported contents on any selected staff', async () => {
  for (const row of [["g'2 a'2", "c'4 d'4 e'2"], ["g'4. a'8 d'2", "c'4 d'4 e'2"],
    ["g'4 a'4 b'2", "\\tuplet 3/2 { d'4 e'4 f'4 } g'2"], ["<g' b'>1", "d'1"]])
    await assert.rejects(implode(score([row])), /same rhythm/)
  for (const row of [["g'2-. a'2", "d'2 e'2"], ["g'1->", "c'1-^"],
    ["g'2( a'2)", 'c2 d2'], ["g'2 s2", 'c2 d2']])
    await assert.rejects(implode(score([row])), /matching articulations/)
  for (const music of ["<< { <c' g'>1 } \\\\ { c1 } >>", "\\grace { d'8 } <e' g'>1",
    "<c' g'>1-2", "<c' g'>1\\mf", "<c' g'>1\\fermata", "<c' g'>1^\"dolce\"",
    "<c' g'>1 \\breathe", "<c' g'>2 s2", "<c' g'>2( e'2)", "<c' g'>2 r2\\p"])
    await assert.rejects(explode(score([[music]])), { code: 'unsupported_edit' })
  await assert.rejects(explode(score([["<c' g'>1", '<< { r1 } \\\\ { r1 } >>']])), /matching articulations/)
})
