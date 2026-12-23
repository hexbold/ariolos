'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const project = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { exportFile, exportName } = require('../operations.cjs')
const { exportScore } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const source = emptyScore('jazz', 'Night')
  .replace('trumpetPart.1 = { R1 }', "trumpetPart.1 = { d'1 }")
  .replace('tenorSax.1 = { R1 }', "tenorSax.1 = { e'1 }")
  .replace('upper.1 = { R1 }', "upper.1 = { g'1 }")
  .replace('lower.1 = { R1 }', 'lower.1 = { c1 }')
  .replace('\\drummode { R1 }', '\\drummode { bd4 sn4 bd4 sn4 }')

async function fixture(t, text = source) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-part-export-')))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  const score = await project.createProject(path.join(root, 'Band'), text)
  const json = (args, status = 0) => {
    const result = spawnSync(process.execPath, [path.resolve(__dirname, '../ariolos'), '--json', ...args],
      { cwd: root, encoding: 'utf8', timeout: 30000 })
    assert.ifError(result.error)
    assert.equal(result.status, status, result.stderr + result.stdout)
    assert.equal(result.stderr, '')
    return JSON.parse(result.stdout)
  }
  return { root, score, json, outputs: path.join(score.directory, 'exports') }
}

test('one player by ensemble ID · a single staff PDF, both piano staves in SVG and no project edits', async t => {
  const { score, outputs, json } = await fixture(t)
  const marker = path.join(score.directory, 'Project.ariolos')
  const before = await fs.stat(score.path, { bigint: true })
  const ensemble = json(['ensemble', marker])
  const piano = ensemble.parts.find(p => p.kind === 'piano')
  assert.equal(piano.id, 'upper')
  const svg = json(['export', 'Band', '--part', piano.id, '--svg', '--font', 'bravura'])
  assert.deepEqual(svg, { part: piano.id, format: 'svg', path: path.join(outputs, 'Band - Piano.svg') })
  const image = await fs.readFile(svg.path, 'utf8')
  assert.match(image, /id="p0_g/)
  assert.equal(image.match(/data-role="staff_line"/g).length, 2)
  assert.deepEqual([...image.matchAll(/data-role="note_head" data-a="n:(\w+)\.1:/g)].map(m => m[1]), piano.streams)
  assert.doesNotMatch(image, /Trumpet|Tenor Saxophone|Drum Kit|Upright Bass/)
  const pdf = json(['export', marker, '--pdf', '--part', 'tenorSax'])
  assert.equal(pdf.path, path.join(outputs, 'Band - Tenor Saxophone.pdf'))
  const bytes = await fs.readFile(pdf.path)
  assert.equal(bytes.toString('ascii', 0, 5), '%PDF-')
  const part = await require('../ensemble.cjs').projectPart(source, 'tenorSax')
  assert.deepEqual(bytes, await exportScore(part.source, 'pdf'))
  assert.ok(!bytes.equals(await exportScore(source, 'pdf')))
  assert.deepEqual(await project.readScore(score.path), score)
  assert.equal((await fs.stat(score.path, { bigint: true })).mtimeNs, before.mtimeNs)
  assert.deepEqual(await project.listHistory(score.directory), [])
  assert.deepEqual(await fs.readdir(path.join(score.directory, 'performances')), [])
  assert.deepEqual((await fs.readdir(outputs)).sort(), ['Band - Piano.svg', 'Band - Tenor Saxophone.pdf'])
})

test('part MIDI keeps the source tempo, both hands or the drum channel and never replaces an existing file', async t => {
  const { score, json, root, outputs } = await fixture(t)
  const notes = async file => parseMidi(await fs.readFile(file)).notes
  const first = await exportFile(score, 'midi', undefined, { part: 'upper' })
  const second = json(['export', score.path, '--midi', '--part', 'upper'])
  assert.equal(first.path, path.join(outputs, 'Band - Piano.mid'))
  assert.equal(second.path, path.join(outputs, 'Band - Piano (2).mid'))
  assert.deepEqual(await fs.readFile(first.path), await fs.readFile(second.path))
  assert.deepEqual((await notes(first.path)).map(n => [n.program, n.key, n.time, n.end]), [
    [0, 67, 0, 2.5], [0, 48, 0, 2.5],
  ])
  const file = path.join(root, 'Solo.ly')
  await fs.writeFile(file, source)
  const drums = json(['export', file, '--part', 'drumPart', '--midi', '--output', 'Percussion.mid'])
  assert.equal(drums.path, path.join(root, 'Percussion.mid'))
  assert.deepEqual((await notes(drums.path)).map(n => [n.channel, n.key, n.time]),
    [[9, 36, 0], [9, 38, .625], [9, 36, 1.25], [9, 38, 1.875]])
  for (const dest of [score.path, file, first.path]) {
    const original = await fs.readFile(dest)
    const result = json(['export', file, '--part', 'trumpetPart', '--pdf', '--output', dest], 3)
    assert.equal(result.code, 'EEXIST')
    assert.deepEqual(await fs.readFile(dest), original)
  }
})

test('portable names survive punctuation and long project names, with an ID fallback for unnamed players', async t => {
  const { score, outputs } = await fixture(t, source.replace('Tenor Saxophone', '..Sax: A/B?*'))
  const file = await exportFile(score, 'midi', undefined, { part: 'tenorSax' })
  assert.equal(file.path, path.join(outputs, 'Band - Sax_ A_B__.mid'))
  assert.equal(exportName(score, 'pdf', { id: 'upper', name: '...' }), 'Band - upper.pdf')
  const long = { ...score, directory: '🎵'.repeat(60) }
  const name = exportName(long, 'musicxml', { id: 'upper', name: '🎹'.repeat(60) })
  assert.ok(name.isWellFormed() && name.includes('🎹'))
  assert.ok(Buffer.byteLength(name) + ' (10000)'.length <= 255)
})

test('missing, ambiguous and incompatible requests cannot fall back to the full score or archive a take', async t => {
  const { json, score, outputs } = await fixture(t)
  for (const args of [
    ['--part'], ['--part', '--pdf'], ['--part', ''], ['--part', '../upper'], ['--part', 'upper', '--part', 'upper'],
    ['--part', 'upper', '--combine'],
  ]) assert.equal(json(['export', 'Band', '--pdf', ...args], 2).code, 'usage')
  assert.equal(json(['export', 'Band', '--part', 'upper', '--wav', '--save-recording'], 2).code, 'usage')
  for (const part of ['unknown', 'lower'])
    assert.ok(json(['export', 'Band', '--part', part, '--midi'], 3).error)
  for (const part of ['', null, false, 1, ['upper']])
    await assert.rejects(exportFile(score, 'pdf', undefined, { part }), /part ID/)
  await assert.rejects(exportFile(score, 'svg', undefined, { part: 'upper', combine: true }), /combine/)
  await assert.rejects(exportFile(score, 'wav', undefined, { part: 'upper', saveTake: true }), /recording/)
  assert.deepEqual(await fs.readdir(outputs), [])
  assert.deepEqual(await fs.readdir(path.join(score.directory, 'performances')), [])
})

test('an edit in an omitted part invalidates an export of the original project snapshot', async t => {
  const { score, root, outputs } = await fixture(t)
  const changed = source.replace("d'1", "f'1")
  await fs.writeFile(score.path, changed)
  const destination = path.join(root, 'Stale.mid')
  await assert.rejects(exportFile(score, 'midi', destination, { part: 'upper' }), /score changed/)
  await assert.rejects(fs.access(destination), { code: 'ENOENT' })
  assert.deepEqual(await fs.readdir(outputs), [])
  assert.equal(await fs.readFile(score.path, 'utf8'), changed)
})

test('cancellation and errors in another instrument prevent publishing an otherwise valid part', async t => {
  const { score, outputs, json } = await fixture(t)
  await assert.rejects(exportFile(score, 'pdf', undefined, { part: 'upper', signal: AbortSignal.abort() }),
    { name: 'AbortError' })
  await fs.writeFile(score.path, source.replace("d'1", "d'4"))
  assert.equal(json(['export', 'Band', '--pdf', '--part', 'upper'], 1).code, 'invalid_score')
  assert.deepEqual(await fs.readdir(outputs), [])
})

test('an explicit destination cannot redirect a part export through a symlink', async t => {
  const { score, root } = await fixture(t)
  const outside = path.join(root, 'Other')
  await fs.mkdir(outside)
  const link = path.join(score.directory, 'redirect')
  await fs.symlink(outside, link, process.platform === 'win32' ? 'junction' : 'dir')
  await assert.rejects(exportFile(score, 'svg', path.join(link, 'new.svg'), { part: 'upper' }), /without links/)
  assert.deepEqual(await fs.readdir(outside), [])
})
