'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { makeIndex, hitObject, acceptsMark, dropTarget, restoredMark } = require('../renderer/notation.js')

const bars = Array.from({ length: 96 }, (_, i) => i + 1)
const point = (bar, index = 0) => ({ stream: 'upper', bar: String(bar), index })
const id = p => 'n:upper.' + p.bar + ':' + p.index
const beat = p => (Number(p.bar) - 1) * 8 + p.index
const chain = [1, 17, 33, 49, 65, 81].map(bar => point(bar)).concat(point(96, 7))
const progression = [
  ["c' e' g' a' g' f' e' d'", 'c4 g4 <c e>4 <e g>4'],
  ["c' e' a' b' c'' b' a' g'", 'a,4 e4 <a, c>4 <e a>4'],
  ["f' a' c'' d'' c'' a' g' f'", 'f,4 c4 <f, a,>4 <c f>4'],
  ["d' g' b' a' g' f' e' d'", 'g,4 d4 <g, b,>4 <d g>4'],
]

function score(changes = []) {
  const signs = new Map(chain.map((p, i) => [id(p), i === 6 ? '\\p' : i % 2 ? '\\f\\>' : '\\p\\<']))
  for (const [at, text] of changes) signs.set(id(at), text)
  const music = bars.flatMap(bar => {
    const [treble, bass] = progression[(bar - 1) % 4]
    const upper = treble.split(' ').map((note, i) => note + '8' + (signs.get(id(point(bar, i))) || '')).join(' ')
    return ['upper.' + bar + ' = { ' + upper + ' } % \\p \\< \\> \\!', 'lower.' + bar + ' = { ' + bass + ' }']
  })
  return emptyScore('piano', 'Courant').replace('upper.1 = { R1 }\nlower.1 = { R1 }', music.join('\n'))
    .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => bars.map(b => '\\' + stream + '.' + b + ' |').join(' '))
    .replaceAll('\n', '\r\n')
}

// Each printed fragment has its own hit area but they all edit the same
// two source positions, including fragments on the next page.
async function rendered(source) {
  const { pages } = await engrave(source)
  assert.ok(pages.length >= 3)
  const index = makeIndex({ pages, summary: await inspect(source) }, await listEvents(source))
  const marks = index.marks.flat()
  const spans = marks.filter(m => m.role === 'hairpin')
  assert.equal(spans.length, pages.reduce((n, p) => n + p.svg.match(/data-role="hairpin"/g).length, 0))
  assert.equal(new Set(spans.map(m => m.segments)).size, 6)
  for (const m of spans) {
    const a = m.anchor
    assert.ok(m.editable && m.segments.includes(m))
    assert.equal(m.segments[0].page, m.event.page)
    assert.equal(m.segments.at(-1).page, m.last.page)
    assert.equal(m.last.hairpinArrival.id, m.event.id)
    assert.equal(hitObject(index, m.page, a.left + a.width / 2, a.top + a.height / 2, 1200, 1697)?.mark === m,
      true, a.a + ' on page ' + (m.page + 1))
  }
  const at = p => index.byID.get(id(p))
  const sign = (p, role = 'hairpin') => marks.find(m => m.event === at(p) && m.role === role)
  return { index, at, sign, lastOnFirst: point(pages[0].measures.at(-1).n, 7) }
}

async function velocities(source, positions) {
  const { midi, bar_map } = await playback(source)
  // The left hand stays below middle C, both hands use channel one.
  const melody = parseMidi(midi, bar_map).notes.filter(n => n.key >= 60)
  assert.equal(melody.length, bars.length * 8)
  const levels = melody.map(n => n.velocity)
  assert.deepEqual(positions.map(p => levels[beat(p)]), [49, 95, 49, 95, 49, 95, 49])
  for (let j = 0; j < positions.length - 1; j++)
    for (let i = beat(positions[j]); i < beat(positions[j + 1]); i++)
      assert.ok(j % 2 ? levels[i + 1] <= levels[i] : levels[i + 1] >= levels[i], 'Attack ' + i)
  return levels
}

test('96 piano measures · shorten a hairpin, move the shared forte across the page and rejoin the chain', async () => {
  const source = score(), initial = await rendered(source)
  const [, , left, pivot, right] = chain
  const where = initial.lastOnFirst
  const rising = initial.sign(left), loud = initial.sign(pivot, 'dynamic')
  assert.equal(rising.last.id, id(pivot))
  assert.ok(rising.event.page < rising.last.page)
  assert.ok(initial.sign(chain[4]).event.page < initial.sign(chain[4]).last.page)
  const target = initial.at(where), a = target.heads[0]
  assert.equal(dropTarget(rising.segments.at(-1), initial.index.byPage[target.page],
    a.left + a.width / 2, a.top + a.height / 2, 1200, 1697)?.id, id(where))
  // The renderer offers the joint edit. The lower-level dynamic action
  // alone must still refuse to terminate an open span in its middle.
  const move = { action: 'dynamic', ...pivot, markIndex: 0, to: where }
  assert.equal(acceptsMark(loud, target), true)
  assert.equal(dropTarget(loud, initial.index.byPage[target.page],
    a.left + a.width / 2, a.top + a.height / 2, 1200, 1697)?.id, id(where))
  await assert.rejects(editScore(source, move), /hairpin/)
  const shorten = { action: 'range', ...left, operation: 'crescendo', end: pivot, moveEnd: where }
  const stopped = await editScore(source, shorten)
  assert.equal(stopped.source, score([[where, '\\!']]))
  const closed = await rendered(stopped.source)
  assert.equal(closed.sign(left).last.id, id(where))
  assert.equal(acceptsMark(closed.sign(pivot, 'dynamic'), closed.at(where)), true)
  const shifted = await editScore(stopped.source, move)
  assert.deepEqual(shifted.focus, { ...where, head: 0 })
  assert.equal(shifted.source, score([[where, '\\f'], [pivot, '\\>']]))
  const detached = await rendered(shifted.source)
  assert.equal(detached.sign(pivot).anchor.a, id(pivot) + '/m0')
  assert.equal(acceptsMark(detached.sign(pivot), detached.at(where), 'start'), true)
  const join = { action: 'range', ...pivot, operation: 'decrescendo', end: right, moveStart: where }
  const joined = await editScore(shifted.source, join)
  assert.deepEqual(joined.focus, { ...where, head: 0 })
  assert.equal(joined.source, score([[where, '\\f\\>'], [pivot, '']]))
  const command = { ...move, action: 'moveHairpinTransition', from: 'f' }
  assert.deepEqual(await editScore(source, command), joined)
  const after = await rendered(joined.source)
  const fall = restoredMark(after.index, after.at(joined.focus), detached.sign(pivot), join)
  assert.equal(fall.anchor.a, id(where) + '/m1')
  assert.equal(fall.last.id, id(right))
  assert.equal(after.sign(where, 'dynamic').value, 'f')
  assert.equal(restoredMark(after.index, after.at(where), loud, command)?.anchor.a, id(where) + '/m0')
  assert.equal(after.sign(left).last.id, fall.event.id)
  assert.ok(fall.event.page < fall.last.page)
  const original = await velocities(source, chain)
  const moved = await velocities(joined.source, chain.with(3, where))
  assert.ok(original[beat(where)] < moved[beat(where)] && original[beat(pivot)] > moved[beat(pivot)])
  assert.deepEqual(original.slice(beat(right)), moved.slice(beat(right)))
  const reverse = await editScore(joined.source, { ...command, ...where, to: pivot })
  assert.deepEqual(reverse, { source, focus: { ...pivot, head: 0 } })
})
