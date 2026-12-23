'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { previewEdit } = require('../session.cjs')

function piano(upper, lower = []) {
  const defs = upper.map((music, i) => 'upper.' + (i + 1) + ' = { ' + music + ' } % 🎵 \\p -.\n' +
    'lower.' + (i + 1) + ' = { ' + (lower[i] || 'R1') + ' }').join('\n')
  let score = emptyScore('piano', 'Étude 🎼').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score.replaceAll('\n', '\r\n')
}

const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const at = (index = 0, markIndex = 0, bar = '1', stream = 'upper') => ({ stream, bar, index, markIndex })
const batch = (role, from, value, ...targets) => ({ action: 'batchMarks', role, from, value, targets })

// Use the same native anchors as a graphical selection. /mN counts signs
// on one event. The printed event number can include preceding grace notes.
async function printed(source, role, value) {
  assert.deepEqual((await check(source)).errors, [])
  const { makeIndex } = await import('../renderer/notation.js')
  const [{ pages }, summary, events] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  return makeIndex({ pages, summary }, events).marks.flat()
    .filter(m => m.editable && m.role === role && m.value === value)
    .map(({ event, markIndex }) => at(event.index, markIndex, event.bar, event.stream))
}

test('one dynamic edit spans staves and changing voice offsets, preserving omitted signs, comments and rests', async () => {
  const piece = value => piano([voices("g'2\\" + value + " f'2", 'r2 c4\\' + value + ' d4'),
    voices("a'1", 'c4\\' + value + ' r2.')], ['c1\\p', 'r4\\' + value + ' d2.'])
  const source = piece('p')
  const printedP = await printed(source, 'dynamic', 'p')
  const targets = printedP.filter(p => p.stream !== 'lower' || p.bar !== '1').reverse()
  assert.equal(targets.length, 4)
  const request = batch('dynamic', 'p', 'mf', ...targets)
  const result = await previewEdit(source, request)
  assert.equal(result.source, piece('mf'))
  const { stream, bar, index } = targets[0]
  assert.deepEqual(result.focus, { stream, bar, index, head: 0 })
  assert.deepEqual(await editScore(source, request), result)
  assert.deepEqual(await printed(result.source, 'dynamic', 'p'), [at(0, 0, '1', 'lower')])
  assert.equal((await printed(result.source, 'dynamic', 'mf')).length, 4)
  assert.notDeepEqual((await playback(result.source)).midi, (await playback(source)).midi)
})

test('articulations retain direction, neighbouring text, tremolo, grace notes and tuplet membership', async () => {
  const source = piano(["\\grace { c'16 d'16 } e'4:32-1-.^\"😽\"\\p \\tuplet 3/2 { g'8^ . a'8 b'8-. } c''2_."])
  const targets = await printed(source, 'articulation', '-.')
  assert.deepEqual(targets.sort((a, b) => a.index - b.index), [at(0, 2), at(1), at(3), at(4)])
  const sign = await editScore(source, batch('articulation', '-.', '\\trill', ...targets))
  assert.equal(sign.source, piano(["\\grace { c'16 d'16 } e'4:32-1-\\trill^\"😽\"\\p " +
    "\\tuplet 3/2 { g'8^ \\trill a'8 b'8-\\trill } c''2_\\trill"]))
  const trills = await printed(sign.source, 'articulation', '\\trill')
  assert.equal(trills.length, 4)
  const back = await editScore(sign.source, batch('articulation', '\\trill', '-.', ...trills))
  assert.equal(back.source, source)
})

test('head and whole-event digits use independent slots, preserving tie order, spaces and compact chord boundaries', async () => {
  const original = piano(["<c'-1 g'!^ 1>4:32-1 c'4^ 1 d'4_ 1 e'4"])
  const digits = await printed(original, 'fingering', '1')
  assert.equal(digits.length, 5)
  const result = await editScore(original, batch('fingering', '1', '0', at(0, 2), at(0, 3), at(1), at(2)))
  assert.equal(result.source, piano(["<c'-1 g'!^ 0>4:32-0 c'4^ 0 d'4_ 0 e'4"]))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 0, head: 1 })
  assert.equal((await printed(result.source, 'fingering', '0')).length, 4)
  const compact = piano(["<c-1f-1>4-1 <c'-1~ e'!-2>4 <c' f'>4 g'4-1"])
  const remove = batch('fingering', '1', '', ...await printed(compact, 'fingering', '1'))
  const cleared = await previewEdit(compact, remove)
  assert.equal(cleared.source, piano(["<c f>4 <c'~ e'!-2>4 <c' f'>4 g'4"]))
  assert.deepEqual((await playback(cleared.source)).midi, (await playback(compact)).midi)
})

test('deleting neighbouring signs preserves command boundaries and a single exact slot stays independent', async () => {
  const source = piano(["c'4\\p-.-.d'4 e'4 f'4"])
  const edit = (value, ...where) => previewEdit(source, batch('articulation', '-.', value, ...where))
  assert.equal((await edit('', at(0, 2), at(0, 1))).source, piano(["c'4\\p d'4 e'4 f'4"]))
  assert.equal((await edit('\\trill', at(0, 2))).source, piano(["c'4\\p-.-\\trill d'4 e'4 f'4"]))
  await assert.rejects(edit('->', at(0, 1), at(0, 2)), /already exists/)
  const conflict = piano(["c'4-. d'4-.-> e'2"])
  await assert.rejects(editScore(conflict, batch('articulation', '-.', '->', at(), at(1))), /already exists/)
})

test('implicit hairpin endings cannot disappear when the voice changes global index across bars', async () => {
  const source = piano([voices("c'2 d'2", 'g2\\< f2'), voices("a'4 b'4 c''2", 'e1\\p')], ['c1\\p'])
  const targets = [at(0, 0, '1', 'lower'), at(3, 0, '2')]
  await assert.rejects(editScore(source, batch('dynamic', 'p', '', ...targets)), /hairpin/)
  const changed = await previewEdit(source, batch('dynamic', 'p', 'f', ...targets))
  assert.equal(changed.source, source.replace('e1\\p', 'e1\\f').replace('c1\\p', 'c1\\f'))
  const explicit = piano(["c'4\\< d'4 e'4\\!\\p f'4\\p"])
  const result = await previewEdit(explicit, batch('dynamic', 'p', '', at(2, 1), at(3)))
  assert.equal(result.source, piano(["c'4\\< d'4 e'4\\! f'4"]))
})

test('deleting a dynamic on a rest cannot cut a parallel hairpin in playback', async () => {
  for (const reversed of [false, true]) {
    const piece = (end, mark) => {
      const line = "r4 r4" + mark + " d'4 e'4"
      const swell = end ? 'a4\\< b4\\! c4 d4' : 'a4\\< b4 c4 d4\\!'
      return piano([reversed ? voices(swell, line) : voices(line, swell)])
    }
    const source = piece('', '\\p')
    const targets = await printed(source, 'dynamic', 'p')
    assert.deepEqual(targets, [at(reversed ? 5 : 1)])
    assert.notDeepEqual((await playback(source)).midi, (await playback(piece('', ''))).midi)
    const remove = batch('dynamic', 'p', '', ...targets)
    await assert.rejects(editScore(source, remove), /Removing this dynamic would change a hairpin/)
    const result = await previewEdit(piece('\\!', '\\p'), remove)
    assert.equal(result.source, piece('\\!', ''))
  }
})

test('a single printed dynamic shared by simultaneous voices cannot conceal an unselected source sign', async () => {
  const piece = value => piano([voices("g'2\\" + value + " f'2\\mp", 'c4\\' + value + ' d4 e2\\mp')])
  const source = piece('p')
  const targets = await printed(source, 'dynamic', 'p')
  assert.deepEqual(targets, [at()])
  for (const value of ['mf', ''])
    await assert.rejects(editScore(source, batch('dynamic', 'p', value, ...targets)), /Another voice/)
  const all = await previewEdit(source, batch('dynamic', 'p', 'mf', at(), at(2)))
  assert.equal(all.source, piece('mf'))
  assert.equal((await printed(all.source, 'dynamic', 'mf')).length, 1)
  for (const hidden of ['s1\\p', 'r1\\p', 'c1\\f']) {
    const parallel = piano([voices("g'1\\p", hidden)])
    await assert.rejects(editScore(parallel, batch('dynamic', 'p', 'ff', at())), /Another voice/)
  }
})

test('one shared dynamic at a fractional tuplet beat needs both independently grouped source signs', async () => {
  const piece = (value, before = '') => piano([voices(
    "\\tuplet 3/2 { c'8 d'8 e'8 f'8 g'8" + before + " a'8" + value + " } b'2",
    "g4 \\tuplet 3/2 { g8 a8 b8" + value + " } c'2")])
  const source = piece('\\p')
  assert.deepEqual(await printed(source, 'dynamic', 'p'), [at(5)])
  for (const value of ['f', '']) {
    for (const target of [at(5), at(10)])
      await assert.rejects(editScore(source, batch('dynamic', 'p', value, target)), /Another voice/)
    const both = await previewEdit(source, batch('dynamic', 'p', value, at(10), at(5)))
    assert.equal(both.source, piece(value && '\\' + value))
    assert.notDeepEqual((await playback(both.source)).midi, (await playback(source)).midi)
  }
  const earlier = await previewEdit(piece('\\p', '\\p'), batch('dynamic', 'p', 'f', at(4)))
  assert.equal(earlier.source, piece('\\p', '\\f'))
})

test('invalid, stale, duplicated or mismatched targets abort the complete request', async () => {
  const source = piano(["c'4\\p-1 d'4\\pp e'2\\p"])
  const request = batch('dynamic', 'p', 'mf', at(), at(2))
  for (const target of [null, {}, at(), at(1), at(0, 1), at(0, -1), at(0, '0'), at(0, 5), at(1.5),
    at(-1), at(8), at(0, 0, 1), at(0, 0, '8'), at(0, 0, '1', 'missing')])
    await assert.rejects(editScore(source, { ...request, targets: [at(), target] }), { code: 'invalid_edit' })
  for (const more of [{ targets: [] }, { targets: null }, { targets: 'all' }, { role: 'text' }, { from: '' },
    { value: null }, { value: 'ff\\bar' }, { value: ['mf'] }, { value: '->' },
    batch('fingering', '1', 2, at(0, 1)), batch('fingering', '1', '6', at(0, 1)),
    batch('articulation', '-.', '\\include "file"', at())])
    await assert.rejects(editScore(source, { ...request, ...more }), { code: 'invalid_edit' })
  assert.deepEqual(await printed(source, 'dynamic', 'p'), [at(), at(2)])
})
