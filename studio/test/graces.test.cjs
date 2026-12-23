'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { graceAt } = require('../graces.cjs')

const score = (...bars) => emptyScore('empty', 'Étude')
  .replace('melody.1 = { R1 }', "% 🎵 \\grace { d'8 }\n" +
    bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const point = { stream: 'melody', bar: '1', index: 0, head: 0 }
const note = (pitch, duration = '16') => ({ pitch, duration })
const single = { kind: 'grace', notes: [note("d'")] }
const remove = { remove: true }

async function grace(source, change, address = {}) {
  const result = await editScore(source, { ...point, action: 'grace', ...change, ...address })
  assert.deepEqual(result.focus, { ...point, ...address })
  return result.source
}

async function printed(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { pages: [page] } = await engrave(source)
  return {
    svg: page.svg,
    token(id, token) {
      const anchor = page.anchors.find(a => a.a === 'n:melody.' + id)
      assert.ok(anchor?.width > 0 && anchor.height > 0, id)
      assert.ok(source.split('\n')[anchor.line - 1].startsWith(token, anchor.col), id + ' ' + token)
    },
  }
}

test('all four native grace styles have distinct principal and grace anchors and preserve the bar duration', async () => {
  const source = score("c'4 e'4-. g'2")
  const { parseMidi } = await import('../renderer/player-midi.js')
  const heard = async s => parseMidi((await playback(s)).midi)
  const reference = await heard(source)
  for (const kind of ['grace', 'acciaccatura', 'appoggiatura', 'slashedGrace']) {
    const group = { ...single, kind }
    const result = await grace(source, group, { index: 1 })
    assert.equal(result, score("c'4 \\" + kind + " { d'16 } e'4-. g'2"))
    const events = await listEvents(result)
    assert.deepEqual(events.map(e => e.index), [0, 1, 2])
    assert.deepEqual(events.map(e => e.engravingIndex ?? e.index), [0, 2, 3])
    assert.deepEqual(events[1].grace, group)
    const page = await printed(result)
    page.token('1:1/h0', "d'16")
    page.token('1:2/h0', "e'4")
    page.token('1:2/m0', '-.')
    page.token('1:3/h0', "g'2")
    assert.equal(page.svg.includes('data-role="grace_slash" data-a="n:melody.1:1"'),
      ['acciaccatura', 'slashedGrace'].includes(kind))
    const play = await heard(result)
    assert.deepEqual(play.notes.map(n => n.key), [60, 62, 64, 67])
    assert.equal(play.notes[1].time, reference.notes[1].time)
    assert.ok(play.notes[2].time > play.notes[1].time)
    assert.ok(Math.abs(play.notes[3].time - reference.notes[2].time) < 1e-8)
    assert.equal(play.duration, reference.duration)
    assert.equal(await grace(result, remove, { index: 1 }), source)
  }
})

test('changing style, duration, spelling and count preserves chord focus, marks and unrelated text', async () => {
  const source = score("c'4^\"\\\\grace { d'8 }\" <e'-1 g'-3>4-.\\p r2")
  const target = { index: 1, head: 1 }
  const one = await grace(source, single, target)
  assert.equal(one, source.replace("<e'", "\\grace { d'16 } <e'"))
  const group = { kind: 'appoggiatura', notes: [note("cs'", '8.'), note("dff'", '32'), note('b', '16')] }
  const three = await grace(one, group, target)
  assert.equal(three, source.replace("<e'", "\\appoggiatura { cs'8. dff'32 b16 } <e'"))
  const events = await listEvents(three)
  assert.deepEqual(events[1].grace, group)
  assert.deepEqual(events[1].pitches, ["e'", "g'"])
  assert.deepEqual(events.map(e => e.engravingIndex ?? e.index), [0, 4, 5])
  const page = await printed(three)
  page.token('1:1/h0', "cs'8.")
  page.token('1:2/h0', "dff'32")
  page.token('1:3/h0', 'b16')
  page.token('1:4/h1', "g'-3")
  page.token('1:4/m3', '\\p')
  const changed = await editScore(three, { ...point, ...target, action: 'pitch', pitch: "a'" })
  assert.deepEqual(changed.focus, { ...point, ...target })
  assert.equal(changed.source, three.replace("g'-3", "a'-3"))
  assert.equal(await grace(three, single, target), one)
  assert.equal(await grace(three, remove, target), source)
})

test('adjacent grace groups accumulate native indices within a measure only', async () => {
  const source = score("c'4 e'4 \\breathe g'2", "a'1")
  const first = await grace(source, single)
  const second = await grace(first, { kind: 'slashedGrace', notes: [note("f'"), note("g'")] }, { index: 1 })
  const both = score("\\grace { d'16 } c'4 \\slashedGrace { f'16 g'16 } e'4 \\breathe g'2", "a'1")
  assert.equal(second, both)
  const events = await listEvents(second)
  assert.deepEqual(events.map(e => e.index), [0, 1, 2, 0])
  assert.deepEqual(events.map(e => e.engravingIndex ?? e.index), [1, 4, 5, 0])
  const page = await printed(second)
  page.token('1:1/h0', "c'4")
  page.token('1:4/m0', '\\breathe')
  page.token('1:5/h0', "g'2")
  page.token('2:0/h0', "a'1")
  const changed = await editScore(second, { ...point, action: 'pitch', index: 2, pitch: "af'" })
  assert.equal(changed.source, both.replace("g'2", "af'2"))
  assert.equal(await grace(second, remove, { index: 1 }), first)
  const next = await grace(second, single, { bar: '2' })
  assert.equal(next, second.replace("a'1", "\\grace { d'16 } a'1"))
  assert.equal(await grace(next, remove, { bar: '2' }), second)
})

test('an imported group retains custom spacing and compact commands never absorb the principal', async () => {
  const original = score("\\grace\t{  c' 16  df'8}\te'1")
  const same = { kind: 'grace', notes: [note("c'"), note("df'", '8')] }
  assert.equal(await grace(original, same), original)
  const changed = await grace(original, { kind: 'acciaccatura', notes: [note('b', '32'), note("df'", '8'), note("f'")] })
  assert.equal(changed, score("\\acciaccatura\t{  b 32  df'8 f'16}\te'1"))
  assert.equal(await grace(changed, same), original)
  const compact = score("c'4\\p\\grace{d'16}e'4 g'2")
  const plain = await grace(compact, remove, { index: 1 })
  assert.equal(plain, score("c'4\\p e'4 g'2"))
  await printed(plain)
})

test('an incoming tie, head tie or glissando must not acquire a different target', async () => {
  for (const source of [score("c'2~ c'2"), score("<c'~ g'>2 <c' f'>2"), score("c'2\\glissando e'2")])
    await assert.rejects(grace(source, single, { index: 1 }), { code: 'unsupported_edit' })
  for (const source of [score("c'1~", "c'1"), score("c'1\\glissando", "e'1")])
    await assert.rejects(grace(source, single, { bar: '2' }), { code: 'unsupported_edit' })
  const original = score("c'2\\glissando \\grace { d'16 } e'2")
  await assert.rejects(grace(original, remove, { index: 1 }), { code: 'unsupported_edit' })
})

test('ordinary edits retain principal timing and cannot strand a grace or silently target it', async () => {
  const source = score("c'4 \\grace { d'16 } e'4-.\\p r2")
  const principal = { ...point, index: 1 }
  const resized = await editScore(source, { ...principal, action: 'duration', duration: '8' })
  assert.deepEqual(resized.focus, principal)
  assert.equal(resized.source, score("c'4 \\grace { d'16 } e'8-.\\p r8 r2"))
  await printed(resized.source)
  for (const change of [{ action: 'delete' }, { action: 'rest' }, { action: 'input', pitch: 'r', duration: '4' },
    { action: 'tuplet' }, { action: 'clef', clef: 'bass' }, { action: 'tie', index: 0 }])
    await assert.rejects(editScore(source, { ...principal, ...change }), { code: 'unsupported_edit' })
  await assert.rejects(editScore(source, { ...point, action: 'glissando', value: 'glissando' }), { code: 'invalid_edit' })
  for (const change of [{ action: 'tempo', bpm: 88, unit: '4' }, { action: 'keyChange', key: 'bf', mode: 'major' }]) {
    const updated = await editScore(source, { ...principal, ...change })
    assert.deepEqual(updated.focus, principal)
    assert.ok(updated.source.includes("c'4 \\grace { d'16 } e'4-.\\p r2"))
  }
})

test('unsafe values, decorated groups, missing principals and complex contexts stay protected', async () => {
  const source = score("e'1")
  const max = { ...single, notes: Array(16).fill(note("d'")) }
  const many = await grace(source, max)
  assert.deepEqual((await listEvents(many))[0].grace, max)
  await printed(many)
  for (const change of [remove, { ...single, remove: true }, { ...single, to: point }, { ...single, remove: 1 },
    { ...single, kind: 'afterGrace' }, { ...single, kind: 'grace\\p' }, { ...single, notes: [] },
    { ...single, notes: [...max.notes, note("c'")] }, { ...single, notes: [null] }])
    await assert.rejects(grace(source, change), { code: 'invalid_edit' })
  for (const n of [note("c'4 d'"), note('r'), note('c!'), note('c', 8), note('c', '16\\p'), note('c', '8\n'),
    note('c', '3'), note('c', '8...'), { pitch: 'c' }, { duration: '8' }])
    await assert.rejects(grace(source, { ...single, notes: [n] }), { code: 'invalid_edit' })
  await assert.rejects(grace(score('r1'), single), { code: 'invalid_edit' })
  for (const music of ["\\grace { c'8-. } e'1", "\\grace { <c' d'>8 } e'1", "\\grace { c'!8 } e'1",
    "\\grace { c'8 } \\clef alto e'1", "\\grace { c'8 } \\grace { d'16 } e'1",
    "<< { c'2 g'2 } \\\\ { b2 } >>"])
    await assert.rejects(grace(score(music), single), { code: 'unsupported_edit' }, music)
})

test('the exact child position and the main note boundary must agree with the grace syntax', () => {
  const source = "c'2 \\grace { d'8 } e'2"
  const pointer = '/measures/0/bars/melody/items/1'
  const item = { type: 'note', pitch: { step: 'd', alter: 0, octave: 4 }, dur: { base: 8 } }
  const graceGroup = { type: 'grace', kind: 'grace', items: [item] }
  const event = { start: source.indexOf("e'2"), data: {}, tokens: [{}] }
  const locations = new Map([[pointer + '/items/0', { at: source.indexOf("d'8") }]])
  const read = overrides => graceAt({ source, pointer, locations, event, graceGroup, ...overrides })
  assert.deepEqual(read({}), { kind: 'grace', notes: [note("d'", '8')], start: 4, end: event.start - 1,
    tokens: [{ at: source.indexOf("d'8"), pitch: item.pitch }] })
  for (const change of [{ locations: new Map() }, { pointer: pointer + '0' }, { event: { ...event, start: event.start + 1 } },
    { source: source.replace("d'8", "d'4") }, { source: source.replace("d'8", "f'8") },
    { source: source.replace(' } ', '-1}') }, { source: source.replace('\\grace', '\\other') }])
    assert.equal(read(change), null)
})
