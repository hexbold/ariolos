'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { parseJSON, withEngine } = require('../engine-process.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { appendBar } = require('../append-bar.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { linearAssemblies } = require('../assembly.cjs')
const { editMeterChange, meterChanges, meterLength, meterRows, signaturePatches } = require('../meter-change.cjs')

const address = { action: 'meterChange', stream: 'lower', bar: '2', index: 0 }
const edit = (snapshot, fields) => editMeterChange({ ...snapshot, change: { ...address, ...fields } })
const voices = (...parts) => '<< { ' + parts.join(' } \\\\ { ') + ' } >>'
const timed = (source, bar, meter) => source.replaceAll(new RegExp('(?<=\\| )\\\\(upper|lower)\\.' + bar + '\\b', 'g'),
  '\\time ' + meter + ' $&')

function piano(...bars) {
  const defs = bars.map(([up = 'R1', down = 'R1'], i) =>
    'upper.' + (i + 1) + ' = { ' + up + ' }\nlower.' + (i + 1) + ' = { ' + down + ' }')
  let score = emptyScore('piano', 'Taktwechsel').replace('upper.1 = { R1 }\nlower.1 = { R1 }',
    '% 🎼 \\time 5/4 \\upper.2 | R1\n' + defs.join('\n'))
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    bars.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score
}

async function parse(source) {
  const { model, positions } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(source))))
  const chars = Array.from(source)
  const locations = new Map(positions.map(([p, n]) => [p, { at: chars.slice(0, n).join('').length }]))
  return { source, model, locations }
}

async function verify(source, expected) {
  assert.deepEqual((await check(source)).errors, [])
  const layout = await engrave(source)
  const { bar_map, midi } = await playback(source)
  assert.deepEqual(bar_map.measures.map(m => m.time), expected)
  return { page: layout.pages[0], bars: bar_map.bars, midi }
}

test('a later explicit meter protects the music beyond two empty piano bars, including on removal', async () => {
  const original = piano([voices("c'2 d'2", 'a1')], [], [], ["d'1", 'c1']).replaceAll('\n', '\r\n')
  const boundary = edit(await parse(original), { bar: '4', meter: '4/4' }).source
  assert.equal(boundary, timed(original, '4', '4/4'))
  const before = await parse(boundary)
  assert.deepEqual([...meterChanges({ ...before, assemblies: linearAssemblies(before) })], [
    ['1', { meter: '4/4', explicit: true }], ['2', { meter: '4/4', explicit: false }],
    ['3', { meter: '4/4', explicit: false }], ['4', { meter: '4/4', explicit: true }],
  ])
  const result = edit(before, { meter: '3/4' })
  assert.deepEqual(result.focus, { stream: 'lower', bar: '2', index: 0, head: 0 })
  assert.equal(result.source, timed(boundary, '2', '3/4').replaceAll(/(\.[23] = \{ )R1/g, '$1R2.'))
  const three = await verify(result.source, ['4/4', '3/4', '3/4', '4/4'])
  assert.deepEqual(three.bars.map(b => b.tick), [0, 3840, 6720, 9600])
  assert.equal(three.page.svg.match(/data-role="time_signature" data-a="m:2\/time"/g).length, 4)
  assert.ok(!three.page.svg.includes('data-a="m:3/time"'))
  const changed = await parse(result.source)
  assert.deepEqual(meterChanges(changed).get('3'), { meter: '3/4', explicit: false })
  assert.equal(edit(changed, { meter: '3/4' }).source, result.source)
  assert.equal(edit(changed, { remove: true }).source, boundary)
  assert.equal(edit(before, { remove: true, bar: '4' }).source, original)
})

test('a 3/4 to 6/8 change retains every sounding voice and chord head, with a new native MIDI signature', async () => {
  const music = piano([], [voices("d'4 e'4 f'4", "<a c'>2."), 'g2.'], ["c'2.", 'R2.'], [])
  const source = timed(timed(music, '2', '3/4'), '4', '4/4')
    .replace('\\time 3/4 \\upper.2', '\\time 3/4 \\tempo "Andante" 4 = 84 \\upper.2')
  const focus = { stream: 'upper', bar: '2', index: 3, head: 1 }
  const before = await parse(source)
  const result = edit(before, { ...focus, meter: '6/8' })
  assert.deepEqual(result.focus, focus)
  assert.equal(result.source, source.replaceAll('\\time 3/4', '\\time 6/8'))
  const after = await parse(result.source)
  assert.deepEqual(after.model.measures, before.model.measures)
  const a = await verify(source, ['4/4', '3/4', '3/4', '4/4'])
  const b = await verify(result.source, ['4/4', '6/8', '6/8', '4/4'])
  assert.deepEqual(b.bars, a.bars)
  assert.ok(a.midi.includes(Buffer.from('ff58040302', 'hex')))
  assert.ok(b.midi.includes(Buffer.from('ff58040603', 'hex')))
  assert.ok(b.page.anchors.some(a => a.a === 'n:upper.2:3/h1'))
  assert.throws(() => edit(after, { remove: true }), /upper\.2 needs/)
  assert.throws(() => edit(after, { meter: '5/4' }), /upper\.2 needs/)
})

test('a separate rebar caller receives only verified assembly patches, all against the original source', async () => {
  const source = timed(piano([], ["c'1", 'c1'], [], []), '4', '4/4')
  const snapshot = await parse(source)
  const change = { ...address, meter: '3/4' }
  const { patches, rows, row, meter, focus } = signaturePatches({ ...snapshot, change })
  assert.deepEqual(rows, meterRows(snapshot))
  assert.equal(row, rows.get('2'))
  assert.equal(row.i, 1)
  assert.equal(row.previous, '4/4')
  assert.equal(meterLength(meter), 384)
  assert.equal(meterLength(row.info.meter), 512)
  assert.deepEqual(focus, { stream: 'lower', bar: '2', index: 0, head: 0 })
  assert.deepEqual(patches, row.points.map(at => [at, at, '\\time 3/4 ']))
  const apply = edits => edits.toSorted((a, b) => b[0] - a[0])
    .reduce((text, [from, to, patch]) => text.slice(0, from) + patch + text.slice(to), source)
  assert.equal(apply(patches), timed(source, '2', meter))
  // There is no flag in an external change command to bypass normal refilling.
  assert.throws(() => edit(snapshot, { ...change, refill: false }), /upper\.2 needs/)
  const repeated = { ...address, bar: '4', meter: '4/4' }
  assert.deepEqual(signaturePatches({ ...snapshot, change: repeated }).patches, [])
  const remove = signaturePatches({ ...snapshot, change: { ...address, bar: '4', remove: true } })
  assert.equal(remove.meter, '4/4')
  assert.equal(apply(remove.patches), piano([], ["c'1", 'c1'], [], []))
})

test('irregular meters use a scaled full-measure rest on both staves, including subsequent bars', async () => {
  const source = piano([], [], []).replace('lower.2 = { R1 }', 'lower.2 = { R  1 } % 🎹 R1*5/4')
  const five = edit(await parse(source), { meter: '5/4' }).source
  assert.equal(five, timed(source, '2', '5/4').replaceAll(/\.[23] = \{ R *1/g, '$&*5/4'))
  const { page, bars } = await verify(five, ['4/4', '5/4', '5/4'])
  assert.deepEqual(bars.map(b => b.end_tick - b.tick), [3840, 4800, 4800])
  for (const name of ['upper', 'lower']) assert.ok(page.anchors.some(a => a.a === 'n:' + name + '.2:0'))
  const snapshot = await parse(five)
  assert.deepEqual(snapshot.model.measures[1].bars.lower.items[0].dur.scale, [5, 4])
  assert.equal(edit(snapshot, { remove: true }).source, source)
  const next = edit(snapshot, { meter: '6/8' }).source
  await verify(next, ['4/4', '6/8', '6/8'])
  assert.ok(next.includes('lower.2 = { R  2. } % 🎹 R1*5/4'))
})

test('the fifth beat is available to note input and protected on a later removal', async () => {
  const five = await editScore(piano([], [], []), { ...address, meter: '5/4' })
  const lower = (await listEvents(five.source)).filter(e => e.stream === 'lower')
  assert.deepEqual(lower.map(e => e.meter), [
    { meter: '4/4', explicit: true }, { meter: '5/4', explicit: true }, { meter: '5/4', explicit: false },
  ])
  assert.equal(lower[1].durationTicks, 640)
  const filled = await editScore(five.source, { ...five.focus, action: 'input', pitch: "c'", duration: '4', offset: 512 })
  assert.deepEqual(filled.focus, { stream: 'lower', bar: '2', index: 1, head: 0 })
  assert.equal(filled.source, five.source.replace('lower.2 = { R1*5/4 }', "lower.2 = { r1 c'4 }"))
  await verify(filled.source, ['4/4', '5/4', '5/4'])
  await assert.rejects(editScore(filled.source, { ...address, remove: true }), /lower\.2 needs/)
})

test('both breve and integer-scaled full rests are editable, preserving the command spacing', async () => {
  const source = timed(piano([], ['R1*2', 'R\\breve']), '2', '2/1').replaceAll('\\time 2/1', '\\time \t 2/1')
  const altered = await editScore(source, { ...address, meter: '6/8' })
  assert.equal(altered.source, source.replaceAll('2/1', '6/8').replace('R1*2', 'R2.').replace('R\\breve', 'R2.'))
  await verify(altered.source, ['4/4', '6/8'])
  const restored = await editScore(altered.source, { ...address, meter: '2/1' })
  assert.equal(restored.source, source.replace('R1*2', 'R\\breve'))
  await verify(restored.source, ['4/4', '2/1'])
})

test('a cleared bar of ordinary rests becomes a single full rest with a valid selection', async () => {
  const source = piano([], ['r1', 'r4 r4 r2'])
  const result = await editScore(source, { ...address, index: 2, meter: '3/4' })
  assert.equal(result.source, timed(piano([], ['R2.', 'R2.']), '2', '3/4'))
  assert.deepEqual(result.focus, { stream: 'lower', bar: '2', index: 0, head: 0 })
  await verify(result.source, ['4/4', '3/4'])
})

test('refill parallel empty voices separately and retain focus when a voice gains or loses events', async () => {
  const original = piano([], ['R1', voices('R1', 'r1', 'r2 r2')])
  const result = edit(await parse(original), { index: 3, meter: '5/4' })
  assert.ok(result.source.includes('lower.2 = { ' + voices('r1 r4', 'r1 r4', 'r1 r4') + ' }'))
  assert.deepEqual(result.focus, { stream: 'lower', bar: '2', index: 4, head: 0 })
  const { page } = await verify(result.source, ['4/4', '5/4'])
  assert.ok(page.anchors.some(a => a.a === 'n:lower.2:4'))
  const later = (await listEvents(result.source)).find(e => e.stream === 'lower' && e.bar === '2' && e.index === 4)
  assert.equal(later.voice, 3)
  const shorter = edit(await parse(result.source), { meter: '3/4', index: 5 })
  assert.equal(shorter.focus.index, 2)
  assert.ok(shorter.source.includes(voices('r2.', 'r2.', 'r2.')))
  await verify(shorter.source, ['4/4', '3/4'])
  const two = piano([], [voices('R1', 'r1')])
  const second = edit(await parse(two), { stream: 'upper', index: 1, meter: '5/4' })
  assert.equal(second.focus.index, 2)
})

test('the initial meter can change without rewriting an existing pickup or crossing the next change', async () => {
  const source = emptyScore('empty', 'Auftakt')
    .replace('melody.1 = { R1 }', "melody.0 = { g4 }\nmelody.1 = { R1 }\nmelody.2 = { c'2. }")
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 | \\time 6/8 \\melody.2 |')
  const snapshot = await parse(source)
  const start = { stream: 'melody', bar: '0' }
  const three = edit(snapshot, { ...start, meter: '3/4' })
  assert.equal(three.source, source.replace('\\time 4/4', '\\time 3/4').replace('R1', 'R2.'))
  const { bars } = await verify(three.source, ['3/4', '3/4', '6/8'])
  assert.equal(bars[0].end_tick, 960)
  assert.throws(() => edit(snapshot, { ...start, meter: '1/8' }), /pickup is longer/)
  assert.throws(() => edit(snapshot, { ...start, remove: true }), /initial time signature/)
})

test('include drum assemblies and stop safely at an existing grouped signature', async () => {
  const jazz = (await appendBar(emptyScore('jazz', 'Band'), { action: 'append' })).source
  const change = { meter: '3/4', stream: 'tenorSax' }
  const three = edit(await parse(jazz), change)
  assert.ok(three.source.includes('\\time 3/4 \\drumPart.2 |'))
  assert.ok(three.source.includes('drumPart.2 = \\drummode { R2. }'))
  await verify(three.source, ['4/4', '3/4'])
  const source = timed(piano([], [], ['R2..', 'R2..']), '3', '2,2,3 7/8')
  const snapshot = await parse(source)
  assert.deepEqual(meterChanges(snapshot).get('3'), { meter: '7/8', explicit: true, groups: [2, 2, 3] })
  const local = edit(snapshot, { meter: '3/4' })
  await verify(local.source, ['4/4', '3/4', '7/8'])
  assert.equal(local.source.match(/\\time 2,2,3 7\/8/g).length, 2)
  assert.throws(() => edit(snapshot, { bar: '3', meter: '6/8' }), { code: 'unsupported_edit' })
})

test('changing 7/8 grouping moves native beams on both staves, with the same notes, MIDI and focus', async () => {
  const music = "c'8 d'8 e'8 f'8 g'8 a'8 b'8"
  const original = timed(piano([], [music, music], [music, music]), '2', '7/8')
  const selection = { ...address, meter: '7/8', index: 4 }
  const grouped = await editScore(original, { ...selection, groups: [3, 2, 2] })
  assert.equal(grouped.source, original.replaceAll('\\time 7/8', '\\time 3,2,2 7/8'))
  assert.deepEqual(grouped.focus, { stream: 'lower', bar: '2', index: 4, head: 0 })
  const snapshot = await parse(grouped.source)
  const groupedInfo = { meter: '7/8', explicit: true, groups: [3, 2, 2] }
  assert.deepEqual(meterChanges(snapshot).get('2'), groupedInfo)
  assert.deepEqual(meterChanges(snapshot).get('3'), { ...groupedInfo, explicit: false })
  const events = await listEvents(grouped.source)
  assert.deepEqual(events.find(e => e.stream === 'lower' && e.bar === '2').meter, groupedInfo)
  assert.equal(edit(snapshot, selection).source, grouped.source)
  assert.equal(edit(snapshot, { ...selection, groups: [3, 2, 2] }).source, grouped.source)
  const changed = edit(snapshot, { ...selection, groups: [2, 3, 2] })
  assert.equal(changed.source, grouped.source.replaceAll('3,2,2 7/8', '2,3,2 7/8'))
  const reset = await editScore(changed.source, { ...selection, groups: [] })
  assert.equal(reset.source, original)
  assert.deepEqual(meterChanges(await parse(reset.source)).get('3'), { meter: '7/8', explicit: false })
  const expected = ['4/4', '7/8', '7/8']
  const a = await verify(grouped.source, expected)
  const b = await verify(changed.source, expected)
  const automatic = await verify(reset.source, expected)
  const beams = ({ page }, id) => [...page.svg.matchAll(/data-role="beam" data-a="n:([^:]+):(\d+)\/beam"/g)]
    .filter(m => m[1] === id).map(m => Number(m[2]))
  for (const id of ['upper.2', 'lower.2', 'upper.3', 'lower.3']) {
    assert.deepEqual(beams(a, id), [0, 3, 5])
    assert.deepEqual(beams(b, id), [0, 2, 5])
    assert.deepEqual(beams(automatic, id), [0, 2, 4])
  }
  assert.deepEqual(a.midi, automatic.midi)
  assert.deepEqual(b.midi, automatic.midi)
})

test('insert, repeat and remove a grouped boundary without erasing the inherited grouping', async () => {
  const original = piano([], [], [], [])
  const first = await editScore(original, { ...address, meter: '7/8', groups: [2, 2, 3] })
  assert.equal(first.source, timed(original, '2', '2,2,3 7/8').replaceAll(/(\.[234] = \{ )R1/g, '$1R2..'))
  const snapshot = await parse(first.source)
  const third = { bar: '3', meter: '7/8' }
  const repeated = edit(snapshot, third)
  assert.equal(repeated.source, timed(first.source, '3', '2,2,3 7/8'))
  const automatic = edit(snapshot, { ...third, groups: [] })
  assert.equal(automatic.source, timed(first.source, '3', '7/8'))
  const next = await parse(automatic.source)
  assert.deepEqual(meterChanges(next).get('4'), { meter: '7/8', explicit: false })
  assert.equal(edit(next, { bar: '3', remove: true }).source, first.source)
  const switched = edit(snapshot, { ...third, groups: [3, 2, 2] })
  assert.equal(switched.source, timed(first.source, '3', '3,2,2 7/8'))
  const { page } = await verify(switched.source, ['4/4', '7/8', '7/8', '7/8'])
  assert.ok(page.svg.includes('data-role="time_signature" data-a="m:3/time"'))
  assert.deepEqual(meterChanges(await parse(switched.source)).get('4'),
    { meter: '7/8', explicit: false, groups: [3, 2, 2] })
})

test('preserve grouped syntax and adjacent text until a new pattern or automatic grouping is requested', async () => {
  const original = piano([], []).replaceAll('\\time 4/4', '\\time \t4/4')
    .replace('\\tempo 4 = 96', '\\tempo "2,2,3 7/8" 4 = 96')
  const start = { bar: '1' }
  const first = edit(await parse(original), { ...start, meter: '7/8', groups: [2, 2, 3] })
  const expected = original.replaceAll('\\time \t4/4', '\\time \t2,2,3 7/8').replaceAll('{ R1 }', '{ R2.. }')
  assert.equal(first.source, expected)
  const spaced = first.source.replaceAll('\\time \t2,2,3 7/8', '\\time \t2,2,3 \t7/8')
  const snapshot = await parse(spaced)
  const denominator = edit(snapshot, { ...start, meter: '7/16' })
  assert.equal(denominator.source, spaced.replaceAll('\t7/8', '\t7/16').replaceAll('{ R2.. }', '{ R4.. }'))
  await verify(denominator.source, ['7/16', '7/16'])
  const shorter = edit(snapshot, { ...start, meter: '5/8', groups: [3, 2] })
  assert.equal(shorter.source, spaced.replaceAll('\t2,2,3 \t7/8', '\t3,2 \t5/8').replaceAll('{ R2.. }', '{ R1*5/8 }'))
  await verify(shorter.source, ['5/8', '5/8'])
  const restored = edit(await parse(first.source), { ...start, meter: '4/4', groups: [] })
  assert.equal(restored.source, original)
})

test('a rebar with a grouped signature carries the pattern into the new measure', async () => {
  const source = emptyScore('empty', 'Achtel').replace('R1', "c'8 d'8 e'8 f'8 g'8 a'8 b'8 c''8")
  const change = { action: 'meterChange', stream: 'melody', bar: '1', index: 7,
    meter: '7/8', groups: [3, 2, 2], rebar: true }
  const result = await editScore(source, change)
  assert.deepEqual(result.focus, { stream: 'melody', bar: '2', index: 0, head: 0 })
  assert.ok(result.source.includes('\\time 3,2,2 7/8'))
  const { page } = await verify(result.source, ['7/8', '7/8'])
  assert.ok(page.svg.includes('data-role="beam" data-a="n:melody.1:3/beam"'))
  const next = (await listEvents(result.source)).find(e => e.bar === '2')
  assert.deepEqual(next.meter, { meter: '7/8', explicit: false, groups: [3, 2, 2] })
  assert.deepEqual(next.pitches, ["c''"])
})

test('grouping must be a positive integer partition shared by every staff', async () => {
  const before = await parse(piano([], []))
  for (const groups of [null, 7, '2,2,3', {}, [7], [2, 2], [1, 7], [2, 2, 0, 3], [-1, 8], [2.5, 4.5],
    [NaN, 3], ['2', 2, 3], [3, , 4], ['2,2,3 7/8 \\bar', 7]]) {
    assert.throws(() => edit(before, { meter: '7/8', groups }), { code: 'invalid_edit' })
  }
  assert.throws(() => edit(before, { remove: true, groups: [] }), { code: 'invalid_edit' })
  const conflict = timed(piano([], ['R2..', 'R2..']), '2', '2,2,3 7/8').replace('2,2,3 7/8', '3,2,2 7/8')
  const snapshot = await parse(conflict)
  assert.equal(meterChanges(snapshot).size, 0)
  assert.throws(() => edit(snapshot, { meter: '7/8', groups: [2, 2, 3] }), { code: 'unsupported_edit' })
})

test('reject the first occupied, decorated, non-uniform or ambiguous location before any edit', async () => {
  for (const music of ["c'1", 'R1\\fermata', 'R1^"tacet"', 'R1 \\breathe', 's1', 'r2 r2\\p', 'r2 % keep\n r2',
    voices('R1', 'r1\\p'), voices('r1', 'r2'), voices('r1', 's1'), voices("c'1", 'r1')]) {
    const snapshot = await parse(piano([], [], ['R1', music]))
    assert.throws(() => edit(snapshot, { meter: '3/4' }), /lower\.3 needs/, music)
  }
  const source = piano([], [])
  for (const unsafe of [
    source.replace('\\lower.2', '\\time 4/4 \\lower.2'),
    source.replace('\\time 4/4', '\\time 2/2'),
    timed(source, '2', '3/4 \\time 4/4'),
    source.replace('\\lower.2 |', '\\repeat volta 2 { $& }'),
  ]) {
    const snapshot = await parse(unsafe)
    assert.equal(meterChanges(snapshot).size, 0)
    assert.throws(() => edit(snapshot, { meter: '3/4' }), { code: 'unsupported_edit' })
  }
  const before = await parse(source)
  assert.throws(() => edit(before, { remove: true }), /no meter change/)
  assert.throws(() => edit(before, { meter: '3/4', remove: true }), { code: 'invalid_edit' })
  for (const meter of [null, 3, '0/4', '03/4', '3/3', '257/4', '3/256', '3/4 \\time 1/4', '3/4\n'])
    assert.throws(() => edit(before, { meter }), { code: 'invalid_edit' })
})
