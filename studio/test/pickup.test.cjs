'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { parse, editScore, listEvents } = require('../edit.cjs')
const { check, playback, engrave } = require('../engine.cjs')
const { starter, templates } = require('../operations.cjs')
const { emptyScore } = require('../templates.cjs')
const { editPickup, pickupInfo } = require('../pickup.cjs')

const snapshot = async source => ({ source, ...await parse(source) })
const edit = (context, value, selection = {}) => editPickup({ ...context, change: {
  action: 'pickup', stream: context.model.streams[0], bar: '1', index: 0, value, ...selection,
} })
const base = emptyScore('empty', 'Auftakt 🎻').replace('R1', "c'1")
const pickup = (music, value = '4') => base
  .replace('melody.1 =', 'melody.0 = { ' + music + ' }\nmelody.1 =')
  .replace('\\melody.1 |', '\\partial ' + value + ' \\melody.0 | \\melody.1 |')

async function written(source, ticks) {
  const { errors, warnings } = await check(source)
  assert.deepEqual(errors, [])
  assert.deepEqual(warnings, [])
  const [layout, { bar_map }] = await Promise.all([engrave(source), playback(source)])
  assert.equal(layout.pages[0].measures[0].n, 0)
  assert.equal(bar_map.bars[0].n, 0)
  assert.equal(bar_map.bars[0].end_tick, ticks)
  assert.equal(bar_map.bars[1].tick, ticks)
  return layout.pages[0]
}

test('all templates get a synchronized dotted eighth before bar 1, including drum staves', async () => {
  for (const template of templates) {
    const original = await starter('Frühling 🎵', template)
    const state = await snapshot(original)
    const { streams } = state.model
    const info = pickupInfo(state)
    assert.equal(info.duration, '')
    assert.equal(info.meter, '4/4')
    assert.ok(!info.removable && info.values.includes('8.') && !info.values.includes('1'))
    const stream = streams.findLast(s => state.model.measures[0].bars[s].mode !== 'drum')
    const { source, focus } = edit(state, '8.', { stream })
    assert.deepEqual(focus, { stream, bar: '0', index: 0, head: 0 })
    for (const name of streams) {
      const drum = state.model.measures[0].bars[name].mode === 'drum'
      assert.ok(source.includes(name + '.0 = ' + (drum ? '\\drummode ' : '') + '{ r8. }'))
      assert.ok(source.includes('\\partial 8. \\' + name + '.0 | \\' + name + '.1 |'))
    }
    const page = await written(source, 720)
    assert.ok(page.anchors.some(a => a.a === 'n:' + stream + '.0:0'))
    const added = await snapshot(source)
    assert.equal(pickupInfo(added).duration, '8.')
    assert.ok(pickupInfo(added).removable)
    const resized = edit(added, '16', focus)
    assert.equal(resized.source, source.replaceAll('r8. }', 'r16 }').replaceAll('\\partial 8.', '\\partial 16'))
    const removed = edit(await snapshot(resized.source), '', focus)
    assert.equal(removed.source, original)
    assert.deepEqual(removed.focus, { stream, bar: '1', index: 0, head: 0 })
  }
})

test('the first meter governs the pickup while rehearsal signs, grouped beats and comments stay put', async () => {
  const original = base
    .replace("melody.1 = { c'1 }", "% 🎵 \\partial 8 \\melody.0 |\n  melody.1 = { c'2.. } % end\nmelody.2 = { c'2. }")
    .replace('\\time 4/4', '\\time 2,2,3 7/8')
    .replace('\\melody.1 |', '\\mark \\default \\melody.1 | \\time 3/4 \\sectionLabel "B" \\melody.2 |')
    .replaceAll('\n', '\r\n')
  const context = await snapshot(original)
  assert.equal(pickupInfo(context).meter, '7/8')
  assert.ok(!pickupInfo(context).values.includes('2..'))
  const { source } = edit(context, '4..', { bar: '2' })
  assert.ok(source.includes('melody.0 = { r4.. }\r\n% 🎵 \\partial 8 \\melody.0 |\r\n  melody.1 ='))
  assert.ok(source.includes('\\partial 4.. \\melody.0 | \\mark \\default \\melody.1 |'))
  const page = await written(source, 1680)
  assert.match(page.svg, /data-role="rehearsal_mark" data-a="m:1\/mark"/)
  assert.match(page.svg, /data-role="rehearsal_mark" data-a="m:2\/mark"/)
  const events = await listEvents(source)
  assert.deepEqual(events.map(e => e.meter.meter), ['7/8', '7/8', '3/4'])
  assert.equal(edit(await snapshot(source), '').source, original)
})

test('resizing keeps attacks, tuplets, grace groups and ties at the same distance from the downbeat', async () => {
  for (const music of ["<c' e'>4\\p", "\\tuplet 3/2 { c'8 d'8 e'8 }", "\\grace { g16 } c'4", "c'4~", 'r4\\fermata']) {
    const original = pickup(music)
    const context = await snapshot(original)
    const info = pickupInfo(context)
    assert.ok(!info.removable && !info.values.includes('8') && info.values.includes('4.'))
    for (const value of ['', '8']) assert.throws(() => edit(context, value), { code: 'unsupported_edit' })
    const { source } = edit(context, '4.')
    assert.equal(source, pickup('r8 ' + music, '4.'))
    await written(source, 1440)
    assert.equal(edit(await snapshot(source), '4').source, original)
  }
})

test('the least available leading silence limits the change across staves and voices', async () => {
  const original = emptyScore('piano', 'Duo')
    .replace('upper.1 =', "upper.0 = { << { r8 e'8 } \\\\ { r16 c'8. } >> }\nlower.0 = { r8 r8 }\nupper.1 =")
    .replaceAll(/\\(upper|lower)\.1 \|/g, '\\partial 4 \\$1.0 | $&')
  const context = await snapshot(original)
  const info = pickupInfo(context)
  assert.ok(!info.removable && !info.values.includes('8') && info.values.includes('8.'))
  assert.throws(() => edit(context, '8'), { code: 'unsupported_edit' })
  const shortened = edit(context, '8.', { stream: 'lower', bar: '0', index: 1 })
  assert.ok(shortened.source.includes("upper.0 = { << { r16 e'8 } \\\\ { c'8. } >> }"))
  assert.ok(shortened.source.includes('lower.0 = { r8. }'))
  assert.deepEqual(shortened.focus, { stream: 'lower', bar: '0', index: 0, head: 0 })
  await written(shortened.source, 720)
})

test('adding or removing a silent pickup keeps the sung syllable on the original note', async () => {
  const original = (await editScore(base, { action: 'lyrics', stream: 'melody', bar: '1', index: 0,
    verse: 1, text: 'Ah' })).source
  const { source } = edit(await snapshot(original), '8')
  const page = await written(source, 480)
  assert.ok(page.anchors.some(a => a.a === 'l:0:0'))
  const events = await listEvents(source)
  assert.equal(events.find(e => e.lyricIndex === 0).bar, '1')
  assert.equal(edit(await snapshot(source), '').source, original)
})

test('the editor receives one score-wide pickup state and can write immediately at the returned focus', async () => {
  const original = emptyScore('piano', 'Duo')
  const request = { stream: 'lower', bar: '1', index: 0, action: 'pickup', value: '8' }
  const events = await listEvents(original)
  assert.deepEqual(events[0].pickup, pickupInfo(await snapshot(original)))
  assert.ok(events.slice(1).every(e => !e.pickup))
  const inserted = await editScore(original, request)
  assert.deepEqual(inserted.focus, { stream: 'lower', bar: '0', index: 0, head: 0 })
  const empty = await listEvents(inserted.source)
  assert.equal(empty[0].pickup.duration, '8')
  assert.equal(empty[0].pickup.removable, true)
  assert.ok(empty.slice(1).every(e => !e.pickup))
  assert.equal((await editScore(inserted.source, { ...request, value: '' })).source, original)
  const entered = await editScore(inserted.source, { ...inserted.focus, action: 'input', pitch: 'g', duration: '8' })
  const filled = await listEvents(entered.source)
  assert.ok(!filled[0].pickup.removable && !filled[0].pickup.values.includes('16'))
  await assert.rejects(editScore(entered.source, { ...request, value: '' }), { code: 'unsupported_edit' })
  const longer = await editScore(entered.source, { ...request, value: '4' })
  assert.ok(longer.source.includes('lower.0 = { r8 g8 }'))
  assert.ok(longer.source.includes('upper.0 = { r4 }'))
  await written(longer.source, 960)
  assert.equal((await editScore(longer.source, request)).source, entered.source)
})

test('never merge a pickup mark, barline or meter change into the first full bar', async () => {
  const original = pickup('r4')
  for (const source of [
    original.replace('\\partial', '\\sectionLabel "A" \\partial'),
    original.replace('\\partial', '\\mark \\default \\partial'),
    original.replace('\\melody.0 |', '\\melody.0 | \\bar "||"'),
    original.replace('\\melody.0 |', '\\melody.0 | \\key g \\major'),
    original.replace('\\melody.0 |', '\\melody.0 | \\time 3/4').replace("c'1", "c'2."),
  ]) {
    const context = await snapshot(source)
    assert.equal(pickupInfo(context).removable, false)
    assert.throws(() => edit(context, ''), { code: 'unsupported_edit' })
    const resized = edit(context, '8')
    assert.equal(resized.source, source.replace('r4 }', 'r8 }').replace('\\partial 4', '\\partial 8'))
    await written(resized.source, 480)
  }
})

test('reject ambiguous sources, stale positions, oversized pickups and commands as values', async () => {
  const state = await snapshot(base)
  for (const value of ['', '1', '1.', '4...', '4 \\mark \\default', '8*2', '3', '4\n', null, 8, [], undefined])
    assert.throws(() => edit(state, value), { code: 'invalid_edit' })
  for (const invalid of [{ bar: '0' }, { index: 1 }, { stream: 'wrong' }, { remove: true }, { action: 'append' }])
    assert.throws(() => edit(state, '8', invalid), { code: 'invalid_edit' })
  const marked = await snapshot(pickup('r4'))
  const repeated = await snapshot(base.replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | }'))
  for (const bad of [repeated, { ...state, locations: new Map() },
    { ...marked, source: marked.source.replace('\\partial 4', '\\partial 8') },
    { ...marked, source: marked.source.replace('r4 }', 'c4 }') }]) {
    assert.equal(pickupInfo(bad), undefined)
    assert.throws(() => edit(bad, '8'), { code: 'unsupported_edit' })
  }
})
