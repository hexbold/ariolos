'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const notation = import('../renderer/notation.js')
const similar = import('../renderer/similar.js')

async function preview(upper, lower = [], prepare = source => source) {
  const defs = upper.map((music, i) => 'upper.' + (i + 1) + ' = { ' + music + ' }\n' +
    'lower.' + (i + 1) + ' = { ' + (lower[i] || 'R1') + ' }').join('\n')
  let source = emptyScore('piano', 'Etüde 🎼').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
  for (const stream of ['upper', 'lower']) source = source.replace('\\' + stream + '.1 |',
    upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  source = prepare(source)
  const [layout, summary, events, { makeIndex }] = await Promise.all([
    engrave(source), inspect(source), listEvents(source), notation,
  ])
  return makeIndex({ ...layout, summary }, events)
}

test('scope follows staff, voice or measure, ordering parallel voices and other staves by written onset', async () => {
  const { similarMarks, markTargets } = await similar
  const index = await preview([
    "<< { a'2\\p b'2\\mp } \\\\ { c'4\\p d'4\\f e'4\\p f'4\\p } >>", "c'4\\p d'2\\f r4",
  ], ["g4\\p a4\\f b4\\mf c'4\\p", 'r4\\p r2.'])
  const p = index.marks[0].find(m => m.role === 'dynamic' && m.event.voice === 2 && m.value === 'p')
  // Two simultaneous p marks on this staff share one printed dynamic.
  // Do not invent a CLI target for the unengraved slot on the other voice.
  assert.equal(index.byID.get('n:upper.1:2').dynamic, 'p')
  assert.ok(!index.marks[0].some(m => m.anchor.a === 'n:upper.1:2/m0'))
  const ids = (scope, match) => similarMarks(index, p, { scope, match }).map(m => m.event.id.slice(2))
  assert.deepEqual(ids('score'), [
    'upper.1:0', 'lower.1:0', 'upper.1:4', 'upper.1:5', 'lower.1:3', 'upper.2:0', 'lower.2:0',
  ])
  assert.deepEqual(ids('staff'), ['upper.1:0', 'upper.1:4', 'upper.1:5', 'upper.2:0'])
  assert.deepEqual(ids('voice'), ['upper.1:4', 'upper.1:5'])
  assert.deepEqual(ids('bar'), ['upper.1:0', 'upper.1:4', 'upper.1:5'])
  assert.deepEqual(ids('bar', 'kind'), ['upper.1:0', 'upper.1:3', 'upper.1:1', 'upper.1:4', 'upper.1:5'])
  const firstVoice = similarMarks(index, p)[0]
  assert.deepEqual(markTargets(similarMarks(index, firstVoice, { scope: 'voice' })), [
    { stream: 'upper', bar: '1', index: 0, markIndex: 0 },
    { stream: 'upper', bar: '2', index: 0, markIndex: 0 },
  ])
})

test('head fingerings, ordinary fingerings and articulations address the exact parser slots after grace notes', async () => {
  const { similarMarks, markTargets } = await similar
  const index = await preview(["\\grace { d'8 f'8 } <g'^5 c'!_1 e'?-3>4\\p-.^\"dolce\" d'4^1-. e'4-2-> f'4-3"])
  const chord = index.ordered[0]
  const onChord = index.marks[0].filter(m => m.event === chord)
  const finger = onChord.find(m => m.role === 'fingering' && m.value === '1')
  assert.equal(finger.anchor.a, 'n:upper.1:2/m1')
  const target = (index, markIndex) => ({ stream: 'upper', bar: '1', index, markIndex })
  assert.deepEqual(markTargets(similarMarks(index, finger)), [target(0, 1), target(1, 0)])
  const fingers = similarMarks(index, finger, { match: 'kind' })
  assert.deepEqual(fingers.map(m => m.headIndex), [0, 1, 2, undefined, undefined, undefined])
  assert.deepEqual(markTargets(fingers), [target(0, 0), target(0, 1), target(0, 2), target(1, 0), target(2, 0), target(3, 0)])
  const dot = onChord.find(m => m.role === 'articulation')
  assert.deepEqual(markTargets(similarMarks(index, dot)), [target(0, 4), target(1, 1)])
  assert.deepEqual(similarMarks(index, dot, { match: 'kind' }).map(m => m.value), ['-.', '-.', '->'])
  assert.deepEqual(markTargets(similarMarks(index, onChord.find(m => m.role === 'dynamic'))), [target(0, 3)])
  for (const role of ['text', 'grace']) assert.deepEqual(similarMarks(index, onChord.find(m => m.role === role)), [])
})

test('deduplicate original and repeated fragments, reject stale or uneditable marks without mutating the index', async () => {
  const { similarMarks, markTargets } = await similar
  const index = await preview(["c'2\\p d'2\\p"])
  const [first, second] = index.marks[0].filter(m => m.role === 'dynamic')
  const repeated = { ...first, page: 1 }
  const disabled = { ...second, editable: false }
  const wrongSlot = { ...second, markIndex: 2 }
  const wrongAnchor = { ...second, anchor: first.anchor }
  const page = Object.freeze([disabled, wrongSlot, wrongAnchor, first])
  const copy = { ...index, marks: [page, [repeated]] }
  const group = similarMarks(copy, repeated)
  assert.equal(group.length, 1)
  assert.equal(group[0], repeated)
  assert.deepEqual(markTargets([repeated, first, wrongAnchor, disabled, wrongSlot]),
    [{ stream: 'upper', bar: '1', index: 0, markIndex: 0 }])
  assert.deepEqual(similarMarks(index, repeated), [])
  assert.deepEqual(similarMarks(index, disabled), [])
  assert.deepEqual(similarMarks(index, first, { scope: 'unknown' }), [])
  assert.deepEqual(similarMarks(index, first, { match: 'unknown' }), [])
})

test('the entire printed score is searchable from the last page, including double-digit bar labels', async () => {
  const { similarMarks, markTargets } = await similar
  const bars = Array(90).fill("a'8\\p b'8 c''8 d''8 e''8 f''8 g''8 a''8")
  const index = await preview(bars)
  assert.ok(index.marks.length > 1)
  const last = index.marks.at(-1).findLast(m => m.role === 'dynamic')
  const group = similarMarks(index, last)
  assert.deepEqual(markTargets(group).map(t => t.bar), bars.map((_, i) => String(i + 1)))
  assert.equal(group.at(-1), last)
})

test('spelled names, MIDI sound and exact octaves retain each timed chord-head address after a grace group', async () => {
  const { similarPitches, pitchTargets } = await similar
  const index = await preview(["\\grace { cs'8 } <e' cs'! g'>4 df'4 cs''4 cs'?4", "bs4 c'4 bf4 r4"],
    ["cs'4 c'4 cs4 ds'4"])
  const first = { event: index.ordered[0], head: 1 }
  assert.equal(first.event.heads[1].a, 'n:upper.1:1/h1')
  const result = similarPitches(index, first)
  assert.deepEqual(pitchTargets(result), [
    { stream: 'upper', bar: '1', index: 0, head: 1, pitch: "cs'" },
    { stream: 'lower', bar: '1', index: 0, head: 0, pitch: "cs'" },
    { stream: 'upper', bar: '1', index: 3, head: 0, pitch: "cs'" },
  ])
  const tones = (point, pitch) => pitchTargets(similarPitches(index, point, { pitch })).map(t => t.pitch)
  assert.deepEqual(tones(first, 'sound'), ["cs'", "cs'", "df'", "cs'"])
  assert.deepEqual(tones(first, 'name'), ["cs'", "cs'", "cs''", 'cs', "cs'"])
  assert.equal(tones(first, 'all').length, 13)
  const sharpB = { event: index.byID.get('n:upper.2:0'), head: 0 }
  assert.deepEqual(tones(sharpB, 'sound'), ["c'", 'bs', "c'"])
  assert.deepEqual(tones(sharpB, 'name'), ['bs'])
  const chord = similarPitches(index, first, { pitch: 'all', chord: true })
  assert.deepEqual(pitchTargets([...chord, first]).map(t => [t.head, t.pitch]), [[0, "e'"], [1, "cs'"], [2, "g'"]])
})

test('independent unisons, chord heads, a reversed phrase and a simultaneous voice stay in native source order', async () => {
  const { similarPitches } = await similar
  const index = await preview(["<< { <c' e'>2 c'2 } \\\\ { c'4 <c' g'>4 c'4 c'4 } >>", "c'1"], ["c'1"])
  const at = i => index.byID.get('n:upper.1:' + i)
  const point = { event: at(3), head: 0 }
  const ids = options => similarPitches(index, point, options).map(({ event, head }) => event.id.slice(2) + '/' + head)
  assert.deepEqual(ids(), ['upper.1:0/0', 'upper.1:2/0', 'lower.1:0/0', 'upper.1:3/0', 'upper.1:1/0',
    'upper.1:4/0', 'upper.1:5/0', 'upper.2:0/0'])
  assert.deepEqual(ids({ scope: 'voice' }), ['upper.1:2/0', 'upper.1:3/0', 'upper.1:4/0', 'upper.1:5/0'])
  assert.deepEqual(ids({ scope: 'staff', chord: true }), ['upper.1:0/0', 'upper.1:3/0'])
  assert.deepEqual(ids({ scope: 'bar', duration: true }), ids({ scope: 'voice' }))
  assert.deepEqual(ids({ range: [at(4), at(3)], pitch: 'all' }), ['upper.1:3/0', 'upper.1:3/1', 'upper.1:4/0'])
  assert.deepEqual(ids({ range: [at(2), at(4)], chord: true }), ['upper.1:3/0'])
  assert.deepEqual(ids({ range: [at(1), at(2)] }), [])
  assert.deepEqual(ids({ range: [at(2), { ...at(4) }] }), [])
  assert.deepEqual(similarPitches(index, { event: { ...at(3) }, head: 0 }), [])
  assert.deepEqual(similarPitches(index, { event: at(3), head: 2 }), [])
  assert.deepEqual(similarPitches(index, { event: index.byID.get('n:lower.2:0'), head: 0 }, { pitch: 'all' }), [])
})

test('written duration includes dots and beat compares subdivisions using the local written denominator', async () => {
  const { similarPitches } = await similar
  const index = await preview(["c'4. c'8 c'4 c'4", "c'8. c'16 c'8 c'4."], ['R1', 'R2.'],
    source => source.replaceAll(/\\(upper|lower)\.2 \|/g, '\\time 6/8 \\$1.2 |'))
  const ids = (i, options) => similarPitches(index, { event: index.ordered[i], head: 0 }, options)
    .map(({ event }) => event.id.slice(2))
  assert.deepEqual(ids(0, { duration: true }), ['upper.1:0', 'upper.2:3'])
  assert.deepEqual(ids(1, { beat: true }), ['upper.1:1', 'upper.2:1'])
  assert.deepEqual(ids(1, { beat: true, duration: true }), ['upper.1:1'])
})

test('a system includes the printed staves on that row only, even when another page reuses its top coordinate', async () => {
  const { similarPitches } = await similar
  const bars = Array(90).fill("a'8 b'8 c''8 d''8 e''8 f''8 g''8 a''8")
  const index = await preview(bars, bars.map(() => "a'1"))
  assert.ok(index.byPage.length > 1)
  const event = index.ordered[0]
  const group = similarPitches(index, { event, head: 0 }, { scope: 'system' })
  assert.ok(group.length > 2 && group.length < index.byPage[0].length)
  assert.deepEqual([...new Set(group.map(p => p.event.stream))], ['upper', 'lower'])
  assert.ok(group.every(p => p.event.page === event.page && p.event.box.top === event.box.top))
  assert.equal(group.length, index.byPage[0].filter(e => e.staff === event.staff && e.pitches.includes("a'")).length * 2)
})
