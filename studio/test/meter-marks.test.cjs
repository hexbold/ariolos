'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const notation = import('../renderer/notation.js')

const pattern = ['4/4', '3/4', '12/8', '6/8']
const music = ["c'4 d'4 e'4 f'4", "f'4 g'4 a'4", "c'4. d'4. e'4. f'4.", "c'8 d'8 e'8 f'8 g'8 a'8"]
function piano(count) {
  const bars = Array.from({ length: count }, (_, i) => i)
  const definitions = bars.flatMap(i => ['upper', 'lower'].map(stream =>
    stream + '.' + (i + 1) + ' = { ' + music[i % music.length] + ' }'))
  return emptyScore('piano', 'Metrum')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', definitions.join('\n'))
    .replaceAll(/\\(upper|lower)\.1 \|/g, (_, stream) => bars.map(i =>
      (i ? '\\time ' + pattern[i % pattern.length] + ' ' : '') + '\\' + stream + '.' + (i + 1) + ' |').join(' '))
}

async function fixture(source, meter) {
  const [{ makeIndex }, layout, summary, data] = await Promise.all([notation, engrave(source), inspect(source), listEvents(source)])
  const events = meter ? data.map(e => ({ ...e, meter: meter(e) })) : data
  const read = (pages = layout.pages) => makeIndex({ pages, summary }, events)
  return { pages: layout.pages, read }
}

const changes = index => index.marks.flat().filter(m => m.role === 'meterChange')

test('one target per printed meter and staff includes every digit and never covers the gap between staves', async () => {
  const { hitObject, movableMark } = await notation
  const { pages, read } = await fixture(piano(4))
  const index = read(), meters = changes(index)
  assert.equal(meters.length, 8)
  assert.equal(pages[0].svg.match(/data-a="m:3\/time"/g).length, 6, '12/8 uses three glyphs on each staff')
  for (const mark of meters) {
    const { anchor: a, event } = mark
    assert.ok(mark.signature && mark.editable && !movableMark(mark))
    assert.equal(mark.operation, 'meterChange')
    assert.equal(a.a, 'm:' + event.bar + '/time')
    assert.equal(mark.removable, event.box.k !== 0)
    assert.equal(event.index, 0)
    assert.deepEqual(mark.segments, [mark])
    const { y, space } = event.staff
    assert.ok(Math.abs(a.top + a.height / 2 - y - 2 * space) < 0.15 * space)
    for (const width of [480, 980, 2400]) {
      for (const [x, v] of [[0.2, 0.2], [0.8, 0.2], [0.5, 0.8]]) {
        const hit = hitObject(index, mark.page, a.left + a.width * x, a.top + a.height * v, width, width * 297 / 210)
        assert.ok(hit?.mark === mark, event.id)
      }
    }
  }
  const [upper, lower] = meters.filter(m => m.event.bar === '3')
  assert.equal(upper.event.stream, 'upper')
  assert.equal(lower.event.stream, 'lower')
  const a = upper.anchor, b = lower.anchor
  assert.ok(a.top + a.height < b.top)
  assert.notEqual(hitObject(index, 0, a.left + a.width / 2, (a.top + a.height + b.top) / 2, 960, 1358)?.mark?.role,
    'meterChange')
})

test('courtesy time signatures do not duplicate or steal the next system or page’s change', async () => {
  const { hitObject } = await notation
  const { pages, read } = await fixture(piano(48))
  assert.ok(pages.length > 1)
  assert.ok(pages.some(page => /data-role="time_signature"[^>]+data-derived="1"/.test(page.svg)))
  const index = read(), meters = changes(index)
  assert.equal(meters.length, 96)
  assert.equal(new Set(meters.map(m => m.event.id)).size, 96)
  for (const { event, anchor: a, page } of meters) {
    assert.equal(page, event.page)
    assert.ok(a.left < event.heads[0].left)
    const hit = hitObject(index, page, a.left + a.width / 2, a.top + a.height / 2, 1250, 1768)
    assert.ok(hit?.mark?.event === event && hit.mark.role === 'meterChange', event.id)
  }
})

test('a pickup uses the first measure position, cut time uses one glyph, inherited values have no target', async () => {
  const source = emptyScore('empty', 'Auftakt').replace('4/4', '2/2')
    .replace('melody.1 = { R1 }', "melody.0 = { c'4 }\nmelody.1 = { R1 }")
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 |')
  const { read, pages } = await fixture(source)
  assert.equal(pages[0].svg.match(/data-role="time_signature"/g).length, 1)
  const marks = changes(read())
  assert.equal(marks.length, 1)
  assert.equal(marks[0].anchor.a, 'm:0/time')
  assert.equal(marks[0].event.bar, '0')
  assert.equal(marks[0].removable, false)
  const implicit = await fixture(source, () => ({ explicit: false, meter: '2/2' }))
  assert.deepEqual(changes(implicit.read()), [])
})

test('the same native meter paths at a smaller glyph scale still resolve to their own staff', async () => {
  const { pages, read } = await fixture(piano(2))
  const original = changes(read())
  // Exercise the alternate translate/scale placement with the native paths
  // and origins, regardless of the engraver's chosen staff size.
  const svg = pages[0].svg.replace(/<use href="#(\w+)" x="([\d.]+)" y="([\d.]+)" data-role="time_signature"/g,
    '<use href="#$1" transform="translate($2 $3) scale(0.75)" data-role="time_signature"')
  assert.notEqual(svg, pages[0].svg)
  const scaled = changes(read([{ ...pages[0], svg }]))
  assert.equal(scaled.length, original.length)
  for (const [i, mark] of scaled.entries()) {
    const before = original[i]
    assert.equal(mark.event.id, before.event.id)
    assert.ok(mark.anchor.width < before.anchor.width)
    assert.ok(mark.anchor.height < before.anchor.height)
    assert.ok(mark.anchor.width > 0 && mark.anchor.height > 0)
  }
})
