'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')

const solo = (...bars) => emptyScore('empty', 'Zeichen 🎼')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % \\p \\< ' + music).join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')

async function preview(source) {
  const [layout, summary, plain, events] = await Promise.all([
    engrave(source), inspect(source), listEvents(source), listEvents(source, { sourceSpans: true }),
  ])
  assert.deepEqual(events.map(({ sourceSpan, ...event }) => event), plain)
  const index = makeIndex({ ...layout, summary }, events)
  const objects = index.marks.flat()
  const token = m => source.slice(m.start, m.end)
  const signs = event => event.sourceSpan.marks ?? []
  for (const event of index.ordered) {
    let previous = -1
    for (const entry of signs(event)) {
      assert.ok(entry.start >= previous && entry.start < entry.end && entry.end <= source.length)
      previous = entry.start
      if (entry.edge === 'end') {
        if (entry.from) {
          const { bar, index: i, markIndex } = entry.from
          const origin = index.byID.get('n:' + event.stream + '.' + bar + ':' + i)
          assert.ok(objects.some(m => m.event === origin && m.role === entry.role && m.markIndex === markIndex))
          assert.ok(signs(origin).some(m => m.role === entry.role && m.markIndex === markIndex && m.edge === 'start'))
        }
        continue
      }
      const printed = objects.find(m => m.event === event && m.role === entry.role && m.markIndex === entry.markIndex &&
        (entry.headIndex === undefined || entry.headIndex === m.headIndex))
      assert.ok(printed, event.id + ' ' + token(entry))
      if (printed.anchor.line != null) {
        const lines = source.slice(0, entry.start).split('\n')
        assert.deepEqual([printed.anchor.line, printed.anchor.col], [lines.length, [...lines.at(-1)].length], token(entry))
      }
    }
  }
  return { notes: index.ordered, objects, signs, token }
}

test('mark slots stay separate from chord-head numbers and exact UTF-16 offsets include original directions', async () => {
  const source = solo("<cs'!-1~ e'?-3 g'^5>4:32\\p-.^\"dolce 🎼\"<g' cs'>4 d'4^ 3_> e'4^\\fermata ^ \\upbow")
  const { notes, signs, token } = await preview(source)
  const slots = notes.flatMap(signs).map(m => [m.role, m.markIndex, m.headIndex, token(m)])
  assert.deepEqual(slots, [
    ['fingering', 1, 0, '-1'], ['tie', undefined, 0, '~'], ['fingering', 2, 1, '-3'], ['fingering', 3, 2, '^5'],
    ['tremolo', 0, undefined, ':32'], ['dynamic', 4, undefined, '\\p'], ['articulation', 5, undefined, '-.'],
    ['text', 6, undefined, '^"dolce 🎼"'], ['fingering', 0, undefined, '^ 3'], ['articulation', 1, undefined, '_>'],
    ['articulation', 0, undefined, '^\\fermata'], ['articulation', 1, undefined, '^ \\upbow'],
  ])
})

test('a closing dynamic owns the token before its implicit hairpin end, with a different slot for the new opening', async () => {
  const { notes, signs, token } = await preview(solo("c'4\\p\\<(\\( d'4\\f\\>\\) r4\\!\\< f'4)\\p"))
  const rows = notes.flatMap(signs).map(m => [m.role, token(m), m.edge, m.markIndex, !!m.implicit, m.from])
  const from = (index, markIndex) => ({ bar: '1', index, markIndex })
  assert.deepEqual(rows.slice(4), [
    ['dynamic', '\\f', undefined, 0, false, undefined],
    ['hairpin', '\\f', 'end', 0, true, from(0, 1)],
    ['hairpin', '\\>', 'start', 1, false, undefined],
    ['phraseSlur', '\\)', 'end', 2, false, from(0, 3)],
    ['hairpin', '\\!', 'end', 0, false, from(1, 1)],
    ['hairpin', '\\<', 'start', 1, false, undefined],
    ['slur', ')', 'end', 0, false, from(0, 2)],
    ['dynamic', '\\p', undefined, 1, false, undefined],
    ['hairpin', '\\p', 'end', 1, true, from(2, 1)],
  ])
})

test('adjacent line endpoints resolve independently, including read-only slur chains and pedal release glyphs', async () => {
  for (const [role, start, end] of [
    ['slur', '(', ')'], ['phraseSlur', '\\(', '\\)'], ['trillSpan', '\\startTrillSpan', '\\stopTrillSpan'],
    ['pedal', '\\sustainOn', '\\sustainOff'],
  ]) {
    const first = role === 'pedal' ? start : '^ ' + start
    const { notes, signs, token } = await preview(solo("c'4" + first + " d'4" + end + start + " e'4 f'4" + end))
    const marks = notes.flatMap(signs)
    assert.ok(marks.every(m => m.role === role))
    assert.deepEqual(marks.map(m => [m.edge, token(m)]), [
      ['start', first], ['end', end], ['start', start], ['end', end],
    ])
    assert.deepEqual(marks[1].from, { bar: '1', index: 0, markIndex: 0 })
    assert.deepEqual(marks[3].from, { bar: '1', index: 1, markIndex: 1 })
    assert.equal(marks[1].end, marks[2].start)
  }
})

test('cross-bar links keep the correct parallel voice and global indices when the first voice changes rhythm', async () => {
  const source = solo("<< { c''2( d''2 } \\\\ { b4 a4 g2( } >>", "<< { f''1) } \\\\ { e2 d2) } >>")
  const { notes, signs } = await preview(source)
  assert.deepEqual(notes.flatMap(signs).filter(m => m.edge === 'end').map(m => m.from), [
    { bar: '1', index: 0, markIndex: 0 }, { bar: '1', index: 4, markIndex: 0 },
  ])
})

test('single and whole chord ties have one written sign while other printed signs retain their own anchors', async () => {
  const source = solo("c'4_~ c'4 <g' a'>4~ <a' g'>4",
    "\\grace { b16 c' 16 } c'4^\\markup { \\bold \"Cmaj7/E\" } d'4\\glissando e'4\\laissezVibrer f'4\\breathe",
    "<c' e'>2\\arpeggio fs'8[ a'8] af'4\\caesura")
  const { notes, signs, token } = await preview(source)
  const markers = notes.flatMap(signs)
  assert.deepEqual(markers.map(m => [m.role, token(m)]), [
    ['tie', '_~'], ['tie', '~'], ['grace', 'b16'], ['grace', "c' 16"], ['harmony', '^\\markup { \\bold "Cmaj7/E" }'],
    ['glissando', '\\glissando'], ['laissezVibrer', '\\laissezVibrer'], ['breath', '\\breathe'],
    ['arpeggio', '\\arpeggio'], ['beam', '['], ['beam', ']'], ['breath', '\\caesura'],
  ])
  assert.ok(markers.slice(0, 2).every(m => m.headIndex === undefined && m.markIndex === undefined))
})

test('never jump beyond normalized markup by searching for the next similar command', async () => {
  const source = solo("c'4-1-.^\\markup {  \\bold \"Cmaj7/E\"   }\\p d'4\\p e'4 f'4")
  const { notes, signs, token } = await preview(source)
  assert.deepEqual(signs(notes[0]).map(token), ['-1', '-.'])
  assert.deepEqual(signs(notes[1]).map(token), ['\\p'])
  assert.equal(notes[2].sourceSpan.marks, undefined)
})

test('implicit drum marks reserve a native slot without creating a fictitious source token', async () => {
  const source = emptyScore('jazz', 'Percussion').replace('\\drummode { R1 }',
    '\\drummode { hho4\\p-. sn4:32\\f <bassdrum snare>4-> r4 }')
  const { notes, signs, token } = await preview(source)
  assert.deepEqual(notes.flatMap(signs).map(m => [m.markIndex, token(m)]), [
    [1, '\\p'], [2, '-.'], [1, '\\f'], [0, '->'],
  ])
})
