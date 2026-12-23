'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const notation = import('../renderer/notation.js')

function piano(labels) {
  const defs = labels.map((_, i) =>
    'upper.' + (i + 1) + ' = { ' + (i === 1 ? 'R1' : "c'4 d'4 e'4 f'4") + ' }\nlower.' + (i + 1) + ' = { R1 }')
  return emptyScore('piano', 'Chor')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs.join('\n'))
    .replaceAll(/\\(upper|lower)\.1 \|/g, (_, stream) => labels.map((label, i) => {
      const mark = label === true ? '\\mark \\default ' : label ? '\\sectionLabel ' + JSON.stringify(label) + ' ' : ''
      return (stream === 'upper' ? mark : '') + '\\' + stream + '.' + (i + 1) + ' |'
    }).join(' '))
}

async function fixture(source) {
  const [{ makeIndex }, { pages }, summary, events] = await Promise.all([
    notation, engrave(source), inspect(source), listEvents(source),
  ])
  const read = (rows = events, layout = pages) => makeIndex({ pages: layout, summary }, rows)
  return { pages, events, read }
}
const marks = index => index.marks.flat().filter(m => m.role === 'rehearsal')

test('bar previews include the full frame and tempo above stacked chord symbols and text', async () => {
  const { annotationBounds } = await import('../renderer/signature-marks.js')
  const piece = piano([true, 'Refrain', null])
    .replace("c'4", "c'4^\"dolce\"^\\markup { \\bold \"Cmaj7/E\" }")
  const { pages, read } = await fixture(piece)
  const annotations = read().marks.flat().filter(m => ['tempo', 'rehearsal'].includes(m.role))
  assert.equal(annotations.length, 3)
  for (const { page, anchor, event } of annotations) {
    const sheet = pages[page]
    const height = +/viewBox="0 0 [\d.]+ ([\d.]+)"/.exec(sheet.svg)[1]
    const box = annotationBounds(sheet).get(event.bar)
    assert.ok(box.t <= anchor.top * height + 1e-6)
    assert.ok(box.b >= (anchor.top + anchor.height) * height - 1e-6)
    assert.equal(annotationBounds(sheet).has('3'), false)
  }
})

test('printed labels and framed letters select the top staff, including on a rest and in the first bar', async () => {
  const { hitObject, movableMark } = await notation
  const text = 'Zum "A" & <Tanz>'
  const { pages, events, read } = await fixture(piano([true, 'Refrain', true, text, 'A', null]))
  const index = read(events.toReversed()), signs = marks(index)
  assert.ok(pages[0].svg.includes('aria-label="Zum &quot;A&quot; &amp; &lt;Tanz&gt;"'))
  assert.deepEqual(signs.map(m => m.value), ['A', 'Refrain', 'B', text, 'A'])
  assert.ok(signs[1].event.fullRest)
  for (const [i, mark] of signs.entries()) {
    const { anchor: a, event } = mark
    assert.equal(event.id, 'n:upper.' + (i + 1) + ':0')
    assert.equal(a.a, 'm:' + event.bar + '/mark')
    assert.equal(mark.operation, 'rehearsal')
    assert.ok(mark.signature && mark.editable && mark.removable && movableMark(mark))
    assert.equal(movableMark({ ...mark, editable: false }), false)
    // Only the bar-anchored route can move this sign, never a note-to-note transfer.
    assert.equal((await notation).acceptsMark(mark, index.ordered.at(-1)), false)
    assert.deepEqual(mark.segments, [mark])
    assert.ok(a.width > 0 && a.height > 0 && a.top + a.height < event.staff.y)
    for (const width of [480, 980, 2400]) {
      for (const x of [0.08, 0.5, 0.92]) {
        const hit = hitObject(index, mark.page, a.left + a.width * x, a.top + a.height / 2, width, width * 297 / 210)
        assert.ok(hit?.mark === mark, event.id)
      }
    }
  }
  // Compare the actual frame corner, not just the inner letter's center.
  const svg = pages[0].svg
  const [, w, h] = svg.match(/viewBox="0 0 ([\d.]+) ([\d.]+)"/)
  const [, x, y] = svg.match(/<g class="system"[^>]*translate\(([\d.]+) ([\d.]+)\)/)
  const [, l, t] = svg.match(/<path d="M([-\d.]+) ([-\d.]+)[^>]*data-role="rehearsal_mark" data-a="m:1\/mark"/)
  const a = signs[0].anchor
  assert.ok(a.left <= (+x + +l) / w && a.top < (+y + +t) / h)
})

test('automatic letters follow native numbering across systems and pages without leaking to the previous staff', async () => {
  const { hitObject } = await notation
  const { pages, read } = await fixture(piano(Array(72).fill(true)))
  assert.ok(pages.length > 1)
  const index = read(), signs = marks(index)
  assert.equal(signs.length, 72)
  assert.equal(new Set(signs.map(m => m.anchor.a)).size, 72)
  assert.equal(signs[8].value, 'J')
  assert.equal(signs[25].value, 'AA')
  for (const mark of signs) {
    const { page, event, anchor: a } = mark
    assert.equal(page, event.page)
    assert.equal(event.staff.id, 0)
    assert.ok(pages[page].svg.includes('data-a="' + a.a + '" aria-label="' + mark.value + '"'))
    assert.ok(a.top < event.staff.y && a.top > event.staff.y - 10 * event.staff.space)
    const hit = hitObject(index, page, a.left + a.width / 2, a.top + a.height / 2, 1300, 1839)
    assert.ok(hit?.mark === mark, event.id)
  }
})

test('missing, contradictory or duplicated targets do not fall back to another note or the lower staff', async () => {
  const { events, read, pages } = await fixture(piano(['Refrain', true]))
  const rows = rehearsal => events.map(e => ({ ...e, rehearsal }))
  for (const data of [rows(undefined), rows({ value: '' }), rows({ value: 'Other' }),
    events.filter(e => e.stream === 'lower' || e.index !== 0)]) {
    assert.deepEqual(marks(read(data)), [])
  }
  const render = svg => marks(read(events, [{ ...pages[0], svg }])).map(m => m.value)
  const svg = pages[0].svg
  const run = svg.match(/<g data-role="rehearsal_mark" data-a="m:1\/mark"[^\n]*?<\/g>/)[0]
  assert.deepEqual(render(svg.replace(run, run + run)), ['A'])
  assert.deepEqual(render(svg.replace(run, '')), ['A'])
  assert.deepEqual(render(svg.replace(/<path [^>]+data-role="rehearsal_mark"[^>]+\/>/, '')), ['Refrain'])
})

test('a label in a different system from its event is never assigned to the nearest bar', async () => {
  const { read, events, pages } = await fixture(piano(['Solo', ...Array(12).fill(null)]))
  const { svg } = pages[0]
  const run = svg.match(/<g data-role="rehearsal_mark" data-a="m:1\/mark"[^\n]*?<\/g>/)[0]
  const sections = svg.replace(run, '').split('<g class="system"')
  assert.ok(sections.length > 2)
  sections[2] = sections[2].replace('>', '>' + run)
  const moved = { ...pages[0], svg: sections.join('<g class="system"') }
  assert.equal(marks(read()).length, 1)
  assert.deepEqual(marks(read(events, [moved])), [])
})
