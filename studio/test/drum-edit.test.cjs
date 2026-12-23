'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents, parse } = require('../edit.cjs')
const { check, playback, engrave, inspect } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { makeIndex } = require('../renderer/notation.js')
const { drumKit } = require('../renderer/drum-kit.js')

const score = music => emptyScore('jazz', 'Rhythmus 🎵').replace('drumPart.1 = \\drummode { R1 }',
  'drumPart.1 = \\drummode { ' + music + ' } % sn4 hh4 bd4 cymc4').replaceAll('\n', '\r\n')
const point = (index = 0, head = 0) => ({ stream: 'drumPart', bar: '1', index, head })
const edit = (source, operation, fields) => editScore(source, { ...point(), action: 'drum', operation, ...fields })
const input = (source, drums, fields) => edit(source, 'input', { drums, duration: '4', ...fields })
const events = async source => (await listEvents(source)).filter(e => e.stream === 'drumPart')
async function render(source) {
  const [status, rows, { pages }, { midi, bar_map }] = await Promise.all([
    check(source), events(source), engrave(source), playback(source),
  ])
  assert.deepEqual(status.errors, [])
  const anchors = pages.flatMap(p => p.anchors)
  const anchor = id => anchors.find(a => a.a === 'n:drumPart.1:' + id)
  return { rows, anchor, notes: parseMidi(midi, bar_map).notes }
}

test('all 47 drum names agree with native parser positions, printed heads and General MIDI', async () => {
  assert.deepEqual(drumKit.map(d => d.midi), Array.from({ length: 47 }, (_, i) => 35 + i))
  assert.deepEqual(Object.fromEntries(drumKit.filter(d => d.key).map(d => [d.key, d.value])), {
    a: 'bd', b: 'sn', c: 'hh', d: 'hho', e: 'cymc', f: 'cymr', g: 'tomh', h: 'tomfl',
  })
  for (let start = 0; start < drumKit.length; start += 16) {
    const group = drumKit.slice(start, start + 16)
    const music = group.map(d => d.value + '16').join(' ') + (group.length < 16 ? ' r16' : '')
    const source = score(music)
    const { rows, anchor, notes } = await render(source)
    const { locations } = await parse(source)
    assert.deepEqual(notes.map(n => n.key), group.map(d => d.midi))
    assert.ok(notes.every(n => n.drum && n.channel === 9))
    for (const [j, d] of group.entries()) {
      assert.ok(d.de && d.en)
      const event = rows[j], head = anchor(j + '/h0')
      assert.deepEqual(event.pitches, [])
      assert.deepEqual(event.drums, [d.value])
      assert.equal(event.onset, j * 32)
      assert.equal(head.role, 'note_head')
      assert.deepEqual([head.line, head.col], [event.line, event.col])
      const { at } = locations.get('/measures/0/bars/drumPart/items/' + j)
      assert.ok(source.startsWith(d.value + '16', at))
    }
  }
})

test('split whole-bar and adjacent rests at an exact offset, including a deliberate silent step', async () => {
  const first = await input(score('R1'), ['bd', 'hh'], { duration: '8', offset: 128 })
  assert.deepEqual(first, { source: score('r4 <bd hh>8 r8 r2'), focus: point(1) })
  const { rows, notes } = await render(first.source)
  assert.deepEqual(rows.map(e => [e.drums, e.onset]), [[[], 0], [['bd', 'hh'], 128], [[], 192], [[], 256]])
  assert.ok(rows.at(-1).freeRest && rows.at(-1).restBarrierAfter)
  assert.deepEqual(notes.map(n => [n.key, n.time, n.end]), [[36, .625, .9375], [42, .625, .9375]])
  const next = await input(first.source, ['sn', 'hho'], { index: 2, duration: '8' })
  assert.equal(next.source, score('r4 <bd hh>8 <sn hho>8 r2'))
  assert.deepEqual((await render(next.source)).notes.map(n => n.key), [36, 42, 38, 46])
  assert.equal((await input(score('r2 r2'), ['bd'], { duration: '2', offset: 128 })).source, score('r4 bd2 r4'))
  assert.deepEqual(await input(score('R1'), [], { offset: 256 }), { source: score('r2 r4 r4'), focus: point(1) })
  const long = score('R1').replaceAll('4/4', '5/4').replaceAll('R1', 'R1*5/4')
  const last = await input(long, ['cymc'], { offset: 512 })
  assert.equal(last.source, long.replace('\\drummode { R1*5/4 }', '\\drummode { r1 cymc4 }'))
  assert.equal((await render(last.source)).rows[1].onset, 512)
})

test('source head order, implicit hi-hat signs and explicit marks survive compact dynamics and head edits', async () => {
  const source = score('sn4\\p<hho bd>4->\\f r2')
  const { rows, anchor } = await render(source)
  const event = rows[1], line = source.split('\n')[event.line - 1]
  assert.deepEqual(event.drums, ['hho', 'bd'])
  assert.deepEqual(event.headMarks.map(m => m.tied), [false, false])
  assert.ok(anchor('1/h0').top < anchor('1/h1').top)
  for (const [head, value] of event.drums.entries()) assert.ok(line.startsWith(value, anchor('1/h' + head).col))
  assert.deepEqual(event.postMarks, [null, { kind: 'articulation', value: '->' }, { kind: 'dynamic', value: 'f' }])
  assert.ok(line.startsWith('->', anchor('1/m1').col))
  assert.ok(line.startsWith('\\f', anchor('1/m2').col))
  const dynamic = await editScore(source, { ...point(1, 1), action: 'dynamic', markIndex: 2, value: 'mf' })
  const accent = await editScore(dynamic.source, { ...point(1), action: 'articulation', markIndex: 1, value: '-.' })
  assert.equal(accent.source, score('sn4\\p<hho bd>4-.\\mf r2'))
  await assert.rejects(editScore(source, { ...point(1), action: 'articulation', markIndex: 0, value: '' }), /marking/)
  const closed = await edit(accent.source, 'replace', { index: 1, value: 'hh' })
  assert.equal(closed.source, score('sn4\\p<hh bd>4-.\\mf r2'))
  const after = await render(closed.source)
  assert.equal(after.rows[1].dynamic, 'mf')
  assert.equal(after.rows[1].articulation, '-.')
  assert.equal(after.anchor('1/m0').role, 'articulation')
  assert.equal(after.anchor('1/m1').role, 'dynamic')
  const removed = await edit(closed.source, 'delete', { index: 1, head: 1 })
  assert.deepEqual(removed, { source: score('sn4\\p hh4-.\\mf r2'), focus: point(1) })
  await render(removed.source)
})

test('toggle just one articulation on a hit or chord while retaining the open hi-hat and other directions', async () => {
  const toggle = (source, value, options = point(1, 1)) => edit(source, 'toggleArticulation', { ...options, value })
  const before = score('sn4\\p<hho bd>4^>\\f r2')
  const dotted = await toggle(before, '-.')
  assert.deepEqual(dotted, { source: score('sn4\\p<hho bd>4-.^>\\f r2'), focus: point(1, 1) })
  const { rows, anchor } = await render(dotted.source)
  assert.deepEqual(rows[1].postMarks, [null, { kind: 'articulation', value: '-.' },
    { kind: 'articulation', value: '->' }, { kind: 'dynamic', value: 'f' }])
  assert.deepEqual(rows[1].markDirections, ['auto', 'auto', 'up', 'auto'])
  const line = dotted.source.split('\n')[rows[1].line - 1]
  for (const [index, text] of [[1, '-.'], [2, '^>'], [3, '\\f']])
    assert.ok(line.startsWith(text, anchor('1/m' + index).col))
  assert.equal((await toggle(dotted.source, '-.')).source, before)
  const plain = await toggle(dotted.source, '->')
  assert.equal(plain.source, score('sn4\\p<hho bd>4-.\\f r2'))
  await render(plain.source)
  const compact = await toggle(score('sn4\\p-.hh4 r2'), '-.', point())
  assert.equal(compact.source, score('sn4\\p hh4 r2'))
  await render(compact.source)
  await assert.rejects(toggle(before, '-.', point(2)), /drum hit/)
  await assert.rejects(toggle(before, '\\f'), { code: 'invalid_edit' })
  await assert.rejects(toggle(score('hh4-.^. r2.'), '-.', point()), /more than one/)
})

test('the score index skips synthetic signs, roll strokes and chord fingers before an accent', async () => {
  const source = score('<hho trim>4->\\p <hhho sn>4->\\p <hho-1 bd-2>4->\\p hho4:32->\\p')
  const [{ pages }, summary, list] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  const { ordered, marks } = makeIndex({ pages, summary }, list)
  const hits = ordered.filter(e => e.stream === 'drumPart')
  assert.deepEqual(hits.map(e => e.drums), [['hho', 'trim'], ['hho', 'sn'], ['hho', 'bd'], ['hho']])
  for (const [i, hit] of hits.entries()) {
    const accent = [2, 1, 3, 2][i]
    const visible = marks[0].filter(m => m.event === hit && m.editable && !m.signature)
    assert.deepEqual(visible.map(m => [m.markIndex, m.value]), [[accent, '->'], [accent + 1, 'p']])
  }
})

test('add and remove individual hits, preserving long names and distinct instruments sharing a line', async () => {
  const before = score('bassdrum4 snare4 hihat4 openhihat4')
  assert.deepEqual((await events(before)).map(e => e.drums[0]), ['bd', 'sn', 'hh', 'hho'])
  assert.equal((await edit(before, 'replace', { value: 'bd' })).source, before)
  const duo = await edit(before, 'add', { index: 1, value: 'sne' })
  assert.deepEqual(duo, { source: score('bassdrum4 <snare sne>4 hihat4 openhihat4'), focus: point(1, 1) })
  const { anchor, notes } = await render(duo.source)
  assert.equal(anchor('1/h0').top, anchor('1/h1').top)
  assert.notEqual(anchor('1/h0').left, anchor('1/h1').left)
  assert.deepEqual(notes.map(n => n.key), [36, 38, 40, 42, 46])
  const stack = await edit(duo.source, 'add', { index: 1, value: 'cymc' })
  assert.equal(stack.source, score('bassdrum4 <snare sne cymc>4 hihat4 openhihat4'))
  const less = await edit(stack.source, 'delete', { index: 1, head: 1 })
  assert.deepEqual(less, { source: score('bassdrum4 <snare cymc>4 hihat4 openhihat4'), focus: point(1, 1) })
  assert.equal((await edit(less.source, 'delete', { index: 1, head: 1 })).source, before)
  assert.equal((await edit(less.source, 'rest', { index: 1 })).source, score('bassdrum4 r4 hihat4 openhihat4'))
  assert.equal((await edit(score('cymc1'), 'delete')).source, score('R1'))
  assert.equal((await edit(score('<sn-1 cymc>1'), 'delete', { head: 1 })).source, score('<sn-1>1'))
})

test('duration changes keep marks on their attack and consume only unmarked rests', async () => {
  const original = score('<bd hh>4->\\p r4 sn4 hho4')
  const longer = await edit(original, 'duration', { duration: '2' })
  assert.equal(longer.source, score('<bd hh>2->\\p sn4 hho4'))
  assert.equal((await render(longer.source)).rows[1].onset, 256)
  assert.equal((await edit(longer.source, 'duration', { duration: '4' })).source, original)
  const compact = await edit(score('sn4\\p r4hh4bd4'), 'duration', { duration: '2' })
  assert.equal(compact.source, score('sn2\\p hh4bd4'))
  await render(compact.source)
  const roll = await edit(score('sn4:32 r4 r2'), 'duration', { duration: '2' })
  assert.equal(roll.source, score('sn2:32 r2'))
  assert.equal((await render(roll.source)).notes.length, 16)
  await assert.rejects(edit(score('sn4:32 r2.'), 'duration', { duration: '8' }), /marking/)
  for (const tail of ['r4\\f sn2', 'r4^"Solo" sn2', 's4 sn2', 'hh4 sn2', 'r4\\breathe sn2'])
    await assert.rejects(edit(score('bd4 ' + tail), 'duration', { duration: '2' }), { code: 'unsupported_edit' })
  await assert.rejects(edit(score('bd8[ hh8 sn8] r8 r2'), 'duration', { index: 1, duration: '16' }), /marking/)
})

test('step input replaces one hit of equal length or re-enters a matching chord without dropping signs', async () => {
  const before = score('hh4->\\p <sn cymc>4-. r2')
  const first = await input(before, ['hho'])
  assert.equal(first.source, score('hho4->\\p <sn cymc>4-. r2'))
  assert.equal((await input(first.source, ['cymc', 'sn'], { index: 1 })).source, first.source)
  for (const [drums, fields] of [[['sn'], { duration: '8' }], [['hh', 'sn']], [[], {}],
    [['sn'], { index: 1 }], [['sn', 'hh'], { index: 1 }]])
    await assert.rejects(input(before, drums, fields), /equal-length/)
  await assert.rejects(input(score('r4\\p r2.'), ['bd']), /unmarked rest/)
  await assert.rejects(edit(before, 'delete'), /marking/)
  await assert.rejects(edit(before, 'rest', { index: 1 }), /marking/)
})

test('spacers and tuplets keep the native indices, unlocated parallel drum voices stay protected', async () => {
  const before = score('s4 \\tuplet 3/2 { bd8 sn8 hh8 } r2')
  const after = await edit(before, 'replace', { index: 2, value: 'hc' })
  assert.equal(after.source, score('s4 \\tuplet 3/2 { bd8 hc8 hh8 } r2'))
  const { rows, anchor } = await render(after.source)
  assert.deepEqual(rows.map(e => e.index), [1, 2, 3, 4])
  assert.equal(rows[1].col, anchor('2/h0').col)
  assert.equal(rows[3].onset, 256)
  const parallel = score('<< { hh2 hh2 } \\\\ { bd2 sn2 } >>')
  assert.deepEqual((await check(parallel)).errors, [])
  assert.equal((await parse(parallel)).model.measures[0].bars.drumPart.text_only, true)
  assert.deepEqual(await events(parallel), [])
  await assert.rejects(input(parallel, ['hh']), { code: 'unsupported_edit' })
})

test('the orchestra has two percussion staves on different MIDI ports, timpani stay pitched', async () => {
  const original = emptyScore('orchestra', 'Schlagwerk').replace('timpaniPart.1 = { R1 }', 'timpaniPart.1 = { c2 g2 }')
  const crash = await input(original, ['cymc'], { stream: 'cymbalPart', duration: '2' })
  const bass = await input(crash.source, ['bd'], { stream: 'bassDrumPart' })
  const { parts } = await inspect(bass.source)
  assert.deepEqual(parts.filter(p => p.percussion).flatMap(p => p.streams), ['cymbalPart', 'bassDrumPart'])
  const { notes } = await render(bass.source)
  assert.deepEqual(notes.filter(n => n.drum).map(n => [n.channel, n.key]), [[9, 49], [25, 36]])
  assert.deepEqual(notes.filter(n => !n.drum).map(n => n.key), [48, 55])
  await assert.rejects(input(original, ['bd'], { stream: 'timpaniPart' }), { code: 'unsupported_edit' })
})

test('reject invalid instruments, duplicate MIDI attacks, invalid targets, ties and unsafe requests', async () => {
  const before = score('R1')
  for (const drums of [null, undefined, 'bd', ['bd', 'bd'], ['sn', 'sn'], ['constructor'], ['cym'], ['bd4 sn4'], ['hh\\p']])
    await assert.rejects(input(before, drums), { code: 'invalid_edit' })
  for (const offset of [-1, 0, 512, '64']) await assert.rejects(input(before, ['bd'], { offset }), { code: 'invalid_edit' })
  await assert.rejects(edit(score('snare1'), 'add', { value: 'sn' }), /already/)
  await assert.rejects(edit(score('<hh bd>1'), 'replace', { head: 1, value: 'hh' }), /already/)
  await assert.rejects(edit(score('<hh bd>1'), 'delete', { head: 2 }), /Unknown note/)
  await assert.rejects(edit(before, 'add', { value: 'sn' }), /drum hit/)
  await assert.rejects(edit(score('<hh-1 bd>1'), 'delete'), /marking/)
  for (const body of ['sn4~ sn4 r2', '<hh~ bd>4 <hh sn>4 r2']) {
    for (const index of [0, 1]) await assert.rejects(edit(score(body), 'replace', { index, value: 'cymc' }), /tie/)
  }
  await assert.rejects(editScore(score('sn1'), { ...point(), action: 'pitch', pitch: "c'" }), { code: 'unsupported_edit' })
})

test('drag a written drum dynamic by attack, leaving the automatic open sign and accent on the first beat', async () => {
  const source = score('hho4->\\f r4 <sn bd>4 hh4\\p')
  const [{ pages }, summary, list] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  const { ordered, marks } = makeIndex({ pages, summary }, list)
  const [a, rest, b, busy] = ordered.filter(e => e.stream === 'drumPart')
  const { acceptsMark, dropTarget } = require('../renderer/notation.js')
  const signs = marks[0].filter(m => m.event === a && !m.signature)
  assert.deepEqual(signs.map(m => m.value), ['->', 'f'])
  const dynamic = signs[1]
  assert.equal(acceptsMark(dynamic, rest), false)
  assert.equal(acceptsMark(dynamic, busy), false)
  const head = b.heads[0]
  assert.equal(dropTarget(dynamic, ordered, head.left + head.width / 2, head.top + head.height / 2, 840, 1190), b)
  const move = { ...point(0), action: 'dynamic', markIndex: 2, to: point(2) }
  const edited = await editScore(source, move)
  assert.equal(edited.source, score('hho4-> r4 <sn bd>4\\f hh4\\p'))
  assert.deepEqual(edited.focus, point(2))
  assert.equal((await render(edited.source)).anchor('2/m0').role, 'dynamic')
  await assert.rejects(editScore(source, { ...move, to: point(3) }), /already has/)
  await assert.rejects(editScore(source, { ...move, to: point(1) }), /Move the marking/)
})
