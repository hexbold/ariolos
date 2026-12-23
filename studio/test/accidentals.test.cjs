'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { accidental } = require('../accidentals.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parseJSON, withEngine } = require('../engine-process.cjs')

const edit = (pitch, value, suffix = '', key) => accidental({ pitch, suffix, key }, { action: 'accidental', value })
const spell = (pitch, key) => edit(pitch, 'enharmonic', '', key).pitch
const token = ({ pitch, suffix }) => pitch + suffix
const score = music => emptyScore('empty', 'Enharmonics').replace('R1', music)

async function rendered(source) {
  const result = await check(source)
  assert.deepEqual(result.errors, [])
  assert.equal(result.engravable, true)
  const { model } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(source))))
  const { pages } = await engrave(source)
  const signs = new Map()
  for (const [, glyph, id] of pages[0].svg.matchAll(/<use href="#([^"]+)"[^>]*data-role="accidental" data-a="([^"]+)"/g)) {
    if (!signs.has(id)) signs.set(id, [])
    signs.get(id).push(glyph)
  }
  return { items: model.measures[0].bars.melody.items, glyphs: (event, head = 0) => signs.get('n:melody.1:' + event + '/h' + head) || [] }
}

test('enharmonics cross octave boundaries and resolve single accidentals in both directions', async () => {
  for (const [a, b] of [
    ["cs'", "df'"], ['ds,', 'ef,'], ["fs''", "gf''"], ['gs', 'af'], ["as'", "bf'"],
    ['bs', "c'"], ["bs'", "c''"], ['bs,,', 'c,'], ["cf'", 'b'], ['cf', 'b,'],
    ["es'", "f'"], ['ff,', 'e,'],
  ]) {
    assert.deepEqual(edit(a, 'enharmonic', '?'), { pitch: b, suffix: '?' })
    assert.deepEqual(edit(b, 'enharmonic', '!'), { pitch: a, suffix: '!' })
  }
  const original = ['bs', "cf'", "es'", "ff'"]
  const quarters = notes => score(notes.map(p => p + '4').join(' '))
  const before = quarters(original)
  const after = quarters(original.map(p => spell(p)))
  const { items } = await rendered(after)
  assert.deepEqual(items.map(i => i.pitch.octave), [4, 3, 4, 4])
  assert.deepEqual(items.map(i => i.pitch.step), ['c', 'b', 'f', 'e'])
  assert.deepEqual((await playback(before)).midi, (await playback(after)).midi)
})

test('every natural, sharp, flat and double alteration has a distinct equal-sounding spelling', async () => {
  const { unpack } = await import('../renderer/notation.js')
  const sharp = { tonic: { step: 'd', alter: 0 }, mode: 'major' }
  const flat = { tonic: { step: 'd', alter: 0 }, mode: 'minor' }
  for (const step of 'cdefgab') for (const sign of ['ff', 'f', '', 's', 'ss']) {
    for (const octave of [',,,', '', "'", "''"]) for (const key of [undefined, sharp, flat]) {
      const pitch = step + sign + octave
      const next = spell(pitch, key)
      assert.notEqual(next[0], step)
      assert.equal(unpack(next).midi, unpack(pitch).midi, pitch + ' → ' + next)
    }
  }
  assert.equal(spell("d'", sharp), "css'")
  assert.equal(spell("d'", flat), "eff'")
  assert.equal(spell('bss'), "cs'")
  assert.equal(spell('bss', flat), "df'")
  assert.equal(spell("cff'", sharp), 'as')
  assert.equal(spell("cff'", flat), 'bf')
  assert.equal(spell("fff'", sharp), "ds'")
  assert.equal(spell("fff'", flat), "ef'")
})

test('absolute accidental values replace the old sign but retain letter, octave and printed suffix', async () => {
  for (const [value, expected] of [['ff', 'fff,,'], ['f', 'ff,,'], ['natural', 'f,,'], ['s', 'fs,,'], ['ss', 'fss,,']]) {
    assert.deepEqual(edit('fs,,', value, '?'), { pitch: expected, suffix: '?' })
    assert.deepEqual(edit(expected, value, '!'), { pitch: expected, suffix: '!' })
  }
  const heads = ['ff', 'f', 'natural', 's', 'ss'].map(v => token(edit("cs'", v, '!')))
  const { items, glyphs } = await rendered(score(heads.map(h => h + '8').join(' ') + ' r8 r4'))
  assert.deepEqual(items.slice(0, 5).map(i => i.pitch.alter), [-2, -1, 0, 1, 2])
  assert.equal(new Set(heads.map((_, n) => glyphs(n)[0])).size, 5)
  for (let i = 0; i < heads.length; i++) assert.equal(glyphs(i).length, 1)
})

test('auto, force and cautionary affect only the targeted chord head and its printed glyphs', async () => {
  const forced = edit("e'", 'force', '?')
  const cautionary = accidental(forced, { action: 'accidental', value: 'cautionary' })
  const automatic = accidental(cautionary, { action: 'accidental', value: 'auto' })
  assert.equal(token(forced), "e'!")
  assert.equal(token(cautionary), "e'?")
  assert.equal(token(automatic), "e'")
  const sequence = [automatic, forced, cautionary, automatic]
  const music = sequence.map(head => "<c' " + token(head) + " g'>4").join(' ')
  const { items, glyphs } = await rendered(score(music))
  assert.deepEqual(items.map(i => i.notes[1].accidental), [undefined, 'force', 'cautionary', undefined])
  for (const i of sequence.keys()) {
    assert.equal(items[i].notes[0].accidental, undefined)
    assert.equal(items[i].notes[2].accidental, undefined)
    assert.deepEqual(glyphs(i, 0), [])
    assert.deepEqual(glyphs(i, 2), [])
  }
  assert.deepEqual(sequence.map((_, i) => glyphs(i, 1).length), [0, 1, 3, 0])
  assert.equal(glyphs(2, 1)[1], glyphs(1, 1)[0])
  assert.notEqual(glyphs(2, 1)[0], glyphs(2, 1)[2])
  assert.deepEqual((await playback(score(music))).midi, (await playback(score(music.replace(/[!?]/g, '')))).midi)
})

test('reject rests, malformed absolute pitches, embedded suffixes and unknown commands', () => {
  for (const pitch of [undefined, null, 60, '', 'r', 's', 'Cs', 'csss', 'cfs', "d',", "c'?", "e'4", 'f\\p', 'g a'])
    assert.throws(() => edit(pitch, 'enharmonic'), { code: 'invalid_edit' })
  for (const suffix of ['!?', '?4', '!!', false, null])
    assert.throws(() => edit("c'", 'auto', suffix), { code: 'invalid_edit' })
  for (const value of ['constructor', '__proto__', 'sharp', '', null, 1])
    assert.throws(() => edit("c'", value), { code: 'invalid_edit' })
  assert.throws(() => accidental({ pitch: "c'" }, { action: 'pitch', value: 's' }), { code: 'invalid_edit' })
})
