'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { emptyScore } = require('../templates.cjs')
const { createProject, readScore, readSnapshot } = require('../project.cjs')
const { engrave } = require('../engine.cjs')

const cli = path.resolve(__dirname, '../ariolos')
const initial = emptyScore('empty', 'Vorschau')
  .replace('\\time 4/4', '\\time 5/4')
  .replace('R1', "c'4 d'4 e'4 f'4 g'4")
const change = JSON.stringify({
  action: 'meterChange', stream: 'melody', bar: '1', index: 4, head: 0, meter: '3/4', rebar: true,
})

async function fixture(t) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-preview-edit-')))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  const project = 'Five quarters'
  const doc = await createProject(path.join(root, project), initial)
  function json(cmd, args = [], status = 0) {
    const result = spawnSync(process.execPath, [cli, cmd, project, ...args, '--json'],
      { cwd: root, encoding: 'utf8', timeout: 30000 })
    assert.ifError(result.error)
    assert.equal(result.status, status, result.stderr || result.stdout)
    assert.equal(result.stderr, '')
    return JSON.parse(result.stdout)
  }
  async function diskState() {
    const { ino, mtimeNs } = await fs.stat(doc.path, { bigint: true })
    const files = (await fs.readdir(doc.directory, { recursive: true })).sort()
    return { ino, mtimeNs, files, source: await fs.readFile(doc.path, 'utf8') }
  }
  return { doc, json, diskState }
}

test('CLI preview-edit returns the checked 3/4 rebar without saving and edit publishes precisely that draft', async t => {
  const { doc, json, diskState } = await fixture(t)
  const { hash, events } = json('events')
  assert.equal(hash, doc.hash)
  assert.deepEqual(events[4].pitches, ["g'"])
  const before = await diskState()
  const draft = json('preview-edit', [hash, change])
  assert.deepEqual(Object.keys(draft).sort(), ['focus', 'hash', 'path', 'source', 'summary'])
  assert.equal(draft.path, doc.path)
  assert.equal(draft.hash, hash)
  assert.deepEqual(draft.focus, { stream: 'melody', bar: '2', index: 1, head: 0 })
  assert.equal(draft.summary.from, '5/4')
  assert.equal(draft.summary.to, '3/4')
  assert.equal(draft.summary.before, 1)
  assert.equal(draft.summary.after, 2)
  assert.equal(draft.summary.staves, 1)
  assert.equal(draft.summary.ties, 0)
  assert.doesNotMatch(JSON.stringify(draft), /<svg\b|"pages":/)
  assert.match(draft.source, /\\time 3\/4\b/)
  assert.match(draft.source, /melody\.1 = \{ c'4 d'4 e'4 \}/)
  assert.match(draft.source, /melody\.2 = \{ f'4 g'4 r4 \}/)
  assert.match(draft.source, /\\melody\.1 \|\s+\\melody\.2 \|/)
  const { pages } = await engrave(draft.source)
  assert.equal(pages[0].measures.length, 2)
  assert.ok(pages[0].anchors.some(a => a.a === 'n:melody.2:1/h0'))
  assert.deepEqual(await diskState(), before)
  assert.deepEqual(json('history').versions, [])

  const saved = json('edit', [hash, change])
  const current = await readScore(doc.directory)
  assert.equal(current.source, draft.source)
  assert.notEqual(current.hash, hash)
  assert.equal(saved.hash, current.hash)
  assert.deepEqual(saved.focus, draft.focus)
  const history = json('history').versions
  assert.equal(history.length, 2)
  assert.equal(await readSnapshot(doc.directory, history[1].id), initial)
  assert.equal(await readSnapshot(doc.directory, history[0].id), draft.source)

  const after = await diskState()
  const stale = json('preview-edit', [hash, change], 3)
  assert.match(stale.error, /changed/i)
  assert.deepEqual(await diskState(), after)
  assert.deepEqual(json('history').versions, history)
})

test('CLI preview-edit validates the entire proposed score and leaves no history on failure', async t => {
  const { doc, json, diskState } = await fixture(t)
  const before = await diskState()
  const missingBeat = initial.replace(" g'4 }", ' }')
  const error = json('preview-edit', [doc.hash, JSON.stringify({ action: 'source', source: missingBeat })], 1)
  assert.ok(error.details.errors.some(issue => issue.at === 'melody.1' && issue.code === 'L1.bar_length'))
  assert.ok(!Object.hasOwn(error, 'source'))
  assert.deepEqual(await diskState(), before)
  assert.deepEqual(json('history').versions, [])
})
