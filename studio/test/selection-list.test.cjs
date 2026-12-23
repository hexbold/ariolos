'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { emptyScore } = require('../templates.cjs')
const ui = import('../renderer/notation.js')

const center = a => [a.left + a.width / 2, a.top + a.height / 2]
const onMark = mark => mark.curve?.[Math.floor(mark.curve.length / 2)] ?? center(mark.anchor)
const heads = hits => hits.filter(hit => !hit.mark)
const signs = (hits, role) => hits.filter(hit => hit.mark?.role === role)

async function preview(...bars) {
  const source = emptyScore('empty', 'Auswahl 🎶')
    .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
    .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  const [layout, summary, events, { makeIndex, hitObject, objectsAt, objectsFor }] = await Promise.all([
    engrave(source), inspect(source), listEvents(source), ui,
  ])
  const index = makeIndex({ ...layout, summary }, events)
  function at([x, y], width = 1600, preferred, page = 0) {
    const height = width * 297 / 210
    const primary = hitObject(index, page, x, y, width, height, false, preferred)
    const hits = objectsAt(index, page, x, y, width, height, preferred)
    if (!primary) assert.deepEqual(hits, [])
    else {
      assert.ok(hits[0]?.event === primary.event)
      assert.equal(hits[0].head, primary.head)
      assert.ok(hits[0].mark === primary.mark)
    }
    // Keep distinct heads and source marks, even when their printed
    // coordinates coincide. A second segment shares a selection.
    const seen = new Set()
    for (const { event, head, mark } of hits) {
      assert.ok(index.byID.get(event.id) === event)
      assert.ok(event.heads[head])
      if (mark) {
        assert.ok(mark.event === event)
        assert.equal(head, mark.headIndex ?? 0)
      }
      const key = mark ? mark.segments : event.heads[head]
      assert.ok(!seen.has(key), 'duplicate ' + (mark?.anchor.a ?? event.heads[head].a))
      seen.add(key)
    }
    return hits
  }
  const forHead = (event, head = 0) => objectsFor(index, { event, head })
  return { ...index, at, forHead }
}

test('a chord offers its heads, fingers, ties and markings with their original addresses', async () => {
  const { ordered: [chord], marks, at } = await preview(
    "<g'^5 c'!_1 e'?-3>4\\p^\"dolce\"~(\\< <e' g' c'>4 d'4 e'4)\\f")
  const attached = marks[0].filter(m => m.event === chord && !m.signature)
  assert.deepEqual(attached.map(m => m.role).sort(), [
    'dynamic', 'fingering', 'fingering', 'fingering', 'hairpin', 'slur', 'text', 'tie', 'tie', 'tie',
  ])
  for (const [head, anchor] of chord.heads.entries()) {
    const hits = at(center(anchor))
    assert.ok(!hits[0].mark && hits[0].head === head)
    assert.deepEqual(heads(hits).map(h => h.head).sort(), [0, 1, 2])
    assert.ok(hits.every(hit => hit.event === chord))
    for (const mark of attached) assert.ok(hits.some(h => h.mark === mark), mark.anchor.a)
    for (const role of ['tie', 'fingering'])
      assert.deepEqual(signs(hits, role).map(h => h.head).sort(), [0, 1, 2])
  }
  for (const mark of attached) {
    const hits = at(onMark(mark))
    assert.ok(hits[0].mark === mark, mark.anchor.a)
  }
})

test('coincident unison heads remain independently selectable with either voice preferred', async () => {
  const { ordered: [one, , two], at } = await preview("<< { c'2\\p~ c'2 } \\\\ { c'2\\f~ c'2 } >>")
  const point = center(one.heads[0])
  assert.deepEqual(point, center(two.heads[0]))
  for (const width of [480, 980, 2400]) {
    for (const preferred of [one, two]) {
      const hits = at(point, width, preferred)
      assert.ok(hits[0].event === preferred && !hits[0].mark)
      assert.deepEqual(heads(hits).map(h => h.event.voice).sort(), [1, 2])
      assert.ok(signs(hits, 'tie').some(h => h.event === preferred))
      assert.ok(signs(hits, 'dynamic').some(h => h.event === preferred))
    }
  }
})

test('a small-scale click between opposite tie arcs includes direct hits from both voices', async () => {
  const { marks, at } = await preview("<< { c'2~ c'2 } \\\\ { c'2~ c'2 } >>")
  const ties = marks[0].filter(m => m.role === 'tie')
  assert.equal(ties.length, 2)
  const [a, b] = ties.map(onMark)
  const between = a.map((n, i) => (n + b[i]) / 2)
  const hits = at(between, 360)
  assert.deepEqual(signs(hits.slice(0, 2), 'tie').map(h => h.event.voice).sort(), [1, 2])
  for (const mark of ties) {
    const separate = at(onMark(mark), 2400)
    assert.ok(separate[0].mark === mark)
    // At high zoom only this arc is directly hit. The other voice's
    // tie is still offered, after the primary event's own head.
    assert.ok(!separate[1].mark && separate[1].event === mark.event)
    assert.equal(signs(separate, 'tie').length, 2)
  }
})

test('a single click offers only ambiguous printed curves, never unrelated marks or a nearby notehead', async () => {
  const { hitObject, ambiguousLines } = await ui
  for (const [music, types] of [
    ["c'4( \\( d'4 e'4 f'4\\) )", ['phraseSlur', 'slur']],
    ["c'4~( c'4) e'4 f'4", ['slur', 'tie']],
  ]) {
    const index = await preview(music)
    const curves = index.marks[0].filter(m => m.curve)
    assert.equal(curves.length, 2)
    const [a, b] = curves.map(onMark)
    const middle = a.map((n, i) => (n + b[i]) / 2)
    const choose = ([x, y], width) => {
      const hits = []
      const primary = hitObject(index, 0, x, y, width, width * 297 / 210, false, undefined, hits)
      return ambiguousLines(primary, hits)
    }
    assert.deepEqual(choose(middle, 520).map(c => c.mark.role).sort(), types)
    for (const mark of curves) assert.equal(choose(onMark(mark), 3200), undefined)
    assert.equal(choose(center(index.ordered[0].heads[0]), 520), undefined)
    assert.equal(choose(middle, 6000), undefined)
  }
})

test('keyboard and pointer offer a different voice only at a shared onset', async () => {
  const { ordered, at, forHead } = await preview("<< { c''4 d''4 e''4 f''4 } \\\\ { <g c'>2\\p <a d'>2\\f } >>")
  for (const [i, second, dynamic] of [[0, 4, 'p'], [2, 5, 'f']]) {
    const event = ordered[i]
    for (const hits of [forHead(event), at(center(event.heads[0]), 2400)]) {
      assert.deepEqual(heads(hits).map(h => [h.event.index, h.head]), [[i, 0], [second, 0], [second, 1]])
      assert.deepEqual(signs(hits, 'dynamic').map(h => h.mark.value), [dynamic])
    }
    const next = ordered[i + 1]
    for (const hits of [forHead(next), at(center(next.heads[0]), 2400)])
      assert.ok(hits.length && hits.every(h => h.event === next))
  }
})

test('the same beat in independently grouped tuplets offers both voices and refuses a colliding drop', async () => {
  const { ordered, forHead, marks } = await preview(
    "<< { \\tuplet 3/2 { c'8 d'8 e'8 f'8\\f g'8 a'8 } b'2 } \\\\ { g4 \\tuplet 3/2 { g8 a8 b8\\p } c'2 } >>")
  const choices = forHead(ordered[5])
  assert.deepEqual(heads(choices).map(h => h.event.index), [5, 10])
  assert.deepEqual(signs(choices, 'dynamic').map(h => h.mark.value), ['p'])
  const { acceptsMark } = await ui
  const loud = marks[0].find(m => m.role === 'dynamic' && m.value === 'f')
  assert.ok(loud)
  assert.ok(acceptsMark(loud, ordered[4]))
  assert.ok(!acceptsMark(loud, ordered[5]))
})

test('line endpoints expose their source objects and ties retain distinct incoming and outgoing heads', async () => {
  const { ordered: [first, middle, last], at, forHead } = await preview(
    "<g' c'~ e'~>4\\p(\\< <e' g' c'>4~ <c' e' g'>2)\\f")
  for (const hits of [forHead(middle, 2), at(center(middle.heads[2]))]) {
    assert.ok(hits[0].event === middle && hits[0].head === 2)
    assert.deepEqual(signs(hits, 'tie').map(h => [h.event.index, h.head]).sort(),
      [[0, 1], [0, 2], [1, 0], [1, 1], [1, 2]])
    assert.equal(signs(hits, 'slur').length, 0)
    assert.equal(signs(hits, 'hairpin').length, 0)
  }
  for (const hits of [forHead(last), at(center(last.heads[0]))]) {
    assert.deepEqual(signs(hits, 'tie').map(h => [h.event.index, h.head]).sort(), [[1, 0], [1, 1], [1, 2]])
    assert.deepEqual(signs(hits, 'dynamic').map(h => h.mark.value), ['f'])
    for (const role of ['slur', 'hairpin']) {
      const line = signs(hits, role)
      assert.equal(line.length, 1)
      assert.ok(line[0].event === first && line[0].mark.last === last)
    }
  }
})

test('a grace group and partial ties use the main note despite different native indices', async () => {
  const { ordered: [event], at } = await preview("\\grace { d'8 f'8 } <g' c'~ e'~>2\\p <e' g' c'>2")
  assert.equal(event.index, 0)
  assert.equal(event.engravingIndex, 2)
  const hits = at(center(event.heads[1]))
  assert.deepEqual(signs(hits, 'tie').map(h => h.head).sort(), [1, 2])
  assert.deepEqual(signs(hits, 'grace').map(h => h.mark.markIndex).sort(), [0, 1])
  for (const [i, head] of event.graceHeads.entries()) {
    const [first] = at(center(head))
    assert.ok(first.event === event)
    assert.equal(first.mark?.role, 'grace')
    assert.equal(first.mark.markIndex, i)
  }
})

test('both printed halves of a tie select the clicked segment and list each source arc only once', async () => {
  const { marks, at } = await preview(...Array(19).fill("<c' e' g'>1~"), "<c' e' g'>1")
  const split = marks.flat().find(m => m.role === 'tie' && m.segments.length > 1)
  assert.ok(split)
  for (const segment of split.segments) {
    const hits = at(onMark(segment), 1600, undefined, segment.page)
    assert.ok(hits[0].mark === segment)
    assert.equal(signs(hits, 'tie').filter(h => h.mark.anchor.a === segment.anchor.a).length, 1)
  }
  const hits = at(center(split.event.heads[0]), 1600, undefined, split.event.page)
  const outgoing = signs(hits, 'tie').filter(h => h.event === split.event)
  assert.deepEqual(outgoing.map(h => h.head).sort(), [0, 1, 2])
})

test('one long slur and hairpin produce one choice each across several systems', async () => {
  const { ordered, marks, at, forHead } = await preview(
    "c'4(\\< d'4 e'4 f'4", ...Array(14).fill("c'4 d'4 e'4 f'4"), "c'4 d'4 e'4 f'4)\\!")
  const slur = marks.flat().find(m => m.role === 'slur')
  assert.ok(slur.segments.length > 1)
  const clefs = marks.flat().filter(m => m.role === 'clef' && m.event === ordered[0])
  assert.ok(clefs.length > 1)
  assert.equal(signs(forHead(ordered[0]), 'clef').length, 1)
  for (const clef of clefs) {
    const hits = at(center(clef.anchor), 1600, undefined, clef.page)
    assert.ok(hits[0].mark === clef)
    assert.equal(signs(hits, 'clef').length, 1)
  }
  for (const segment of slur.segments) {
    const hits = at(onMark(segment), 1600, undefined, segment.page)
    assert.ok(hits[0].mark === segment)
    assert.equal(signs(hits, 'slur').length, 1)
    assert.equal(signs(hits, 'hairpin').length, 1)
  }
  for (const end of [ordered[0], ordered.at(-1)]) {
    const hits = forHead(end)
    assert.equal(signs(hits, 'slur').length, 1)
    assert.equal(signs(hits, 'hairpin').length, 1)
  }
})

test('a rest exposes its own dynamic and empty paper produces no options even with a preferred voice', async () => {
  const { ordered: [rest], at } = await preview('r2\\p r2')
  const hits = at(center(rest.heads[0]))
  assert.ok(hits[0].event === rest && !hits[0].mark)
  assert.deepEqual(signs(hits, 'dynamic').map(h => h.mark.value), ['p'])
  for (const width of [480, 980, 2400]) {
    assert.deepEqual(at([0.5, 0.85], width, rest), [])
    assert.deepEqual(at([0, 0], width), [])
  }
})
