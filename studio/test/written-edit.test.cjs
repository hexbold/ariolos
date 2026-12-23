'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { emptyScore } = require('../templates.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { Session, previewEdit, applyEdit } = require('../session.cjs')
const { editBarBlock } = require('../append-bar.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { makeIndex } = require('../renderer/notation.js')
const { writtenPart } = require('../written-part.cjs')
const { projectPart } = require('../ensemble.cjs')

const id = 'clarinetTwo'
const point = { stream: id, bar: '1', index: 0 }
const address = { ...point, written: 'bb', part: id }
const initial = emptyScore('orchestra', 'Duo 🎵')
  .replace('clarinetOne.1 = { R1 }', "clarinetOne.1 = { g'1 } % erste Stimme")
  .replace('clarinetTwo.1 = { R1 }', 'clarinetTwo.1 = { R1 } % zweite Stimme')
  .replaceAll('\n', '\r\n')
const score = music => initial.replace(id + '.1 = { R1 }', id + '.1 = { ' + music + ' }')
const run = async (before, change) => (await previewEdit(before, { ...address, ...change })).source

test('written clarinet · a second-voice grace on a triplet preserves the other voice and all logical offsets', async () => {
  const part = group => score("<< { \\grace { d''16 } c''1 } \\\\ { \\tuplet 3/2 { c8 " + group + "d8 e8 } f2. } >>")
  const added = await run(part(''), { action: 'grace', index: 2, kind: 'grace', notes: [{ pitch: 'g', duration: '16' }] })
  assert.equal(added, part('\\grace { f16 } '))
  const printed = await writtenPart((await projectPart(added, id)).editSource, 'bb')
  assert.match(printed, /\\tuplet 3\/2 \{ d8 \\grace \{ g16 \} e8 fs8 \} g2\./)
  assert.equal(await run(added, { action: 'grace', index: 2, remove: true }), part(''))
})

test('a grace entered on the written clarinet triplet round-trips at concert pitch and leaves the other part untouched', async () => {
  const music = "\\tuplet 3/2 { c'8 d'8 e'8 } f'2."
  const start = score(music)
  const moved = await run(start, { action: 'grace', kind: 'acciaccatura', notes: [{ pitch: "e'", duration: '16' }] })
  assert.equal(moved, score(music.replace("c'8", "\\acciaccatura { d'16 } c'8")))
  const printed = await writtenPart((await projectPart(moved, id)).editSource, 'bb')
  assert.match(printed, /\\tuplet 3\/2 \{ \\acciaccatura \{ e'16 \} d'8 e'8 fs'8 \} g'2\./)
  assert.equal(await run(moved, { action: 'grace', remove: true }), start)
})

test('orchestral part · D4 as written is stored as C4 and sounds as C4 with either display', async t => {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-concert-')))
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
  const { directory, path: file, hash } = await createProject(path.join(root, 'Orchester'), initial)
  const change = { ...address, action: 'input', pitch: "d'", duration: '4' }
  const expected = score("c'4 r4 r2")
  assert.equal((await previewEdit(initial, change)).source, expected)
  assert.equal(await fs.readFile(file, 'utf8'), initial)
  const saved = await applyEdit(directory, hash, change)
  assert.equal(await fs.readFile(file, 'utf8'), expected)
  await assert.rejects(applyEdit(directory, hash, change), /changed/)
  await session.open(directory)
  await ready.promise
  await session.historyQueue
  const history = await listHistory(directory)
  const concert = await session.partView(file, saved.hash, id)
  const written = await session.partView(file, saved.hash, id, 'bb')
  const first = makeIndex(written, written.events).byID.get('n:clarinetTwo.1:0')
  assert.deepEqual(first.pitches, ["d'"])
  assert.deepEqual(first.sounding, ["c'"])
  assert.deepEqual(first.keyChange, { key: 'd', mode: 'major' })
  assert.equal(expected.split('\n')[first.sourceLine - 1].trim(), "clarinetTwo.1 = { c'4 r4 r2 } % zweite Stimme")
  assert.deepEqual(concert.events[0].pitches, first.sounding)
  assert.notEqual(written.pages[0].svg, concert.pages[0].svg)
  assert.deepEqual(written.midi, concert.midi)
  assert.deepEqual(parseMidi(written.midi).notes.map(n => [n.program, n.key]), [[71, 60]])
  assert.deepEqual(await listHistory(directory), history)
  const raised = await run(expected, { action: 'transpose', semitones: 1 })
  assert.equal(raised, score("cs'4 r4 r2"))
  assert.equal(await run(raised, { action: 'accidental', value: 'enharmonic' }), score("df'4 r4 r2"))
})

test('absolute and relative changes use the displayed pitch, accidental, chord root and slash bass', async () => {
  const before = score("e'2 c'2")
  // The score's E looks like F sharp in the part. Removing the sharp
  // should write an E flat in score.ly, not a sounding E natural.
  assert.equal(await run(before, { action: 'accidental', value: 'natural' }), score("ef'2 c'2"))
  assert.equal(await run(before, { action: 'pitch', pitch: "f'" }), score("ef'2 c'2"))
  assert.equal(await run(before, { action: 'harmony', value: 'D7/F#' }),
    score("e'2^\\markup { \\bold \"C7/E\" } c'2"))
  assert.equal(await run(before, { action: 'grace', kind: 'acciaccatura', notes: [{ pitch: "e'", duration: '16' }] }),
    score("\\acciaccatura { d'16 } e'2 c'2"))
  assert.equal(await run(initial, { action: 'input', pitches: ["d'", "fs'", "a'"], duration: '2' }),
    score("<c' e' g'>2 r2"))
  assert.equal(await run(before, { action: 'range', operation: 'interval', steps: 1, semitones: 2,
    end: { bar: '1', index: 1 } }), score("fs'2 d'2"))
  assert.equal(await run(before, { action: 'batchPitches', semitones: 1,
    targets: [{ ...point, head: 0, pitch: "fs'" }] }), score("f'2 c'2"))
  assert.equal((await previewEdit(before, { action: 'batchArticulation', value: '->', part: id, written: 'bb',
    targets: [{ ...point, head: 0, pitch: "fs'" }, { ...point, index: 1, head: 0, pitch: "d'" }] })).source,
    score("e'2-> c'2->"))
})

test('a change of written key affects the sounding score and respects all neighbouring notes', async () => {
  const before = score("d'1")
  const after = await run(before, { action: 'keyChange', key: 'g', mode: 'major' })
  assert.equal(after, before.replaceAll('\\key c \\major', '\\key f \\major'))
  const written = await writtenPart((await projectPart(after, id)).source, 'bb')
  assert.ok(written.includes('\\key g \\major'))
})

test('a written tied pitch crosses definitions in one edit, even in a solo project', async () => {
  const { source } = await editBarBlock(emptyScore('empty', 'Solo'), { action: 'bars', operation: 'append', count: 1 })
  const tied = source.replace('melody.1 = { R1 }', "melody.1 = { c'1~ }")
    .replace('melody.2 = { R1 }', "melody.2 = { c'1 }")
  const result = await run(tied, { stream: 'melody', part: 'melody', bar: '2', action: 'pitch', pitch: "e'" })
  assert.equal(result, tied.replaceAll("c'1", "d'1"))
})

test('mismatched streams, stale written targets and actions without written pitch are rejected', async () => {
  const before = score("e'2 c'2")
  for (const change of [
    { action: 'pitch', pitch: "f'", stream: 'clarinetOne' },
    { action: 'pitch', pitch: "f'", written: 'constructor' },
    { action: 'pitch', pitch: "f'", written: null },
    { action: 'source', source: initial },
    { action: 'batchPitches', semitones: 1, targets: [{ ...point, head: 0, pitch: "e'" }] },
    { action: 'batchPitches', semitones: 1, targets: [{ ...point, stream: 'clarinetOne', head: 0, pitch: "a'" }] },
  ]) await assert.rejects(run(before, change))
})
