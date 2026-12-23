'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { previewEdit } = require('../session.cjs')
const { engrave, inspect, playback } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')

// The upper voice changes from two attacks to four. Its grace and the
// lower spacer consume different kinds of index before the first triplet.
const bar = (n, upper, lower) => 'melody.' + n + ' = { << { ' + upper + ' } \\\\ { ' + lower + ' } >> } % 🎵 \\< \\! ( )'
function piece({ first = '', third = '', ordinary = '', next = '' } = {}) {
  const one = bar(1, "\\grace { b'16 } c''2 d''2",
    "s4 \\tuplet 3/2 { \\acciaccatura { b16 } c'8" + first + " d'8-. \\slashedGrace { d'32 } e'8" +
    third + " } \\tempo \"Lento\" 4=72 \\appoggiatura { f'16 } g'2" + ordinary)
  const two = bar(2, "e''4-. f''4 \\tempo 4=108 g''4 a''4",
    "\\grace { a16 } b4 \\slashedGrace { c'16 } d'4" + next + ' s2')
  return emptyScore('empty', 'Stimmen 🎵')
    .replace('melody.1 = { R1 }', one + '\n' + two)
    .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |').replaceAll('\n', '\r\n')
}

const at = (index, bar = '1') => ({ bar, index })
const first = at(3), third = at(5), ordinary = at(6), next = at(5, '2')
const span = (text, operation, start, end, extra) =>
  previewEdit(text, { action: 'range', stream: 'melody', operation, ...start, end, ...extra })

async function timing(text) {
  const { midi, bar_map } = await playback(text)
  const { timeline, notes } = parseMidi(midi, bar_map)
  // Extra trill attacks split the floating-point sum in parseMidi.
  // Compare exact MIDI ticks in each tempo segment.
  const tick = time => {
    const tempo = timeline.tempos.findLast(t => t.seconds <= time)
    return tempo.tick + Math.round((time - tempo.seconds) / tempo.secondsPerTick)
  }
  // Sustain and dynamics act on the whole staff. The other voice's
  // note-on pitches and times must remain identical.
  return {
    tempos: timeline.tempos.slice(1).map(t => [t.tick, Math.round(60 / t.secondsPerTick / timeline.ppq)]),
    upper: notes.filter(n => n.key >= 70).map(n => [n.key, tick(n.time)]),
  }
}

const lines = [
  ['slur', '(', ')'], ['phraseSlur', '\\(', '\\)'],
  ['crescendo', '\\<', '\\!'], ['decrescendo', '\\>', '\\!'],
  ['pedal', '\\sustainOn', '\\sustainOff'], ['trillSpan', '\\startTrillSpan', '\\stopTrillSpan'],
]

for (const [operation, open, close] of lines) {
  test(operation + ' · edit voice two over grace notes, a tuplet, a tempo change and a barline', async () => {
    const source = piece()
    const added = await span(source, operation, first, ordinary)
    assert.equal(added.source, piece({ first: open, ordinary: close }))
    const extended = await span(added.source, operation, first, ordinary, { moveEnd: next })
    assert.equal(extended.source, piece({ first: open, next: close }))
    const moved = await span(extended.source, operation, first, next, { moveStart: third })
    assert.equal(moved.source, piece({ third: open, next: close }))
    assert.deepEqual(moved.focus, { stream: 'melody', ...third, head: 0 })

    const [events, summary, layout, before, after] = await Promise.all([
      listEvents(moved.source, { sourceSpans: true }), inspect(moved.source), engrave(moved.source),
      timing(source), timing(moved.source),
    ])
    assert.deepEqual(before.tempos, [[0, 96], [1920, 72], [5760, 108]])
    assert.deepEqual(before.upper.map(([key]) => key), [71, 72, 74, 76, 77, 79, 81])
    assert.deepEqual(after, before)
    const index = makeIndex({ ...layout, summary }, events)
    const line = index.marks.flat().find(m => m.operation === operation && m.segments[0] === m)
    assert.ok(line?.editable)
    assert.equal(line.anchor.a, 'n:melody.1:8/m0')
    assert.equal(line.event, index.byID.get('n:melody.1:5'))
    assert.equal(line.last, index.byID.get('n:melody.2:5'))
    assert.deepEqual([line.event.voice, line.event.voiceIndex, line.event.tuplet.index], [2, 3, 2])
    assert.deepEqual([line.last.voice, line.last.voiceIndex, line.last.engravingIndex], [2, 1, 7])
    for (const [e, edge, token] of [[line.event, 'start', open], [line.last, 'end', close]]) {
      const sign = e.sourceSpan.marks.find(m => m.role === line.role && m.edge === edge)
      assert.equal(moved.source.slice(sign.start, sign.end), token)
      if (edge === 'end') assert.deepEqual(sign.from, { ...third, markIndex: 0 })
    }
    const removed = await span(moved.source, operation, third, next)
    assert.equal(removed.source, source)
  })
}

test('spacers, voice boundaries and shared staff controls protect the other voice', async () => {
  const source = piece()
  const blocked = error => ['unsupported_edit', 'invalid_edit'].includes(error.code)
  const arc = await span(source, 'slur', first, ordinary)
  await assert.rejects(span(arc.source, 'slur', first, ordinary, { moveEnd: at(3, '2') }), blocked)
  await assert.rejects(span(arc.source, 'slur', first, ordinary, { moveStart: at(2) }), blocked)
  const gap = source.replace("d'8-.", 's8')
  await assert.rejects(span(gap, 'slur', first, third), blocked)
  const sustain = source.replace("c''2 d''2", "c''2\\sustainOn d''2\\sustainOff")
  await assert.rejects(span(sustain, 'pedal', first, next), /Another voice controls the pedal/)
  const held = source.replace("f''4 \\tempo", "f''4\\sustainOn \\tempo").replace("a''4 }", "a''4\\sustainOff }")
  const added = await span(held, 'pedal', first, ordinary)
  await assert.rejects(span(added.source, 'pedal', first, ordinary, { moveEnd: next }), /Another voice controls the pedal/)
  const dynamic = source.replace("d''2", "d''2\\mf")
  await assert.rejects(span(dynamic, 'crescendo', first, next), /Another voice has a dynamic/)
})
