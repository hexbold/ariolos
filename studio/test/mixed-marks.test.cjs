'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { previewEdit } = require('../session.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')

const score = (...bars) => emptyScore('empty', 'Zeichen 🎼')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + " } % \\ppp-1-. d'4\\f").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const address = (index, markIndex = 0, bar = '1') => ({ stream: 'melody', bar, index, markIndex })
const at = (from, ...args) => ({ ...address(...args), from })
const mixed = (role, value, ...targets) => ({ action: 'batchMarks', role, value, targets })
const invalid = { code: 'invalid_edit' }

async function printed(source, role) {
  assert.deepEqual((await check(source)).errors, [])
  const index = makeIndex({ ...await engrave(source), summary: await inspect(source) }, await listEvents(source))
  return index.marks.flat().filter(m => m.role === role && m.editable).map(({ event, value, markIndex }) =>
    ({ stream: event.stream, bar: event.bar, index: event.index, markIndex, from: value }))
}

test('one dynamic change across staves uses the exact original at each address, including no-ops', async () => {
  const piece = (a, b, c) => emptyScore('piano', 'Duo')
    .replace('upper.1 = { R1 }', "upper.1 = { c'4\\" + a + "\\< d'4 e'4\\" + b + " f'4\\mf } % \\ppp \\f")
    .replace('lower.1 = { R1 }', 'lower.1 = { r2\\' + c + ' g2 }')
  const source = piece('ppp', 'f', 'sfz')
  const targets = await printed(source, 'dynamic')
  assert.deepEqual(targets.map(t => t.from).sort(), ['f', 'mf', 'ppp', 'sfz'])
  const order = [targets.find(t => t.from === 'mf'), ...targets.filter(t => t.from !== 'mf')]
  const request = mixed('dynamic', 'mf', ...order)
  const result = await previewEdit(source, request)
  assert.equal(result.source, piece('mf', 'mf', 'mf'))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 3, head: 0 })
  assert.deepEqual((await printed(result.source, 'dynamic')).map(t => t.from), Array(4).fill('mf'))
  assert.notDeepEqual((await playback(result.source)).midi, (await playback(source)).midi)
  await assert.rejects(editScore(result.source, request), invalid)
  await assert.rejects(editScore(source, { ...request, value: '' }), /hairpin/)
})

test('articulation spelling, direction and spaces survive replacement without merging separate hits', async () => {
  const source = score("c'4^ \\accent d'4_. e'4-- f'4\\trill")
  const signs = await printed(source, 'articulation')
  assert.deepEqual(signs.map(s => s.from), ['->', '-.', '--', '\\trill'])
  const result = await previewEdit(source, mixed('articulation', '\\turn', ...signs.reverse()))
  assert.equal(result.source, score("c'4^ \\turn d'4_\\turn e'4-\\turn f'4\\turn"))
  assert.deepEqual((await printed(result.source, 'articulation')).map(t => t.from), Array(4).fill('\\turn'))
  const overlap = score("c'4-.-> d'4-- e'2")
  for (const [value, targets] of [
    ['--', [at('-.', 0), at('->', 0, 1)]],
    ['->', [at('->', 0, 1), at('-.', 0)]],
    ['->', [at('--', 1), at('-.', 0)]],
  ]) await assert.rejects(editScore(overlap, mixed('articulation', value, ...targets)), /already exists/)
})

test('adjacent mixed deletions preserve command boundaries regardless of target order', async () => {
  const source = score("c'4\\p-.->d'4\\f\\trill-.e'4 f'4")
  const remove = mixed('articulation', '', at('-.', 1, 2), at('->', 0, 2), at('-.', 0, 1), at('\\trill', 1, 1))
  assert.equal((await previewEdit(source, remove)).source, score("c'4\\p d'4\\f e'4 f'4"))
  const digits = score("c'4\\p-1-2d'4 e'4 f'4")
  const clear = mixed('fingering', '', at('2', 0, 2), at('1', 0, 1))
  assert.equal((await previewEdit(digits, clear)).source, score("c'4\\p d'4 e'4 f'4"))
  await assert.rejects(editScore(digits, { ...clear, value: '3' }), /already exists/)
})

test('head digits are independent of each other and the note-level digit, even in compact tied chords', async () => {
  const source = score("<c-1f-3>4-2 <c'-5~ e'!-4>4 <c' f'>4 g'4-1")
  const targets = [at('3', 0, 1), at('1', 0), at('2', 0, 2), at('5', 1), at('4', 1, 1)]
  const changed = await previewEdit(source, mixed('fingering', '0', ...targets))
  assert.deepEqual(changed.focus, { stream: 'melody', bar: '1', index: 0, head: 1 })
  assert.equal(changed.source, score("<c-0f-0>4-0 <c'-0~ e'!-0>4 <c' f'>4 g'4-1"))
  const removed = await previewEdit(source, mixed('fingering', '', ...targets))
  assert.equal(removed.source, score("<c f>4 <c'~ e'!>4 <c' f'>4 g'4-1"))
  assert.deepEqual((await playback(removed.source)).midi, (await playback(source)).midi)
})

test('simultaneous dynamics require every source sign, even when one already has the desired value', async () => {
  const piece = (first, second, lower) => score(voices("c'2" + first + " d'2" + second, 'g2' + lower + ' a2'))
  const source = piece('\\p', '\\mp', '\\f')
  const upper = [at('p', 0), at('mp', 1)]
  for (const value of ['f', '']) {
    await assert.rejects(editScore(source, mixed('dynamic', value, ...upper)), /Another voice/)
    const result = await previewEdit(source, mixed('dynamic', value, ...upper, at('f', 2)))
    assert.equal(result.source, value ? piece('\\f', '\\f', '\\f') : piece('', '', ''))
  }
  const implicit = score(voices("c'2 d'2\\pp", 'g2\\< f2'), voices("a'4 b'4 c''2", 'e1\\mf'))
  const removal = mixed('dynamic', '', at('pp', 1), at('mf', 3, 0, '2'))
  await assert.rejects(editScore(implicit, removal), /hairpin/)
  const explicit = score("c'4\\pp\\< d'4 e'4\\!\\mf f'4")
  assert.equal((await previewEdit(explicit, mixed('dynamic', '', at('pp', 0), at('mf', 2, 1)))).source,
    score("c'4\\< d'4 e'4\\! f'4"))
})

test('independent streams on one shared staff cannot bypass the dynamic guard in either format', async () => {
  const source = emptyScore('piano', 'Duo').replace('upper.1 = { R1 }', "upper.1 = { c'2\\p d'2\\pp }")
    .replace('lower.1 = { R1 }', 'lower.1 = { g1\\p }').replace('clef bass', 'clef treble')
    .replace(/\\new PianoStaff[\s\S]+?>>/,
      '\\new Staff \\with { midiInstrument = "acoustic grand" } << \\new Voice \\upper \\new Voice \\lower >>')
  assert.deepEqual((await check(source)).errors, [])
  const first = { ...address(0), stream: 'upper' }
  const second = { ...first, index: 1 }
  for (const value of ['mf', '']) {
    await assert.rejects(editScore(source, { ...mixed('dynamic', value, first), from: 'p' }), { code: 'unsupported_edit' })
    await assert.rejects(editScore(source, mixed('dynamic', value, { ...first, from: 'p' }, { ...second, from: 'pp' })),
      { code: 'unsupported_edit' })
  }
})

test('strict original values, roles and addresses are checked before any changes, including skipped events', async () => {
  const source = score("c'4\\p-1 d'4\\ff s4 e'4\\mp")
  const old = { ...mixed('dynamic', 'mf', address(0)), from: 'p' }
  assert.equal((await editScore(source, old)).source, score("c'4\\mf-1 d'4\\ff s4 e'4\\mp"))
  const a = at('p', 0), b = at('ff', 1)
  const request = mixed('dynamic', 'ff', a, b)
  for (const point of [null, [], address(1), a, at('mp', 1), at('p', 0, 1), at('p', 2), at('ff', 8),
    at('', 1), at(null, 1), at(undefined, 1), at(1, 1), at(['ff'], 1), at('-.', 1), at('ff\\bar', 1),
    at('ff', 1, 0, 1), at('ff', 1, 0, '3'), at('ff', 1, '0'), { ...b, stream: 'other' }])
    await assert.rejects(editScore(source, { ...request, targets: [a, point] }), invalid)
  for (const change of [{ ...request, from: undefined }, { ...request, from: 'ff' },
    { ...old, targets: [a] }, { ...old, targets: [address(0), b] }, { ...request, targets: [a, b, b] },
    { ...request, role: 'text' }, { ...request, value: null }, { ...request, value: '->' },
    { ...request, targets: [] }, mixed('fingering', '0', at(1, 0, 1))])
    await assert.rejects(editScore(source, change), invalid)
  assert.equal((await editScore(source, mixed('dynamic', 'ff', b))).source, source)
  assert.deepEqual(await printed(source, 'dynamic'), [a, b, at('mp', 3)])
})
