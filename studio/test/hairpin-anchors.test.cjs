'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')

const score = (...bars) => emptyScore('empty', 'Gabeln 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % \\< \\> \\!').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const point = (index, bar = '1') => ({ bar, index })
const edit = (source, operation, start, end, extra) => editScore(source, {
  action: 'range', stream: 'melody', operation, ...start, end, ...extra,
})
const left = (source, extra) => edit(source, 'crescendo', point(0), point(2), extra)
const right = (source, extra) => edit(source, 'decrescendo', point(2), point(4), extra)

async function rendered(source, velocities) {
  assert.deepEqual((await check(source)).errors, [])
  const { parseMidi } = await import('../renderer/player-midi.js')
  const { notes } = parseMidi((await playback(source)).midi)
  assert.deepEqual(notes.map(n => n.velocity), velocities)
  const { pages } = await engrave(source)
  const anchors = pages.flatMap(p => p.anchors)
  return role => anchors.filter(a => a.role === role).map(a => a.a)
}

test('a rest at either end carries the dynamic and the printed hairpin spans the exact selection', async () => {
  const source = score("r4\\p d'4 e'4 r4\\f", "c'1")
  const result = await edit(source, 'crescendo', point(0), point(3))
  assert.equal(result.source, score("r4\\p\\< d'4 e'4 r4\\f", "c'1"))
  const anchors = await rendered(result.source, [61, 76, 95])
  assert.deepEqual(anchors('hairpin'), ['n:melody.1:0/m1'])
  assert.deepEqual(anchors('dynamic'), ['n:melody.1:0/m0', 'n:melody.1:3/m0'])
  const [rest] = await listEvents(result.source)
  assert.deepEqual(rest.hairpinEnd, point(3))
  assert.equal(rest.hairpinDirection, 'crescendo')
  assert.equal((await edit(result.source, 'crescendo', point(0), point(3))).source, source)
  assert.equal((await edit(source, 'slur', point(0), point(3))).source, score("r4\\p d'4( e'4) r4\\f", "c'1"))
})

test('move either endpoint onto a full-measure rest, crossing barlines without changing dynamics', async () => {
  const middle = bar => score('R1\\p', bar, 'R1\\f', "c'1")
  const short = middle("d'4\\< e'4 f'4 g'4\\!")
  const earlier = await edit(short, 'crescendo', point(0, '2'), point(3, '2'), { moveStart: point(0) })
  assert.deepEqual(earlier.focus, { stream: 'melody', bar: '1', index: 0, head: 0 })
  const long = await edit(earlier.source, 'crescendo', point(0), point(3, '2'), { moveEnd: point(0, '3') })
  assert.equal(long.source, score('R1\\p\\<', "d'4 e'4 f'4 g'4", 'R1\\f', "c'1"))
  const [start] = await listEvents(long.source)
  assert.equal(start.fullRest, true)
  assert.deepEqual(start.hairpinEnd, point(0, '3'))
  const anchors = await rendered(long.source, [68, 74, 81, 88, 95])
  assert.deepEqual(anchors('hairpin'), ['n:melody.1:0/m1'])
  const reverted = await edit(long.source, 'crescendo', point(0), point(0, '3'), { moveEnd: point(3, '2') })
  assert.equal(reverted.source, earlier.source)
})

test('create both halves in either order, then flip or remove each independently at the shared dynamic', async () => {
  const phrase = (a, b) => score("c'8\\p" + a + " d'8 e'8\\f" + b + " f'8 g'8\\p a'8 b'8 c''8")
  const source = phrase('', '')
  const up = (await left(source)).source
  const down = (await right(source)).source
  const chain = (await left(down)).source
  assert.equal(chain, phrase('\\<', '\\>'))
  assert.equal((await right(up)).source, chain)
  const [a, , b] = await listEvents(chain)
  assert.deepEqual(a.hairpinEnd, point(2))
  assert.deepEqual(b.hairpinEnd, point(4))
  assert.equal(b.hairpinDirection, 'decrescendo')
  const anchors = await rendered(chain, [49, 68, 95, 68, 49, 49, 49, 49])
  assert.deepEqual(anchors('hairpin'), ['n:melody.1:0/m1', 'n:melody.1:2/m1'])
  assert.equal((await edit(chain, 'decrescendo', point(0), point(2))).source, phrase('\\>', '\\>'))
  assert.equal((await edit(chain, 'crescendo', point(2), point(4))).source, phrase('\\<', '\\<'))
  assert.equal((await left(chain)).source, down)
  assert.equal((await right(chain)).source, up)
})

test('shorten both halves and extend them back to a shared rest without consuming the other opener', async () => {
  const chain = score("c'8\\p\\< d'8 r8\\f\\> f'8 g'8\\p a'8 b'8 c''8")
  const anchors = await rendered(chain, [49, 68, 68, 49, 49, 49, 49])
  assert.deepEqual(anchors('hairpin'), ['n:melody.1:0/m1', 'n:melody.1:2/m1'])
  const [a, , b] = await listEvents(chain)
  assert.deepEqual(a.hairpinEnd, point(2))
  assert.deepEqual(b.hairpinEnd, point(4))
  const up = await left(chain, { moveEnd: point(1) })
  assert.equal(up.source, chain.replace("d'8", "d'8\\!"))
  assert.equal((await edit(up.source, 'crescendo', point(0), point(1), { moveEnd: point(2) })).source, chain)
  const down = await right(chain, { moveStart: point(3) })
  assert.equal(down.source, chain.replace("r8\\f\\> f'8", "r8\\f f'8\\>"))
  assert.equal((await edit(down.source, 'decrescendo', point(3), point(4), { moveStart: point(2) })).source, chain)
  await assert.rejects(left(chain, { moveEnd: point(3) }), /overlap/)
  await assert.rejects(right(chain, { moveStart: point(1) }), /overlap/)
})

test('both explicit joins can be built, flipped, shortened and rejoined without changing their neighbor', async () => {
  for (const [first, second, level, velocities] of [
    ['crescendo', 'decrescendo', '\\p', [49, 55, 62, 55, 49, 49, 49, 49]],
    ['decrescendo', 'crescendo', '\\f', [95, 85, 76, 85, 95, 95, 95, 95]],
  ]) {
    const [a, b] = first === 'crescendo' ? ['\\<', '\\>'] : ['\\>', '\\<']
    const phrase = (open, join) => score("c'8" + level + open + " d'8 e'8" + join + " f'8 g'8" + level + " a'8 b'8 c''8")
    const split = (source, extra) => edit(source, first, point(0), point(2), extra)
    const tail = (source, extra) => edit(source, second, point(2), point(4), extra)
    const chain = phrase(a, '\\!' + b)
    const headOnly = phrase(a, '\\!')
    const tailOnly = phrase('', b)
    assert.equal((await split(tailOnly)).source, chain)
    assert.equal((await tail(headOnly)).source, chain)
    const [head, , middle] = await listEvents(chain)
    assert.deepEqual(head.hairpinEnd, point(2))
    assert.deepEqual(middle.hairpinEnd, point(4))
    const anchors = await rendered(chain, velocities)
    assert.deepEqual(anchors('hairpin'), ['n:melody.1:0/m1', 'n:melody.1:2/m1'])
    assert.equal((await edit(chain, second, point(0), point(2))).source, phrase(b, '\\!' + b))
    assert.equal((await edit(chain, first, point(2), point(4))).source, phrase(a, '\\!' + a))
    assert.equal((await split(chain)).source, tailOnly)
    assert.equal((await tail(chain)).source, headOnly)
    const shorter = await split(chain, { moveEnd: point(1) })
    assert.equal(shorter.source, phrase(a, b).replace("d'8", "d'8\\!"))
    assert.equal((await edit(shorter.source, first, point(0), point(1), { moveEnd: point(2) })).source, chain)
    const later = await tail(chain, { moveStart: point(3) })
    assert.equal(later.source, headOnly.replace("f'8", "f'8" + b))
    assert.equal((await edit(later.source, second, point(3), point(4), { moveStart: point(2) })).source, chain)
    await assert.rejects(split(chain, { moveEnd: point(3) }), /overlap/)
    await assert.rejects(tail(chain, { moveStart: point(1) }), /overlap/)
  }
})

test('keep the projected voice, printed indices and compact command boundaries', async () => {
  const source = score("<< { c''1 } \\\\ { r4\\p d'4 e'4 r4\\f } >>")
  const result = await edit(source, 'crescendo', point(1), point(4))
  assert.equal(result.source, source.replace('r4\\p', 'r4\\p\\<'))
  const [, first] = await listEvents(result.source)
  assert.equal(first.voice, 2)
  assert.deepEqual(first.hairpinEnd, point(4))
  await assert.rejects(edit(source, 'crescendo', point(0), point(4)))
  const compact = score("r4\\p\\<d'4 e'4\\f r4")
  const removed = await left(compact)
  assert.equal(removed.source, score("r4\\p d'4 e'4\\f r4"))
  assert.deepEqual((await check(removed.source)).errors, [])
})

test('avoid guessing at ambiguous transitions, spacers, reversed order or interior dynamics', async () => {
  for (const join of ['\\>\\f', '\\!\\f\\>', '\\f\\p\\>', '\\>\\!', '\\!\\!', '\\>']) {
    const source = score("c'8\\p\\< d'8 r8" + join + " f'8 g'8\\p a'8 b'8 c''8")
    assert.ok(!(await listEvents(source)).some(e => e.hairpinEnd))
    await assert.rejects(left(source), /overlap/)
    await assert.rejects(right(source), /overlap/)
  }
  await assert.rejects(left(score("r4\\p c'4\\mf r4\\f d'4")), /overlap/)
  await assert.rejects(left(score("r4 s4 r4 d'4")), /continuous passage/)
  await assert.rejects(edit(score('R1'), 'crescendo', point(0), point(0)), /two notes or rests/)
})
