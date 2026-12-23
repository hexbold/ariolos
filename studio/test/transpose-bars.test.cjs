'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { emptyScore } = require('../templates.cjs')
const { createProject, readScore, readSnapshot } = require('../project.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { Session } = require('../session.cjs')

const cli = path.resolve(__dirname, '../ariolos')
const change = { action: 'transposeBars', bar: '2', endBar: '3', targetKey: 'd', direction: 'closest' }
const symbol = name => '^\\markup { \\bold "' + name + '" }'
const original = emptyScore('piano', 'Tonarten')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
    "upper.1 = { c'1" + symbol('Cmaj7/E') + ' } % 🎼',
    'lower.1 = { c1 }',
    "upper.2 = { <c' e'>2" + symbol('Cmaj7/E') + " b'4\\p g'4-. } % 🎹 Cmaj7/E",
    'lower.2 = { c2' + symbol('C') + ' e2 }',
    'upper.3 = { r2' + symbol('G7') + " f'4 g'4 }",
    'lower.3 = { <d f>2 g2^"G7" }',
    "upper.4 = { f'4" + symbol('G7') + " g'4 b'2 }",
    'lower.4 = { c1 }',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => [1, 2, 3, 4].map(n => '\\' + stream + '.' + n + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const notesOnly = original
  .replace("<c' e'>2", "<d' fs'>2").replace("b'4\\p g'4-.", "cs''4\\p a'4-.")
  .replace('lower.2 = { c2', 'lower.2 = { d2').replace(' e2 }', ' fs2 }')
  .replace(" f'4 g'4 }", " g'4 a'4 }").replace('<d f>2 g2', '<e g>2 a2')
  .replaceAll(/\\(upper|lower)\.2 \|/g, '\\key d \\major $&')
  .replaceAll(/\\(upper|lower)\.4 \|/g, '\\key c \\major $&')
const transposed = notesOnly
  .replace("fs'>2" + symbol('Cmaj7/E'), "fs'>2" + symbol('Dmaj7/F#'))
  .replace(symbol('C'), symbol('D'))
  .replace('r2' + symbol('G7'), 'r2' + symbol('A7'))

async function fixture(t, source = original) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-transpose-bars-')))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  const doc = await createProject(path.join(root, 'Piano'), source)
  function run(cmd, args = [], status = 0) {
    const result = spawnSync(process.execPath, [cli, cmd, doc.directory, ...args, '--json'],
      { cwd: root, encoding: 'utf8', timeout: 30000 })
    assert.ifError(result.error)
    assert.equal(result.status, status, result.stderr || result.stdout)
    assert.equal(result.stderr, '')
    return JSON.parse(result.stdout)
  }
  async function disk() {
    const { ino, mtimeNs } = await fs.stat(doc.path, { bigint: true })
    const files = (await fs.readdir(doc.directory, { recursive: true })).sort()
    return { ino, mtimeNs, files, source: await fs.readFile(doc.path, 'utf8') }
  }
  return { doc, run, disk }
}

async function music(source) {
  const { midi, bar_map } = await playback(source)
  return parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end, n.velocity, n.program])
}

async function checkMusic(source) {
  const before = await music(original)
  assert.equal(before.length, 17)
  // Four quarters at 96 bpm occupy 2.5 seconds per measure.
  const expected = before.map(([key, time, ...rest]) =>
    [time >= 2.5 && time < 7.5 ? key + 2 : key, time, ...rest])
  assert.deepEqual(await music(source), expected)
  assert.deepEqual(await music(notesOnly), expected)

  const { pages, warnings } = await engrave(source)
  const svg = pages.map(p => p.svg).join('')
  assert.deepEqual(warnings.filter(w => w.code === 'text.missing'), [])
  assert.equal((svg.match(/data-role="note_head"/g) || []).length, before.length)
  // SMuFL accidentalSharp, then accidentalNatural on returning to C major.
  const keys = [...svg.matchAll(/<use href="#[^"]*(E\w{3})"[^>]+data-role="key_signature" data-a="([^"]+)"/g)]
  for (const staff of [0, 1]) for (const [bar, glyph] of [[2, 'E262'], [4, 'E261']]) {
    const ref = 'm:' + bar + '/key@' + staff
    assert.deepEqual(keys.filter(m => m[2] === ref).map(m => m[1]), [glyph, glyph], ref)
  }
  for (const [ref, label] of [['upper.1', 'Cmaj7/E'], ['upper.2', 'Dmaj7/F#'],
    ['lower.2', 'D'], ['upper.3', 'A7'], ['upper.4', 'G7']]) {
    const id = 'n:' + ref + ':0/m0'
    assert.ok(svg.includes('data-role="text" data-a="' + id + '" aria-label="' + label + '"'), id)
  }
}

// The CLI's restore command creates a separate copy. Use the same headless
// session history as the editor to test an actual undo and redo of the CLI edit.
async function checkUndo(doc, saved, versions) {
  const ready = Promise.withResolvers()
  const session = new Session((name, data) => {
    if (name === 'ready') ready.resolve()
    if (name === 'error') ready.reject(new Error(data.message))
  })
  try {
    await session.open(doc.directory)
    await ready.promise
    const state = await session.historyState()
    assert.equal(state.current, saved.id)
    assert.equal(state.previous, versions[1].id)
    await session.restore(state.previous, saved.hash)
    const undo = await session.historyState()
    assert.equal(undo.hash, doc.hash)
    assert.equal(undo.previous, null)
    assert.equal(undo.next, saved.id)
    assert.equal((await readScore(doc.directory)).source, original)
    await session.restore(undo.next, undo.hash)
    assert.deepEqual(await session.historyState(), state)
    assert.equal((await readScore(doc.directory)).source, transposed)
  } finally {
    session.close()
    await session.historyQueue
  }
}

test('CLI transposeBars · transpose two complete piano bars, restore C major, undo as one edit', async t => {
  const { doc, run, disk } = await fixture(t)
  const { hash } = run('events')
  assert.equal(hash, doc.hash)
  const before = await disk()
  const args = [hash, JSON.stringify({ ...change, includeHarmony: true })]
  const draft = run('preview-edit', args)
  assert.equal(draft.path, doc.path)
  assert.equal(draft.hash, hash)
  assert.equal(draft.source, transposed)
  assert.deepEqual(run('preview-edit', [hash, JSON.stringify(change)]), draft)
  const plain = run('preview-edit', [hash, JSON.stringify({ ...change, includeHarmony: false })])
  assert.equal(plain.source, notesOnly)
  assert.deepEqual(await disk(), before)
  assert.deepEqual(run('history').versions, [])

  const saved = run('edit', args)
  const current = await readScore(doc.directory)
  assert.equal(current.source, draft.source)
  assert.equal(current.hash, saved.hash)
  assert.notEqual(saved.hash, hash)
  assert.deepEqual(saved.focus, draft.focus)
  const score = run('events')
  assert.equal(score.hash, saved.hash)
  for (const stream of ['upper', 'lower']) {
    for (const bar of ['1', '2', '3', '4']) {
      const events = score.events.filter(e => e.stream === stream && e.bar === bar)
      const step = bar === '2' || bar === '3' ? 'd' : 'c'
      assert.ok(events.length)
      for (const e of events) {
        assert.deepEqual(e.key.tonic, { step, alter: 0 })
        assert.equal(e.key.mode, 'major')
      }
    }
  }
  await checkMusic(current.source)
  const history = run('history').versions
  assert.equal(history.length, 2)
  assert.equal(await readSnapshot(doc.directory, history[0].id), draft.source)
  assert.equal(await readSnapshot(doc.directory, history[1].id), original)
  const after = await disk()
  for (const cmd of ['preview-edit', 'edit']) assert.match(run(cmd, args, 3).error, /changed/i)
  assert.deepEqual(await disk(), after)
  assert.deepEqual(run('history').versions, history)
  await checkUndo(doc, saved, history)
  assert.deepEqual(run('history').versions, history)
})

test('CLI transposeBars · a tie entering just the lower staff blocks the entire change', async t => {
  const tied = original.replace('lower.1 = { c1 }', 'lower.1 = { c1~ }')
  assert.deepEqual((await check(tied)).errors, [])
  const { doc, run, disk } = await fixture(t, tied)
  const before = await disk()
  for (const cmd of ['preview-edit', 'edit']) {
    const failure = run(cmd, [doc.hash, JSON.stringify(change)], 3)
    assert.match(failure.error, /tie/i)
    assert.ok(!Object.hasOwn(failure, 'source'))
    assert.deepEqual(await disk(), before)
  }
  assert.deepEqual(run('history').versions, [])
})
