'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { previewEdit, applyEdit } = require('../session.cjs')
const { createProject, listHistory, readSnapshot, historySteps } = require('../project.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { pitchTargets } = require('../renderer/similar.js')

const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const piano = (upper, lower = ['R1']) => emptyScore('piano', 'Etüde 🎹')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', upper.map((music, i) =>
    'upper.' + (i + 1) + ' = { ' + music + ' } % 🎵 \\fermata\nlower.' + (i + 1) + ' = { ' + lower[i] + ' } % c4-.').join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const piece = (chord = '^\\staccato', dot = '') => piano([
  voices("g''4\\p e''4-. f''2" + dot, "s4 <c'!-1~ e'?-3>4" + chord + "\\p <e' c'>4 r4"),
  "\\grace { d'8 } c'4" + dot + " \\tuplet 3/2 { d'8 e'8" + dot + " f'8 } g'2",
], ['c4' + dot + '^"dolce" d4-. e4' + dot + '-> f4', 'R1'])
const note = (pitch, index, head = 0, bar = '1', stream = 'upper') => ({ stream, bar, index, head, pitch })
const toggle = (targets, value = '-.') => ({ action: 'batchArticulation', targets, value })
const targets = [note("e'", 4, 1), note("f''", 2), note('c', 0, 0, '1', 'lower'), note("c'", 4),
  note('e', 2, 0, '1', 'lower'), note("c'", 0, 0, '2'), note("e'", 2, 0, '2')]
const focus = { stream: 'upper', bar: '1', index: 4, head: 1 }

async function rendered(source) {
  const [layout, summary, events] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  return makeIndex({ ...layout, summary }, events)
}

test('one toggle fills gaps across voices and staves, then clears only those attacks including a partial tie', async () => {
  const original = piece(), index = await rendered(original)
  const points = targets.map(({ stream, bar, index: i, head }) => ({
    event: index.byID.get('n:' + stream + '.' + bar + ':' + i), head,
  }))
  assert.equal(points[0].event.voice, 2)
  assert.deepEqual(pitchTargets(points), targets)
  const request = toggle(pitchTargets(points))
  const filled = await previewEdit(original, request)
  assert.deepEqual(filled, { source: piece(undefined, '-.'), focus })
  const signs = (await rendered(filled.source)).marks.flat()
  const anchors = (role, value) => signs.filter(m => m.role === role && (!value || m.value === value)).map(m => m.anchor.a).sort()
  assert.deepEqual(anchors('articulation', '-.'), [
    'n:lower.1:0/m0', 'n:lower.1:1/m0', 'n:lower.1:2/m0', 'n:upper.1:1/m0',
    'n:upper.1:2/m0', 'n:upper.1:4/m2', 'n:upper.2:1/m0', 'n:upper.2:3/m0',
  ])
  assert.deepEqual(anchors('tie'), ['n:upper.1:4/t0'])
  assert.deepEqual(anchors('fingering'), ['n:upper.1:4/m0', 'n:upper.1:4/m1'])
  assert.deepEqual(anchors('grace'), ['n:upper.2:0/h0'])
  const cleared = await previewEdit(filled.source, request)
  assert.deepEqual(cleared, { source: piece(''), focus })
  const both = toggle([targets[0], targets[3]])
  const chord = await previewEdit(cleared.source, both)
  assert.deepEqual(chord, { source: piece('-.'), focus })
  assert.deepEqual(await previewEdit(cleared.source, toggle([targets[0]])), chord)
})

test('keep pitch, finger and portato boundaries in compact notes when adding named or deleting short signs', async () => {
  const points = [note("c'", 0), note("e'", 2), note("f'", 3)]
  const added = await previewEdit(piano(["c'4d'4e'4_2f'4-_"]), toggle(points, '\\fermata'))
  assert.equal(added.source, piano(["c'4\\fermata d'4e'4\\fermata _2f'4\\fermata -_"]))
  const removed = await previewEdit(piano(["c'4\\p-.d'4e'4\\pp-._2f'4\\ff-.-_"]), toggle(points))
  assert.equal(removed.source, piano(["c'4\\p d'4e'4\\pp _2f'4\\ff -_"]))
})

test('validate every head before collapsing chords and reject rests, spacers, mixed targets and unknown commands', async () => {
  const original = piece(), first = targets[0], other = targets[3]
  for (const bad of [null, [], {}, first, { ...other, pitch: undefined }, { ...other, head: '0' },
    { ...other, markIndex: 2 }, { ...other, bar: 1 }, { ...other, stream: 'unknown' },
    note("cs'", 4), note("c'", 4, 2), note("c'", 3), note("c'", 6), note('r', 0, 0, '2', 'lower'),
    note("d'", 0, 0, '2'), note("e'", 999)]) {
    await assert.rejects(editScore(original, toggle([first, bad])), { code: 'invalid_edit' })
  }
  for (const invalid of [toggle([]), toggle(null), toggle(first), toggle([first], ''),
    toggle([first], '\\staccato'), toggle([first], '\\f'), toggle([first], '-.\\fermata')])
    await assert.rejects(editScore(original, invalid), { code: 'invalid_edit' })
})

test('a late conflict aborts before any write, a successful multi-staff edit creates one undo step', async t => {
  const dir = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-batch-articulation-')))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const conflict = piece().replace("d'8 e'8 f'8", "d'8 e'8^.-. f'8")
  const blocked = await createProject(path.join(dir, 'Conflict'), conflict)
  await assert.rejects(applyEdit(blocked.directory, blocked.hash, toggle(targets)), /more than one such marking/)
  assert.equal(await fs.readFile(blocked.path, 'utf8'), conflict)
  assert.deepEqual(await listHistory(blocked.directory), [])
  const doc = await createProject(path.join(dir, 'Piano'), piece())
  const saved = await applyEdit(doc.directory, doc.hash, toggle(targets))
  assert.deepEqual(saved.focus, focus)
  assert.equal(await fs.readFile(doc.path, 'utf8'), piece(undefined, '-.'))
  await assert.rejects(applyEdit(doc.directory, doc.hash, toggle(targets)), /score changed/)
  const history = await listHistory(doc.directory)
  assert.equal(history.length, 2)
  const previous = historySteps(history, history.findIndex(item => item.id === saved.id)).previous
  assert.equal(await readSnapshot(doc.directory, previous), piece())
})
