'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { appendBar, editBars } = require('../append-bar.cjs')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')

const notes = ["c'1", "d'1", "e'1", "f'1", "g'1", "a'1"]
function piano(body, music = notes) {
  const defs = music.flatMap((note, i) => ['upper', 'lower'].map(stream =>
    stream + '.' + (i + 1) + ' = { ' + (stream === 'lower' ? note.replaceAll("'", '') : note) + ' }'))
  return emptyScore('piano', 'Volten 🎶')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs.join('\n'))
    .replaceAll(/\\(upper|lower)\.1 \| \\bar "\|\."/g, (_, stream) => body.replace(/@(\d+)/g, '\\' + stream + '.$1 |'))
}
const change = (source, action, bar) => editBars(source, { action, bar, stream: 'lower' })
const append = source => appendBar(source, { action: 'append', stream: 'lower' })
const refusal = { code: 'unsupported_edit' }

async function verify(source, order, pitches) {
  const { parseMidi } = await import('../renderer/player-midi.js')
  assert.deepEqual((await check(source)).errors, [])
  const [{ pages }, { midi, bar_map }, events] = await Promise.all([
    engrave(source), playback(source), listEvents(source),
  ])
  assert.equal(pages.flatMap(p => p.measures).length, new Set(order).size)
  assert.deepEqual(bar_map.bars.map(b => b.n), order)
  const keys = parseMidi(midi, bar_map).notes.map(n => n.key)
  assert.deepEqual(keys.filter(n => n >= 60), pitches)
  assert.deepEqual(keys.filter(n => n < 60), pitches.map(p => p - 12))
  return events
}

test('append once after all endings, keeping the meter, terminal stroke, comments and both piano hands', async () => {
  const body = '@1 \\time 3/4 \\repeat volta 3 { @2 } \\alternative { { @3 } { @4 } }'
  for (const tail of [' % 🎵 \\repeat volta 2 { @4 }\n  \\bar "|."', ' \\bar "||" % @4', '']) {
    const original = piano(body + tail, ["c'1", "d'2.", "e'2.", "f'2."]).replaceAll('\n', '\r\n')
    const { source, focus } = await append(original)
    assert.deepEqual(focus, { stream: 'lower', bar: '5', index: 0, head: 0 })
    assert.doesNotMatch(source, /(?<!\r)\n/)
    assert.deepEqual(source.match(/%[^\r\n]*/g), original.match(/%[^\r\n]*/g))
    const events = await verify(source, [1, 2, 3, 2, 3, 2, 4, 5], [60, 62, 64, 62, 64, 62, 65])
    for (const stream of ['upper', 'lower']) {
      const last = events.find(e => e.stream === stream && e.bar === '5')
      assert.deepEqual(last.repeat, {})
      assert.ok(last.fullRest && last.duration === '2.')
      if (tail.includes('||')) assert.ok(source.includes('\\bar "||" % \\' + stream + '.4 |\r\n  \\' + stream + '.5 |'))
      if (tail.includes('|.')) assert.ok(source.includes('\\' + stream + '.5 |\r\n  \\bar "|."'))
    }
    assert.equal((await change(source, 'removeBar', '5')).source, original)
  }
})

test('editing before and after the repeat renumbers only written measures and keeps both endings audible', async () => {
  const original = piano('@1 \\repeat volta 2 { @2 } \\alternative { { @3 } { @4 } } @5 @6 \\bar "|."')
  const played = [60, 62, 64, 62, 65, 67, 69]
  for (const action of ['insertBar', 'duplicateBar']) {
    const before = await change(original, action, '1')
    const sound = action === 'duplicateBar' ? [60, ...played] : played
    const events = await verify(before.source, [1, 2, 3, 4, 3, 5, 6, 7], sound)
    assert.deepEqual(events.find(e => e.bar === '3').repeat,
      { start: '3', end: '5', endings: ['4', '5'], count: 2, number: 0 })
    assert.equal((await change(before.source, 'removeBar', before.focus.bar)).source, original)
    const after = await change(original, action, '5')
    const last = action === 'duplicateBar' ? [...played.slice(0, -1), 67, 69] : played
    await verify(after.source, [1, 2, 3, 2, 4, 5, 6, 7], last)
    assert.equal((await change(after.source, 'removeBar', after.focus.bar)).source, original)
  }
  await verify((await change(original, 'removeBar', '1')).source, [1, 2, 1, 3, 4, 5], played.slice(1))
  await verify((await change(original, 'removeBar', '5')).source, [1, 2, 3, 2, 4, 5], [60, 62, 64, 62, 65, 69])
})

test('no bar edit inside the repeated music or an ending, or across a protected boundary', async () => {
  const original = piano('@1 \\repeat volta 2 { @2 } \\alternative { { @3 } { @4 } } \\time 4/4 @5 @6 \\bar "|."')
  for (const bar of ['2', '3', '4']) for (const action of ['insertBar', 'duplicateBar', 'removeBar'])
    await assert.rejects(change(original, action, bar), refusal)
  await assert.rejects(change(original, 'removeBar', '5'), refusal)
  const crossing = piano('@1 \\repeat volta 2 { @2 } @3 \\bar "|."', ["c'1", "d'1~", "d'1"])
  await assert.rejects(append(crossing), /tie crosses a repeat boundary/)
  const mismatch = original.replace('volta 2', 'volta 3')
  await assert.rejects(append(mismatch), refusal)
  await assert.rejects(change(mismatch, 'duplicateBar', '1'), refusal)
})

test('a closed repeat with simultaneous voices does not prevent editing between two repeats', async () => {
  const body = '\\repeat volta 2 { @1 } @2 @3 @4 @5 @6 @7 @8 \\repeat volta 3 { @9 @10 } \\bar "|."'
  const music = ['<< { c1 } \\\\ { g1 } >>', ...Array(9).fill('R1')]
  const original = piano(body, music).replace('upper.9 =', '% 🎵 \\upper.9 |\nupper.9 =')
  const { source } = await change(original, 'insertBar', '8')
  assert.ok(source.includes('% 🎵 \\upper.9 |\nupper.10 ='))
  for (const stream of ['upper', 'lower'])
    assert.ok(source.includes('\\repeat volta 3 { \\' + stream + '.10 | \\' + stream + '.11 | }'))
  assert.deepEqual((await playback(source)).bar_map.bars.map(b => b.n),
    [1, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 10, 11, 10, 11])
  assert.equal((await change(source, 'removeBar', '9')).source, original)
})
