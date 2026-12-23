'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { withEngine, parseJSON } = require('../engine-process.cjs')
const { check, engrave } = require('../engine.cjs')
const { parseVerse, writtenVerse, displayVerse, validSyllable, useSyllableKey } = require('../renderer/lyric-entry.js')

function roundTrip(items) {
  for (const format of [writtenVerse, displayVerse]) {
    const text = format(items)
    assert.deepEqual(parseVerse(text), items)
    assert.equal(format(parseVerse(text)), text)
  }
}

test('ordinary syllable entry and explicit separators describe the same verse', () => {
  const expected = [
    { value: 'Gu', hyphen: true }, { value: 'ten' },
    { value: 'Mor', hyphen: true }, { value: 'gen' }, { value: '' }, { value: 'Welt!' },
  ]
  for (const input of ['Gu-ten Mor-gen _ Welt!', 'Gu -- ten Mor -- gen _ Welt!',
    ' Gu- ten    Mor - gen _ Welt! ', 'Gu--ten Mor-gen _ Welt!']) {
    assert.deepEqual(parseVerse(input), expected)
  }
  assert.equal(displayVerse(expected), 'Gu-ten Mor-gen _ Welt!')
  assert.equal(writtenVerse(expected), 'Gu -- ten Mor -- gen _ Welt!')
  roundTrip(expected)
  roundTrip([])
  assert.deepEqual(parseVerse('   '), [])
})

test('extenders and hyphens modify the previous syllable while each skip occupies a separate note', () => {
  const items = parseVerse('Glo-ri-a __ _ _ in ex-cel-sis!')
  assert.deepEqual(items, [
    { value: 'Glo', hyphen: true }, { value: 'ri', hyphen: true }, { value: 'a', extender: true },
    { value: '' }, { value: '' }, { value: 'in' },
    { value: 'ex', hyphen: true }, { value: 'cel', hyphen: true }, { value: 'sis!' },
  ])
  assert.equal(writtenVerse(items), 'Glo -- ri -- a __ _ _ in ex -- cel -- sis!')
  roundTrip(items)
  roundTrip([{ value: '' }, { value: 'Lie', hyphen: true }, { value: '' }, { value: 'be' }])
})

test('quotes protect literal connectors, multiple words at one note, punctuation and numeric suffixes', () => {
  const items = parseVerse('"non-stop" "zwei  Worte" "__" "_" "--" C4 2026')
  assert.deepEqual(items.map(i => i.value), ['non-stop', 'zwei  Worte', '__', '_', '--', 'C4', '2026'])
  assert.equal(writtenVerse(items), '"non-stop" "zwei  Worte" "__" "_" "--" "C4" "2026"')
  roundTrip(items)
  roundTrip([{ value: 'l’amour,', hyphen: true }, { value: 'jour-née', hyphen: true }, { value: 'la la' }])
  roundTrip(parseVerse("O’er l'or, cœur! Mai-grün, dé-jà. 草-原 אהבה حُبّ 👩‍🎤"))
  assert.equal(writtenVerse(parseVerse("D'rum singt, l’oiseau!")), "D'rum singt, l’oiseau!")
})

function lyricScore(items, music) {
  return emptyScore('empty', 'Verse')
    .replace('R1', music)
    .replace('melody = {', 'verseOne = \\lyricmode { ' + writtenVerse(items) + ' }\n\nmelody = {')
    .replace('  \\new Staff \\with { midiInstrument = "acoustic grand" } \\melody', [
      '  <<', '    \\new Staff \\with { midiInstrument = "acoustic grand" } << \\new Voice = "song" \\melody >>',
      '    \\new Lyrics \\lyricsto "song" \\verseOne', '  >>',
    ].join('\n'))
}

test('written lyrics preserve the eight native slots through parsing and engraving', async () => {
  const input = 'Gu-ten "zwei Worte" _ "non-stop" __ l’or, C4 Welt!'
  const source = lyricScore(parseVerse(input), "c'8 d'8 e'8 f'8 g'8 a'8 b'8 c''8")
  const { model } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(source))))
  const native = model.tail.find(assignment => assignment.name === 'verseOne').value.items
  assert.deepEqual(native, [
    { text: 'Gu', hyphen: true }, { text: 'ten' }, { text: '"zwei Worte"' }, { skip: true },
    { text: '"non-stop"', extender: true }, { text: 'l’or,' }, { text: '"C4"' }, { text: 'Welt!' },
  ])
  const { errors, warnings } = await check(source)
  assert.deepEqual(errors, [])
  assert.deepEqual(warnings, [])
  // The text runs for two words share one anchor. The skip consumes
  // a note in the parsed verse but has no printed syllable number.
  const { svg } = (await engrave(source)).pages[0]
  const runs = svg.matchAll(/data-role="lyric" data-a="l:0:(\d+)" aria-label="([^"]+)"/g)
  assert.deepEqual(Array.from(runs, m => [Number(m[1]), m[2]]), [
    [0, 'Gu'], [1, 'ten'], [2, 'zwei'], [2, 'Worte'], [3, 'non-stop'], [4, 'l’or,'], [5, 'C4'], [6, 'Welt!'],
  ])
})

test('one underscore reserves the next note; repeating it reaches one more note without moving existing words', () => {
  const original = Object.freeze(parseVerse('Ah _ _ _').map(Object.freeze))
  const first = useSyllableKey(original, 0, '_')
  assert.equal(first.pos, 2)
  assert.equal(writtenVerse(first.items.with(first.pos, { value: 'loo' })), 'Ah __ _ loo _')
  const second = useSyllableKey(first.items, first.pos, '_')
  assert.equal(second.pos, 3)
  assert.equal(writtenVerse(second.items.with(second.pos, { value: 'loo' })), 'Ah __ _ _ loo')
  assert.equal(writtenVerse(original), 'Ah _ _ _')

  const occupied = parseVerse('Ah Fol-ge')
  const blocked = useSyllableKey(occupied, 0, '_')
  assert.equal(blocked.pos, 0)
  assert.equal(blocked.items, occupied)
  assert.equal(writtenVerse(occupied), 'Ah Fol -- ge')
  const beforeWord = useSyllableKey(parseVerse('Ah _ Fol-ge'), 0, '_')
  assert.equal(beforeWord.pos, 2)
  assert.equal(writtenVerse(beforeWord.items), 'Ah __ _ Fol -- ge')
})

test('space, hyphen and extender retain the fixed slot count and stop at the last note', () => {
  const syllables = parseVerse('Gu ten _')
  assert.deepEqual(useSyllableKey(syllables, 0, ' '), { items: syllables, pos: 1 })
  const split = useSyllableKey(syllables, 0, '-')
  assert.deepEqual(split, { items: parseVerse('Gu-ten _'), pos: 1 })
  const last = useSyllableKey(split.items, split.pos, '_')
  assert.deepEqual(last, { items: parseVerse('Gu-ten __ _'), pos: 2 })
  for (const key of [' ', '-', '_']) {
    assert.deepEqual(useSyllableKey(last.items, last.pos, key), last)
    assert.equal(useSyllableKey(syllables, 1, key).items.length, syllables.length)
    const full = parseVerse('Am End')
    assert.deepEqual(useSyllableKey(full, 1, key), { items: full, pos: 1 })
    const blanks = parseVerse('_ _ _')
    assert.deepEqual(useSyllableKey(blanks, 0, key), { items: blanks, pos: 1 })
  }
  const extended = useSyllableKey(parseVerse('Ah -- _ loo'), 1, '_')
  assert.deepEqual(extended, { items: parseVerse('Ah __ _ loo'), pos: 2 })
  assert.deepEqual(useSyllableKey(extended.items, 0, '-'), { items: parseVerse('Ah -- _ loo'), pos: 1 })
})

test('the engraved extender ends at the last skipped note or a tied or slurred continuation', async () => {
  const music = "c'4 d'4 e'4 f'4"
  const first = useSyllableKey(parseVerse('Ah _ _ _'), 0, '_')
  const second = useSyllableKey(first.items, first.pos, '_')
  for (const [notes, items, end] of [
    [music, first.items.with(first.pos, { value: 'loo' }), 1],
    [music, second.items.with(second.pos, { value: 'loo' }), 2],
    [music, useSyllableKey(parseVerse('_ _ Ah _'), 2, '_').items, 3],
    [music, parseVerse('Ah __ loo _ _'), null],
    [music, parseVerse('_ _ _ Ah __'), null],
    ["c'4( d'4) e'4 f'4", parseVerse('Ah __ loo _'), 1],
    ["c'4~ c'4 e'4 f'4", parseVerse('Ah __ loo _'), 1],
  ]) {
    const source = lyricScore(items, notes)
    const { errors, warnings } = await check(source)
    assert.deepEqual(errors, [])
    assert.deepEqual(warnings, [])
    const { anchors } = (await engrave(source)).pages[0]
    const line = anchors.find(a => a.a === 'l:0:0/extender')
    if (end === null) {
      assert.equal(line, undefined)
    } else {
      const head = anchors.find(a => a.a === 'n:melody.1:' + end + '/h0')
      assert.ok(line && head)
      assert.ok(Math.abs((line.left + line.width) - (head.left + head.width)) < 0.0001)
    }
  }
})

test('reject malformed connectors, unterminated quotes, controls, commands and invalid direct edits', () => {
  for (const raw of ['-- la', '__', 'a __ -- b', 'a -- __', 'a --- b', '_ __', '_ - la',
    'la __ __', 'a "b', '"ab"c', 'a"b"', '"a""b"', '"a"__', '""', '"   "', 5, null, undefined])
    assert.throws(() => parseVerse(raw))
  for (const value of ['\\markup', '\\', '{', '}', 'A|B', '<b>', '##f', '$value', '%comment',
    'foo\nbar', 'x\ry', 'a\0b', '\t', '\u202e', '\u2067', '\ud800', '\u2028', '\u200b']) {
    assert.equal(validSyllable(value), false)
    assert.throws(() => parseVerse(value))
    assert.throws(() => parseVerse('"' + value + '"'))
    assert.throws(() => writtenVerse([{ value }]))
    assert.throws(() => displayVerse([{ value }]))
  }
  for (const value of [null, 3, 'a"b', '   ', '\u200d']) assert.equal(validSyllable(value), false)
  for (const item of [null, {}, { value: '', hyphen: true }, { value: 'la', hyphen: true, extender: true },
    { value: 'la', extender: 'yes' }]) assert.throws(() => writtenVerse([item]))
})

test('bounds count Unicode code points and syllable slots, including the expanded score spelling', () => {
  assert.equal(validSyllable(''), true)
  assert.equal(validSyllable('🎵'.repeat(80)), true)
  assert.equal(validSyllable('🎵'.repeat(81)), false)
  assert.throws(() => parseVerse('x'.repeat(81)))
  const verse = Array(256).fill('𐐷'.repeat(63)).join(' ') + 'a'
  assert.equal(Array.from(verse).length, 16384)
  roundTrip(parseVerse(verse))
  assert.throws(() => parseVerse(verse + 'a'))
  const many = Array(4096).fill('a').join(' ')
  assert.equal(parseVerse(many).length, 4096)
  assert.throws(() => parseVerse(many + ' a'))
  assert.throws(() => writtenVerse(Array(4097).fill({ value: '' })))
  assert.throws(() => writtenVerse(parseVerse(Array(4096).fill('a').join('-'))))
})
