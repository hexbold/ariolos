'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { Session } = require('../session.cjs')
const { starter } = require('../operations.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { makeIndex } = require('../renderer/notation.js')

async function openDuo(t, violin = "g'1") {
  const source = (await starter('Duo', 'violin-piano'))
    .replace('violinPart.1 = { R1 }', 'violinPart.1 = { ' + violin + ' }')
    .replace('upper.1 = { R1 }', "upper.1 = { <c' e'>2 d'2 }")
    .replace('lower.1 = { R1 }', 'lower.1 = { c1 }')
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-parts-')))
  const ready = Promise.withResolvers()
  const session = new Session((name, data) => {
    if (name === 'ready') ready.resolve(data)
    if (name === 'error') ready.reject(new Error(data.message))
  })
  t.after(async () => {
    session.close()
    await session.historyQueue
    await fs.rm(root, { force: true, recursive: true })
  })
  const { directory, path: file, hash } = await createProject(path.join(root, 'Duo'), source)
  await session.open(directory)
  await ready.promise
  await session.historyQueue
  return { session, directory, file, hash, source }
}

test('part view uses engraved positions for hit testing and complete score lines for source edits', async t => {
  const { session, directory, file, hash, source } = await openDuo(t)
  const before = await listHistory(directory)
  const view = await session.partView(file, hash, 'upper')
  assert.equal(view.hash, hash)
  assert.equal(view.partId, 'upper')
  assert.equal('source' in view, false)
  assert.deepEqual(view.summary.streams, ['upper', 'lower'])
  const index = makeIndex(view, view.events)
  assert.equal(index.ordered.length, 3)
  assert.equal(index.byID.get('n:upper.1:0').heads.length, 2)
  assert.deepEqual(index.ordered.map(({ sourceSpan: s }) => source.slice(s.start, s.end)), ["<c' e'>2", "d'2", 'c1'])
  for (const note of index.ordered) {
    assert.deepEqual(note.sourceSpan.heads.map(([a, b]) => source.slice(a, b)), note.pitches)
    assert.equal(note.heads[0].line, note.line)
    assert.notEqual(note.sourceLine, note.line)
    assert.ok(source.split('\n')[note.sourceLine - 1].startsWith(note.stream + '.1 = '))
  }
  await assert.rejects(session.partView(file, hash, 'lower'))
  await assert.rejects(session.partView(file, 'stale', 'upper'), /changed/)
  await assert.rejects(session.partView(file + '.other', hash, 'upper'), /changed/)
  assert.equal(await fs.readFile(file, 'utf8'), source)
  assert.deepEqual(await listHistory(directory), before)
})

test('a written part navigates to the original concert heads even when a sharp changes subsequent columns', async t => {
  const { session, file, hash, source } = await openDuo(t, "<c'! e'?>2\\p f'4 g'4")
  const concert = await session.partView(file, hash, 'violinPart')
  const written = await session.partView(file, hash, 'violinPart', 'bb')
  const { ordered } = makeIndex(written, written.events)
  assert.deepEqual(ordered.map(e => e.pitches), [["d'", "fs'"], ["g'"], ["a'"]])
  assert.notEqual(ordered[1].col, concert.events[1].col)
  assert.deepEqual(ordered.map(e => e.sourceSpan), concert.events.map(e => e.sourceSpan))
  assert.deepEqual(ordered.map(({ sourceSpan: s }) => source.slice(s.start, s.end)), ["<c'! e'?>2", "f'4", "g'4"])
  const dynamic = ordered[0].sourceSpan.marks.find(m => m.role === 'dynamic')
  assert.equal(source.slice(dynamic.start, dynamic.end), '\\p')
  for (const note of ordered) {
    assert.deepEqual(note.sourceSpan.heads.map(([a, b]) => source.slice(a, b)), note.sounding)
    assert.equal(note.heads[0].col, note.col)
  }
})

test('an edit in a hidden staff while engraving invalidates a part before it reaches the editor', async t => {
  const { session, file, hash, source } = await openDuo(t)
  const render = session.render.bind(session)
  const changed = source.replace("g'1", "a'1")
  assert.notEqual(source, changed)
  session.render = async (...args) => {
    const view = await render(...args)
    await fs.writeFile(file, changed)
    return view
  }
  await assert.rejects(session.partView(file, hash, 'upper'), /changed|aborted/i)
  assert.equal(await fs.readFile(file, 'utf8'), changed)
})
