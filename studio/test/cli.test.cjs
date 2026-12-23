'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { readScore, saveSnapshot } = require('../project.cjs')
const { writeZip } = require('../archive.cjs')
const { exportFile } = require('../operations.cjs')
const cli = path.resolve(__dirname, '../ariolos')

async function fixture(t) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-cli-test-')))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  function run(args, status = 0, input) {
    const result = spawnSync(process.execPath, [cli, ...args], { cwd: root, encoding: 'utf8', timeout: 30000, input })
    assert.ifError(result.error)
    if (status !== null) assert.equal(result.status, status, JSON.stringify({ args, stderr: result.stderr, stdout: result.stdout }))
    return result
  }
  function json(args, status = 0) {
    const result = run(['--json', ...args], status)
    assert.equal(result.stderr, '', 'machine mode emits a single JSON record')
    return JSON.parse(result.stdout)
  }
  return { root, run, json }
}

test('new projects, file and marker entry points, metadata and local documentation', async t => {
  const { root, run, json } = await fixture(t)
  const name = 'Etüde $1 & Co'
  const { path: score } = json(['new', name])
  assert.equal(path.normalize(score).normalize('NFC'), path.join(root, name, 'score.ly'))
  assert.match(json(['new', name], 3).error, /already exists/i)
  assert.ok(json(['check', score]).valid)
  assert.equal(json(['check', path.join(name, 'Project.ariolos')]).path, score)
  const info = JSON.parse(run(['inspect', name, '--json']).stdout)
  assert.equal(info.title, name)
  assert.equal(info.bars, 1)
  assert.deepEqual(info.streams, ['melody'])
  assert.equal(info.parts[0].name, null)
  assert.match(run(['inspect', score]).stdout, /1 bar\n/)
  assert.match(run(['docs']).stdout, /score\.ly/)
  assert.match(run(['docs', '--notation']).stdout, /^# Strict LilyPond reference/)
  assert.match(run(['docs', '--edit']).stdout, /^# Edit actions/)
  assert.equal(run(['docs', '--edit', '--notation'], 2).status, 2)
  await fs.unlink(path.join(root, name, 'AGENTS.md'))
  assert.deepEqual(json(['docs', name]).files, ['AGENTS.md'])
  assert.deepEqual(json(['docs', name]).files, [])
  const empty = json(['new', '--template', 'empty', 'Blank'])
  const source = await fs.readFile(empty.path, 'utf8')
  assert.equal(source.match(/\{ R1 \}/g)?.length, 1)
  assert.ok(json(['check', empty.path]).valid)
  const quartet = json(['new', '--template', 'quartet', 'Quartet'])
  assert.equal(json(['inspect', quartet.path]).parts.length, 4)
})

test('the project guide contains complete Strict LilyPond scores that render and play', async t => {
  const { root, json } = await fixture(t)
  const examples = [...json(['docs']).manual.matchAll(/^```lilypond\n([\s\S]*?)^```$/gm)]
  assert.ok(examples.length >= 2)
  const score = path.join(root, 'score.ly')
  for (const [, source] of examples) {
    await fs.writeFile(score, source)
    const verdict = json(['check', score])
    assert.equal(verdict.valid, true)
    assert.deepEqual(verdict.warnings, [])
    const svg = await fs.readFile(json(['export', score, '--svg']).path, 'utf8')
    assert.match(svg, /data-role="note_head"/)
    if (source.includes('\\ottava')) assert.match(svg, /data-role="ottava"/)
    if (source.includes('\\glissando')) assert.match(svg, /data-role="glissando"/)
    if (source.includes('\\startTrillSpan')) assert.match(svg, /data-role="articulation"/)
    const midi = await fs.readFile(json(['export', score, '--midi']).path)
    assert.equal(midi.toString('ascii', 0, 4), 'MThd')
  }
})

test('print options select the font and group eligible player pairs without editing the score', async t => {
  const { json } = await fixture(t)
  const { path: score } = json(['new', 'Orchestra', '--template', 'orchestra'])
  const original = await fs.readFile(score, 'utf8')
  const svg = (...flags) => fs.readFile(json(['export', score, '--svg', ...flags]).path, 'utf8')
  const full = await svg()
  const compact = await svg('--combine', '--font', 'bravura')
  const staves = text => [...text.matchAll(/data-role="staff_line"/g)].length
  assert.ok(staves(compact) > 0 && staves(compact) < staves(full))
  assert.match(full, /id="p0_emm/)
  assert.match(compact, /id="p0_g/)
  const pdf = json(['export', score, '--pdf', '--combine', '--font', 'bravura'])
  assert.equal((await fs.readFile(pdf.path)).subarray(0, 5).toString(), '%PDF-')
  assert.equal(await fs.readFile(score, 'utf8'), original)
})

test('an invalid measure has actionable diagnostics and stops every export', async t => {
  const { root, run, json } = await fixture(t)
  const { path: score } = json(['new', 'Song', '--template', 'piano'])
  const original = await fs.readFile(score, 'utf8')
  await fs.writeFile(score, original.replace(/upper\.1 = .*/, "upper.1 = { e'4 }"))
  const result = json(['check', 'Song'], 1)
  assert.equal(result.valid, false)
  assert.ok(result.errors.some(i => i.at === 'upper.1' && i.line > 0 && i.code === 'L1.bar_length'))
  assert.match(run(['check', score], 1).stdout, /upper\.1.*L1.bar_length/)
  const invalid = json(['inspect', 'Song'], 1)
  assert.equal(invalid.code, 'invalid_score')
  assert.equal(invalid.exit, 1)
  assert.deepEqual(invalid.details.errors, result.errors)
  assert.equal(json(['export', 'Song', '--pdf'], 1).code, 'invalid_score')
  assert.equal(json(['export', 'Song', '--mp3','--save-recording'], 1).code, 'invalid_score')
  assert.deepEqual(await fs.readdir(path.join(root, 'Song/exports')), [])
  assert.deepEqual(await fs.readdir(path.join(root, 'Song/performances')), [])
  await fs.writeFile(score, 'invalid')
  assert.ok(json(['check', score], 1).errors.length)
})

test('CLI separates option and file errors, including dash-prefixed folders', async t => {
  const { run, json } = await fixture(t)
  assert.match(run(['--help']).stdout, /ariolos check/)
  assert.equal(json(['--version']).version, require('../package.json').version)
  for (const args of [['check'], ['unknown'], ['new', 'x', '--json'], ['docs', '--invalid'],
    ['new', 'x', '--template'], ['new', 'x', '--template', 'constructor'],
    ['new', 'x', '--template', 'piano', '--template', 'jazz'], ['new', 'x', '--template', '../example'],
    ['export', '.', '--midi','--save-recording'], ['export', '.', '--pdf','--save-recording'],
    ['export', '.', '--midi', '--combine'], ['export', '.', '--wav', '--font', 'bravura'],
    ['export', '.', '--svg', '--font'], ['export', '.', '--pdf', '--font', 'missing'],
    ['export', '.'], ['export', '.', '--wav', '--mp3'], ['export', '.', '--pdf', '--output']]) {
    assert.equal(json(args, 2).code, 'usage')
  }
  assert.equal(json(['check', 'missing.ly'], 3).code, 'ENOENT')
  assert.ok(json(['new', '--', '--help']).path.endsWith('score.ly'))
  assert.ok(json(['check', '--', '--help']).valid)
  assert.match(run(['check', '--', '--json'], 3).stderr, /not found/)
})

test('optional recording keeps a matching copy of the source and rendered MIDI alongside the WAV', async t => {
  const { root, run, json } = await fixture(t)
  const { path: score } = json(['new', 'Take', '--template', 'example'])
  const result = run(['export', 'Take', '--wav', '--save-recording', '--json'], null)
  const take = JSON.parse(result.stdout)
  if (take.code === 'soundfont_missing' && !process.env.ARIOLOS_HQ_SOUNDFONT) {
    return t.skip(take.error)
  }
  assert.equal(result.status, 0, result.stdout)
  assert.equal(take.format, 'wav')
  assert.equal(path.dirname(take.path),path.join(root,'Take/exports'))
  assert.equal(path.dirname(take.recording), path.join(root, 'Take/performances'))
  const file = name => fs.readFile(path.join(take.recording, name))
  assert.deepEqual(await file('score.ly'), await fs.readFile(score))
  const midi = json(['export', 'Take', '--midi'])
  assert.deepEqual(await file('performance.mid'), await fs.readFile(midi.path))
  assert.deepEqual(await fs.readFile(take.path),await file('audio.wav'))
  assert.equal((await file('audio.wav')).toString('ascii', 0, 4), 'RIFF')
  assert.deepEqual((await fs.readdir(take.recording)).sort(), ['audio.wav', 'performance.mid', 'score.ly'])
})

test('exports are non-destructive, support standalone scores and reject stale input', async t => {
  const { root, json } = await fixture(t)
  const { path: score } = json(['new', 'Song'])
  const before = await readScore(score)
  const first = json(['export', 'Song', '--pdf'])
  const second = json(['export', 'Song', '--pdf'])
  assert.equal(first.format, 'pdf')
  assert.notEqual(first.path, second.path)
  assert.equal((await fs.readFile(first.path)).toString('ascii', 0, 5), '%PDF-')
  assert.equal(json(['export', 'Song', '--svg', '--output', first.path], 3).code, 'EEXIST')
  assert.equal((await fs.readFile(first.path)).toString('ascii', 0, 5), '%PDF-')
  await fs.copyFile(score, path.join(root, 'Solo.ly'))
  const svg = json(['export', 'Solo.ly', '--svg', '--output', 'Solo 2.svg'])
  assert.match(await fs.readFile(svg.path, 'utf8'), /^<svg /)
  await fs.appendFile(score, '\n')
  await assert.rejects(exportFile(before, 'midi', path.join(root, 'stale.mid')), /changed/)
  await assert.rejects(fs.access(path.join(root, 'stale.mid')), { code: 'ENOENT' })
})

test('import preserves strict input and returns conversion notes for general LilyPond, MIDI and MusicXML', async t => {
  const { root, json } = await fixture(t)
  const { path: score } = json(['new', 'Original', '--template', 'example'])
  const src = await fs.readFile(score)
  const same = json(['import', score, 'Copy'])
  assert.deepEqual(await fs.readFile(same.path), src)
  assert.deepEqual(same.report, [])
  const midi = json(['export', 'Original', '--midi'])
  const xml = json(['export', 'Original', '--musicxml'])
  const compressed = path.join(root, 'Piece.mxl')
  const archive = await fs.open(compressed, 'wx')
  try {
    await writeZip(archive, [
      { name: 'META-INF/container.xml', read: () => Buffer.from('<container><rootfiles><rootfile full-path="part.xml" media-type="application/vnd.recordare.musicxml+xml"/></rootfiles></container>') },
      { name: 'part.xml', read: () => fs.readFile(xml.path) },
    ])
  } finally { await archive.close() }
  await fs.writeFile(path.join(root, 'sample.ly'), "{ c'4 d' e' f' }")
  for (const [label, input, bars] of [['Midi', midi.path, 4], ['Xml', xml.path, 4], ['Mxl', compressed, 4], ['Score', 'sample.ly', 1]]) {
    const converted = json(['import', input, label])
    assert.ok(Array.isArray(converted.warnings))
    assert.ok(converted.report.some(item => item.code))
    assert.equal(json(['inspect', converted.path]).bars, bars)
  }
  await fs.writeFile(path.join(root, 'sample.ly'), '\\include "missing.ly"')
  assert.equal(json(['import', 'sample.ly', 'Refused'], 3).code, 'import_refused')
  await assert.rejects(fs.access(path.join(root, 'Refused')), { code: 'ENOENT' })
  await fs.writeFile(path.join(root, 'sample.ly'), Buffer.from([255]))
  assert.match(json(['import', 'sample.ly', 'Invalid'], 3).error, /UTF-8/)
})

test('archive, history and recovery still allow recovering when the working file is lost', async t => {
  const { root, json } = await fixture(t)
  const { path: score } = json(['new', 'Song'])
  const dir = path.dirname(score)
  const source = await fs.readFile(score, 'utf8')
  const { id } = await saveSnapshot(dir, source)
  const zip = json(['archive', 'Song', '--history', '--output', 'Archive.zip'])
  const bytes = await fs.readFile(zip.path)
  assert.equal(bytes.readUInt32LE(0), 0x04034b50)
  assert.ok(bytes.includes(Buffer.from(id)))
  assert.equal(json(['archive', 'Song', '--output', 'Archive.zip'], 3).code, 'EEXIST')
  await fs.unlink(score)
  assert.equal(json(['history', 'Song']).versions[0].id, id)
  const recovered = json(['restore', 'Song', id])
  assert.equal(path.dirname(recovered.path), dir)
  assert.equal(await fs.readFile(recovered.path, 'utf8'), source)
  assert.notEqual(json(['restore', dir, id]).path, recovered.path)
  await assert.rejects(fs.access(path.join(root, 'Song/score.ly')), { code: 'ENOENT' })
})

test('ensemble CLI · read, preview without writing, commit only once at the original hash', async t => {
  const { run, json } = await fixture(t)
  const { path: file } = json(['new', 'Ensemble', '--template', 'piano'])
  const { parts, hash, catalog } = json(['ensemble', file])
  assert.deepEqual(catalog, require('../renderer/instrument-catalog.js').instrumentCatalog)
  assert.deepEqual(parts[0].streams, ['upper', 'lower'])
  const change = JSON.stringify({ action: 'ensemble', parts: [{ instrument: 'flute' }, ...parts] })
  const preview = json(['preview-edit', file, hash, change])
  assert.equal(preview.summary.after, 2)
  assert.equal(json(['ensemble', file]).hash, hash)
  // A change from standard input, with the byte order mark that Windows tools write.
  assert.equal(run(['preview-edit', file, hash, '-', '--json'], 0, '\uFEFF' + change + '\r\n').stdout, run(['preview-edit', file, hash, change, '--json']).stdout)
  assert.match(run(['preview-edit', file, hash, '-'], 2, '{action:pitch}').stderr, /one JSON edit object/)
  assert.equal(run(['inspect', '-'], 2, '').status, 2)
  const saved = json(['edit', file, hash, change])
  assert.notEqual(saved.hash, hash)
  assert.equal(await fs.readFile(file, 'utf8'), preview.source)
  assert.notEqual(run(['edit', file, hash, change], null).status, 0)
  assert.equal(json(['ensemble', file]).hash, saved.hash)
})

test('studio takes at most one project and rejects Electron options', async t => {
  const { run, json } = await fixture(t)
  assert.match(run(['--help']).stdout, /ariolos studio \[project\]/)
  assert.match(json(['studio', 'one', 'two'], 2).error, /number of arguments/)
  assert.match(json(['studio', '--disable-gpu'], 2).error, /Unknown/)
})
