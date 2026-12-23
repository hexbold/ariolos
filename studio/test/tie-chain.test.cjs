'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore } = require('../edit.cjs')
const { emptyScore } = require('../templates.cjs')

const score = (...bars) => emptyScore('empty', 'Etüde 🎼')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + " } % cs'1~ 🎵").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const point = (bar = '1', index = 0, head = 0) => ({ stream: 'melody', bar, index, head })
const edit = (source, where, pitch) => editScore(source, { ...where, action: 'pitch', pitch })

async function ties(source) {
  assert.deepEqual((await check(source)).errors, [])
  return (await engrave(source)).pages[0].anchors.filter(a => a.role === 'tie').map(a => a.a).sort()
}

test('a correction from either end or the middle follows the written pitch across reordered chords and bars', async () => {
  const music = p => score(
    '<' + p + "!_3~ e'~ g'-5>2\\p <e' " + p + '?^2>2~',
    '<' + p + "-1_~ e' a'>2 " + p + '!2-2',
    "cs'1")
  const source = music("cs'")
  const target = music('bf,')
  for (const where of [point(), point('1', 1, 1), point('2'), point('2', 1)]) {
    const result = await edit(source, where, 'bf,')
    assert.deepEqual(result, { source: target, focus: where })
  }
  assert.deepEqual(await ties(target), await ties(source))
})

test('accidental spelling propagates across several bars, while print overrides affect one head only', async () => {
  const source = score("cs'!1~", "cs'1~", "cs'?1")
  const apply = value => editScore(source, { ...point('2'), action: 'accidental', value })
  const result = await apply('enharmonic')
  assert.equal(result.source, score("df'!1~", "df'1~", "df'?1"))
  assert.deepEqual(result.focus, point('2'))
  assert.equal((await apply('natural')).source, score("c'!1~", "c'1~", "c'?1"))
  assert.equal((await apply('force')).source, score("cs'!1~", "cs'!1~", "cs'?1"))
  assert.equal((await apply('cautionary')).source, score("cs'!1~", "cs'?1~", "cs'?1"))
  assert.deepEqual(await ties(result.source), ['n:melody.1:0/t0', 'n:melody.2:0/t0'])
})

test('transposing a tuplet continuation reaches its onset but stops at a repeated attack', async () => {
  const source = score("c'4~ \\tuplet 3/2 { c'8~ c'?8~ c'8 } c'2")
  const where = point('1', 2)
  const result = await editScore(source, { ...where, action: 'transpose', semitones: 1 })
  assert.equal(result.source, score("cs'4~ \\tuplet 3/2 { cs'8~ cs'?8~ cs'8 } c'2"))
  assert.deepEqual(result.focus, where)
  assert.equal((await ties(result.source)).length, 3)
})

test('a unison in two voices stays independent with global event indices restored', async () => {
  const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
  const source = score(voices("c'1~", "c'2~ c'2~"), voices("c'1", "c'2 r2"))
  const where = point('2', 1)
  const result = await edit(source, where, "fs'")
  assert.deepEqual(result.focus, where)
  assert.equal(result.source, score(voices("c'1~", "fs'2~ fs'2~"), voices("c'1", "fs'2 r2")))
  assert.deepEqual(await ties(result.source), await ties(source))
})

test('an untied chord member remains local and a compact chord keeps a following F separate', async () => {
  const source = score("c'4~ <c' e'>4 <c' e'~>4 <c' e'>4")
  assert.equal((await edit(source, point('1', 1, 1), 'a')).source,
    score("c'4~ <c' a>4 <c' e'~>4 <c' e'>4"))
  assert.equal((await edit(source, point('1', 2), 'a')).source,
    score("c'4~ <c' e'>4 <a e'~>4 <c' e'>4"))
  const result = await edit(score("<c'~f>2 <c'f>2"), point(), 'g')
  assert.equal(result.source, score('<g~f>2 <g f>2'))
  assert.equal((await ties(result.source)).length, 1)
})

test('a conflict anywhere in the chain blocks the whole correction in either direction', async () => {
  const source = score("<c'~ e'>4 <d' c'~>4 c'2")
  for (const where of [point(), point('1', 2)]) {
    await assert.rejects(edit(source, where, "d'"), { code: 'invalid_edit' })
  }
  for (const music of [
    "<c'~ e'>2 <c' c'>2", "<c'~ c'>2 c'2", "<c'~ e'>2~ <c' e'>2",
    "c'2~~ c'2", "<c'-6~ e'>2 c'2",
  ]) {
    await assert.rejects(edit(score(music), point('1', 1), "d'"), { code: 'unsupported_edit' })
  }
  for (const music of ["c'2~ r2", "c'4~ s4 c'2", "c'2~ <c'-6 e'>2", "cs'2~ df'2", "c'1~"]) {
    await assert.rejects(edit(score(music), point(), "d'"), { code: 'unsupported_edit' })
  }
})

test('a new sounding unison at any tied head blocks pitch, transposition and accidental edits', async () => {
  const conflict = { code: 'invalid_edit', message: 'This pitch is already in the chord.' }
  const source = score("<c'~ e'>2 <c' gf'>2")
  for (const where of [point(), point('1', 1)]) await assert.rejects(edit(source, where, "fs'"), conflict)
  const middle = score("<f' a'>1~", "<a' gf' f'~>1", "f'1")
  await assert.rejects(editScore(middle, { ...point('3'), action: 'transpose', semitones: 1 }), conflict)
  await assert.rejects(editScore(middle, { ...point(), action: 'accidental', value: 's' }), conflict)
  // B sharp and C meet across a written octave, as do C flat and B.
  await assert.rejects(edit(score("<bs d'~>2 d'2"), point('1', 1), "c'"), conflict)
  await assert.rejects(edit(score("d'2~ <cf' d'>2"), point(), 'b'), conflict)
  await assert.rejects(edit(score("<c' gf'>2~ <gf' c'>2"), point(), "fs'"), conflict)
})

test('a corrected tie has one sounding attack and leaves independent enharmonic heads alone', async () => {
  const { parseMidi } = await import('../renderer/player-midi.js')
  for (const chord of ["gf'", "fs' gf'"]) {
    // The second case already contains a separate F sharp/G flat.
    const source = score("<c'~ e'>2 <c' " + chord + '>2')
    const result = await edit(source, point('1', 1), "f'")
    assert.deepEqual(result.focus, point('1', 1))
    assert.equal(result.source, score("<f'~ e'>2 <f' " + chord + '>2'))
    assert.deepEqual(await ties(result.source), ['n:melody.1:0/t0'])
    const { midi, bar_map } = await playback(result.source)
    const { notes } = parseMidi(midi, bar_map)
    const held = notes.filter(n => n.key === 65)
    assert.equal(held.length, 1)
    assert.equal(held[0].time, 0)
    assert.equal(held[0].end, notes.find(n => n.key === 66).end)
  }
  const repaired = await edit(score("<fs'~ e'>2 <fs' gf'>2"), point(), "f'")
  assert.equal(repaired.source, score("<f'~ e'>2 <f' gf'>2"))
  const free = await edit(score("<e' gf'>1"), point(), "fs'")
  assert.equal(free.source, score("<fs' gf'>1"))
  assert.deepEqual(await ties(free.source), [])
  const octave = await edit(score("c'2~ <c' gf'>2"), point(), "fs''")
  assert.equal(octave.source, score("fs''2~ <fs'' gf'>2"))
})

test('moving an untied neighbour onto a sustained pitch is guarded at either end only', async () => {
  const source = score("<fs'~ e'>1", "<a' fs' g'>1", "<fs' g'>1")
  const conflict = { code: 'invalid_edit', message: 'This pitch is already in the chord.' }
  await assert.rejects(edit(source, point('1', 0, 1), "gf'"), conflict)
  await assert.rejects(edit(source, point('2', 0, 2), "gf'"), conflict)
  const independent = await edit(source, point('2', 0, 2), "bff'")
  assert.equal(independent.source, score("<fs'~ e'>1", "<a' fs' bff'>1", "<fs' g'>1"))
  assert.deepEqual(await ties(independent.source), ['n:melody.1:0/t0'])
  const later = await edit(source, point('3', 0, 1), "gf'")
  assert.equal(later.source, score("<fs'~ e'>1", "<a' fs' g'>1", "<fs' gf'>1"))
})
