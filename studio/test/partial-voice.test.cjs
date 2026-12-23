'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { emptyScore } = require('../templates.cjs')
const { createProject } = require('../project.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, exportScore, inspect, playback } = require('../engine.cjs')
const { makeIndex, phraseBetween } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')

const upper = "c'4 d'4 e'4 f'4"
const sim = (...voices) => '<< ' + voices.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
const score = (...bars) => emptyScore('empty', 'Stimmen 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % s4 r2 s4').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = (index, bar = '1', stream = 'melody') => ({ stream, bar, index, head: 0 })
const add = (source, index, last, bar = '1') =>
  editScore(source, { ...point(index, bar), action: 'addVoice', end: { bar, index: last } })
const invalid = { code: 'invalid_edit' }, unsupported = { code: 'unsupported_edit' }

async function rendered(source) {
  const [events, summary, { pages }, { midi, bar_map }] = await Promise.all([
    listEvents(source), inspect(source), engrave(source), playback(source),
  ])
  const index = makeIndex({ pages, summary }, events)
  assert.equal(index.ordered.length, events.length)
  return { events, index, midi, bar_map, anchors: pages[0].anchors.map(a => a.a) }
}

test('only the selected beats have a printed rest, with a real anchor and unchanged sound', async () => {
  const source = score(upper)
  const before = await playback(source)
  for (const [first, last, branch, at, hidden] of [
    [2, 3, 's2 r2', 5, [4]], [0, 1, 'r2 s2', 4, [5]], [1, 2, 's4 r2 s4', 5, [4, 6]],
    [1, 1, 's4 r4 s2', 5, [4, 6]], [0, 3, 'r1', 4, []],
  ]) {
    const added = await add(source, first, last)
    assert.deepEqual(added, { source: score(sim(upper, branch)), focus: point(at) })
    const { midi, bar_map, events, index, anchors } = await rendered(added.source)
    assert.deepEqual(midi, before.midi)
    assert.deepEqual(bar_map.bars, before.bar_map.bars)
    const rest = index.byID.get('n:melody.1:' + at)
    assert.equal(rest.heads[0].role, 'rest')
    assert.deepEqual([rest.voice, rest.voiceIndex, rest.onset], [2, at - 4, first * 128])
    assert.deepEqual((events[0].hiddenRests || []).map(r => r.index), hidden)
    for (const j of hidden) assert.ok(!anchors.includes('n:melody.1:' + j))
    const removed = await editScore(added.source, { ...added.focus, action: 'removeVoice', voice: 2 })
    assert.equal(removed.source, source)
  }
  const whole = await editScore(source, { ...point(2), action: 'addVoice' })
  assert.deepEqual(whole, { source: score(sim(upper, 'r2 r2')), focus: point(5) })
})

test('an additional piano voice preserves the lower staff, chord, text, comments and spelling', async () => {
  const music = "<c' e'>4-1\\p g'8 a'8 b'2^\"dolce { } 100%\""
  const piano = emptyScore('piano', 'Etüde 🎼')
    .replace('upper.1 = { R1 }', '% upper.1 = { R1 }\n  upper.1  = {   ' + music + ' } % { s2 }')
    .replace('lower.1 = { R1 }', 'lower.1 = { c2 d2 }')
    .replaceAll('\n', '\r\n')
  const added = await editScore(piano, {
    ...point(0, '1', 'upper'), head: 1, action: 'addVoice', end: point(2, '1', 'upper'),
  })
  assert.equal(added.source, piano.replace('{   ' + music + ' }', '{ ' + sim('  ' + music, 'r2 s2') + ' }'))
  assert.deepEqual(added.focus, point(4, '1', 'upper'))
  const { midi, index } = await rendered(added.source)
  assert.deepEqual(midi, (await playback(piano)).midi)
  assert.equal(index.byID.get('n:upper.1:0').heads.length, 2)
  assert.equal(index.byID.get('n:lower.1:1').onset, 256)
  assert.equal((await editScore(added.source, { ...added.focus, action: 'removeVoice' })).source, piano)
})

test('step input and selected pitch edits stay between the hidden beats, including offset input', async () => {
  const { source } = await add(score(upper), 1, 2)
  const input = (s, i, pitch, offset, duration = '4') =>
    editScore(s, { ...point(i), action: 'input', pitch, offset, duration })
  const late = await input(source, 5, 'b', 128)
  assert.deepEqual(late, { source: score(sim(upper, 's4 r4 b4 s4')), focus: point(6) })
  const first = await input(source, 5, 'g')
  const second = await input(first.source, 6, 'a')
  assert.equal(second.source, score(sim(upper, 's4 g4 a4 s4')))
  const { index, midi } = await rendered(second.source)
  const notes = parseMidi(midi).notes
  assert.deepEqual(notes.filter(n => n.key < 60).map(n => [n.key, n.time, n.end]), [[55, 0.625, 1.25], [57, 1.25, 1.875]])
  assert.deepEqual(notes.filter(n => n.key >= 60).map(n => n.key), [60, 62, 64, 65])
  const phrase = phraseBetween(index.byID.get('n:melody.1:5'), index.byID.get('n:melody.1:6'))
  assert.deepEqual(phrase.map(e => e.index), [5, 6])
  assert.equal(phrase[1].gapAfter, true)
  for (const [change, music] of [
    [{ operation: 'transpose', semitones: 12 }, "s4 g'4 a'4 s4"],
    [{ operation: 'interval', steps: 1, semitones: 2 }, 's4 a4 b4 s4'],
    [{ operation: 'articulation', value: '-.' }, 's4 g4-. a4-. s4'],
  ]) {
    const result = await editScore(second.source, { ...point(5), action: 'range', end: point(6), ...change })
    assert.equal(result.source, score(sim(upper, music)))
    assert.deepEqual(result.focus, point(5))
  }
  for (const index of [4, 6]) await assert.rejects(input(source, index, 'g'), unsupported)
  await assert.rejects(input(source, 5, 'g', undefined, '2.'), unsupported)
  await assert.rejects(editScore(second.source, { ...point(5), action: 'removeVoice' }), unsupported)
  const shown = await editScore(source, { ...point(4), action: 'restVisibility', visible: true })
  assert.equal(shown.source, score(sim(upper, 'r4 r2 s4')))
})

test('selecting a partial second voice creates an independent third and fourth voice', async () => {
  const low = 's4 g4 a4 s4', rests = 's4 r2 s4'
  const original = score(sim(upper, low))
  const three = await add(original, 5, 6)
  assert.deepEqual(three, { source: score(sim(upper, low, rests)), focus: point(9) })
  const four = await add(three.source, 9, 9)
  assert.deepEqual(four, { source: score(sim(upper, low, rests, rests)), focus: point(12) })
  const { midi, index } = await rendered(four.source)
  assert.deepEqual(midi, (await playback(original)).midi)
  assert.equal(index.byID.get('n:melody.1:9').voice, 3)
  assert.equal(index.byID.get('n:melody.1:12').voice, 4)
  await assert.rejects(add(four.source, 12, 12), /at most four/)
  const removed = await editScore(four.source, { ...four.focus, action: 'removeVoice', voice: 4 })
  assert.equal(removed.source, three.source)
})

test('exact boundaries cover complete tuplets, split spacers, pickups and local meter changes', async () => {
  const tuplet = "\\tuplet 3/2 { c'8 d'8 e'8 } g'4 a'2"
  const triplet = await add(score(tuplet), 0, 2)
  assert.deepEqual(triplet, { source: score(sim(tuplet, 'r4 s2.')), focus: point(5) })
  await assert.rejects(add(score(tuplet), 1, 2), /writable start and end/)
  await assert.rejects(add(score(tuplet), 0, 1), /writable start and end/)
  const uneven = "c'2 d'8 e'8 f'4"
  assert.deepEqual(await add(score(uneven), 2, 2), { source: score(sim(uneven, 's2 s8 r8 s4')), focus: point(6) })
  const source = score(upper, "f'2 g'8", 'R1*5/4')
    .replace('melody.1 =', "melody.0 = { e'8 f'8 }\r\nmelody.1 =")
    .replace('\\melody.1 | \\melody.2 | \\melody.3 |',
      '\\partial 4 \\melody.0 | \\melody.1 | \\time 5/8 \\melody.2 | \\time 5/4 \\melody.3 |')
  for (const [bar, notes, from, rest, index] of [
    ['0', "e'8 f'8", 1, 's8 r8', 3], ['2', "f'2 g'8", 1, 's2 r8', 3], ['3', 'R1*5/4', 0, 'r1 r4', 1],
  ]) {
    const result = await add(source, from, from, bar)
    assert.equal(result.source, source.replace(notes, sim(notes, rest)))
    assert.deepEqual(result.focus, point(index, bar))
    const { midi } = await rendered(result.source)
    assert.deepEqual(midi, (await playback(source)).midi)
  }
})

test('stale or discontinuous endpoints cannot silently create or edit another voice', async () => {
  const source = score(sim(upper, 's4 g4 a4 s4'), upper)
  for (const end of [null, {}, point(-1), point(0), point(4), point(2, '2'), point(2, '1', 'other'),
    { bar: '1', index: '2' }, { ...point(2), head: 1 }]) {
    await assert.rejects(editScore(source, { ...point(1), action: 'addVoice', end }), invalid)
  }
  await assert.rejects(add(source, 4, 5), invalid)
  await assert.rejects(add(source, 5, 7), invalid)
  const gap = score(sim(upper, 'g4 s4 a4 s4'))
  await assert.rejects(add(gap, 4, 6), invalid)
  const range = (s, first, last, operation = 'transpose') =>
    editScore(s, { ...point(first), action: 'range', operation, semitones: 12, end: point(last) })
  await assert.rejects(range(gap, 4, 6), unsupported)
  await assert.rejects(range(source, 5, 7), unsupported)
  await assert.rejects(range(gap, 4, 6, 'slur'), unsupported)
  // Two real attacks between spacers are continuous in voice two.
  const slurred = await range(source, 5, 6, 'slur')
  assert.equal(slurred.source, source.replace('s4 g4 a4 s4', 's4 g4( a4) s4'))
  assert.deepEqual(slurred.focus, point(5))
  assert.equal((await range(slurred.source, 5, 6, 'slur')).source, source)
  await assert.rejects(range(score('s4 g4 a4 s4'), 1, 2), unsupported)
  for (const music of ["c'2 " + sim("e'2", 'r2'), sim(upper, 'r2'), "c'2 \\clef bass d2", "\\grace { d'8 } e'1"]) {
    await assert.rejects(add(score(music), 0, 0), unsupported)
  }
  await assert.rejects(editScore(emptyScore('jazz', 'Band'), {
    ...point(0, '1', 'drumPart'), action: 'addVoice', end: { bar: '1', index: 0 },
  }), unsupported)
})

test('adding a branch never breaks a cross-bar tie, slur, glissando or sung lyric', async () => {
  for (const source of [score("c'2 c'2~", "c'2 c'2"), score("c'2 c'2(", "d'2) c'2"), score("c'1\\glissando", "g'1")]) {
    assert.deepEqual((await check(source)).errors, [])
    for (const bar of ['1', '2']) await assert.rejects(add(source, 0, 0, bar), unsupported)
  }
  const sung = await editScore(score(upper), { ...point(0), action: 'lyrics', verse: 1, text: 'Gu-ten Mor-gen' })
  await assert.rejects(add(sung.source, 1, 2), unsupported)
  const music = "c'4\\p\\< d'4 e'4 f'4\\f"
  const added = await add(score(music), 1, 2)
  assert.equal(added.source, score(sim(music, 's4 r2 s4')))
  assert.deepEqual((await playback(added.source)).midi, (await playback(score(music))).midi)
})

test('the CLI previews, saves, checks the source revision and exports a silent partial voice', async t => {
  const dir = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-partial-voice-')))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const source = score(upper)
  const doc = await createProject(path.join(dir, 'Stimmen'), source)
  function run(args, success = true) {
    const child = spawnSync(process.execPath, [path.resolve(__dirname, '../ariolos'), '--json', ...args],
      { cwd: dir, timeout: 30000, encoding: 'utf8' })
    assert.ifError(child.error)
    assert.equal(child.status === 0, success, child.stderr + child.stdout)
    return JSON.parse(child.stdout)
  }
  const { hash } = run(['events', doc.path])
  const request = { ...point(2), action: 'addVoice', end: { bar: '1', index: 3 } }
  assert.equal(run(['edit', doc.path, hash, JSON.stringify({ ...request, end: point(0) })], false).code, 'invalid_edit')
  const args = [doc.path, hash, JSON.stringify(request)]
  const preview = run(['preview-edit', ...args])
  assert.equal(preview.source, score(sim(upper, 's2 r2')))
  assert.equal(await fs.readFile(doc.path, 'utf8'), source)
  const saved = run(['edit', ...args])
  assert.deepEqual(saved.focus, point(5))
  assert.notEqual(saved.hash, hash)
  run(['edit', ...args], false)
  assert.equal(await fs.readFile(doc.path, 'utf8'), preview.source)
  const { path: svg } = run(['export', doc.path, '--svg'])
  const output = await fs.readFile(svg, 'utf8')
  assert.match(output, /data-a="n:melody\.1:5"/)
  assert.doesNotMatch(output, /data-a="n:melody\.1:4"/)
  const { path: midi } = run(['export', doc.path, '--midi'])
  assert.deepEqual(await fs.readFile(midi), await exportScore(source, 'midi'))
})
