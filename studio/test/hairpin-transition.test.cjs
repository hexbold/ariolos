'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { previewEdit, applyEdit } = require('../session.cjs')
const { createProject, listHistory, readSnapshot, historySteps } = require('../project.cjs')
const { inspect, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { makeIndex, restoredMark } = require('../renderer/notation.js')

const score = (...bars) => emptyScore('empty', 'Décalage')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % 🎵 \\p\\< \\f\\> \\!').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const at = (index, bar = '1') => ({ stream: 'melody', bar, index })
const request = (index, to, fields) => ({
  action: 'moveHairpinTransition', ...at(index), from: 'f', markIndex: 0, to: at(to), ...fields,
})
const melody = (i, start = '\\p\\<', shared = '\\f\\>', end = '\\p') => score(
  ["c'8" + start, "d'8", "e'8", "f'8", "g'8" + end, "a'8", "b'8", "c''8"]
    .map((note, j) => note + (j === i ? shared : '')).join(' '))

async function rendered(source) {
  const index = makeIndex({ ...await engrave(source), summary: await inspect(source) }, await listEvents(source))
  const marks = index.marks.flat()
  const spans = marks.filter(m => m.role === 'hairpin').map(m =>
    [m.event.index, m.last?.index, m.operation, m.editable])
  const dynamic = index => marks.find(m => m.role === 'dynamic' && m.event.index === index)
  const { midi, bar_map } = await playback(source)
  const notes = parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end, n.velocity])
  return { index, spans, dynamic, notes }
}

test('move both sides of a shared dynamic in either direction and keep the original note attacks', async () => {
  const source = melody(2)
  const before = await rendered(source)
  for (const [j, velocities] of [[1, [49, 95, 76, 61, 49]], [3, [49, 61, 76, 95, 49]]]) {
    const change = request(2, j)
    const moved = await previewEdit(source, change)
    assert.deepEqual(moved, { source: melody(j), focus: { ...at(j), head: 0 } })
    const after = await rendered(moved.source)
    assert.deepEqual(after.spans, [[0, j, 'crescendo', true], [j, 4, 'decrescendo', true]])
    assert.deepEqual(after.notes.map(n => n.slice(0, 3)), before.notes.map(n => n.slice(0, 3)))
    assert.deepEqual(after.notes.slice(0, 5).map(n => n[3]), velocities)
    assert.equal(after.dynamic(2), undefined)
    const sign = restoredMark(after.index, after.index.ordered[j], before.dynamic(2), change)
    assert.equal(sign?.anchor.a, 'n:melody.1:' + j + '/m0')
    assert.equal(sign.value, 'f')
    assert.equal((await editScore(moved.source, request(j, 2))).source, source)
  }
})

test('a rest between two additional shared dynamics can receive the peak again without disturbing either neighbour', async () => {
  const chain = j => score(["c'8\\f\\>", "d'8\\p\\<", "e'8", 'r8', "g'8", "a'8\\p\\<", "b'8", "c''8\\f"]
    .map((n, k) => n + (j === k ? '\\f\\>' : '')).join(' '))
  for (const index of [2, 4]) {
    const result = await previewEdit(chain(3), request(3, index))
    assert.equal(result.source, chain(index))
    const { spans } = await rendered(result.source)
    assert.deepEqual(spans, [[0, 1, 'decrescendo', true], [1, index, 'crescendo', true],
      [index, 5, 'decrescendo', true], [5, 7, 'crescendo', true]])
    assert.equal((await editScore(result.source, request(index, 3))).source, chain(3))
  }
})

test('keep both original directions, other mark indices, texts, compact commands and explicit stops', async () => {
  for (const [a, b, c, from] of [
    ['\\f\\>', '\\p\\<', '\\f', 'p'], ['\\p\\<', '\\mf\\<', '\\f', 'mf'], ['\\p\\<', '\\f\\>', '\\!', 'f'],
  ]) {
    for (const to of [1, 3])
      assert.equal((await previewEdit(melody(2, a, b, c), request(2, to, { from }))).source, melody(to, a, b, c))
  }
  const original = score("c'8\\p\\< d'8-1 e'8-.\\f-2\\> f'8^\"rit.\" g'8\\p a'8 b'8 c''8")
  const earlier = await previewEdit(original, request(2, 1, { markIndex: 1 }))
  const later = await previewEdit(original, request(2, 3, { markIndex: 1 }))
  assert.equal(earlier.source, score("c'8\\p\\< d'8-1\\f\\> e'8-.-2 f'8^\"rit.\" g'8\\p a'8 b'8 c''8"))
  assert.equal(later.source, score("c'8\\p\\< d'8-1 e'8-.-2 f'8\\f^\"rit.\"\\> g'8\\p a'8 b'8 c''8"))
  const compact = score("c'8\\p\\<d'8e'8\\f\\>f'8g'8\\p a'8 b'8 c''8")
  const result = await previewEdit(compact, request(2, 3))
  assert.deepEqual((await rendered(result.source)).notes, (await rendered(melody(3))).notes)
})

test('restore changing global indices of the second voice over a barline and refuse a parallel collision', async () => {
  const initial = voices("c''1", 'c4\\p\\< e4 f4 g4\\f\\>')
  const next = voices("d''2 c''2", 'r4 f4 e4 c4\\p')
  const change = request(4, 0, { to: at(2, '2') })
  const moved = await previewEdit(score(initial, next), change)
  assert.deepEqual(moved.focus, { ...at(2, '2'), head: 0 })
  assert.equal(moved.source, score(initial.replace('\\f\\>', ''), next.replace('r4', 'r4\\f\\>')))
  const events = await listEvents(moved.source)
  assert.deepEqual(events[1].hairpinEnd, { bar: '2', index: 2 })
  assert.deepEqual(events[7].hairpinEnd, { bar: '2', index: 5 })
  assert.equal(events[7].voice, 2)
  await assert.rejects(editScore(score(initial, next), { ...change, to: at(0, '2') }), /same voice/)
  const conflict = score(initial, next.replace("d''2", "d''2\\ff"))
  await assert.rejects(editScore(conflict, change), /Another voice/)
})

test('stale addresses and values, ambiguous stops, crossing either fixed end and splitting a gap are rejected', async () => {
  const source = melody(2)
  for (const fields of [
    { from: undefined }, { from: 'ff' }, { from: '' }, { from: 0 }, { from: 'f\\<' },
    { markIndex: 1 }, { markIndex: undefined }, { markIndex: '0' }, { markIndex: -1 }, { head: 1 },
    { value: 'p' }, { index: '2' }, { bar: '3' }, { voice: 2 }, { to: null }, { to: at(99) },
    { to: { ...at(3), stream: 'other' } }, { to: { ...at(3), offset: 1 } }, { to: { ...at(3), voice: 2 } },
  ]) await assert.rejects(editScore(source, request(2, 3, fields)), { code: 'invalid_edit' })
  for (const j of [0, 2, 4, 5, 7])
    await assert.rejects(editScore(source, request(2, j)), /outer endpoints/)
  for (const music of [
    melody(2, '\\p', '\\f\\>'), melody(2, '\\p\\<', '\\f'), melody(2, '\\p\\<', '\\f\\p\\>'),
    melody(2, '\\p\\<', '\\f\\!\\>'), melody(2, '\\p\\<', '\\f\\>', ''),
    source.replace("d'8", 's8'), source.replace("d'8", "d'8\\mf"),
  ]) await assert.rejects(editScore(music, request(2, 3)), { code: 'unsupported_edit' })
})

test('save only the complete new transition in one history step, never a temporary stop', async t => {
  const dir = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-transition-')))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const doc = await createProject(path.join(dir, 'Duo'), melody(2))
  const controller = new AbortController()
  controller.abort()
  await assert.rejects(applyEdit(doc.directory, doc.hash, request(2, 1), { signal: controller.signal }), { name: 'AbortError' })
  await assert.rejects(applyEdit(doc.directory, doc.hash, request(2, 1, { from: 'mp' })), { code: 'invalid_edit' })
  assert.deepEqual(await listHistory(doc.directory), [])
  const saved = await applyEdit(doc.directory, doc.hash, request(2, 3))
  await assert.rejects(applyEdit(doc.directory, doc.hash, request(2, 1)), /score changed/)
  const history = await listHistory(doc.directory)
  assert.equal(history.length, 2)
  assert.equal(await fs.readFile(doc.path, 'utf8'), melody(3))
  const previous = historySteps(history, history.findIndex(item => item.id === saved.id)).previous
  assert.equal(await readSnapshot(doc.directory, previous), melody(2))
})
