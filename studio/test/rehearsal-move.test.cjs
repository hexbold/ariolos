'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { emptyScore } = require('../templates.cjs')
const { parse, listEvents, editScore } = require('../edit.cjs')
const { editRehearsal } = require('../rehearsal.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { createProject, readSnapshot } = require('../project.cjs')
const { projectPart } = require('../ensemble.cjs')

const piano = emptyScore('piano', 'Proben 🎼')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
    "upper.1 = { c'4 d'4 e'2 }", 'lower.1 = { c2 <e g>2 }',
    'upper.2 = { R1 }', 'lower.2 = { g1 }',
    "upper.3 = { f'1 }", 'lower.3 = { R1 }',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, '\\$1.1 | \\$1.2 | \\$1.3 |')
const move = { action: 'rehearsal', stream: 'upper', bar: '1', index: 0, to: { bar: '3' } }
const automatic = '\\mark \t \\default'
const label = '\\sectionLabel"Trio"'
const at = (source, bar, command) => source.replace('\\upper.' + bar + ' |', command + ' $&')

async function signs(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { pages } = await engrave(source)
  const token = /<g data-role="rehearsal_mark" data-a="m:(\d+)\/mark" aria-label="([^"]+)"/g
  return pages.flatMap(page => Array.from(page.svg.matchAll(token), match => [match[1], match[2]]))
}

test('moving an escaped label from a lower chord keeps its original spelling and all surrounding comments', async () => {
  const value = 'Più "forte" 50% \\upper.3 |'
  const command = '\\sectionLabel \t  ' + JSON.stringify(value)
  const plain = piano
    .replace('\\upper.1 |', '% \\sectionLabel "A" \\upper.3 | 🎹\n  \\upper.1 |')
    .replace('\\upper.2 | \\upper.3 |', '\\upper.2 | % \\mark \\default\n  \\tempo 4 = 72 \\upper.3 |')
    .replaceAll('\n', '\r\n')
  const source = plain.replace('  \\upper.1 |', '  ' + command + ' \\upper.1 |')
  const request = { ...move, stream: 'lower', index: 1, head: 1 }
  const result = await editScore(source, request)
  assert.deepEqual(result.focus, { stream: 'lower', bar: '3', index: 0, head: 0 })
  assert.equal(result.source, plain.replace('72 \\upper.3 |', '72 ' + command + ' \\upper.3 |'))
  assert.deepEqual(await signs(result.source), [['3', 'Più &quot;forte&quot; 50% \\upper.3 |']])
  const events = await listEvents(result.source)
  for (const event of events) assert.deepEqual(event.rehearsal, { value: event.bar === '3' ? value : '' })
  assert.deepEqual(await playback(result.source), await playback(source))
  const returned = await editScore(result.source, { ...move, bar: '3', to: { bar: '1' } })
  assert.equal(returned.source, source)
})

test('move and exchange across a volta and both endings, numbering only automatic marks in written order', async () => {
  const plain = piano.replace(/\\(upper|lower)\.1 \| \\\1\.2 \| \\\1\.3 \|/g,
    '\\repeat volta 2 { \\$1.1 | } \\alternative { { \\$1.2 | } { \\$1.3 | } }')
    .replace('\\upper.3 |', '% 🎵 \\upper.1 | } {\n    \\upper.3 |')
  const initial = at(at(plain, 1, automatic), 2, label)
  const result = await editScore(initial, move)
  assert.equal(result.source, at(at(plain, 3, automatic), 2, label))
  assert.deepEqual(await signs(result.source), [['2', 'Trio'], ['3', 'A']])
  const exchange = { ...move, bar: '3', to: { bar: '2' }, exchange: true }
  const swapped = await editScore(result.source, exchange)
  assert.equal(swapped.source, at(at(plain, 3, label), 2, automatic))
  assert.deepEqual(swapped.focus, { stream: 'upper', bar: '2', index: 0, head: 0 })
  assert.deepEqual(await signs(swapped.source), [['2', 'A'], ['3', 'Trio']])
  assert.equal((await editScore(swapped.source, exchange)).source, result.source)
  const numbered = at(initial, 3, '\\mark \\default')
  assert.deepEqual(await signs(numbered), [['1', 'A'], ['2', 'Trio'], ['3', 'B']])
  const next = await editScore(numbered, { ...move, to: { bar: '2' }, exchange: true })
  assert.deepEqual(await signs(next.source), [['1', 'Trio'], ['2', 'A'], ['3', 'B']])
  const audio = await playback(initial)
  assert.deepEqual(audio.bar_map.bars.map(b => b.n), [1, 2, 1, 3])
  assert.deepEqual(await playback(swapped.source), audio)
})

test('move back to a pickup before partial and let the next automatic letter change', async () => {
  const plain = piano.replace('upper.1 =', "upper.0 = { e'4 }\nlower.0 = { c4 }\nupper.1 =")
    .replace(/\\(upper|lower)\.1 \|/g, '\\partial 4 \\$1.0 | \\$1.1 |')
  const source = at(at(plain, 1, '\\mark \\default'), 3, automatic)
  const result = await editScore(source, { ...move, bar: '3', to: { bar: '0' } })
  assert.equal(result.source, at(plain, 1, '\\mark \\default').replace('\\partial', automatic + ' \\partial'))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '0', index: 0, head: 0 })
  assert.deepEqual(await signs(result.source), [['0', 'A'], ['1', 'B']])
  assert.deepEqual(await playback(result.source), await playback(source))
  assert.equal((await editScore(result.source, { ...move, bar: '0' })).source, source)
})

test('exchange compares the underlying labels, not the current printed letters or whitespace', async () => {
  const exchange = { ...move, exchange: true }
  for (const [first, last] of [[automatic, '\\mark \\default'], [label, '\\sectionLabel "Trio"']]) {
    await assert.rejects(editScore(at(at(piano, 1, first), 3, last), exchange), /two different rehearsal marks/)
  }
  const fixed = '\\sectionLabel "A"'
  const result = await editScore(at(at(piano, 1, automatic), 3, fixed), exchange)
  assert.equal(result.source, at(at(piano, 1, fixed), 3, automatic))
  assert.deepEqual(await signs(result.source), [['1', 'A'], ['3', 'A']])
  const rows = await listEvents(result.source)
  assert.deepEqual(rows.find(e => e.bar === '1').rehearsal, { value: 'A' })
  assert.deepEqual(rows.find(e => e.bar === '3').rehearsal, { value: '', automatic: true })
})

test('a move never overwrites a mark, combines with a rename, or targets a hidden or ambiguous address', async () => {
  const source = at(at(piano, 1, label), 2, automatic)
  const snapshot = { source, ...await parse(source) }
  const request = fields => editRehearsal({ ...snapshot, change: { ...move, ...fields } })
  for (const to of [null, {}, 3, [], '3', { bar: 3 }, { bar: '1' }, { bar: '30' }, { bar: '3', index: 0 },
    { bar: '3', stream: 'lower' }, { bar: '3', exchange: true }]) {
    assert.throws(() => request({ to }), { code: 'invalid_edit' })
  }
  for (const fields of [{ value: '' }, { value: 'Rondo' }, { automatic: true }, { automatic: false },
    { remove: true }, { remove: false }, { replace: true }, { exchange: 1 }, { exchange: 'false' }, { head: 2 }]) {
    assert.throws(() => request(fields), { code: 'invalid_edit' })
  }
  assert.throws(() => request({ exchange: true }), /two existing/)
  assert.throws(() => request({ bar: '3', to: { bar: '1' } }), /no rehearsal mark/)
  for (const exchange of [undefined, false]) {
    assert.throws(() => request({ to: { bar: '2' }, exchange }), /already has a rehearsal mark/)
  }
  await assert.rejects(editScore(source, { action: 'rehearsal', stream: 'upper', bar: '1', index: 0,
    value: 'Renamed', exchange: true }), { code: 'invalid_edit' })
  await assert.rejects(editScore(source.replace("f'1", "s2 f'2"), move), /event in the current score/)
  await assert.rejects(editScore(at(source, 1, automatic), move), { code: 'unsupported_edit' })
  await assert.rejects(editScore(at(source, 3, '\\mark "A"'), move), { code: 'unsupported_edit' })
})

test('CLI · move the common sign from a viola address and exchange it in the linked part with separate history entries', async t => {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-rehearsal-')))
  t.after(() => fs.rm(root, { force: true, recursive: true }))
  const quartet = emptyScore('quartet', 'Trio')
    .replace(/(?:\w+\.1 = \{ R1 \}\n){4}/, cells => cells + cells.replaceAll('.1', '.2') + cells.replaceAll('.1', '.3'))
    .replace(/\\(\w+)\.1 \|/g, '\\$1.1 | \\$1.2 | \\$1.3 |')
    .replace('\\violinOne.1 |', label + ' \\violinOne.1 |')
    .replace('\\violinOne.2 |', automatic + ' \\violinOne.2 |')
  const doc = await createProject(path.join(root, 'Quartet'), quartet)
  const read = () => fs.readFile(doc.path, 'utf8')
  function run(command, hash, change, status = 0) {
    const args = change ? [hash, JSON.stringify(change)] : []
    const result = spawnSync(process.execPath, [path.resolve(__dirname, '../ariolos'), command, doc.directory, ...args, '--json'],
      { cwd: root, encoding: 'utf8', timeout: 30000 })
    assert.ifError(result.error)
    assert.equal(result.status, status, result.stderr || result.stdout)
    assert.equal(result.stderr, '')
    return JSON.parse(result.stdout)
  }
  const request = { ...move, stream: 'violaPart' }
  const preview = run('preview-edit', doc.hash, request)
  assert.equal(await read(), quartet)
  assert.deepEqual(run('history').versions, [])
  const saved = run('edit', doc.hash, request)
  assert.deepEqual(saved.focus, { stream: 'violaPart', bar: '3', index: 0, head: 0 })
  assert.equal(await read(), preview.source)
  const from = { ...request, bar: '3', to: { bar: '2' } }
  assert.match(run('edit', saved.hash, from, 3).error, /already has a rehearsal mark/)
  assert.equal(await read(), preview.source)
  const next = run('edit', saved.hash, { ...from, exchange: true })
  const swapped = await read()
  assert.match(run('edit', saved.hash, { ...from, exchange: true }, 3).error, /changed/i)
  const expected = [['2', 'Trio'], ['3', 'A']]
  assert.deepEqual(await signs(swapped), expected)
  const part = await projectPart(swapped, 'violaPart')
  assert.deepEqual(part.part.streams, ['violaPart'])
  assert.deepEqual(await signs(part.source), expected)
  assert.equal(await read(), swapped)
  const history = run('history').versions
  assert.equal(history.length, 3)
  assert.deepEqual(history.slice(0, 2).map(h => h.id), [next.id, saved.id])
  assert.deepEqual(await Promise.all(history.map(h => readSnapshot(doc.directory, h.id))), [swapped, preview.source, quartet])
})
