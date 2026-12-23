'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { emptyScore } = require('../templates.cjs')
const { editEnsemble } = require('../ensemble.cjs')
const { editBarBlock } = require('../append-bar.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { Session } = require('../session.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { sourcePositions } = require('../renderer/source-positions.js')

const alto = 'altoPart', soprano = 'sopranoPart'
const label = '\\sectionLabel "Refrain"', letter = '\\mark \\default'
const treble = '\\clef treble', bass = '\\clef bass'

async function duet() {
  const piano = emptyScore('piano', 'Stimmen 🎼').replaceAll('\n', '\r\n')
  const group = await editEnsemble(piano, { action: 'ensemble',
    parts: [{ instrument: 'soprano' }, { instrument: 'alto', join: true }, { id: 'upper' }] })
  const music = group.source.replace('sopranoPart.1 = { R1 }', "sopranoPart.1 = { g'4 a'4 b'4 c''4 }")
    .replace('altoPart.1 = { R1 }', "altoPart.1 = { e'4\\p d'4 \\clef bass e4 f4 }")
  let { source } = await editBarBlock(music, { action: 'bars', operation: 'append', count: 1 })
  // The declaration order differs from printed order. Both alto verses
  // also have identical words, so matching their text is insufficient.
  const line = 'Gu-ten __ _ Tag'
  for (const [stream, verse, text] of [[alto, 1, line], [soprano, 1, 'Gu-ten Mor-gen'], [alto, 2, line]])
    source = (await editScore(source, { action: 'lyrics', stream, bar: '1', index: 0, verse, text })).source
  return source.replaceAll(' _ Tag }', ' _ "Tag" }')
    .replace('\\sopranoPart.1 |', label + ' \\sopranoPart.1 |')
    .replace('\\sopranoPart.2 |', letter + ' \\sopranoPart.2 |')
    .replace('\\altoPart.2 |', treble + ' \\altoPart.2 |')
}

function checkLinks(source, view, part) {
  const text = source.replaceAll('\r\n', '\n')
  const index = makeIndex(view, view.events)
  const { target, selection } = sourcePositions(source, index)
  const marks = index.marks.flat()
  function link(anchor, token, after, stream = alto) {
    const owner = text.indexOf(after)
    assert.ok(owner >= 0, after)
    const start = text.indexOf(token, owner + after.length), end = start + token.length
    assert.ok(start >= 0, token)
    const mark = marks.find(m => m.anchor.a === anchor)
    assert.ok(mark, anchor)
    assert.equal(mark.event.stream, stream)
    assert.deepEqual(selection(mark.event, 0, mark), { start, end }, anchor)
    assert.ok(target(start, end)?.mark === mark, anchor)
    assert.ok(target(end - 1)?.mark === mark, anchor)
    return mark
  }
  const staff = part ? 0 : 1, assembly = 'altoPart = {'
  link('m:1/clef@' + staff, treble, assembly)
  link('m:1/clef@' + staff + '.0', bass, 'altoPart.1 = {')
  link('m:2/clef@' + staff, treble, '\\altoPart.1 |')
  link('n:altoPart.1:0/m0', '\\p', 'altoPart.1 = {')
  const owner = part ? alto : soprano
  assert.equal(link('m:1/mark', label, 'sopranoPart = {', owner).value, 'Refrain')
  assert.equal(link('m:2/mark', letter, 'sopranoPart = {', owner).value, 'A')

  for (const [i, name] of ['verseOne', 'verseThree'].entries()) {
    const def = name + ' = \\lyricmode {', prefix = 'l:' + (staff + i) + ':'
    for (const [suffix, token, slot] of [['0', 'Gu', 0], ['0/hyphen', '--', 0], ['1', 'ten', 1],
      ['1/extender', '__', 1], ['2', '"Tag"', 3]]) {
      const mark = link(prefix + suffix, token, def)
      assert.equal(mark.verse, i + 1)
      assert.equal(mark.markIndex, slot)
      assert.equal(mark.event.lyricIndex, slot)
    }
    const begin = text.indexOf(def)
    assert.equal(target(text.indexOf(' --', begin)), undefined)
    assert.equal(target(text.indexOf(' _ "', begin) + 1), undefined)
    assert.equal(target(text.indexOf('Gu', begin), text.indexOf('ten', begin) + 3), undefined)
  }
  const otherVerse = 'verseTwo = \\lyricmode {'
  if (part) {
    assert.equal(target(text.indexOf('Gu', text.indexOf(otherVerse))), undefined)
    assert.equal(target(text.indexOf(treble, text.indexOf('sopranoPart = {'))), undefined)
  } else link('l:0:0', 'Gu', otherVerse, soprano)
  return index
}

test('full score and both alto views use the original signs despite renumbered anchors and changed pitches', async t => {
  const source = await duet()
  assert.ok(source.includes('🎼') && source.includes('\r\n'))
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-signs-')))
  const ready = Promise.withResolvers()
  const session = new Session((name, data) => {
    if (name === 'ready') ready.resolve(data)
    if (name === 'error') ready.reject(new Error(data.message))
  })
  t.after(async () => {
    session.close()
    await session.historyQueue
    await fs.rm(root, { recursive: true, force: true })
  })
  const { directory, path: file, hash } = await createProject(path.join(root, 'Duett'), source)
  await session.open(directory)
  const score = await ready.promise
  await session.historyQueue
  const history = await listHistory(directory)
  const events = await listEvents(source, { sourceSpans: true })
  assert.deepEqual(events.map(({ sourceSpan, ...event }) => event), await listEvents(source))
  const full = checkLinks(source, { ...score, events }, false)
  const concert = await session.partView(file, hash, alto)
  const written = await session.partView(file, hash, alto, 'bb')
  for (const view of [concert, written]) {
    const index = checkLinks(source, view, true)
    for (const e of index.ordered) assert.deepEqual(e.sourceSpan, full.byID.get(e.id).sourceSpan)
  }
  assert.deepEqual(written.events[0].sounding, ["e'"])
  assert.deepEqual(written.events[0].pitches, ["fs'"])
  assert.notEqual(written.events[2].col, concert.events[2].col)

  // Remove individual printed pieces. The verified source tokens alone
  // must not redirect to another verse, a nearby sign or the underlying note.
  const missing = new Set(['l:0:0/hyphen', 'l:0:1/extender', 'l:0:2', 'm:1/mark', 'm:1/clef@0.0'])
  const pages = written.pages.map(page => ({ ...page, anchors: page.anchors.filter(a => !missing.has(a.a)) }))
  const partial = makeIndex({ ...written, pages }, written.events)
  partial.marks = partial.marks.map(row => row.filter(m => !missing.has(m.anchor.a)))
  const { target } = sourcePositions(source, partial)
  const text = source.replaceAll('\r\n', '\n')
  for (const token of ['--', '__', '"Tag"', label, bass]) assert.equal(target(text.indexOf(token)), undefined, token)
  assert.equal(target(text.indexOf('Gu --'))?.mark?.anchor.a, 'l:0:0')
  assert.equal(target(text.lastIndexOf(' --') + 1)?.mark?.anchor.a, 'l:1:0/hyphen')
  assert.equal(await fs.readFile(file, 'utf8'), source)
  assert.deepEqual(await listHistory(directory), history)
})
