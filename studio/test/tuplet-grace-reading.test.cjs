'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { parse, editScore, listEvents } = require('../edit.cjs')
const { flatten, timed, setTimes, writtenDuration } = require('../rhythm.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const score = music => emptyScore('empty', 'Vorschläge 🎵')
  .replace('melody.1 = { R1 }', 'melody.1 = { ' + music + ' }')
  .replaceAll('\n', '\r\n')
const read = items => flatten(items, { tupletGraces: true })
const timedRows = rows => rows.filter(row => timed.has(row.item.type))
const prefix = '/measures/0/bars/melody'

async function native(source) {
  const { model, locations } = await parse(source)
  const items = model.measures[0].bars.melody.items
  const verdict = await check(source)
  assert.equal(verdict.engravable, true)
  assert.deepEqual(verdict.errors, [])
  const { pages: [page] } = await engrave(source)
  const { midi, bar_map } = await playback(source)
  const played = parseMidi(midi, bar_map)
  assert.equal(bar_map.duration_ticks, bar_map.ppq * 4)
  // The empty template plays at 96 bpm. Compare performance in MIDI ticks.
  const tick = time => Math.round(time * bar_map.ppq * 96 / 60)
  const notes = played.notes.map(n => [n.key, tick(n.time), tick(n.end)])
  return { items, page, notes, locations }
}

test('all four grace styles consume engraved heads but no extra triplet positions or beats', async () => {
  for (const kind of ['grace', 'acciaccatura', 'appoggiatura', 'slashedGrace']) {
    const source = score("\\tuplet 3/2 { c'8 \\" + kind + " { d'16 } e'8 g'8 } a'4 b'2")
    const { items, page, notes, locations } = await native(source)
    const rows = read(items)
    assert.deepEqual(rows.map(row => row.item.type), ['note', 'grace', 'note', 'note', 'note', 'note'])
    const events = timedRows(rows)
    assert.deepEqual(events.map(e => e.graceGroup?.kind), [undefined, kind, undefined, undefined, undefined])
    assert.equal(events[1].item, items[0].items[2])
    assert.equal(events[1].path, '/items/0/items/2')
    assert.equal(events[1].graceGroup.path, '/items/0/items/1')
    assert.equal(rows[1].path, events[1].graceGroup.path)
    for (const [row, suffix, token] of [[events[1].graceGroup, '/items/0', "d'16"], [events[1], '', "e'8"]]) {
      const { at } = locations.get(prefix + row.path + suffix)
      assert.equal(source.slice(at, at + token.length), token)
    }
    for (const [index, e] of events.entries()) {
      if (index >= 3) assert.ok(!e.tuplet)
      else assert.deepEqual(e.tuplet, { actual: 3, normal: 2, start: 0, count: 3, index })
    }
    const time = events.map(({ item, tuplet }) => ({ data: { tuplet, ...writtenDuration(item) } }))
    setTimes(time)
    assert.deepEqual(time.map(e => e.onset), [0, 128 / 3, 256 / 3, 128, 256])
    assert.equal(time.at(-1).finish, 512)
    const split = ['acciaccatura', 'slashedGrace'].includes(kind) ? 428 : 480
    assert.deepEqual(notes, [[60, 0, 320], [62, 320, split], [64, split, 640],
      [67, 640, 960], [69, 960, 1920], [71, 1920, 3840]])
    assert.equal(page.svg.includes('data-role="grace_slash" data-a="n:melody.1:1"'), split === 428)
  }
})

test('graces before the first and last triplet members and inside a quintuplet keep exact native indices', async () => {
  const source = score("\\grace { g16 } b4 \\tuplet 3/2 { \\acciaccatura { b16 } c'8 e'8 " +
    "\\appoggiatura { f'16 a'32 } <g' b'>8 } \\tuplet 5/4 { a'16 b'16 \\slashedGrace { b'32 } c''16 d''16 e''16 } f''4")
  const { items, locations, page, notes } = await native(source)
  const rows = timedRows(read(items))
  assert.equal(rows.length, 10)
  assert.deepEqual(rows.map(row => row.graceGroup?.path ?? null), [
    '/items/0', '/items/2/items/0', null, '/items/2/items/3', null, null, '/items/3/items/2', null, null, null,
  ])
  assert.deepEqual(rows[3].tuplet, { actual: 3, normal: 2, start: 1, count: 3, index: 2 })
  assert.deepEqual(rows[6].tuplet, { actual: 5, normal: 4, start: 4, count: 5, index: 2 })
  const heads = new Map(page.anchors.filter(a => a.role === 'note_head').map(a => [a.a, a]))
  const verify = (id, path) => {
    const anchor = heads.get('n:melody.1:' + id)
    const pos = locations.get(prefix + path)
    assert.deepEqual([anchor.line, anchor.col], [pos.line, pos.col])
    heads.delete(anchor.a)
  }
  let k = 0
  for (const { item, path, graceGroup } of rows) {
    if (graceGroup) for (const j of graceGroup.items.keys()) verify(k++ + '/h0', graceGroup.path + '/items/' + j)
    if (item.notes) for (const h of item.notes.keys()) verify(k + '/h' + h, path + '/notes/' + h)
    else verify(k + '/h0', path)
    k++
  }
  assert.equal(heads.size, 0)
  assert.deepEqual(page.anchors.filter(a => a.role === 'tuplet').map(a => a.a),
    ['n:melody.1:2/tuplet', 'n:melody.1:8/tuplet'])
  const events = await listEvents(source, { sourceSpans: true })
  assert.deepEqual(events.map(e => e.engravingIndex), [1, 3, 4, 7, 8, 9, 11, 12, 13, 14])
  assert.deepEqual(events.map(e => e.tuplet), rows.map(row => row.tuplet || undefined))
  assert.deepEqual(events.flatMap(e => (e.sourceSpan.marks || []).filter(m => m.role === 'grace')
    .map(m => source.slice(m.start, m.end))), ['g16', 'b16', "f'16", "a'32", "b'32"])
  assert.deepEqual(notes.filter(n => n[1] >= 1600 && n[1] <= 1920), [
    [65, 1600, 1680], [69, 1680, 1760], [67, 1760, 1920], [71, 1760, 1920], [69, 1920, 2112],
  ])
  assert.deepEqual(notes.at(-1), [77, 2880, 3840])
  const moved = await editScore(source, { action: 'transposeBars', bar: '1', targetKey: 'd' })
  const expected = score("\\grace { a16 } cs'4 \\tuplet 3/2 { \\acciaccatura { cs'16 } d'8 fs'8 " +
    "\\appoggiatura { g'16 b'32 } <a' cs''>8 } \\tuplet 5/4 { b'16 cs''16 \\slashedGrace { cs''32 } d''16 e''16 fs''16 } g''4")
  assert.equal(moved.source, expected.replace('\\key c ', '\\key d '))
  assert.deepEqual((await native(moved.source)).notes, notes.map(([key, start, end]) => [key + 2, start, end]))
})

test('read mode rejects an orphan, a rest principal, decoration and unsupported nested music', async () => {
  const { model } = await parse(score("\\tuplet 3/2 { c'8 \\grace { d'16 } e'8 g'8 } a'4 b'2"))
  const group = model.measures[0].bars.melody.items[0]
  const [first, grace, note] = group.items
  for (const items of [
    [first, grace], [grace, { type: 'rest' }], [grace, { type: 'skip' }], [grace, grace, note],
    [grace, { type: 'clef', value: 'bass' }, note], [grace, group], [group, note],
    [{ ...grace, items: [] }, note], [{ ...grace, items: [{ type: 'chord' }] }, note],
    [{ ...grace, items: [{ ...note, post: [{ kind: 'articulation', name: 'staccato' }] }] }, note],
  ]) assert.equal(read([{ ...group, items }, note]), undefined)
})

test('the default reader and operations that can replace or resize the group remain closed', async () => {
  const source = score("\\tuplet 3/2 { \\grace { b16 } c'8 r8 r8 } a'4 b'2")
  const { model } = await parse(source)
  const items = model.measures[0].bars.melody.items
  assert.ok(read(items))
  assert.equal(flatten(items), undefined)
  assert.equal(flatten(items, { tupletGraces: false }), undefined)
  assert.equal(flatten(items, { tupletGraces: 'true' }), undefined)
  for (const change of [{ action: 'untuplet' }, { action: 'duration', duration: '4' },
    { action: 'tuplet' }, { action: 'input', mode: 'insert', duration: '8', pitch: "f'" }])
    await assert.rejects(editScore(source, { stream: 'melody', bar: '1', index: 0, ...change }),
      { code: 'unsupported_edit' })
})
