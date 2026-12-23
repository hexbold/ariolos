'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { promisify } = require('node:util')
const exec = promisify(require('node:child_process').execFile)
const { _electron } = require('playwright-core')
const { paths } = require('../launch.cjs')
const { install } = require('../scripts/shortcut.cjs')
const root = path.resolve(__dirname, '..')

test('open Studio from another folder, then open a project in the same window', { timeout: 45000 }, async t => {
  const temp = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-open-')))
  let app
  t.after(async () => {
    try { await app?.close() } finally {
      await fs.rm(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 })
    }
  })
  const { electron, engine } = paths()
  const profile = path.join(temp, 'profile')
  const env = { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile }
  const cli = (cwd, ...args) => exec(process.execPath, [path.join(root, 'ariolos'), ...args],
    { cwd, env, timeout: 10000 })
  const folder = path.join(temp, "Schubert's étude & variations")
  await cli(temp, 'new', folder, '--template', 'piano')
  app = await _electron.launch({ executablePath: electron, args: [root, '--mute-audio'], env })
  const page = await app.firstWindow()
  page.setDefaultTimeout(15000)
  await page.waitForFunction(() => document.querySelector('#demoPage img')?.naturalWidth > 0)
  await app.evaluate(({ app }) => {
    global.activations = 0
    app.on('second-instance', () => { global.activations++ })
  })
  async function waitForActivation(count) {
    for (let i = 0; i < 100; i++) {
      if (await app.evaluate(() => global.activations) === count) return
      await new Promise(resolve => setTimeout(resolve, 75))
    }
    assert.fail('Studio did not receive activation ' + count)
  }

  await cli(temp, 'studio')
  await waitForActivation(1)
  await cli(folder, 'studio', '.')
  await waitForActivation(2)
  await page.waitForFunction(() => document.querySelector('#projectName')?.textContent.includes('variations'))
  await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
    document.querySelector('.paper>img')?.naturalWidth > 0 && !document.querySelector('[data-cmd=play]').disabled)
  if (process.env.ARIOLOS_TEST_PICTURES) {
    await page.screenshot({ path: path.join(process.env.ARIOLOS_TEST_PICTURES, 'studio-score.png') })
  }
  const { stdout } = await cli(folder, 'studio', 'Project.ariolos', '--json')
  assert.equal(JSON.parse(stdout).project, path.join(folder, 'Project.ariolos'))
  await waitForActivation(3)
  if (process.platform === 'darwin') {
    install(electron, { desktop: temp })
    await exec(path.join(temp, 'Ariolos Studio.app/Contents/MacOS/launch'), [], { env, timeout: 12000 })
    await waitForActivation(4)
  }
  assert.equal(app.windows().length, 1)
})
