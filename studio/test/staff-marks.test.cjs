'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')

function piano(upper, lower = []) {
  const defs = upper.map((music, i) => 'upper.' + (i + 1) + ' = { ' + music + ' } % 🎵 \\p -.\n' +
    'lower.' + (i + 1) + ' = { ' + (lower[i] || 'R1') + ' }').join('\n')
  let score = emptyScore('piano', 'Étude 🎼').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score.replaceAll('\n', '\r\n')
}

const voices = (...rows) => '<< ' + rows.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
const request = { action: 'staffMarks', streams: ['upper', 'lower'], bar: '1' }
const dots = (source, fields) => editScore(source, { ...request, operation: 'articulation', value: '-.', ...fields })
const volume = (source, fields) => editScore(source, { ...request, operation: 'dynamic', value: 'mf', ...fields })

async function rendered(source, role) {
  assert.deepEqual((await check(source)).errors, [])
  const { pages } = await engrave(source)
  return pages.flatMap(p => p.anchors.filter(a => a.role === role))
}

test('one articulation toggle fills missing attacks across voices, preserving chord fingers, directions and text', async () => {
  const upper = [voices("a'2^. b'2-.", "r4 c'4\\p d'4-1 e'4"), "\\tuplet 3/2 { c'8-. d'8 e'8 } <d'-1 f'-3>2.", "f'1"]
  const lower = ['R1', 'c2^"dolce -." d2->', 'R1']
  const options = { endBar: '2' }
  const result = await dots(piano(upper, lower), options)
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 0, head: 0 })
  assert.deepEqual(result.summary, { destinationEnd: '2' })
  assert.equal(result.source, piano([
    voices("a'2^. b'2-.", "r4 c'4-.\\p d'4-.-1 e'4-."),
    "\\tuplet 3/2 { c'8-. d'8-. e'8-. } <d'-1 f'-3>2.-.", "f'1",
  ], ['R1', 'c2-.^"dolce -." d2-.->', 'R1']))
  const events = await listEvents(result.source)
  assert.equal(events.filter(e => e.articulation === '-.').length, 11)
  assert.ok((await rendered(result.source, 'articulation')).length >= 11)
  const removed = await dots(result.source, options)
  assert.equal(removed.source, piano([
    voices("a'2 b'2", "r4 c'4\\p d'4-1 e'4"), "\\tuplet 3/2 { c'8 d'8 e'8 } <d'-1 f'-3>2.", "f'1",
  ], lower))
  await rendered(removed.source, 'articulation')
})

test('spacers and written rests are skipped, one sounding note still uses its global voice index', async () => {
  const source = piano([voices('r1', "s4 c'4 r2")], ['r1'])
  const result = await dots(source)
  assert.equal(result.source, source.replace("s4 c'4", "s4 c'4-."))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 2, head: 0 })
  assert.equal((await rendered(result.source, 'articulation'))[0].a, 'n:upper.1:2/m0')
  assert.equal((await dots(result.source)).source, source)
  await assert.rejects(dots(piano(['r1'])), /pitched note/)
})

test('compact named articulations keep command boundaries and leave grace notes unmodified', async () => {
  const source = piano(["\\acciaccatura { c'8 d'8 } e'4f'4 g'4 a'4"], ['c2 d2'])
  const result = await dots(source, { value: '\\upbow', streams: ['upper'] })
  assert.equal(result.source, piano(["\\acciaccatura { c'8 d'8 } e'4\\upbow f'4\\upbow g'4\\upbow a'4\\upbow"], ['c2 d2']))
  assert.equal((await rendered(result.source, 'articulation')).length, 4)
})

test('one shared dynamic at each selected downbeat, including full-measure rests and parallel voices', async () => {
  const source = piano([voices('r1', "c'4 d'4 e'4 f'4"), "g'1"], ['R1', 'c1'])
  const result = await volume(source, { endBar: '2' })
  assert.equal(result.source, piano([voices('r1\\mf', "c'4 d'4 e'4 f'4"), "g'1"], ['R1\\mf', 'c1']))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 0, head: 0 })
  assert.deepEqual(result.summary, { destinationEnd: '2' })
  assert.deepEqual((await rendered(result.source, 'dynamic')).map(a => a.a).sort(), ['n:lower.1:0/m0', 'n:upper.1:0/m0'])
  const { parseMidi } = await import('../renderer/player-midi.js')
  const notes = parseMidi((await playback(result.source)).midi).notes
  assert.equal(new Set(notes.map(note => note.velocity)).size, 1)
  assert.equal((await volume(result.source)).source, result.source)
})

test('find an existing dynamic in voice two or after an initial spacer in voice one, preserving unrelated signs', async () => {
  const source = piano([voices("a'1", "c'4-1\\p-. d'4 e'4 f'4")], ['r4 d4\\p e2'])
  await assert.rejects(volume(source), { code: 'unsupported_edit', message: 'The selection already starts with a different dynamic.' })
  const result = await volume(source, { replace: true })
  assert.equal(result.source, piano([voices("a'1", "c'4-1\\mf-. d'4 e'4 f'4")], ['r4\\mf d4\\p e2']))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 1, head: 0 })
  assert.equal((await rendered(result.source, 'dynamic')).length, 3)
  const skipped = await volume(piano([voices("s2 a'2", "c'4d'4 e'4 f'4")]), { streams: ['upper'] })
  assert.equal(skipped.source, piano([voices("s2 a'2", "c'4\\mf d'4 e'4 f'4")]))
  assert.equal(skipped.focus.index, 2)
  await rendered(skipped.source, 'dynamic')
})

test('an incoming hairpin is protected in any voice, replacing its implicit closing dynamic stays possible', async () => {
  const opening = voices("e''1", "c'2 d'2\\<")
  const source = piano([opening, voices("f''1", "e'4 f'4 g'4 a'4\\!")])
  for (const replace of [false, true])
    await assert.rejects(volume(source, { bar: '2', replace }), /change a hairpin/)
  const closing = piano([opening, voices("f''1", "e'4\\f f'4 g'4 a'4")])
  const result = await volume(closing, { bar: '2', replace: true })
  assert.equal(result.source, closing.replace("e'4\\f", "e'4\\mf").replace('lower.2 = { R1 }', 'lower.2 = { R1\\mf }'))
  assert.equal((await rendered(result.source, 'hairpin')).length, 1)
  const start = await volume(piano(["c'4\\< d'4 e'4 f'4\\!"]))
  assert.ok(start.source.includes("c'4\\mf\\<"))
  assert.equal((await rendered(start.source, 'hairpin')).length, 1)
})

test('reject ambiguous dynamic anchors, hidden markings and arbitrary syntax even when replacing', async () => {
  for (const note of ['c4\\mf', 'c4\\p'])
    await assert.rejects(volume(piano([voices('d1\\mf', note + ' r2.')]), { replace: true }), /Another voice/)
  await assert.rejects(volume(piano(['c4\\p\\f r2.']), { replace: true }), /more than one/)
  await assert.rejects(volume(piano([voices('s1\\p', 'c1')]), { replace: true }), /score.ly/)
  await assert.rejects(volume(piano(['s2 c2'])), /score.ly/)
  const source = piano(['c1'])
  for (const options of [{ streams: [] }, { streams: ['upper', 'upper'] }, { streams: ['unknown'] },
    { bar: '2' }, { endBar: '0' }, { operation: 'other' }, { replace: 'yes' }, { value: '' }, { value: 'p \\bar' }])
    await assert.rejects(volume(source, options), { code: 'invalid_edit' })
  await assert.rejects(dots(source, { value: '-. c4' }), { code: 'invalid_edit' })
})
