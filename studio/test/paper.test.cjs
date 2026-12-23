'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { exportFile, printPreview } = require('../operations.cjs')
const { exportScore, printPages } = require('../engine.cjs')

const viewBox = page => /viewBox="[^"]+"/.exec(page.svg)[0]

test('the preview shows the pages of the export on the chosen paper, and the score stays untouched', async t => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-paper-'))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const score = await createProject(path.join(root, 'Duo'), emptyScore('violin-piano', 'Duo'))
  const cli = (...args) => spawnSync(process.execPath, [path.resolve(__dirname, '../ariolos'), ...args], { cwd: root, encoding: 'utf8' })

  const usual = await printPreview(score, {})
  assert.deepEqual([usual.paper, usual.landscape, usual.fits, usual.larger], ['a4', false, true, null])
  assert.deepEqual([usual.pages[0].width_mm, usual.pages[0].height_mm], [210, 297])

  const letter = await printPreview(score, { paper: 'letter', landscape: true })
  assert.deepEqual([letter.paper, letter.landscape], ['letter', true])
  assert.deepEqual([letter.pages[0].width_mm, letter.pages[0].height_mm].map(Math.round), [279, 216])
  const run = cli('export', 'Duo', '--svg', '--paper', 'letter', '--landscape')
  assert.equal(run.status, 0, run.stderr)
  const drawn = await fs.readFile(run.stdout.trim(), 'utf8')
  assert.ok(drawn.includes(viewBox(letter.pages[0])))
  assert.ok(!drawn.includes(viewBox(usual.pages[0])))
  const pdf = await exportScore(score.source, 'pdf', { paper: 'letter', landscape: true })
  const [, width, height] = /\/MediaBox\s*\[\s*0 0 ([\d.]+) ([\d.]+)/.exec(pdf.toString('latin1'))
  assert.deepEqual([width, height].map(n => Math.round(Number(n))), [792, 612])

  // Part exports take the same choice.
  const part = await printPreview(score, { part: 'violinPart', paper: 'legal' })
  assert.equal(part.paper, 'legal')
  assert.equal(await fs.readFile(score.path, 'utf8'), score.source)
})

test('name the paper that holds a score too large for the chosen one', async () => {
  const source = emptyScore('orchestra', 'Large')
  const small = await printPages(source, { paper: 'a4' })
  assert.deepEqual([small.paper, small.fits], ['a4', false])
  assert.ok(['a3', 'a2'].includes(small.larger), String(small.larger))
  assert.equal((await printPages(source, { paper: small.larger })).fits, true)
  assert.equal((await printPages(source)).fits, true)
})

test('refuse unknown paper, and paper for files without pages', async () => {
  const source = emptyScore('empty', 'Refused')
  for (const opts of [{ paper: 'a5' }, { paper: '' }, { landscape: 'yes' }]) {
    await assert.rejects(exportScore(source, 'pdf', opts), { code: 'invalid_paper' })
    await assert.rejects(printPages(source, opts), { code: 'invalid_paper' })
  }
  await assert.rejects(exportFile({ source }, 'midi', undefined, { paper: 'a4' }), /Paper needs PDF or SVG/)
  const cli = (...args) => spawnSync(process.execPath, [path.resolve(__dirname, '../ariolos'), 'export', '.', ...args]).status
  for (const args of [['--pdf', '--paper'], ['--pdf', '--paper', 'A4'], ['--midi', '--landscape'], ['--wav', '--paper', 'a4']])
    assert.equal(cli(...args), 2, args.join(' '))
})
