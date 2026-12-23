'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { inspect, engrave } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { rehearsalStep, rehearsalDrop } = require('../renderer/rehearsal-target.js')

// Keep the real page, staff, bar and glyph geometry, including the native
// letter assigned to each automatic mark.
async function piano(music, labels, pickup = false) {
  const defs = [], refs = { upper: [], lower: [] }
  for (const [k, notes] of music.entries()) {
    const bar = k + (pickup ? 0 : 1)
    const label = labels[bar]
    const sign = label === true ? '\\mark \\default ' : label ? '\\sectionLabel "' + label + '" ' : ''
    const part = bar === 0 ? '\\partial 4 ' : ''
    defs.push('upper.' + bar + ' = { ' + notes + ' }', 'lower.' + bar + ' = { ' + (bar ? 'R1' : 'r4') + ' }')
    refs.upper.push(sign + part + '\\upper.' + bar + ' |')
    refs.lower.push(part + '\\lower.' + bar + ' |')
  }
  const source = emptyScore('piano', 'Probe')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs.join('\n'))
    .replace(/\\(upper|lower)\.1 \|/g, (_, name) => refs[name].join(' '))
  const [summary, { pages }, events] = await Promise.all([inspect(source), engrave(source), listEvents(source)])
  return makeIndex({ pages, summary }, events)
}

const sign = (index, bar) => index.marks.flat().find(m => m.role === 'rehearsal' && m.event.bar === String(bar))
const note = (index, bar, n = 0, stream = 'upper') => index.byID.get('n:' + stream + '.' + bar + ':' + n)
const expected = (event, label = '') => ({ event, swap: !!label, label })
const drop = (index, mark, event, a, scale = 1, horizontal = .5) =>
  rehearsalDrop(index, mark, event.page, a.left + a.width * horizontal, a.top + a.height / 2, 840 * scale, 1188 * scale)
const staff = (index, mark, event, line, horizontal = .5) =>
  rehearsalDrop(index, mark, event.page, event.box.left + event.box.width * horizontal,
    event.staff.y + line * event.staff.space, 840, 1188)

test('one written bar at a time from the pickup, using the first slot in parallel voices', async () => {
  const index = await piano(["g'4", "<< { e''2 g''2 } \\\\ { c''1 } >>", 'R1', 'R1', 'R1', 'R1', 'R1'],
    { 0: true, 2: 'Verse', 3: true, 4: true, 5: 'C', 6: 'C' }, true)
  const start = sign(index, 0), verse = sign(index, 2), second = note(index, 1, 2)
  assert.equal(second.voice, 2)
  assert.equal(note(index, 1).voice, 1)
  assert.equal(rehearsalStep(index, start, -1), null)
  assert.deepEqual(rehearsalStep(index, start, 1), expected(note(index, 1)))
  assert.deepEqual(rehearsalStep(index, verse, -1), expected(note(index, 1)))
  assert.deepEqual(drop(index, start, second, second.heads[0]), expected(note(index, 1)))
  assert.deepEqual(rehearsalStep(index, verse, 1), expected(note(index, 3), 'B'))
  assert.deepEqual(rehearsalStep(index, sign(index, 3), -1), expected(verse.event, 'Verse'))
  assert.equal(rehearsalStep(index, sign(index, 3), 1), null)
  assert.equal(rehearsalStep(index, sign(index, 5), 1), null)
  // The printed labels coincide, but the automatic and explicit commands differ.
  assert.deepEqual(rehearsalStep(index, sign(index, 4), 1), expected(note(index, 5), 'C'))
  assert.equal(rehearsalStep(index, sign(index, 6), 1), null)
  for (const delta of [0, 2, -2, 1.5, '1']) assert.equal(rehearsalStep(index, start, delta), null)
})

test('bar area, margin and ledger-line heads accept a drop, including a different note in the bar', async () => {
  const index = await piano(['R1', "c'4 d'4 e'4 c''''4", 'R1', "\\acciaccatura { e''8 } d''1"], { 1: 'Intro' })
  const start = sign(index, 1), first = note(index, 2), high = note(index, 2, 3)
  for (const x of [.01, .5, .99]) for (const line of [-2, 0, 2, 4])
    assert.deepEqual(staff(index, start, first, line, x), expected(first))
  assert.ok(high.heads[0].top < high.staff.y - 3 * high.staff.space)
  for (const scale of [.4, 1, 3]) assert.deepEqual(drop(index, start, high, high.heads[0], scale), expected(first))
  const rest = note(index, 3)
  assert.deepEqual(drop(index, start, rest, rest.heads[0]), expected(rest))
  const principal = note(index, 4)
  assert.equal(principal.engravingIndex, 1)
  assert.deepEqual(drop(index, start, principal, principal.graceHeads[0]), expected(principal))
  assert.equal(staff(index, start, start.event, 2), null)
  assert.equal(drop(index, start, start.event, start.anchor), null)
  assert.equal(staff(index, start, note(index, 2, 0, 'lower'), 2), null)
})

test('the printed mark wins over its neighbouring bar even outside the bar rectangle', async () => {
  const index = await piano(['R1', 'R1', 'R1', 'R1', 'R1', 'R1', 'R1', 'R1'],
    { 1: true, 3: true, 5: 'Verse', 6: 'Wiederkehrende Beschriftung' })
  const verse = sign(index, 5), long = sign(index, 6)
  for (const target of [sign(index, 1), sign(index, 3)]) {
    assert.ok(target.anchor.left < target.event.box.left)
    assert.deepEqual(drop(index, verse, target.event, target.anchor, 1, .1), expected(target.event, target.value))
  }
  assert.ok(long.anchor.left + long.anchor.width > long.event.box.left + long.event.box.width)
  assert.deepEqual(drop(index, verse, long.event, long.anchor, 1, .8), expected(long.event, long.value))
  const a = sign(index, 1), b = sign(index, 3)
  assert.equal(drop(index, a, b.event, b.anchor), null)
  assert.equal(staff(index, a, b.event, 2), null)
})

test('spacers never fall through to a later event, another voice, lower staff or more distant measure', async () => {
  const index = await piano(['R1', "s4 c'4 d'4 e'4", 's1', "<< { s2 d''2 } \\\\ { b'1 } >>", 'R1'],
    { 1: 'A', 5: 'B' })
  const start = sign(index, 1)
  assert.equal(rehearsalStep(index, start, 1), null)
  assert.equal(rehearsalStep(index, sign(index, 5), -1), null)
  for (const event of [note(index, 2, 1), index.barCells.get('upper.3'), note(index, 4, 2)])
    assert.equal(staff(index, start, event, 2), null)
})

test('page and system changes follow printed order but not empty space between systems', async () => {
  const music = Array(90).fill("a'4 b'4 c''4 d''4")
  const index = await piano(music, music.map((_, n) => 'M' + n).concat('End'))
  const top = index.ordered.filter(e => e.staff.id === 0 && e.index === 0)
  const page = top.findIndex(e => e.page === 1), system = top.findIndex(e => e.staff.y !== top[0].staff.y)
  assert.ok(page > system && system > 0)
  for (const k of [system, page]) {
    const from = sign(index, top[k - 1].bar), to = sign(index, top[k].bar)
    assert.deepEqual(rehearsalStep(index, from, 1), expected(to.event, to.value))
    assert.deepEqual(rehearsalStep(index, to, -1), expected(from.event, from.value))
    assert.deepEqual(staff(index, from, to.event, 2), expected(to.event, to.value))
  }
  const first = sign(index, 1), next = top[system], lower = note(index, 1, 0, 'lower').staff
  const gap = (lower.y + 4 * lower.space + next.staff.y) / 2
  assert.equal(rehearsalDrop(index, first, 0, next.box.left + next.box.width / 2, gap, 840, 1188), null)
})

test('refuse stale, conflicting and unidentified marks or targets instead of treating them as empty', async () => {
  const index = await piano(['R1', 'R1'], { 1: 'Intro', 2: true })
  const a = sign(index, 1), b = sign(index, 2)
  assert.equal(rehearsalStep(index, { ...a }, 1), null)
  assert.equal(rehearsalStep(index, null, 1), null)
  assert.equal(rehearsalStep({ ...index, marks: [[a]] }, a, 1), null)
  assert.equal(rehearsalStep({ ...index, marks: [[a, b, b]] }, a, 1), null)
  assert.equal(rehearsalStep({ ...index, byID: new Map() }, a, 1), null)
  for (const [page, x, y, w, h] of [[1, .1, .1, 1, 1], [0, NaN, 0, 1, 1], [0, 0, .1, 0, 1]])
    assert.equal(rehearsalDrop(index, a, page, x, y, w, h), null)
  b.anchor.a = 'm:2/unknown'
  assert.equal(rehearsalStep(index, a, 1), null)
  assert.equal(staff(index, a, b.event, 2), null)
  b.anchor.a = 'm:2/mark'
  b.event.heads[0].a = 'n:upper.2:1'
  assert.equal(rehearsalStep(index, a, 1), null)
  b.event.heads[0].a = 'n:upper.2:0'
  delete b.event.rehearsal
  assert.equal(rehearsalStep(index, a, 1), null)
})
