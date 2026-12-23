'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const notation = import('../renderer/notation.js')

function piano(body, music = "c'4 d'4 e'4 f'4") {
  const bars = Array.from(body.matchAll(/@(\d+)/g), m => m[1])
  const definitions = bars.flatMap(n => ['upper.' + n + ' = { ' + music + ' }',
    'lower.' + n + ' = { ' + music.replaceAll("'", '') + ' }'])
  return emptyScore('piano', 'Volta').replace('upper.1 = { R1 }\nlower.1 = { R1 }', definitions.join('\n'))
    .replaceAll(/\\(upper|lower)\.1 \|/g, (_, stream) => body.replace(/@(\d+)/g, '\\' + stream + '.$1 |'))
}

async function fixture(source) {
  const [{ makeIndex }, { pages }, summary, events] = await Promise.all([
    notation, engrave(source), inspect(source), listEvents(source),
  ])
  const index = makeIndex({ pages, summary }, events)
  const marks = index.marks.flat().filter(m => ['barline', 'repeat'].includes(m.role))
  return { pages, index, marks }
}

async function clickable(index, marks) {
  const { hitObject, movableMark } = await notation
  for (const mark of marks) {
    const { anchor: a, event, page } = mark
    assert.ok(mark.signature && mark.editable && !movableMark(mark))
    assert.equal(mark.operation, mark.role)
    assert.equal(event.index, 0)
    assert.equal(event.page, page)
    assert.ok(mark.segments.includes(mark))
    assert.ok(a.width > 0 && a.height > 0)
    for (const width of [480, 960, 2200]) {
      const hit = hitObject(index, page, a.left + a.width / 2, a.top + a.height / 2, width, width * 297 / 210)
      assert.ok(hit?.mark === mark, a.a + ' on ' + event.id)
    }
  }
}

test('native single, double and final strokes have one hit per staff, excluding all piano joins', async () => {
  const { pages, index, marks } = await fixture(piano('@1 @2 \\bar "||" @3', 'R1'))
  assert.equal(marks.length, 6)
  assert.equal(pages[0].svg.match(/data-role="bar_line"/g).length, 12)
  await clickable(index, marks)
  const { hitObject } = await notation
  for (const [i, value] of ['', '||', '|.'].entries()) {
    const a = 'm:' + (i + 1) + '/bar'
    const pair = marks.filter(m => m.anchor.a === a)
    assert.deepEqual(pair.map(m => m.event.stream), ['upper', 'lower'])
    for (const { role, event, removable, anchor } of pair) {
      assert.equal(role, 'barline')
      assert.equal(event.barline.value, value)
      assert.equal(removable, !!value)
      assert.ok(Math.abs((anchor.top - event.staff.y) / event.staff.space) < .1)
      assert.ok(Math.abs(anchor.height / event.staff.space - 4.1) < .01)
      assert.ok(Math.abs(anchor.width * 120 - [.19, .68, 1.095][i]) < .02)
    }
    const [upper, lower] = pair.map(m => m.anchor)
    const gap = (upper.top + upper.height + lower.top) / 2
    assert.notEqual(hitObject(index, 0, upper.left + upper.width / 2, gap, 960, 1358)?.mark?.role, 'barline')
  }
})

test('repeat dots and both strokes form one hit, the printed count remains a separate target', async () => {
  const { index, marks: all } = await fixture(piano('@1 \\repeat volta 3 { @2 @3 } @4'))
  await clickable(index, all)
  const marks = all.filter(m => m.role === 'repeat')
  assert.deepEqual(all.filter(m => m.role === 'barline').map(m => m.anchor.a),
    ['m:2/bar', 'm:4/bar', 'm:2/bar', 'm:4/bar'])
  assert.equal(marks.length, 5)
  assert.ok(marks.every(m => m.role === 'repeat' && m.removable && m.event.repeat.count === 3))
  const signs = marks.filter(m => m.anchor.height > 3 * m.event.staff.space)
  assert.deepEqual(signs.map(m => [m.anchor.a, m.event.bar]), [
    ['r:0/start', '2'], ['r:0/end', '3'], ['r:0/start', '2'], ['r:0/end', '3'],
  ])
  for (const m of signs) assert.ok(m.anchor.width * 120 > 1.6, 'include both dots')
  const count = marks.find(m => !signs.includes(m))
  assert.equal(count.anchor.a, 'r:0/end')
  assert.equal(count.event, signs[1].event)
  assert.ok(count.anchor.top + count.anchor.height < count.event.staff.y)
  const initial = await fixture(piano('\\repeat volta 2 { @1 @2 }'))
  assert.deepEqual(initial.marks.map(m => m.anchor.a), ['m:1/bar', 'r:0/end', 'm:1/bar', 'r:0/end'])
})

test('volta numerals and brackets sit over their first measure, closing signs on the preceding ending', async () => {
  const { index, marks: all } = await fixture(piano(
    '@1 \\repeat volta 3 { @2 } \\alternative { { @3 @4 } { @5 } { @6 } } @7'))
  await clickable(index, all)
  const marks = all.filter(m => m.role === 'repeat')
  assert.deepEqual(all.filter(m => m.role === 'barline').map(m => m.event.bar), ['3','6','7','3','6','7'])
  assert.ok(marks.every(m => m.role === 'repeat' && m.removable))
  assert.equal(marks.length, 9)
  for (const [j, bar] of ['3', '5', '6'].entries()) {
    const id = 'r:0/e' + j
    const bracket = marks.find(m => m.anchor.a === id)
    assert.equal(bracket.event.bar, bar)
    assert.equal(bracket.event.stream, 'upper')
    assert.ok(bracket.anchor.top + bracket.anchor.height < bracket.event.staff.y)
    const end = marks.filter(m => m.anchor.a === id + '/end')
    assert.deepEqual(end.map(m => m.event.bar), [['4', '4'], ['5', '5'], []][j])
  }
})

test('adjacent repeats keep distinct targets on either side of their common stroke', async () => {
  const { index, marks } = await fixture(piano('@1 \\repeat volta 2 { @2 } \\repeat volta 2 { @3 } @4'))
  await clickable(index, marks)
  const left = marks.find(m => m.anchor.a === 'r:0/end')
  const right = marks.find(m => m.anchor.a === 'r:1/start')
  assert.equal(left.event.bar, '2')
  assert.equal(right.event.bar, '3')
  assert.ok(left.anchor.left + left.anchor.width < right.anchor.left)
})

test('bracket continuations use a visible event on their own system and page', async () => {
  const refs = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => '@' + (a + i)).join(' ')
  const { pages, index, marks } = await fixture(piano('@1 \\repeat volta 2 { @2 } \\alternative { { ' +
    refs(3, 62) + ' } { ' + refs(63, 80) + ' } } @81 @82'))
  assert.ok(pages.length > 1)
  await clickable(index, marks)
  const parts = marks.filter(m => m.anchor.a === 'r:0/e0')
  assert.ok(new Set(parts.map(m => m.page)).size > 1)
  assert.ok(parts.every(m => +m.event.bar >= 3 && +m.event.bar <= 62 &&
    Math.abs(m.anchor.top - m.event.staff.y) < 5 * m.event.staff.space))
  assert.deepEqual(marks.filter(m => m.anchor.a === 'r:0/e0/end').map(m => m.event.bar), ['62', '62'])
})

test('native signs without matching metadata or an identifiable individual staff stay unassigned', async () => {
  const { pages, index } = await fixture(piano('@1 @2'))
  const { barlineMarks } = await import('../renderer/barline-marks.js')
  const events = index.byPage[0]
  assert.deepEqual(barlineMarks(pages[0].svg, events.map(e => ({ ...e, barline: undefined })), 0), [])
  assert.deepEqual(barlineMarks(pages[0].svg, events.map(e => ({ ...e, staff: undefined })), 0), [])
  const joins = pages[0].svg.replaceAll(/<path d="M[^"]*? -?0\.05L[^"]+" stroke-width="[\d.]+" data-role="bar_line"[^>]*>/g, '')
  assert.deepEqual(barlineMarks(joins, events.filter(e => e.stream === 'upper'), 0), [])
})
