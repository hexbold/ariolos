'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const { join } = require('node:path')
const { tmpdir } = require('node:os')
const execFile = require('node:util').promisify(require('node:child_process').execFile)
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents, parse, eventsInBar } = require('../edit.cjs')
const { editBatchRestVisibility } = require('../rest-visibility.cjs')
const { playback } = require('../engine.cjs')
const { Session, previewEdit } = require('../session.cjs')
const project = require('../project.cjs')

const at = (index = 0, bar = '1', stream = 'melody', voice = 1) => ({ stream, bar, index, voice })
const focus = ({ stream, bar, index }) => ({ stream, bar, index, head: 0 })
const id = ({ stream, bar, index }) => 'n:' + stream + '.' + bar + ':' + index
const batch = (visible, ...targets) => ({ action: 'batchRestVisibility', visible, targets })
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'

function score(...bars) {
  return emptyScore('empty', 'Pausen').replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % 🎶 s4 r4').join('\n'))
    .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
    .replaceAll('\n', '\r\n')
}

function piano(upper, lower) {
  return emptyScore('piano', 'Duo').replace('upper.1 = { R1 }', 'upper.1 = { ' + upper + ' }')
    .replace('lower.1 = { R1 }', 'lower.1 = { ' + lower + ' }')
}

test('one preview hides rests in both voices and both staves, skipping all disappearing neighbors', async () => {
  const music = r => piano(voices("c''4 " + r + "4 d''2", r + '4 ' + r + '4 ' + r + '2'),
    r + '4 ' + r + '4 f2^"r4 s4"')
  const source = music('r')
  const targets = [at(4, '1', 'upper', 2), at(0, '1', 'lower'), at(1, '1', 'upper'),
    at(5, '1', 'upper', 2), at(3, '1', 'upper', 2), at(1, '1', 'lower')]
  const hidden = await editScore(source, batch(false, ...targets))
  assert.deepEqual(hidden, { source: music('s'), focus: focus(at(0, '1', 'upper')) })
  const preview = await previewEdit(source, batch(false, ...targets), { pages: true })
  assert.deepEqual(preview.focus, hidden.focus)
  const anchors = preview.pages.flatMap(p => p.anchors.map(a => a.a))
  assert.ok(anchors.includes(id(hidden.focus) + '/h0'))
  assert.ok(targets.every(t => !anchors.includes(id(t))))
  const events = await listEvents(hidden.source)
  assert.deepEqual(events.map(id), ['n:upper.1:0', 'n:upper.1:2', 'n:lower.1:2'])
  assert.deepEqual(events[0].hiddenRests.map(t => [id(t), t.voice, t.onset]), [
    ['n:upper.1:1', 1, 128], ['n:upper.1:3', 2, 0], ['n:upper.1:4', 2, 128],
    ['n:upper.1:5', 2, 256], ['n:lower.1:0', 1, 0], ['n:lower.1:1', 1, 128],
  ])
  const shown = await previewEdit(hidden.source, batch(true, ...targets))
  assert.deepEqual(shown, { source, focus: focus(targets[0]) })
  const a = await playback(source), b = await playback(hidden.source)
  assert.deepEqual(b.midi, a.midi)
  assert.deepEqual(b.bar_map.bars, a.bar_map.bars)
})

test('a passage of completely hidden bars keeps one actual selection and preserves scaled durations in a volta', async () => {
  const music = r => score(r + '1*5/4', r + '4*5', "c'1 d'4", r + '1*5/4')
    .replace('\\time 4/4', '\\time 5/4')
    .replace('\\melody.1 | \\melody.2 |', '\\repeat volta 2 { \\melody.1 | \\melody.2 | }')
  const source = music('R')
  const targets = [at(), at(0, '4'), at(0, '2')]
  const out = await previewEdit(source, batch(false, ...targets))
  assert.deepEqual(out, { source: music('s'), focus: focus(at(0, '3')) })
  const hidden = (await listEvents(out.source))[0].hiddenRests
  assert.deepEqual(hidden.map(e => [e.bar, e.durationTicks]), [['1', 640], ['2', 640], ['4', 640]])
  assert.deepEqual(await previewEdit(out.source, batch(true, ...targets)), { source, focus: focus(targets[0]) })
  const after = await playback(out.source)
  assert.deepEqual(after.midi, (await playback(source)).midi)
  assert.deepEqual(after.bar_map.bars.map(b => b.n), [1, 2, 1, 2, 3, 4])
})

test('the last printed event rule holds across the entire selection on each affected staff', async () => {
  const last = /Keep at least one visible note or rest/
  await assert.rejects(editScore(score('r2 r2', 's1', 'R1'), batch(false, at(), at(0, '3'), at(1))), last)
  await assert.rejects(editScore(score(voices('r1', 's2 r2')), batch(false, at(), at(2, '1', 'melody', 2))), last)
  const duo = piano("r2 g'2", 's2 r4 r4')
  await assert.rejects(editScore(duo, batch(false, at(0, '1', 'upper'),
    at(1, '1', 'lower'), at(2, '1', 'lower'))), last)
  const restore = await editScore(piano("g'1", 's2 s2'), batch(true, at(1, '1', 'lower'), at(0, '1', 'lower')))
  assert.deepEqual(restore, { source: piano("g'1", 'r2 r2'), focus: focus(at(1, '1', 'lower')) })
})

test('validate every original voice, visibility and parser token before touching any rest', async () => {
  const source = score(voices("r4 c'4 r2", 's4 r4 g2'))
  const snapshot = { source, ...await parse(source), eventsInBar }
  const run = change => editBatchRestVisibility({ ...snapshot, change })
  const hidden = at(3, '1', 'melody', 2), second = at(4, '1', 'melody', 2)
  for (const change of [batch(false), batch(undefined, at()), batch('false', at()), batch(true, hidden, at()),
    batch(false, at(), hidden), batch(false, at(), at()), batch(true, hidden, { ...hidden }),
    { ...batch(false, at()), targets: {} }, { ...batch(false, at()), action: 'restVisibility' }])
    assert.throws(() => run(change), { code: 'invalid_edit' })
  for (const target of [null, [], {}, { ...second, bar: undefined }, { ...second, index: undefined },
    { ...second, stream: undefined }, { ...second, voice: undefined }, { ...second, voice: '2' },
    { ...second, voice: 1 }, { ...second, stream: 'unknown' }, { ...second, bar: '9' },
    { ...second, index: -1 }, { ...second, head: 1 }, { ...second, index: 4.5 }])
    assert.throws(() => run(batch(false, at(), target)), { code: 'invalid_edit' })
  for (const target of [at(1), at(99)])
    assert.throws(() => run(batch(false, at(), target)), { code: 'unsupported_edit' })
  for (const token of ['r8', 's4', 'r4.', 'r4*2', 'c4']) {
    const changed = source.replace('s4 r4 g2', 's4 ' + token + ' g2')
    assert.throws(() => editBatchRestVisibility({ ...snapshot, source: changed, change: batch(false, at(), second) }),
      { code: 'unsupported_edit' })
  }
})

test('a single protected target stops the entire operation on a rest, skip, tuplet or command', async () => {
  for (const [music, show] of [
    ["r4\\fermata c'4 r2", false], ["r4\\p c'4 r2", false], ["r4 \\breathe c'4 r2", false],
    ["s4^\"s4\" c'4 r2", true], ["c'4\\rest d'4 r2", false], ["\\tuplet 3/2 { r8 d'8 e'8 } r2.", false],
    ["\\tuplet 3/2 { s8 d'8 e'8 } r2.", true], ["s1*1/2 c'2", true],
    ["r4 c'4 \\tempo 4 = 90 d'2", false],
  ]) {
    const source = score(show ? "s2 g'2" : "r2 g'2", music)
    await assert.rejects(editScore(source, batch(show, at(), at(0, '2'))), { code: 'unsupported_edit' })
  }
})

test('only rests allowed by the visibility scan stay available in the event list, including mixed spacer bars', async () => {
  for (const music of ["r4 c'4 \\tempo 4 = 90 d'2", '\\clef bass R1',
    voices("\\grace { c'16 } e'2 r2", 'g2 r2'), "\\tuplet 3/2 { \\grace { c'16 } d'8 e'8 f'8 } r2."]) {
    const source = score(music)
    const free = (await listEvents(source)).filter(e => e.freeRest)
    assert.ok(free.length > 0)
    for (const e of free) {
      assert.equal(e.visibilityLocked, true)
      await assert.rejects(editScore(source, batch(false, at(e.index, e.bar, e.stream, e.voice))),
        { code: 'unsupported_edit' })
    }
  }
  const jazz = await listEvents(emptyScore('jazz', 'Band'))
  assert.deepEqual(jazz.filter(e => e.visibilityLocked).map(id), ['n:drumPart.1:0'])
  const mixed = await listEvents(score(voices("r4 s4 c'2", 's4 r4 g2')))
  assert.deepEqual(mixed[0].hiddenRests.map(t => t.index), [1, 3])
  assert.deepEqual(mixed.filter(e => e.freeRest && !Object.hasOwn(e, 'visibilityLocked')).map(e => e.index), [0, 4])
})

test('512 rests need one event read per searched bar, and a 513th target is rejected', async () => {
  const music = r => score(...Array(8).fill((r + '64 ').repeat(64).trim()), "g'2 r2")
  const source = music('r')
  const targets = Array.from({ length: 512 }, (_, i) => at(i % 64, String(1 + Math.floor(i / 64))))
  const calls = []
  const snapshot = { source, ...await parse(source), eventsInBar: (...args) => {
    calls.push(args[2].label)
    return eventsInBar(...args)
  } }
  const run = change => editBatchRestVisibility({ ...snapshot, change })
  assert.throws(() => run(batch(false, ...targets, at(1, '9'))), { code: 'invalid_edit' })
  assert.deepEqual(calls, [])
  assert.deepEqual(run(batch(false, ...targets)), { source: music('s'), focus: focus(at(0, '9')) })
  assert.deepEqual(calls, ['1', '2', '3', '4', '5', '6', '7', '8', '9'])
})

test('CLI preview, rejected group, one guarded edit and undo preserve the exact project and MIDI', async t => {
  const root = await fs.mkdtemp(join(tmpdir(), 'ariolos-rest-group-'))
  const dir = join(root, 'Project')
  const ready = Promise.withResolvers()
  const session = new Session((name, value) => {
    if (name === 'ready') ready.resolve(value)
    if (name === 'error') ready.reject(new Error(value.message))
  })
  t.after(async () => {
    session.close()
    await session.historyQueue
    await fs.rm(root, { force: true, recursive: true })
  })
  const source = score("\\grace { d'16 } e'4 r4 r2", 'R1')
  const expected = score("\\grace { d'16 } e'4 s4 s2", 's1')
  const { hash } = await project.createProject(dir, source)
  const cli = async (command, change) => {
    const { stdout } = await execFile(process.execPath, [join(__dirname, '../ariolos'), '--json',
      command, dir, hash, JSON.stringify(change)])
    return JSON.parse(stdout)
  }
  const change = batch(false, at(1), at(0, '2'), at(2))
  const preview = await cli('preview-edit', change)
  assert.equal(preview.source, expected)
  assert.deepEqual(preview.focus, focus(at()))
  await assert.rejects(cli('edit', batch(false, at(1), at(0, '2'), at())),
    error => /unmarked rest/.test(JSON.parse(error.stdout).error))
  assert.equal((await project.readScore(dir)).source, source)
  assert.deepEqual(await project.listHistory(dir), [])
  const saved = await cli('edit', change)
  assert.deepEqual(saved.focus, preview.focus)
  await assert.rejects(cli('edit', change), error => /score changed/i.test(JSON.parse(error.stdout).error))
  await session.open(dir)
  const doc = await ready.promise
  assert.equal(doc.source, expected)
  assert.deepEqual(doc.midi, (await playback(source)).midi)
  const history = await session.historyState()
  assert.equal(history.history.length, 2)
  assert.equal(history.current, saved.id)
  await session.restore(history.previous, saved.hash)
  assert.equal((await project.readScore(dir)).source, source)
  assert.equal((await session.historyState()).next, saved.id)
})
