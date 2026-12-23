'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave } = require('../engine.cjs')
const { checkLayout } = require('./check-editor-layout.cjs')

const initial = emptyScore('piano', 'Recent edits')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
    "upper.1 = { c'4 d'4 e'4 f'4 } % dolce",
    'lower.1 = { c2 g2\\p }',
    "upper.2 = { e'4 f'4-. g'2 }",
    'lower.2 = { R1 }',
    "upper.3 = { <a' c''>2 d''2 }",
    'lower.3 = { f1 }',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => [1, 2, 3].map(n => '\\' + stream + '.' + n + ' |').join(' '))
const once = initial.replace("<a' c''>", "<a' cs''>")
const twice = once.replace('g2\\p', 'gs2\\p')
const third = twice.replace("f'4-.", "fs'4-.")
const first = 'n:upper.3:0/h1', second = 'n:lower.1:1/h0', latest = 'n:upper.2:1/h0'
const other = 'n:upper.1:2/h0'

test('recent edits · revisit the exact chord head and both piano staves, then follow the restored revision',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-recent-edits-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Recent edits'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await source(),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
      history: await listHistory(doc.directory),
    })
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(12500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setContentSize(920, 720))
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const image = page.locator('#pages .paper > img')
    const dialog = page.locator('#modal.navigateDialog')
    const rows = dialog.locator('[data-navigate-edit]')
    const recent = dialog.locator('#navigateRecent')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    async function selected(id) {
      await page.locator('.noteRing[data-anchor="' + id + '"]').waitFor()
      assert.equal(await page.locator('[data-tool=input]').getAttribute('aria-pressed'), 'false')
      assert.ok(await page.locator('.noteCaret').isHidden())
    }
    async function go(id) {
      const printed = (await engrave(await source())).pages[0]
      const a = printed.anchors.find(item => item.a === id)
      assert.ok(a, id)
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (a.left + a.width / 2) * rect.width, rect.y + (a.top + a.height / 2) * rect.height)
      await selected(id)
    }
    async function save(change, expected) {
      const previous = await image.getAttribute('src')
      await change()
      await page.waitForFunction(src => document.querySelector('#pages .paper > img')?.getAttribute('src') !== src &&
        document.querySelector('#pages .paper > img').naturalWidth > 0 &&
        document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'), previous)
      const actual = await source()
      assert.equal(actual, expected)
      assert.deepEqual((await check(actual)).errors, [])
      assert.ok(await page.locator('#editFeedback').isHidden())
    }
    const undo = text => save(() => click('[data-cmd=undo]:enabled'), text)
    const redo = text => save(() => click('[data-cmd=redo]:enabled'), text)
    async function jump(key, id) {
      await press(key)
      await selected(id)
    }
    async function list(expected) {
      await press('ControlOrMeta+g')
      await dialog.locator('#navigateQuery').waitFor()
      if (expected.length) await recent.click()
      else assert.ok(await recent.isHidden() || await recent.isDisabled())
      assert.deepEqual(await rows.evaluateAll(items => items.map(el => el.dataset.navigateEdit)), expected)
      const german = await page.locator('html').getAttribute('lang') === 'de'
      for (const [i, id] of expected.entries()) {
        const label = await rows.nth(i).getAttribute('aria-label')
        const upper = id.includes('upper')
        assert.ok(label.includes(upper ? (german ? 'oben' : 'upper') : (german ? 'unten' : 'lower')), label)
        assert.ok(label.includes((german ? 'Takt ' : 'Bar ') + id.split('.')[1].split(':')[0]), label)
      }
      assert.ok(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1 &&
        [...el.querySelectorAll('button')].every(b => b.scrollWidth <= b.clientWidth + 1)))
    }
    async function choose(id) {
      await dialog.locator('[data-navigate-edit="' + id + '"]').click()
      await dialog.waitFor({ state: 'hidden' })
      await selected(id)
    }

    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    // The edit order differs from both the page order and the order in score.ly.
    for (const [id, text] of [[first, once], [second, twice], [latest, third]]) {
      await go(id)
      await save(() => press('ArrowUp'), text)
      await selected(id)
    }
    const before = await snapshot()
    const older = 'Alt+Shift+ArrowLeft', newer = 'Alt+Shift+ArrowRight'
    await jump(older, second)
    await jump(older, first)
    await jump(newer, second)
    await jump(newer, latest)
    await go(other)
    await jump(older, latest)
    await jump(older, second)
    await jump('ControlOrMeta+Shift+g', latest)
    await checkLayout(page)
    await go(other)
    await press('n')
    await page.locator('.noteCaret').waitFor()
    await list([latest, second, first])
    const active = dialog.locator('[data-navigate-edit][aria-selected=true]')
    assert.equal(await active.getAttribute('data-navigate-edit'), latest)
    await press('ArrowDown')
    assert.equal(await active.getAttribute('data-navigate-edit'), second)
    await press('Enter')
    await dialog.waitFor({ state: 'hidden' })
    await selected(second)
    await click('#lang')
    await page.locator('#pages').focus()
    await list([latest, second, first])
    await page.locator('#navigateQuery').fill('3')
    assert.equal(await rows.count(), 1)
    await choose(first)
    assert.deepEqual(await snapshot(), before)

    // Even though the third head still exists, it has no edit in this
    // revision. Redo must bring it back to its earlier place in the list.
    await undo(twice)
    const restored = await snapshot()
    await list([second, first])
    await choose(first)
    await jump('ControlOrMeta+Shift+g', second)
    assert.deepEqual(await snapshot(), restored)
    await redo(third)
    await list([latest, second, first])
    await choose(latest)
    await undo(twice)
    await undo(once)
    await list([first])
    await choose(first)
    await undo(initial)
    await list([])
    await press('Escape')
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.equal(await source(), initial)
    assert.deepEqual(errors, [])
  })
