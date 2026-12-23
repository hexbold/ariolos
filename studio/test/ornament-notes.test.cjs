'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { listEvents, editScore } = require('../edit.cjs')
const { ornamentAt } = require('../ornament-notes.cjs')

const score = music => emptyScore('empty', 'Étude 🎵')
  .replace('{ R1 }', '{ ' + music + ' } % :32 \\arpeggio \\laissezVibrer')
const address = { stream: 'melody', bar: '1', index: 0 }
const edit = (source, action, value, options = {}) => editScore(source, { ...address, action, value, ...options })
const apply = async (source, action, value, options) => (await edit(source, action, value, options)).source

test('only an exact numbered tremolo following the written duration is edited', () => {
  const read = (suffix, tremolo, type = 'note') => ornamentAt({ source: "c'4" + suffix, at: 3, item: { type, tremolo } })
  assert.deepEqual(read('-.'), { end: 3, tremolo: '' })
  assert.deepEqual(read(':32-.', 32), { end: 6, tremolo: '32' })
  assert.deepEqual(read(':16\\f', 16, 'chord'), { end: 6, tremolo: '16' })
  for (const [suffix, tremolo] of [[':', 0], [':32'], ['', 32], [':320', 32], [':32:8', 32], [':32.', 32], [':24', 24]])
    assert.equal(read(suffix, tremolo), null)
  assert.equal(read(':16', 16, 'rest'), null)
})

test('tremolo precedes chord fingerings in the engraver, arpeggio and open tie keep distinct slots', async () => {
  const before = score("<c'-1 e'-2 g'-5>2-.\\f r2")
  const ringing = await apply(before, 'laissezVibrer', 'laissezVibrer')
  const broken = await apply(ringing, 'arpeggio', 'arpeggio')
  const { source, focus } = await edit(broken, 'tremolo', '32', { head: 2 })
  assert.deepEqual(focus, { ...address, head: 2 })
  assert.equal(source, score("<c'-1 e'-2 g'-5>2:32\\arpeggio\\laissezVibrer-.\\f r2"))
  assert.deepEqual((await check(source)).errors, [])
  const [event] = await listEvents(source)
  assert.equal(event.duration, '2')
  assert.equal(event.tremolo, '32')
  assert.deepEqual(event.postMarks.map(m => m.kind),
    ['tremolo', 'fingering', 'fingering', 'fingering', 'arpeggio', 'laissezVibrer', 'articulation', 'dynamic'])
  const { pages } = await engrave(source)
  const tokens = [':32', '-1', '-2', '-5', '\\arpeggio', '\\laissezVibrer', '-.', '\\f']
  const roles = ['other', 'articulation', 'articulation', 'articulation', 'other', 'tie', 'articulation', 'dynamic']
  for (const [i, token] of tokens.entries()) {
    const mark = pages[0].anchors.find(a => a.a === 'n:melody.1:0/m' + i)
    assert.equal(mark?.role, roles[i], token)
    assert.ok(source.split('\n')[mark.line - 1].startsWith(token, mark.col))
  }
  assert.equal(await apply(source, 'fingering', '3', { markIndex: 2 }), source.replace("e'-2", "e'-3"))
  assert.equal(await apply(source, 'dynamic', 'mf', { markIndex: 7 }), source.replace('\\f', '\\mf'))
  assert.equal(await apply(source, 'tremolo', '', { markIndex: 0 }), broken)
  assert.equal(await apply(broken, 'arpeggio', '', { markIndex: 3 }), ringing)
  assert.equal(await apply(ringing, 'laissezVibrer', '', { markIndex: 3 }), before)
})

test('replacing a tremolo preserves dotted duration, signs, compact notes and text that resembles a command', async () => {
  const before = score("c'4.^\":32 \\\\arpeggio\"-1d'8e'2")
  const inserted = await apply(before, 'tremolo', '16')
  assert.equal(inserted, before.replace("c'4.", "c'4.:16"))
  for (const value of ['8', '16', '32', '64', '128', '256', '512', '1024', '2048']) {
    const result = await apply(inserted, 'tremolo', value)
    assert.equal(result, before.replace("c'4.", "c'4.:" + value))
    assert.equal((await listEvents(result))[0].tremolo, value)
    assert.ok((await engrave(result)).pages[0].anchors.some(a => a.a === 'n:melody.1:0/m0' && a.role === 'other'))
    assert.equal(await apply(result, 'tremolo', ''), before)
  }
})

test('command boundaries and existing directions survive compact notation and targeted removal', async () => {
  const original = score("<c' e'>4_\\laissezVibrer-1d'4e'2")
  const broken = await apply(original, 'arpeggio', 'arpeggio')
  assert.equal(broken, original.replace('>4_', '>4\\arpeggio _'))
  assert.deepEqual((await check(broken)).errors, [])
  assert.equal(await apply(broken, 'arpeggio', 'arpeggio'), broken)
  assert.equal(await apply(broken, 'laissezVibrer', 'laissezVibrer'), broken)
  const removed = await apply(broken, 'laissezVibrer', '', { markIndex: 1 })
  assert.equal(removed, broken.replace('_\\laissezVibrer', ''))
  assert.deepEqual((await check(removed)).errors, [])
  const compact = await apply(score("c'4d'4e'2"), 'laissezVibrer', 'laissezVibrer')
  assert.equal(compact, score("c'4\\laissezVibrer d'4e'2"))
  assert.equal(await apply(score("c'4\\arpeggio r2."), 'arpeggio', ''), score("c'4 r2."))
  assert.equal(await apply(score("c'4^ \\laissezVibrer-. r2."), 'laissezVibrer', ''), score("c'4-. r2."))
})

test('resize, tuplet conversion and voice projection retain each sign; clearing the whole event removes the signs', async () => {
  const suffix = ':32\\arpeggio\\laissezVibrer-.\\f'
  const original = score("<c' e'>4" + suffix + ' r4 r2')
  const resized = await apply(original, 'duration', undefined, { duration: '8' })
  assert.equal(resized, score("<c' e'>8" + suffix + ' r8 r4 r2'))
  const grouped = await apply(original, 'tuplet')
  assert.equal(grouped, score("\\tuplet 3/2 { <c' e'>8" + suffix + ' r8 r8 } r4 r2'))
  assert.equal(await apply(grouped, 'untuplet'), original)
  const cleared = await apply(original, 'range', undefined, { operation: 'clear', end: address })
  assert.equal(cleared, score('r4\\f r4 r2'))
  const voices = score("<< { c'2 d'2 } \\\\ { b4 a4 <g b>2:32\\arpeggio } >>")
  const { source, focus } = await edit(voices, 'tremolo', '64', { index: 4, head: 1 })
  assert.equal(source, voices.replace(':32', ':64'))
  assert.deepEqual(focus, { ...address, index: 4, head: 1 })
  assert.equal((await listEvents(source))[4].tremolo, '64')
  for (const result of [resized, grouped, cleared, source]) assert.deepEqual((await check(result)).errors, [])
  for (const action of ['delete', 'rest', 'tie', 'headTie']) await assert.rejects(edit(original, action), { code: 'unsupported_edit' })
  await assert.rejects(edit(original, 'duration', undefined, { duration: '32' }), { code: 'unsupported_edit' })
  await assert.rejects(edit(score("c'4:8 r4 r2"), 'tuplet'), { code: 'unsupported_edit' })
})

test('native MIDI repeats the subdivision, spreads the chord and lets the last note ring over its rest', async () => {
  const single = score("c'4 r2.")
  const played = async source => {
    const { midi, bar_map } = await playback(source)
    assert.equal(bar_map.bars[0].end_seconds, 2.5)
    return midi.toString('hex')
  }
  const repeated = await played(await apply(single, 'tremolo', '32'))
  assert.equal(repeated.match(/903c50/g).length, 8)
  const rolled = await played(await apply(score("<c' e' g'>4 r2."), 'arpeggio', 'arpeggio'))
  assert.match(rolled, /903c50(?!00)..904050(?!00)..904350/)
  assert.match(await played(single), /903c508740803c40/) // 960 ticks
  assert.match(await played(await apply(single, 'laissezVibrer', 'laissezVibrer')), /903c509e00803c40/) // 3840 ticks
})

test('unsafe values, rests, hidden open ties, ambiguous commands and mismatched anchors are rejected', async () => {
  const single = score("c'8 d'8 r2.")
  for (const value of ['8', '4', '32.', '32\\f', '12', '4096', 16, undefined, null])
    await assert.rejects(edit(single, 'tremolo', value), { code: 'invalid_edit' })
  for (const action of ['tremolo', 'arpeggio', 'laissezVibrer']) {
    const value = action === 'tremolo' ? '32' : action
    await assert.rejects(edit(single, action, value, { index: 2 }), { code: 'invalid_edit' })
    await assert.rejects(edit(single, action, value, { markIndex: 0 }), { code: 'invalid_edit' })
    await assert.rejects(edit(single, action, value, { to: address }), { code: 'invalid_edit' })
  }
  for (const action of ['arpeggio', 'laissezVibrer']) {
    await assert.rejects(edit(score("<c' e'>1"), action, '\\' + action), { code: 'invalid_edit' })
    await assert.rejects(edit(score("<c' e'>1\\" + action + '\\' + action), action, ''), { code: 'unsupported_edit' })
  }
  await assert.rejects(edit(single, 'arpeggio', 'arpeggio'), { code: 'invalid_edit' })
  for (const music of ["c'2~ c'2", "<c'~ e'>2 c'2"])
    await assert.rejects(edit(score(music), 'laissezVibrer', 'laissezVibrer'), { code: 'unsupported_edit' })
  await assert.rejects(edit(score("c'4: d'4 r2"), 'tremolo', '32'), { code: 'unsupported_edit' })
  assert.equal(await apply(score("c'8:8 d'8 r2."), 'tremolo', ''), single)
})
