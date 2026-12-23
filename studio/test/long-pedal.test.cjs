'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { makeIndex, hitObject, movableMark, objectsFor } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')

const score = (...bars) => emptyScore('empty', 'Over the page')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
const point = (index, bar = '1') => ({ bar: String(bar), index })
const edit = async (source, operation, start, end, extra) => (await editScore(source, {
  action: 'range', stream: 'melody', operation, ...start, end, ...extra,
})).source
const pedal = (source, a, b, extra) => edit(source, 'pedal', point(a), point(b), extra)

async function preview(source) {
  const [layout, summary, events, audio] = await Promise.all([
    engrave(source), inspect(source), listEvents(source), playback(source),
  ])
  assert.ok(!layout.warnings.some(w => w.code === 'layout.unterminated'))
  const index = makeIndex({ ...layout, summary }, events)
  const midi = parseMidi(audio.midi, audio.bar_map)
  const controls = audio.midi.toString('hex').match(/b040../g)
  return { index, midi, controls, pages: layout.pages }
}

function assertHit(index, mark) {
  const { anchor: a, page } = mark
  const [x, y] = mark.curve?.[Math.floor(mark.curve.length / 2)] ?? [a.left + a.width / 2, a.top + a.height / 2]
  const hit = hitObject(index, page, x, y, 1200, 1200 * 297 / 210, false)
  assert.ok(hit?.mark === mark, 'The segment on page ' + (page + 1) + ' selects ' + a.a)
  assert.ok(movableMark(mark))
}

const bars = Array(92).fill("c'8 d'8 e'8 f'8 g'8 a'8 b'8 c''8")
const original = score(...bars), start = point(1), end = point(5, bars.length)

for (const operation of ['pedal', 'trillSpan']) {
  test(operation + ' is one selectable span through every system and page, including its MIDI release', async () => {
    const text = await edit(original, operation, start, end)
    const { index, pages, controls, midi } = await preview(text)
    assert.ok(pages.length > 1)
    const first = index.byID.get('n:melody.1:1'), last = index.byID.get('n:melody.' + end.bar + ':5')
    assert.deepEqual(first[operation + 'End'], end)
    const marks = index.marks.flat().filter(m => m.role === operation)
    const systems = new Set(index.ordered.map(e => e.page + '/' + e.box.top))
    assert.ok(systems.size > pages.length)
    // The release stroke of a pedal has its own source anchor.
    const lines = marks.filter(m => m.value === '(')
    assert.equal(lines.length, systems.size)
    assert.equal(new Set(lines.map(m => m.page)).size, pages.length)
    assert.equal(marks[0].segments.length, marks.length)
    for (const mark of marks) {
      assert.ok(mark.segments === marks[0].segments && mark.event === first && mark.last === last)
      assertHit(index, mark)
    }
    const eighth = midi.duration / (bars.length * 8)
    const release = midi.duration - 3 * eighth
    const time = n => Math.round(n / eighth * 1000) / 1000
    const after = midi.notes.slice(-3)
    assert.deepEqual(after.map(n => [n.key, time(n.time) - time(release)]), [[69, 0], [71, 1], [72, 2]])
    if (operation === 'pedal') {
      assert.deepEqual(controls, ['b0407f', 'b04000'])
      assert.deepEqual(last.pedalStart, start)
      assert.equal(marks[0].segments.at(-1).anchor.a, last.engraved + '/m0')
      assert.equal(midi.notes[0].end, eighth)
      assert.ok(midi.notes.slice(1, -3).every(n => n.end === release))
    } else {
      // The trill continues on both sides of the page break, with no
      // renewed attack of the first bar or extra trill after the stop.
      const pageTurn = index.ordered.find(e => e.page === 1)
      const at = (Number(pageTurn.bar) - 1) * 8
      for (const [beat, key] of [[at - 1, 72], [at, 60]]) {
        const attacks = midi.notes.filter(n => time(n.time) >= beat && time(n.time) < beat + 1)
        assert.ok(attacks.length > 1)
        assert.deepEqual(attacks.slice(0, 2).map(n => n.key), [key, key + 2])
      }
    }
    const earlier = point(4, bars.length - 1)
    const shortened = await edit(text, operation, start, end, { moveEnd: earlier })
    assert.deepEqual((await listEvents(shortened))[1][operation + 'End'], earlier)
    assert.equal(await edit(shortened, operation, start, earlier), original)
  })
}

test('a pedal change on the first beat of the second page has independent release and attack anchors', async () => {
  const held = await edit(original, 'pedal', start, end)
  const { index: before } = await preview(held)
  const pageTurn = before.ordered.find(e => e.page === 1)
  const split = point(0, pageTurn.bar)
  const first = await edit(held, 'pedal', start, end, { moveEnd: split })
  const both = await edit(first, 'pedal', split, end)
  const { index, midi, controls } = await preview(both)
  const shared = index.byID.get(pageTurn.id)
  assert.equal(shared.page, 1)
  assert.equal(index.ordered.find(e => e.page === 1).id, shared.id)
  assert.deepEqual(shared.pedalStart, start)
  assert.deepEqual(shared.pedalEnd, end)
  const signs = objectsFor(index, { event: shared, head: 0 }).map(o => o.mark).filter(m => m?.role === 'pedal')
  assert.equal(signs.length, 2)
  const off = signs.find(m => m.last === shared).segments.at(-1)
  const on = signs.find(m => m.event === shared).segments[0]
  assert.equal(off.anchor.a, shared.engraved + '/m0')
  assert.equal(on.anchor.a, shared.engraved + '/m1')
  for (const sign of [off, on]) assertHit(index, sign)
  assert.deepEqual(controls, ['b0407f', 'b04000', 'b0407f', 'b04000'])
  const turn = (Number(split.bar) - 1) * 8
  assert.equal(midi.notes[1].end, midi.notes[turn].time)
  assert.equal(midi.notes[turn].end, midi.notes.at(-3).time)
  assert.equal(await edit(both, 'pedal', split, end), first)
  const second = await edit(both, 'pedal', start, split)
  assert.equal(await edit(second, 'pedal', split, end), original)
})

test('two lines meet on a rest and can separate or rejoin in either direction without crossing', async () => {
  const off = "c'8\\sustainOn d'8 r8\\sustainOff^\"resp.\" f'8 g'8 a'8 b'8 c''8"
  const first = score(off)
  const joined = await pedal(first, 2, 5)
  assert.equal(joined, score(off.replace('\\sustainOff', '\\sustainOff\\sustainOn').replace("a'8", "a'8\\sustainOff")))
  const { index, midi } = await preview(joined)
  const rest = index.ordered[2]
  assert.deepEqual(rest.pitches, [])
  assert.deepEqual(rest.pedalStart, point(0))
  assert.deepEqual(rest.pedalEnd, point(5))
  assert.deepEqual(midi.notes.slice(0, 4).map(n => n.end), [.625, .625, 1.5625, 1.5625])
  const release = await pedal(joined, 0, 2, { moveEnd: point(1) })
  assert.equal(await pedal(release, 0, 1, { moveEnd: point(2) }), joined)
  const delay = await pedal(joined, 2, 5, { moveStart: point(3) })
  assert.equal(await pedal(delay, 3, 5, { moveStart: point(2) }), joined)
  await assert.rejects(pedal(joined, 0, 2, { moveEnd: point(3) }), /overlap/)
  await assert.rejects(pedal(joined, 2, 5, { moveStart: point(1) }), /overlap/)
  await assert.rejects(pedal(joined, 0, 5), /overlap/)
  assert.equal(await pedal(joined, 2, 5), first)
})

test('select the correct command across intervening marks and preserve direction, dynamics and comments', async () => {
  const text = score("c'8\\sustainOn d'8 e'8\\sustainOff\\p^\"dolce\"\\sustainOn f'8 g'8 a'8\\sustainOff b'8 c''8")
    .replace('melody.1 =', '% \\sustainOff\\sustainOn 🎶\nmelody.1 =')
  const { index } = await preview(text)
  const marked = index.ordered[2]
  assert.deepEqual(marked.postMarks.map(p => p.kind), ['pedal', 'dynamic', 'text', 'pedal'])
  const left = await pedal(text, 0, 2)
  assert.equal(left, text.replace("c'8\\sustainOn", "c'8").replace("e'8\\sustainOff", "e'8"))
  const moved = await pedal(text, 2, 5, { moveStart: point(3) })
  assert.equal(moved, text.replace("\\sustainOn f'8", " f'8\\sustainOn"))
  assert.deepEqual((await check(moved)).errors, [])
})

test('a shared pedal belongs to one voice only, and reversed pairs cannot be reinterpreted', async () => {
  const voices = (one, two) => score('<< { ' + one + ' } \\\\ { ' + two + ' } >>')
  const other = 'g4 a4 b4 c4'
  const shared = voices(other, 'c4\\sustainOn d4\\sustainOff\\sustainOn e4 f4\\sustainOff')
  const turn = (await listEvents(shared))[5]
  assert.deepEqual(turn.pedalStart, point(4))
  assert.deepEqual(turn.pedalEnd, point(7))
  assert.equal(await pedal(shared, 4, 5), voices(other, 'c4 d4\\sustainOn e4 f4\\sustainOff'))
  await assert.rejects(pedal(shared, 0, 1), /Another voice/)
  await assert.rejects(pedal(shared, 1, 7), /same voice/)
  const reversed = score('c4\\sustainOn d4\\sustainOn\\sustainOff e4 f4\\sustainOff')
  await assert.rejects(pedal(reversed, 0, 1), /overlap/)
  await assert.rejects(pedal(reversed, 1, 3), /overlap/)
})
