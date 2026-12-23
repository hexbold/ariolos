'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')

test('compose guide · keyboard, system actions, project switch, small window and external save',
  { timeout: 60000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-compose-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const source = emptyScore('piano', 'Morgenlied')
    const first = await createProject(path.join(run, 'Musik & Skizzen #1 – Étude'), source)
    const next = await createProject(path.join(run, 'Walzer 🎵 ' + 'Lang'.repeat(37)), source)
    const marker = doc => path.join(doc.directory, 'Project.ariolos')
    app = await _electron.launch({
      executablePath: electron, args: [path.resolve(__dirname, '..'), '--mute-audio'],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    page.setDefaultTimeout(9000)
    await app.evaluate(({ shell, clipboard, dialog }, file) => {
      global.actions = []
      dialog.showOpenDialog = async () => ({ canceled: false, filePaths: [file] })
      shell.openExternal = async url => { global.actions.push(url) }
      shell.showItemInFolder = file => { global.actions.push(file) }
      clipboard.writeText = text => { global.actions.push(text) }
    }, marker(first))
    const actions = () => app.evaluate(() => global.actions.splice(0))
    const shot = async name => {
      if (!process.env.ARIOLOS_TEST_PICTURES) return
      await fs.mkdir(process.env.ARIOLOS_TEST_PICTURES, { recursive: true })
      await page.screenshot({ scale: 'css', path: path.join(process.env.ARIOLOS_TEST_PICTURES, name + '.png') })
    }
    const ready = () => page.waitForSelector('#status[data-state=ready]')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const dialog = page.locator('#modal')
    const assertLayout = async () => {
      const bad = await page.evaluate(() => [...document.querySelectorAll('header,#modal,#dialogBody,.composeContent,.composePath,.composeActions,.composeProviders button')]
        .filter(el => el.scrollWidth > el.clientWidth + 1 || el.getBoundingClientRect().right > innerWidth + 1)
        .map(el => el.id || el.className))
      assert.deepEqual(bad, [])
      for (const selector of ['#copyPath', '#showFolder', '#copyStarter']) {
        assert.ok(await page.locator(selector).evaluate(el => {
          const r = el.getBoundingClientRect()
          return document.elementFromPoint(r.x + 8, r.y + 8)?.closest('button') === el && r.bottom <= innerHeight
        }), selector + ' immediately accessible')
      }
    }

    await page.waitForSelector('#demoPage img')
    await page.evaluate(() => document.fonts.ready)
    if (await page.getAttribute('html', 'lang') !== 'de') await click('#lang')
    await page.selectOption('#theme', 'light')
    await click('#compose')
    await dialog.waitFor()
    assert.equal(await page.textContent('#modalTitle'), 'Mit KI komponieren')
    assert.equal(await page.locator('#copyStarter').count(), 0)
    assert.deepEqual(await actions(), [])
    await shot('compose-welcome')
    await press('Escape')
    await page.waitForSelector('#compose:focus')
    await press('Enter')
    await click('#modal [data-cmd=new]')
    await page.waitForSelector('#modal [data-template]')
    await press('Escape')
    await click('#compose')
    await click('#modal [data-cmd=open]')
    await ready()
    const shortcut = process.platform === 'darwin' ? 'Meta+j' : 'Control+j'
    await press(shortcut)
    await page.waitForSelector('#copyStarter:focus')
    await assertLayout()
    await shot('compose-de')
    const folder = await page.textContent('.composePath')
    assert.equal(folder.normalize(), first.directory.normalize())
    assert.deepEqual(await actions(), [])
    await press('Enter')
    await page.waitForSelector('#composeStatus:text("Starttext kopiert")')
    const [starter] = await actions()
    assert.ok(starter.includes(folder) && starter.includes('Ändere noch nichts'))
    await click('#copyPath')
    await page.waitForSelector('#composeStatus:text("Pfad kopiert")')
    assert.deepEqual(await actions(), [folder])
    await click('#showFolder')
    await click('[data-provider=codex]')
    await click('[data-provider=claude]')
    assert.deepEqual(await actions(), [first.path, 'https://learn.chatgpt.com/docs/quickstart', 'https://code.claude.com/docs/en/desktop-quickstart'])
    await click('.composeSteps li:first-child summary')
    assert.ok(await page.getByText('LM Studio', { exact: false }).isVisible())
    await click('.composeSteps li:first-child summary')
    const idea = 'Ergänze vier ruhige Takte im Bass.'
    await page.fill('#composeIdea', idea)
    await press('Tab')
    await page.waitForSelector('.composeSteps li:last-child summary:focus')
    await press('Enter')
    await page.waitForSelector('.composePreview')
    await assertLayoutAfterPreview()
    const preview = await page.textContent('.composePreview')
    assert.ok(preview.endsWith(idea))
    await click('#copyStarter')
    await page.waitForSelector('#composeStatus:text("Starttext kopiert")')
    assert.deepEqual(await actions(), [preview])
    assert.equal(await fs.readFile(first.path, 'utf8'), source)
    await press('Escape')
    await dialog.waitFor({ state: 'hidden' })
    await click('#lang')
    await page.selectOption('#theme', 'dark')
    await click('#compose')
    await page.waitForSelector('#copyStarter:focus')
    assert.equal(await page.textContent('#modalTitle'), 'Compose with AI')
    await shot('compose-en')
    await app.evaluate(({ app }, file) => app.emit('open-file', { preventDefault() {} }, file), marker(next))
    await dialog.waitFor({ state: 'hidden' })
    await ready()
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setContentSize(920, 625))
    await click('#compose')
    await page.waitForSelector('#copyStarter:focus')
    await assertLayout()
    await shot('compose-small')
    const second = await page.textContent('.composePath')
    assert.equal(second.normalize(), next.directory.normalize())
    assert.equal(await page.inputValue('#composeIdea'), '')
    assert.ok(await page.evaluate(async directory => {
      try { await window.studio.copy({ directory, text: directory }); return false }
      catch { return true }
    }, folder))
    await click('#copyStarter')
    await page.waitForSelector('#composeStatus:text("Starter text copied")')
    const [text] = await actions()
    assert.ok(text.includes(second) && !text.includes(folder) && !text.includes(idea))
    await click('#copyPath')
    await page.waitForSelector('#composeStatus:text("Path copied")')
    assert.deepEqual(await actions(), [second])
    const image = await page.getAttribute('#pages .paper img', 'src')
    await fs.writeFile(next.path, source.replace('Morgenlied', 'Abendlied'))
    await page.waitForFunction(old => document.querySelector('#pages .paper img')?.src !== old, image)
    await ready()
    assert.ok(await dialog.isVisible())
    await press('Escape')
    await dialog.waitFor({ state: 'hidden' })
    assert.deepEqual(errors, [])

    async function assertLayoutAfterPreview() {
      await page.waitForFunction(() => {
        const preview = document.querySelector('.composePreview').getBoundingClientRect()
        const footer = document.querySelector('.composeActions').getBoundingClientRect()
        return preview.y + 60 < footer.y
      })
      await shot('compose-preview')
    }
  })
