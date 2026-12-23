'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { inspect, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { harmonySlot, editHarmony } = require('../harmony.cjs')
const { makeIndex } = require('../renderer/notation.js')

const symbol = value => '^\\markup { \\bold "' + value + '" }'
const mark = value => ({ kind: 'markup', dir: 'up', lily: symbol(value).slice(1) })
const score = (...bars) => emptyScore('empty', 'Akkorde')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % 🎼 ' + symbol('G7')).join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = { stream: 'melody', bar: '1', index: 0, head: 0 }
const edit = (source, change) => editScore(source, { ...point, action: 'harmony', ...change })

async function printed(source) {
  const [summary, { pages, warnings }, events] = await Promise.all([
    inspect(source), engrave(source), listEvents(source),
  ])
  assert.deepEqual(warnings.filter(w => w.code === 'text.missing'), [])
  const index = makeIndex({ pages, summary }, events)
  const marks = index.marks.flat().filter(m => m.role === 'harmony')
  for (const { anchor, value, editable } of marks) {
    assert.ok(editable && anchor.width > 0 && anchor.height > 0)
    assert.equal(anchor.role, 'text')
    assert.ok(source.split('\n')[anchor.line - 1].startsWith(symbol(value), anchor.col))
  }
  return marks
}

test('only canonical bold chord labels above the staff become chord symbols', () => {
  const chord = mark('Cmaj7/E')
  assert.deepEqual(harmonySlot(chord), {
    kind: 'harmony', root: 'C', quality: 'maj7', bass: 'E', value: 'Cmaj7/E',
  })
  for (const candidate of [null, {}, ...['down', 'neutral', undefined].map(dir => ({ ...chord, dir })),
    { ...chord, kind: 'text' }, { ...chord, lily: '\\markup { \\italic "Cmaj7/E" }' },
    { ...chord, lily: chord.lily + ' ' }, { ...chord, lily: chord.lily.replace(' }', '  }') },
    ...['', 'dolce', 'bb', 'NC', 'C♯7', 'C7 / E', 'C" \\italic "F', 'C\n'].map(mark)])
    assert.equal(harmonySlot(candidate), null)
})

test('a chord symbol has its own native anchor, survives replacement and leaves sound and other marks intact', async () => {
  const music = "<c'-1 g'>4-.\\p^\"dolce\"_\"rit.\"-\"meno\"^\\markup { feroce } d'4 r2"
  const source = score(music)
  const value = 'F#7(b9)/C#'
  const result = await edit(source, { head: 1, value: 'F♯7(♭9)/C♯' })
  assert.deepEqual(result.focus, { ...point, head: 1 })
  assert.equal(result.source, score(music.replace('>4', '>4' + symbol(value))))
  const marks = await printed(result.source)
  assert.equal(marks.length, 1)
  const chord = marks[0]
  assert.equal(chord.markIndex, 1)
  assert.equal(chord.anchor.a, 'n:melody.1:0/m1')
  assert.deepEqual(chord.event.postMarks[1], { kind: 'harmony', root: 'F#', quality: '7(b9)', bass: 'C#', value })
  assert.deepEqual((await playback(result.source)).midi, (await playback(source)).midi)
  await assert.rejects(edit(result.source, { action: 'text', value: '', markIndex: 1 }), { code: 'invalid_edit' })
  const changed = await edit(result.source, { value: 'B♭13', markIndex: 1 })
  assert.equal(changed.source, score(music.replace('>4', '>4' + symbol('Bb13'))))
  assert.equal((await printed(changed.source))[0].value, 'Bb13')
  assert.equal((await edit(changed.source, { value: '', markIndex: 1 })).source, source)
})

test('plain text, custom markup and chord-like labels below the staff stay independent', async () => {
  const music = "c'4^\"Cmaj7/E\"^\\markup { \\italic \"C\" }^\\markup { \\bold \"dolce\" }_\\markup { \\bold \"C7\" } r2."
  const source = score(music)
  assert.equal((await printed(source)).length, 0)
  for (let markIndex = 0; markIndex < 4; markIndex++)
    await assert.rejects(edit(source, { value: 'G7', markIndex }), { code: 'invalid_edit' })
  const inserted = await edit(source, { value: 'Cmaj7/E' })
  assert.equal((await printed(inserted.source)).length, 1)
  assert.equal((await edit(inserted.source, { value: '', markIndex: 0 })).source, source)
})

test('transpose changes root and slash bass together, preserving quality, pitch and source outside the label', async () => {
  const music = "c'4\\p" + symbol('C6/9/E') + " d'4 r2"
  for (const [semitones, preferFlats, value] of [[1, true, 'Db6/9/F'], [1, false, 'C#6/9/F'],
    [-2, true, 'Bb6/9/D'], [12, false, 'C6/9/E']]) {
    const result = await edit(score(music), { markIndex: 1, semitones, preferFlats })
    assert.equal(result.source, score(music.replace('C6/9/E', value)))
    assert.deepEqual(result.focus, point)
  }
  const rest = await edit(score('R1'), { value: 'NC' })
  assert.equal(rest.source, score('R1' + symbol('N.C.')))
  assert.equal((await printed(rest.source))[0].value, 'N.C.')
  assert.equal((await edit(rest.source, { markIndex: 0, semitones: 2 })).source, rest.source)
})

test('move to a rest or earlier bar preserves command boundaries and stays on the new native mark', async () => {
  const source = score('R1', "c'4\\p" + symbol('D7') + "d'4 r2")
  const to = { ...point, bar: '2', index: 2 }
  const moved = await edit(source, { bar: '2', markIndex: 1, to })
  assert.deepEqual(moved.focus, to)
  assert.equal(moved.source, score('R1', "c'4\\p d'4 r2" + symbol('D7')))
  assert.equal((await printed(moved.source))[0].anchor.a, 'n:melody.2:2/m0')
  const back = await edit(moved.source, { ...to, markIndex: 0, to: point })
  assert.deepEqual(back.focus, point)
  assert.equal(back.source, score('R1' + symbol('D7'), "c'4\\p d'4 r2"))
  assert.equal((await edit(back.source, { markIndex: 0, to: point })).source, back.source)
})

test('parallel voices keep global indices on transfer and reject crossing a staff or a missing branch', async () => {
  const first = "<< { c'1 } \\\\ { b2" + symbol('G7') + ' r2 } >>'
  const second = "<< { d'2 e'2 } \\\\ { r4 f2. } >>"
  const to = { ...point, bar: '2', index: 2 }
  const change = { index: 1, markIndex: 0, to }
  const moved = await edit(score(first, second), change)
  assert.deepEqual(moved.focus, to)
  assert.equal(moved.source, score(first.replace(symbol('G7'), ''), second.replace('r4', 'r4' + symbol('G7'))))
  const [chord] = await printed(moved.source)
  assert.equal(chord.anchor.a, 'n:melody.2:2/m0')
  assert.equal(chord.event.voice, 2)
  await assert.rejects(edit(score(first, second), { ...change, to: { ...to, index: 0 } }), { code: 'unsupported_edit' })
  await assert.rejects(edit(score(first, 'R1', second), { ...change, to: { ...to, bar: '3' } }), { code: 'unsupported_edit' })
  const upper = score("<< { c'1" + symbol('C') + ' } \\\\ { r1 } >>', 'R1')
  await assert.rejects(edit(upper, { markIndex: 0, to: { ...point, bar: '2' } }), { code: 'unsupported_edit' })
  await assert.rejects(edit(upper, { markIndex: 0, to: { ...point, stream: 'other' } }), { code: 'invalid_edit' })
})

test('a change of duration, tuplet notation and grace anchors retain the symbol on the correct note', async () => {
  const value = 'Cmaj7/E', token = symbol(value)
  const changed = await edit(score("c'4" + token + ' r2.'), { action: 'duration', duration: '2' })
  assert.equal(changed.source, score("c'2" + token + ' r2'))
  assert.equal((await printed(changed.source))[0].value, value)
  for (const [music, engravingIndex] of [["\\tuplet 3/2 { c'8 d'8 e'8 } r2.", 0], ["\\grace { d'16 } c'4~ c'4 r2", 1]]) {
    const source = score(music)
    const inserted = await edit(source, { value })
    const [chord] = await printed(inserted.source)
    assert.equal(chord.anchor.a, 'n:melody.1:' + engravingIndex + '/m0')
    assert.equal(chord.event.index, 0)
    assert.equal((await edit(inserted.source, { markIndex: 0, value: '' })).source, source)
  }
})

test('ambiguous and malformed edits cannot overwrite an existing chord or insert arbitrary markup', async () => {
  const source = score("c'2" + symbol('C') + ' r2' + symbol('G7'))
  const occupied = { code: 'unsupported_edit', message: 'This position already has a chord symbol.' }
  await assert.rejects(edit(source, { value: 'D' }), occupied)
  await assert.rejects(edit(source, { markIndex: 0, to: { ...point, index: 1 } }), occupied)
  const two = score("c'1" + symbol('C') + symbol('F'))
  await assert.rejects(edit(two, { markIndex: 1, value: '' }), { code: 'unsupported_edit' })
  for (const change of [{ value: '' }, { semitones: 1 }, { to: point }, { value: 'C', markIndex: 1 },
    { markIndex: 0, semitones: 0.5 }, { markIndex: 0, semitones: 1, preferFlats: 1 },
    { markIndex: 0, value: 'C', semitones: 1 }, { markIndex: 0, value: '', to: point },
    { markIndex: 0, to: null }, { markIndex: 0, to: { ...point, head: 1 } },
    { markIndex: 0, value: 'C', direction: 'down' }])
    await assert.rejects(edit(source, change), { code: 'invalid_edit' })
  for (const value of ['C" } \\markup { "D', 'C\n', 'C\\p', 'C% text', 'dolce', {}, null])
    await assert.rejects(edit(source, { markIndex: 0, value }), { code: 'invalid_edit' })
})

test('the native locator must match the complete original token before a replacement', async () => {
  // parse --full folds whitespace in markup, while score.ly keeps it.
  const spaced = score("c'1^\\markup {  \\bold \"C7\" }")
  await assert.rejects(edit(spaced, { markIndex: 0, value: 'D' }), { code: 'unsupported_edit' })
  const chord = mark('C')
  const event = { end: 2, post: [chord], slots: [chord] }
  const change = { action: 'harmony', value: '', markIndex: 0 }
  for (const token of [symbol('D'), symbol('C').replace('^', '_'), symbol('C').slice(0, -1), symbol('C') + '\\p']) {
    const marks = () => ({ start: 2, end: 2 + token.length, token })
    assert.throws(() => editHarmony({ source: 'c1' + token, event, change, marks }), { code: 'unsupported_edit' })
  }
})
