'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { emptyScore } = require('../templates.cjs')
const { projectPart } = require('../ensemble.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { Session, applyEdit, previewEdit } = require('../session.cjs')
const { playback, engrave } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')

const command = '\\tempo "Andante" 4 = 60'
const four = "c'4 d'4 " + command + " e'4 f'4"
const two = "g'2 <c'' e''>2\\p"
const score = (violin, upper, lower = 'c1') => emptyScore('violin-piano', 'Duo 🎵')
  .replace('violinPart.1 = { R1 }', 'violinPart.1 = { ' + violin + ' } % Allegro')
  .replace('upper.1 = { R1 }', 'upper.1 = { ' + upper + ' }')
  .replace('lower.1 = { R1 }', 'lower.1 = { ' + lower + ' }')
  .replaceAll('\n', '\r\n')
const unsupported = { code: 'unsupported_edit' }

async function fixture(t, source, open = false) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-part-tempo-')))
  let session
  t.after(async () => {
    session?.close()
    await session?.historyQueue
    await fs.rm(root, { force: true, recursive: true })
  })
  const doc = await createProject(path.join(root, 'Duo'), source)
  if (open) {
    const ready = Promise.withResolvers()
    session = new Session((name, data) => {
      if (name === 'ready') ready.resolve()
      if (name === 'error') ready.reject(new Error(data.message))
    })
    await session.open(doc.directory)
    await ready.promise
    await session.historyQueue
  }
  return { ...doc, session }
}

async function clock(source) {
  const { midi, bar_map } = await playback(source)
  const { duration, timeline } = parseMidi(midi, bar_map)
  return { duration, timeline }
}

test('one shared tempo reaches the first matching piano hand exactly once, including rests', async () => {
  for (const [upper, lower, stream, index] of [
    [two, 'c2 r2', 'upper', 1],
    ["g'1", 'c4 d4 r2', 'lower', 2],
    ["<< { g'1 } \\\\ { b'2 a'2 } >>", 'c2 d2', 'lower', 1],
  ]) {
    const original = score(four, upper, lower)
    const { source, editSource, transfers } = await projectPart(original, 'upper')
    assert.equal(source.replace(command + ' ', ''), editSource)
    assert.equal(editSource.includes(command), false)
    assert.equal(source.includes('violinPart'), false)
    assert.deepEqual([...transfers.keys()], ['m:1/tempo.0'])
    const copy = transfers.get('m:1/tempo.0')
    assert.equal(copy.stream, stream)
    assert.equal(copy.index, index)
    assert.deepEqual(copy.owner, { stream: 'violinPart', bar: '1', index: 2 })
    assert.equal(original.slice(copy.sourceSpan.start, copy.sourceSpan.end), command)
    const time = await clock(source)
    assert.deepEqual(time, await clock(original))
    assert.equal(time.duration, 3.25)
    assert.match((await engrave(source)).pages[0].svg, /data-role="tempo" data-a="m:1\/tempo\.0" aria-label="Andante"/)
  }
})

test('own and inherited marks share the original chronological anchors and source ranges in written parts', async t => {
  const violin = "c'4 d'4 " + command + " e'4\\p f'4"
  const upper = "g'4 \\tempo \"Ora\" 8=180 a'2 \\tempo 4 = 120 b'4"
  const original = score(violin, upper)
  const { session, path: file, hash, directory } = await fixture(t, original, true)
  const before = await listHistory(directory)
  const concert = await session.partView(file, hash, 'violinPart')
  const written = await session.partView(file, hash, 'violinPart', 'bb')
  assert.deepEqual(concert.midi, written.midi)
  assert.deepEqual(parseMidi(written.midi, written.barMap).timeline, (await clock(original)).timeline)
  const index = makeIndex(written, written.events)
  const signs = index.marks.flat().filter(m => m.role === 'tempo' && m.atBeat)
  assert.equal(signs.length, 3)
  const events = index.ordered
  assert.deepEqual(events.map(e => e.pitches[0]), ["d'", "e'", "fs'", "g'"])
  assert.deepEqual(events.map(e => e.sourceSpan), concert.events.map(e => e.sourceSpan))
  assert.deepEqual(events.map(({ sourceSpan: s }) => original.slice(s.start, s.end)), ["c'4", "d'4", "e'4", "f'4"])
  for (const [i, token] of ['\\tempo "Ora" 8=180', command, '\\tempo 4 = 120'].entries()) {
    const e = events[i + 1], tempo = e.beatTempo
    assert.equal(signs.find(m => m.anchor.a === 'm:1/tempo.' + i)?.event, e)
    if (i === 1) {
      assert.equal(tempo.readOnly, undefined)
      assert.equal(tempo.owner, undefined)
      assert.equal(tempo.label, 'Andante')
      const dynamic = e.sourceSpan.marks.find(m => m.role === 'dynamic')
      assert.equal(original.slice(dynamic.start, dynamic.end), '\\p')
    } else {
      assert.equal(tempo.readOnly, true)
      assert.deepEqual(tempo.owner, { stream: 'upper', bar: '1', index: i === 0 ? 1 : 2 })
      assert.equal(original.slice(tempo.sourceSpan.start, tempo.sourceSpan.end), token)
    }
  }
  assert.equal(await fs.readFile(file, 'utf8'), original)
  assert.deepEqual(await listHistory(directory), before)
})

test('written edits keep synthetic tempos out of the score and preserve original tempo commands byte for byte', async t => {
  const original = score(two, four)
  const { path: file, hash, directory } = await fixture(t, original)
  const point = { stream: 'violinPart', bar: '1', index: 1 }
  const change = { ...point, action: 'pitch', pitch: "e''", written: 'bb', part: point.stream }
  const expected = original.replace("<c'' e''>", "<d'' e''>")
  assert.equal((await previewEdit(original, change)).source, expected)
  const key = await previewEdit(original, { ...change, action: 'keyChange', key: 'g', mode: 'major' })
  assert.equal(key.source, original.replaceAll('\\key c \\major', '\\key f \\major'))
  for (const fields of [{ remove: true }, { unit: '4', bpm: 98 }])
    await assert.rejects(previewEdit(original, { ...point, ...fields, action: 'tempo', atBeat: true }), unsupported)
  assert.equal(await fs.readFile(file, 'utf8'), original)
  await applyEdit(directory, hash, change)
  assert.equal(await fs.readFile(file, 'utf8'), expected)
  assert.deepEqual(await clock(expected), await clock(original))
  const own = score(four, "c'4 \\tempo 4=92 d'4 e'2")
  const updated = await previewEdit(own, { ...change, index: 2, pitch: "g'" })
  assert.equal(updated.source, own.replace(command + " e'4", command + " f'4"))
})

test('omitting a singer cannot enable local tempo edits forbidden in the score', async t => {
  const { source } = await editScore(score("c'4 d'4 e'4 f'4", two), {
    action: 'lyrics', stream: 'violinPart', bar: '1', index: 0, verse: 1, text: 'Gu-ten Mor-gen',
  })
  const projected = await projectPart(source, 'upper')
  assert.ok((await listEvents(projected.source))[1].beatTempo)
  const { session, path: file, hash } = await fixture(t, source, true)
  const view = await session.partView(file, hash, 'upper')
  assert.ok(view.events.every(e => !e.beatTempo && e.tempo.bpm === 96))
  await assert.rejects(previewEdit(source, { action: 'tempo', stream: 'upper', bar: '1', index: 1,
    atBeat: true, bpm: 60, unit: '4' }), unsupported)
})

test('no guessed tempo inside sustained music, unsupported voices or duplicate onsets', async () => {
  for (const original of [
    score(four, "g'1"),
    score(four, "g'2. r4", 'R1'),
    score(four, "<< { g'1 } \\\\ { c'2 d'2 } >>"),
    score(four, "c'2 " + command + " d'2"),
    score("c'4 \\tempo 4=102 d'4 " + command + " e'4 f'4", two),
  ]) await assert.rejects(projectPart(original, 'upper'), unsupported)
  // An edit that consumes the only matching rest cannot round-trip to a written part.
  const source = score("g'2 r2", four)
  await assert.rejects(previewEdit(source, { action: 'input', pitch: "a'", duration: '1',
    written: 'bb', part: 'violinPart', stream: 'violinPart', bar: '1', index: 0 }), unsupported)
})

test('CLI part exports preserve the performed tempo and written SVG without adding a second command on disk', async t => {
  const source = score(two, four)
  const doc = await fixture(t, source)
  const run = (...args) => {
    const result = spawnSync(process.execPath, [path.resolve(__dirname, '../ariolos'), '--json', 'export',
      doc.directory, '--part', 'violinPart', ...args], { encoding: 'utf8', timeout: 30000 })
    assert.ifError(result.error)
    assert.equal(result.status, 0, result.stderr + result.stdout)
    return JSON.parse(result.stdout).path
  }
  const svg = await fs.readFile(run('--svg', '--written', 'bb'), 'utf8')
  assert.match(svg, /data-role="tempo" data-a="m:1\/tempo\.0" aria-label="Andante"/)
  assert.match(svg, /data-a="n:violinPart\.1:1\/h1"/)
  assert.doesNotMatch(svg, /n:upper|n:lower/)
  const midi = parseMidi(await fs.readFile(run('--midi')))
  assert.deepEqual(midi.notes.map(n => [n.key, n.time, n.end]), [[67, 0, 1.25], [72, 1.25, 3.25], [76, 1.25, 3.25]])
  assert.equal(await fs.readFile(doc.path, 'utf8'), source)
  assert.deepEqual(await listHistory(doc.directory), [])
})
