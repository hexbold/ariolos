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
const { engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const score = (...bars) => emptyScore('piano', 'Dynamik 🎶')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', bars.map(([a, b], i) =>
    'upper.' + (i + 1) + ' = { ' + a + ' } % \\<\nlower.' + (i + 1) + ' = { ' + b + ' } % \\f\\>').join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => bars.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const request = (index, end, fields = {}) => ({
  action: 'copyDynamics', stream: 'upper', bar: '1', index, to: { stream: 'lower', voice: 1 },
  end: typeof end === 'number' ? { bar: '1', index: end } : end, ...fields,
})
const melody = "c'4\\p\\< d'4 e'4\\f\\> f'4"
const next = "g'4\\p r4 a'2"
const lower = 'c8-. d8 e4 <f a>4-1 g4'
const after = 'r4^"dolce" a4 b2'
const marked = 'c8\\p-.\\< d8 e4 <f a>4\\f-1\\> g4'
const last = 'r4\\p^"dolce" a4 b2'
const base = score([melody, lower], [next, after])
const expected = score([melody, marked], [next, last])
const change = request(0, { bar: '2', index: 0 })

async function notes(source) {
  const { midi, bar_map } = await playback(source)
  return parseMidi(midi, bar_map).notes
}

test('copy connected hairpins by beat over a barline, with a chord, a rest and unrelated markings', async () => {
  const result = await previewEdit(base, change)
  assert.deepEqual(result, { source: expected, focus: { stream: 'lower', bar: '1', index: 0, head: 0 } })
  assert.deepEqual(await editScore(result.source, change), result)
  await assert.rejects(previewEdit(result.source, change, { pages: true }), /All dynamics are already present/)
  const events = (await listEvents(result.source)).filter(e => e.stream === 'lower')
  assert.deepEqual(events.filter(e => e.hairpinEnd).map(e => [e.index, e.hairpinDirection, e.hairpinEnd]),
    [[0, 'crescendo', { bar: '1', index: 3 }], [3, 'decrescendo', { bar: '2', index: 0 }]])
  const { pages } = await engrave(result.source)
  const anchors = [...pages[0].svg.matchAll(/data-role="(hairpin|dynamic)" data-a="n:lower\.([^"]+)"/g)]
  assert.deepEqual(anchors.map(m => m[1] + ' ' + m[2]).sort(),
    ['dynamic 1:0/m0', 'dynamic 1:3/m0', 'dynamic 2:0/m0', 'hairpin 1:0/m2', 'hairpin 1:3/m2'])
  const before = await notes(base), copied = await notes(result.source)
  const timing = n => [n.key, n.time, n.end]
  assert.deepEqual(copied.map(timing), before.map(timing))
  const upper = ns => ns.filter(n => n.key >= 60).map(n => n.velocity)
  assert.deepEqual(upper(copied), upper(before))
  assert.deepEqual(copied.filter(n => n.key < 60).map(n => n.velocity), [49, 58, 68, 95, 95, 68, 49, 49])
})

test('copy a single level between instruments and match differently grouped triplet beats', async () => {
  const original = emptyScore('quartet', 'Quartet')
    .replace('violinOne.1 = { R1 }', "violinOne.1 = { c'4\\pp d'4 e'2 }")
  const single = request(0, 0, { stream: 'violinOne', to: { stream: 'celloPart' } })
  const copied = await previewEdit(original, single)
  assert.equal(copied.source, original.replace('celloPart.1 = { R1 }', 'celloPart.1 = { R1\\pp }'))
  assert.deepEqual(copied.focus, { stream: 'celloPart', bar: '1', index: 0, head: 0 })
  const tuplet = score(["\\tuplet 3/2 { c'8 d'8 e'8 f'8 g'8 a'8\\p } b'2", "g4 \\tuplet 3/2 { g8 a8 b8 } c'2"])
  const result = await previewEdit(tuplet, request(5, 5))
  assert.equal(result.source, tuplet.replace('b8 }', 'b8\\p }'))
  assert.equal(result.focus.index, 3)
})

test('keep existing levels and matching lines, including a shared explicit stop at a rest', async () => {
  const line = "c'4\\< d'4\\!\\> e'4\\! f'4"
  const complete = score([line, 'r4\\< r4\\!\\> r4\\! r4'])
  for (const music of ['r4 r4 r4 r4', 'r4\\< r4\\! r4 r4', 'r4 r4\\> r4\\! r4'])
    assert.equal((await previewEdit(score([line, music]), request(0, 3))).source, complete)
  const partial = score([melody, 'c8\\p-.\\< d8 e4 <f a>4-1\\!\\> g4'], [next, last])
  const result = await previewEdit(partial, change)
  assert.equal(result.source, score([melody, 'c8\\p-.\\< d8 e4 <f a>4-1\\f\\> g4'], [next, last]))
})

test('use the global addresses of two independently numbered second voices and protect the other voices', async () => {
  const pair = (a, b) => score([voices("c''1", melody), voices('c2 d2', a)], [voices("e''2 f''2", next), voices('g1', b)])
  const second = request(1, { bar: '2', index: 2 }, { to: { stream: 'lower', voice: 2 } })
  const result = await previewEdit(pair(lower, after), second)
  assert.deepEqual(result, { source: pair(marked, last), focus: { stream: 'lower', bar: '1', index: 2, head: 0 } })
  for (const parallel of ['c2\\p d2', 'c2\\< d2\\!'])
    await assert.rejects(editScore(pair(lower, after).replace('c2 d2', parallel), second), /Another voice/)
})

test('never shorten an existing explicit, implicit or unfinished line by inserting a dynamic', async () => {
  const level = "c'4 d'4\\mf e'4 f'4"
  for (const end of ['\\!', '\\ff', '']) {
    const source = score([level, 'c4\\< d4 e4' + end + ' f4'])
    await assert.rejects(editScore(source, request(1, 1)), /Adding this dynamic would change a hairpin/)
  }
  const stop = score([level, 'c4\\< d4\\! e4 f4'])
  assert.equal((await previewEdit(stop, request(1, 1))).source, stop.replace('d4\\!', 'd4\\mf'))
  for (const orphan of ['\\!', '\\<', '\\>']) {
    const source = score([level, 'c4 d4' + orphan + ' e4 f4'])
    await assert.rejects(editScore(source, request(1, 1)), /different hairpin/)
  }
})

test('reject cut lines, ambiguous signs, conflicts, gaps, stale addresses and unknown destinations', async () => {
  for (const partial of [request(0, 2), request(1, change.end), request(2, change.end), request(1, 1)])
    await assert.rejects(editScore(base, partial), /Select the entire hairpin/)
  for (const source of ["c'4\\p d'4\\< e'4 f'4", "c'4\\! d'4\\p e'4 f'4", "c'4\\p\\f d'4 e'4 f'4"])
    await assert.rejects(editScore(score([source, lower]), request(0, 3)), { code: 'unsupported_edit' })
  for (const [music, message] of [
    ['c4\\pp d4 e4 f4', /different dynamic/], ['c4\\< d4\\! e4 f4', /different hairpin/],
    ['c4\\> d4 e4\\! f4', /different hairpin/], ['c4 d4\\p e4 f4', /overlap another marking/],
    ['c1', /no event at this beat/], ['c2 s2', /no event at this beat/],
  ]) await assert.rejects(editScore(score([melody, music], [next, after]), change), message)
  await assert.rejects(editScore(score(["c'2 d'2", lower]), request(0, 1)), /Select dynamics or complete hairpins/)
  for (const fields of [
    { index: '0' }, { index: -1 }, { head: 1 }, { stream: 'unknown' }, { voice: 2 }, { bar: '3' },
    { end: null }, { end: { ...change.end, stream: 'lower' } }, { end: { bar: '1', index: 9 } },
    { to: { stream: 'lower', bar: '2' } }, { to: { stream: 'lower', voice: 5 } }, { to: { stream: 'upper' } },
    { to: { stream: 'unknown' } }, { to: null },
  ]) await assert.rejects(editScore(base, { ...change, ...fields }), { code: 'invalid_edit' })
})

const quartet = (viola = 'c4\\p\\< d4 e4\\! f4', cello = 'c2 g2') => emptyScore('quartet', 'Dynamics 🎻')
  .replace('violinOne.1 = { R1 }', "violinOne.1 = { " + voices("g''1", "f'4\\p\\< g'4 a'4\\f b'4") + ' }')
  .replace('violinTwo.1 = { R1 }', "violinTwo.1 = { g'4\\p\\< a'4 b'4\\f c''4 }")
  .replace('violaPart.1 = { R1 }', "violaPart.1 = { " + voices("g'2 f'2", viola) + ' } % untouched')
  .replace('celloPart.1 = { R1 }', 'celloPart.1 = { ' + cello + ' }')
const multi = request(1, { bar: '1', index: 3, voice: 2 }, {
  stream: 'violinOne', voice: 2,
  to: [{ stream: 'violinTwo' }, { stream: 'violaPart', voice: 2 }, { stream: 'celloPart', voice: 1 }],
})
const complete = quartet('c4\\p\\< d4 e4\\f f4', 'c2\\p\\< g2\\f')
const violaFocus = { stream: 'violaPart', bar: '1', index: 4, head: 0 }

test('copy from voice two to several staves, skipping complete signs and focusing the first change in request order', async () => {
  const original = quartet()
  assert.deepEqual(await previewEdit(original, multi), { source: complete, focus: violaFocus })
  const reversed = await previewEdit(original, { ...multi, to: [...multi.to].reverse() })
  assert.equal(reversed.source, complete)
  assert.deepEqual(reversed.focus, { stream: 'celloPart', bar: '1', index: 0, head: 0 })
  assert.deepEqual(await editScore(complete, multi), {
    source: complete, focus: { stream: 'violinTwo', bar: '1', index: 0, head: 0 },
  })
  await assert.rejects(previewEdit(complete, multi, { pages: true }), /All dynamics are already present/)
  const preview = await previewEdit(original, multi, { pages: true })
  assert.deepEqual(preview.focus, violaFocus)
  assert.match(preview.pages[0].svg, /data-role="dynamic" data-a="n:violaPart\.1:4\/m0"/)
  assert.match(preview.pages[0].svg, /data-role="hairpin" data-a="n:celloPart\.1:0\/m1"/)
  assert.deepEqual(await editScore(base, { ...change, to: [change.to] }), await editScore(base, change))
})

test('reject duplicate staves even across voices and identify the failing destination without relabelling source errors', async () => {
  const original = quartet()
  await assert.rejects(editScore(original, { ...multi, to: [] }), { code: 'invalid_edit' })
  for (const bad of [null, [], {}, { stream: 'violinOne' }, { stream: 'violinTwo', voice: 2 },
    { stream: 'unknown' }, { stream: 'violaPart', bar: '1' }, { stream: 'violaPart', voice: '2' },
    { stream: 'violaPart', voice: 0 }, { stream: 'violaPart', voice: 5 }]) {
    await assert.rejects(editScore(original, { ...multi, to: [multi.to[0], bad] }),
      { name: 'EngineError', code: 'invalid_edit', message: /^Destination 2: / })
  }
  await assert.rejects(editScore(quartet('c4\\pp d4 e4 f4'), multi), {
    code: 'unsupported_edit', message: 'Destination 2: The destination has a different dynamic.',
  })
  await assert.rejects(editScore(quartet(undefined, 'c1'), multi), {
    code: 'unsupported_edit', message: 'Destination 3: The destination has no event at this beat.',
  })
  await assert.rejects(editScore(quartet(undefined, 'c1'), { ...multi, to: [multi.to[2]] }),
    { message: 'The destination has no event at this beat.' })
  await assert.rejects(editScore(original, { ...multi, end: { bar: '1', index: 2 } }),
    { message: 'Select the entire hairpin.' })
})

test('apply all staves in one history step or none if the last hairpin conflicts during application', async t => {
  const dir = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-copy-dynamic-multi-')))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const conflict = quartet(undefined, 'c4 d4\\mp e2')
  const blocked = await createProject(path.join(dir, 'Blocked'), conflict)
  await assert.rejects(applyEdit(blocked.directory, blocked.hash, multi),
    { name: 'EngineError', code: 'unsupported_edit', message: /^Destination 3: .*overlap another marking/ })
  assert.equal(await fs.readFile(blocked.path, 'utf8'), conflict)
  assert.deepEqual(await listHistory(blocked.directory), [])
  const original = quartet()
  const doc = await createProject(path.join(dir, 'Quartet'), original)
  const saved = await applyEdit(doc.directory, doc.hash, multi)
  assert.deepEqual(saved.focus, violaFocus)
  assert.equal(await fs.readFile(doc.path, 'utf8'), complete)
  const history = await listHistory(doc.directory)
  assert.equal(history.length, 2)
  const previous = historySteps(history, history.findIndex(item => item.id === saved.id)).previous
  assert.equal(await readSnapshot(doc.directory, previous), original)
})

test('save the entire sequence in one history step, never a partial transfer', async t => {
  const dir = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-copy-dynamic-')))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  // The target p is inside the copied crescendo. The three levels can be
  // inserted separately, but the subsequent line must fail atomically.
  const conflict = score([melody, 'c4 d4\\p e4 f4'], [next, after])
  const blocked = await createProject(path.join(dir, 'Conflict'), conflict)
  await assert.rejects(applyEdit(blocked.directory, blocked.hash, change), /overlap another marking/)
  assert.equal(await fs.readFile(blocked.path, 'utf8'), conflict)
  assert.deepEqual(await listHistory(blocked.directory), [])
  const doc = await createProject(path.join(dir, 'Duo'), base)
  const controller = new AbortController()
  controller.abort()
  await assert.rejects(applyEdit(doc.directory, doc.hash, change, { signal: controller.signal }), { name: 'AbortError' })
  await assert.rejects(applyEdit(doc.directory, doc.hash, request(0, 3)), /Select the entire hairpin/)
  const preview = await previewEdit(base, change, { pages: true })
  assert.match(preview.pages[0].svg, /data-role="hairpin" data-a="n:lower\.1:3\/m2"/)
  assert.deepEqual(await listHistory(doc.directory), [])
  assert.equal(await fs.readFile(doc.path, 'utf8'), base)
  const saved = await applyEdit(doc.directory, doc.hash, change)
  await assert.rejects(applyEdit(doc.directory, doc.hash, change), /score changed/)
  const history = await listHistory(doc.directory)
  assert.equal(history.length, 2)
  assert.equal(await fs.readFile(doc.path, 'utf8'), expected)
  const previous = historySteps(history, history.findIndex(item => item.id === saved.id)).previous
  assert.equal(await readSnapshot(doc.directory, previous), base)
})
