'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { exportScore } = require('../engine.cjs')
const { buildScore } = require('../bench/scores.cjs')

test('print preview · choose paper, turn it, leaf through the pages and save exactly these', { timeout: 90000 }, async t => {
  const { electron, engine } = paths()
  const { _electron } = require('playwright-core')
  const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-print-')))
  let app
  t.after(async () => {
    try { await app?.close() } finally { await fs.rm(run, { recursive: true, force: true }) }
  })
  await fs.mkdir(path.join(run, 'profile'))
  const source = buildScore('piano', 60)
  const doc = await createProject(path.join(run, 'Druck'), source)
  app = await _electron.launch({
    executablePath: electron,
    args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
    env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: path.join(run, 'profile') },
  })
  const page = await app.firstWindow()
  page.setDefaultTimeout(12500)
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  await page.waitForFunction(() => document.querySelector('#status[data-state=ready]'))
  const place = page.locator('.printTurn output'), image = page.locator('.printSheet img')
  const info = page.locator('.printInfo'), sheet = page.locator('.printSheet')
  const drawn = () => page.waitForFunction(() => !document.querySelector('.printSheet[aria-busy]') &&
    document.querySelector('.printSheet img')?.naturalWidth > 0)
  const shape = () => image.evaluate(img => img.naturalWidth / img.naturalHeight)

  await page.locator('header [data-cmd=export]').click()
  await page.locator('.exportDialog [data-cmd=printPreview]').click()
  await drawn()
  assert.match(await info.innerText(), /^A4 · 210 × 297 mm · \d+ /)
  const count = Number((await place.innerText()).split('/')[1])
  assert.ok(count > 1)
  assert.ok(await page.locator('#printBack').isDisabled())
  const first = await image.getAttribute('src')
  await page.keyboard.press('ArrowRight')
  assert.equal(await place.innerText(), '2 / ' + count)
  assert.notEqual(await image.getAttribute('src'), first)
  await page.keyboard.press('End')
  assert.ok(await page.locator('#printNext').isDisabled())

  // Two quick choices: only the last one may stay on the screen.
  await page.locator('#paperSize').selectOption('letter')
  await page.locator('#paperTurn').selectOption('true')
  await page.waitForFunction(() => /^Letter · 279 × 216 mm/.test(document.querySelector('.printInfo').textContent))
  await drawn()
  assert.ok(Math.abs(await shape() - 279.4 / 215.9) < 0.02)
  const box = await image.boundingBox(), frame = await sheet.boundingBox()
  assert.ok(box.x >= frame.x && box.y >= frame.y && box.x + box.width <= frame.x + frame.width &&
    box.y + box.height <= frame.y + frame.height, 'The whole page must be visible')
  const save = await page.locator('.printPreview [data-format=pdf]').boundingBox()
  const dialog = await page.locator('#modal').boundingBox()
  assert.ok(save.y + save.height <= dialog.y + dialog.height - 8, 'The buttons must be visible without scrolling')
  if (process.env.ARIOLOS_TEST_PICTURES)
    await page.screenshot({ path: path.join(process.env.ARIOLOS_TEST_PICTURES, 'print-preview.png') })
  await page.locator('.printPreview [data-format=pdf]').click()
  await page.locator('#busy').waitFor({ state: 'hidden' })
  await page.locator('#toast', { hasText: '.pdf' }).waitFor()
  const file = path.join(doc.directory, 'exports', 'Druck.pdf')
  assert.ok((await fs.readFile(file)).equals(await exportScore(source, 'pdf', { paper: 'letter', landscape: true })))

  // The export dialog keeps the choice, also for a file without a preview.
  await page.locator('header [data-cmd=export]').click()
  assert.equal(await page.locator('#paperSize').inputValue(), 'letter')
  assert.equal(await page.locator('#paperTurn').inputValue(), 'true')
  if (process.env.ARIOLOS_TEST_PICTURES)
    await page.screenshot({ path: path.join(process.env.ARIOLOS_TEST_PICTURES, 'export-dialog.png') })
  await page.locator('#paperSize').selectOption('')
  await page.locator('#paperTurn').selectOption('false')
  await page.locator('.exportDialog [data-format=svg]').click()
  await page.locator('#toast', { hasText: '.svg' }).waitFor()
  assert.ok((await fs.readFile(path.join(doc.directory, 'exports', 'Druck.svg'))).equals(await exportScore(source, 'svg')))
  assert.equal(await fs.readFile(doc.path, 'utf8'), source)
  assert.deepEqual(errors, [])
})

test('print preview · a score too large for the paper says so and names a larger one, in German', { timeout: 90000 }, async t => {
  const { electron, engine } = paths()
  const { _electron } = require('playwright-core')
  const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-print-')))
  let app
  t.after(async () => {
    try { await app?.close() } finally { await fs.rm(run, { recursive: true, force: true }) }
  })
  await fs.mkdir(path.join(run, 'profile'))
  const doc = await createProject(path.join(run, 'Groß'), buildScore('orchestra', 12))
  app = await _electron.launch({
    executablePath: electron,
    args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
    env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: path.join(run, 'profile') },
  })
  const page = await app.firstWindow()
  page.setDefaultTimeout(12500)
  await page.waitForFunction(() => document.querySelector('#status[data-state=ready]'))
  await page.evaluate(() => { localStorage.paper = 'a4' })
  await page.locator('#theme').selectOption('dark')
  if (await page.evaluate(() => document.documentElement.lang) !== 'de') await page.locator('[data-cmd=lang]').first().click()
  await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setSize(900, 640))
  await page.locator('header [data-cmd=export]').click()
  await page.locator('.exportDialog [data-cmd=printPreview]').click()
  const warning = page.locator('.printWarning')
  await warning.waitFor()
  assert.match(await page.locator('.printInfo').innerText(), /^A4 · \d+ Seiten?$/)
  assert.match(await warning.innerText(), /passen nicht auf dieses Papier.*Nimm A[23]\.$/)
  if (process.env.ARIOLOS_TEST_PICTURES)
    await page.screenshot({ path: path.join(process.env.ARIOLOS_TEST_PICTURES, 'print-warning.png') })
  await page.locator('#paperSize').selectOption('')
  await page.waitForFunction(() => /^A[23] · \d+ × \d+ mm/.test(document.querySelector('.printInfo').textContent))
  assert.ok(await warning.isHidden())
})
