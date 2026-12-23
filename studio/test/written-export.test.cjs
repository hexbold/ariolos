'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const path = require('node:path')
const os = require('node:os')
const { spawnSync } = require('node:child_process')
const project = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { exportName, exportFile } = require('../operations.cjs')
const { projectPart } = require('../ensemble.cjs')
const { exportScore } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const original = emptyScore('orchestra', 'Orchester')
  .replace('clarinetOne.1 = { R1 }', "clarinetOne.1 = { g'1 }")
  .replace('clarinetTwo.1 = { R1 }', "clarinetTwo.1 = { c'1 }")
const id = 'clarinetTwo'

async function fixture(t) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-written-export-')))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  const score = await project.createProject(path.join(root, 'Band'), original)
  const output = path.join(score.directory, 'exports')
  const cli = (args, status = 0) => {
    const result = spawnSync(process.execPath, [path.resolve(__dirname, '../ariolos'), '--json', 'export', 'Band', ...args],
      { cwd: root, encoding: 'utf8', timeout: 30000 })
    assert.ifError(result.error)
    assert.equal(result.status, status, result.stderr + result.stdout)
    assert.equal(result.stderr, '')
    return JSON.parse(result.stdout)
  }
  return { score, output, cli }
}

// Spell the written C-major test part in the target key by hand.
// The reference engraving uses the same native renderer as a normal export.
function reference(source, key, pitch) {
  return source.replace('\\key c \\major', '\\key ' + key + ' \\major')
    .replace("clarinetTwo.1 = { c'1 }", 'clarinetTwo.1 = { ' + pitch + '1 }')
}

test('CLI · explicitly written Bb clarinet and the original sounding part coexist without a project edit', async t => {
  const { score, output, cli } = await fixture(t)
  const before = (await fs.stat(score.path, { bigint: true })).mtimeNs
  const { source } = await projectPart(original, id)
  const expected = reference(source, 'd', "d'")
  const pdf = cli(['--part', id, '--written', 'bb', '--pdf'])
  assert.deepEqual(pdf, { format: 'pdf', part: id, written: 'bb', path: path.join(output, 'Band - Clarinet 2 - Bb.pdf') })
  const bytes = await fs.readFile(pdf.path)
  assert.equal(bytes.subarray(0, 5).toString(), '%PDF-')
  assert.ok(bytes.equals(await exportScore(expected, 'pdf')))
  const sounding = cli(['--pdf', '--part', id])
  assert.deepEqual(sounding, { format: 'pdf', part: id, path: path.join(output, 'Band - Clarinet 2.pdf') })
  const originalPdf = await fs.readFile(sounding.path)
  assert.ok(originalPdf.equals(await exportScore(source, 'pdf')))
  assert.ok(!originalPdf.equals(bytes))
  const svg = cli(['--written', 'bb', '--svg', '--part', id, '--font', 'bravura'])
  assert.equal(svg.path, path.join(output, 'Band - Clarinet 2 - Bb.svg'))
  const image = await fs.readFile(svg.path)
  assert.ok(image.equals(await exportScore(expected, 'svg', { font: 'bravura' })))
  assert.match(image.toString(), /data-role="note_head" data-a="n:clarinetTwo\.1:0\/h0"/)
  assert.doesNotMatch(image.toString(), /clarinetOne/)
  const midi = cli(['--part', id, '--midi'])
  assert.deepEqual(parseMidi(await fs.readFile(midi.path)).notes.map(n => [n.program, n.key]), [[71, 60]])
  assert.deepEqual(await project.readScore(score.path), score)
  assert.equal((await fs.stat(score.path, { bigint: true })).mtimeNs, before)
  assert.deepEqual(await project.listHistory(score.directory), [])
  assert.deepEqual(await fs.readdir(path.join(score.directory, 'performances')), [])
})

test('every explicit written interval produces the corresponding key, octave and a distinct portable filename', async t => {
  const { score, output } = await fixture(t)
  const { source } = await projectPart(original, id)
  const long = { ...score, directory: '🎵'.repeat(60) }
  for (const [written, label, key, pitch] of [
    ['bb', 'Bb', 'd', "d'"], ['a', 'A', 'ef', "ef'"], ['eb', 'Eb', 'a', "a'"], ['f', 'F', 'g', "g'"],
    ['bb8', 'Bb - 8', 'd', "d''"], ['8va', '8va', 'c', "c''"], ['8vb', '8vb', 'c', 'c'],
  ]) {
    const file = await exportFile(score, 'svg', undefined, { part: id, written })
    assert.equal(file.path, path.join(output, 'Band - Clarinet 2 - ' + label + '.svg'))
    assert.equal(file.written, written)
    const expected = await exportScore(reference(source, key, pitch), 'svg')
    assert.ok((await fs.readFile(file.path)).equals(expected), written)
    const name = exportName(long, 'pdf', { id, name: '🎶'.repeat(65) }, written)
    assert.ok(name.isWellFormed() && name.endsWith(' - ' + label + '.pdf'))
    assert.ok(Buffer.byteLength(name) + ' (10000)'.length <= 255)
  }
  const duplicate = await exportFile(score, 'svg', undefined, { part: id, written: 'bb' })
  assert.equal(duplicate.path, path.join(output, 'Band - Clarinet 2 - Bb (2).svg'))
})

test('missing part, invalid tuning and incompatible formats fail before any export', async t => {
  const { score, output, cli } = await fixture(t)
  const args = ['--part', id, '--written', 'bb']
  for (const other of [
    ['--written', 'bb', '--pdf'], ['--part', id, '--pdf', '--written'], ['--part', id, '--written', '--svg'],
    ['--part', id, '--written', 'Bb', '--pdf'], ['--part', id, '--written', 'constructor', '--svg'],
    [...args, '--written', 'a', '--svg'], [...args, '--pdf', '--combine'], [...args, '--pdf', '--save-recording'],
    ...['--audio', '--wav', '--mp3', '--midi', '--musicxml', '--mscz'].map(format => [...args, format]),
  ]) assert.equal(cli(other, 2).code, 'usage')
  for (const written of [null, '', 'concert', false, true, 1, ['bb'], '../bb', 'toString'])
    await assert.rejects(exportFile(score, 'pdf', undefined, { part: id, written }), /written pitch/)
  await assert.rejects(exportFile(score, 'svg', undefined, { written: 'bb' }), /requires a part/)
  await assert.rejects(exportFile(score, 'midi', undefined, { part: id, written: 'bb' }), /PDF or SVG/)
  assert.deepEqual(await fs.readdir(output), [])
})

test('abort, stale full score and occupied destination block publication of a written part', async t => {
  const { score, output, cli } = await fixture(t)
  const options = { part: id, written: 'bb' }
  await assert.rejects(exportFile(score, 'svg', undefined, { ...options, signal: AbortSignal.abort() }),
    { name: 'AbortError' })
  const existing = cli(['--pdf', '--part', id, '--written', 'bb', '--output', score.path], 3)
  assert.equal(existing.code, 'EEXIST')
  assert.equal(await fs.readFile(score.path, 'utf8'), original)
  await fs.writeFile(score.path, original.replace("g'1", "f'1"))
  await assert.rejects(exportFile(score, 'pdf', undefined, options), /score changed/)
  assert.deepEqual(await fs.readdir(output), [])
})
