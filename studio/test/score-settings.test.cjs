'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const path = require('node:path')
const os = require('node:os')
const execFile = require('node:util').promisify(require('node:child_process').execFile)
const { templates, emptyScore } = require('../templates.cjs')
const { appendBar } = require('../append-bar.cjs')
const { readSettings, editSettings } = require('../score-settings.cjs')
const engine = require('../engine.cjs')

const piano = emptyScore('piano', '🎶 Étude')
const edit = (source, change) => editSettings(source, { action: 'settings', ...change })

test('all templates accept an engraved change of credits, tempo and key, preserving the original notes', async () => {
  for (const template of templates) {
    const example = template === 'example'
    const source = example ? await fs.readFile(path.join(__dirname, '../templates/score.ly'), 'utf8') : emptyScore(template, '🎶 Étude')
    const initial = await readSettings(source)
    assert.deepEqual(initial, {
      title: example ? 'Piano' : '🎶 Étude', subtitle: '', composer: '', poet: '', opus: '',
      tempo: example ? 92 : 96, key: 'c', mode: 'major',
      meter: '4/4', meterEditable: !example,
    }, template)
    const change = {
      title: 'No. 2 "Été" 50% 🎹', composer: 'C. D. \\ Arr.', tempo: 128,
      key: 'ef', mode: 'minor', meter: example ? '4/4' : '3/4',
    }
    const result = await edit(source, change)
    assert.equal(result.focus, null)
    assert.deepEqual(await readSettings(result.source), { ...initial, ...change })
    assert.equal((await edit(result.source, change)).source, result.source)
    const before = source.match(/^[a-zA-Z]+\.\d+ = .*/gm)
    const after = result.source.match(/^[a-zA-Z]+\.\d+ = .*/gm)
    assert.deepEqual(after, example ? before : before.map(line => line.replace('R1', 'R2.')))
    assert.equal(result.source.match(/\\key ef \\minor/g).length, source.match(/\\key c \\major/g).length)
    assert.equal(result.source.match(/\\time /g).length, source.match(/\\time /g).length)
    assert.deepEqual((await engine.check(result.source)).errors, [], template)
    assert.equal((await engine.inspect(result.source)).title, change.title)
    assert.ok((await engine.engrave(result.source)).pages.length, template)
  }
})

test('header edits preserve comments, whitespace, compact headers, escaped strings and text tempo labels', async () => {
  const decorated = piano
    .replace('\\tempo 4 = 96', '\\tempo "Andante" 4=96')
    .replace('  title', '  % title = "Étude" \\time 4/4 \\key c \\major \\tempo 4 = 96\n  title')
    .replace('  tagline', '  subtitle = "tagline = ##f }"\n  tagline')
    .replace('  \\clef bass', '  % composer = "Keep" \\key c \\major\n  \\clef bass')
    .replaceAll('\n', '\r\n')
  const title = 'Act 1" } \\time 3/8 %'
  const result = await edit(decorated, { title, composer: 'Anne', tempo: 87 })
  assert.equal(result.source, decorated.replace('"🎶 Étude"', JSON.stringify(title))
    .replace('  tagline = ##f', '  composer = "Anne"\r\n  tagline = ##f').replace('"Andante" 4=96', '"Andante" 4=87'))
  assert.deepEqual(await readSettings(result.source), {
    ...await readSettings(piano), title, subtitle: 'tagline = ##f }', composer: 'Anne', tempo: 87,
  })
  assert.deepEqual((await engine.check(result.source)).errors, [])
  const compact = piano.replace(/\\header \{[^}]*}/, '\\header { tagline = ##f }')
  const both = await edit(compact, { title: 'III', composer: 'A. B.' })
  assert.equal(both.source, compact.replace('tagline', 'title = "III" composer = "A. B." tagline'))
  assert.equal((await edit(both.source, { composer: '' })).source, both.source.replace('"A. B."', '""'))
})

test('global meter changes resize only plain full-bar rests, including scaled bars across both staves', async () => {
  let source = (await appendBar(piano, { action: 'append' })).source.replace('upper.2 = { R1 }', 'upper.2 = { R1 } % R1')
  for (const [meter, rest] of [['6/8', 'R2.'], ['7/8', 'R2..'], ['5/4', 'R1*5/4'], ['4/2', 'R\\breve'], ['2/2', 'R1']]) {
    source = (await edit(source, { meter })).source
    assert.equal((await readSettings(source)).meter, meter)
    assert.equal(source.split('{ ' + rest + ' }').length, 5)
    assert.ok(source.includes('} % R1'))
    assert.deepEqual((await engine.check(source)).errors, [])
  }
  for (const bar of ["c'1", 'r2 r2', 'R1\\pp', 'R1^"silent"']) {
    const scored = piano.replace('R1', bar)
    assert.equal((await readSettings(scored)).meterEditable, false)
    await assert.rejects(edit(scored, { meter: '3/4' }), { code: 'unsupported_edit' })
  }
})

test('ambiguous and non-quarter settings stay in source, independently of editable fields', async () => {
  const base = (await appendBar(piano, { action: 'append' })).source
  const source = base.replaceAll('\\upper.2 |', '\\key g \\major \\time 2/2 \\upper.2 |')
    .replaceAll('\\lower.2 |', '\\key g \\major \\time 2/2 \\lower.2 |')
    .replace('\\tempo 4 = 96', '\\tempo 8 = 120')
  assert.deepEqual((await engine.check(source)).errors, [])
  assert.deepEqual(await readSettings(source), {
    title: '🎶 Étude', subtitle: '', composer: '', poet: '', opus: '',
    tempo: null, key: null, mode: null, meter: null, meterEditable: false,
  })
  for (const change of [{ tempo: 82 }, { key: 'g', mode: 'major' }, { meter: '4/4' }])
    await assert.rejects(edit(source, change), { code: 'unsupported_edit' })
  assert.equal((await edit(source, { title: 'Coda' })).source, source.replace('🎶 Étude', 'Coda'))
})

test('malformed settings cannot introduce commands or change unrelated notation', async () => {
  for (const change of [
    { title: 'line\nbreak' }, { composer: 'a\0b' }, { title: 99 }, { tempo: 0 }, { tempo: 1.5 },
    { tempo: '120' }, { key: 'bf \\minor' }, { mode: 'other' }, { key: 'gs', mode: 'major' },
    { meter: '0/4' }, { meter: '257/8' }, { meter: '3/5' }, { meter: '4/4 \\bar' }, { meter: ['4/4'] },
  ]) await assert.rejects(edit(piano, change), { code: 'invalid_edit' })
  const signal = AbortSignal.abort()
  await assert.rejects(readSettings(piano, { signal }), { name: 'AbortError' })
})

test('settings via the shared CLI commit one score revision and reject a stale form', async t => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-settings-'))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  const cli = async (...args) => {
    const { stdout } = await execFile(process.execPath, [path.join(__dirname, '../ariolos'), '--json', ...args], { cwd: root })
    return JSON.parse(stdout)
  }
  const { path: score } = await cli('new', 'Duet', '--template', 'piano')
  const original = await cli('settings', 'Duet')
  const change = { composer: 'Frida', meter: '6/8', tempo: 118, key: 'd', mode: 'minor' }
  const save = () => cli('edit', 'Duet', original.hash, JSON.stringify({ action: 'settings', ...change }))
  const saved = await save()
  assert.notEqual(saved.hash, original.hash)
  const current = await cli('settings', 'Duet')
  assert.equal(current.hash, saved.hash)
  assert.deepEqual(current.settings, { ...original.settings, ...change })
  assert.equal((await cli('history', 'Duet')).versions.length, 2)
  await assert.rejects(save(), e => e.code === 3 && /changed/i.test(JSON.parse(e.stdout).error))
  assert.equal((await cli('settings', score)).hash, saved.hash)
})
