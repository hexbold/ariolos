'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave } = require('../engine.cjs')

test('score zoom · keep the next input position on the new system visible when zooming from 100% to 200%',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-zoom-entry-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const bars = Array.from({ length: 16 }, (_, i) => 'melody.' + (i + 1))
    const initial = emptyScore('empty', 'Zoom entry')
      .replace('melody.1 = { R1 }', bars.map(id => id + " = { e'4 r4 r2 }").join('\n'))
      .replace('\\melody.1 |', bars.map(id => '\\' + id + ' |').join(' '))
    const doc = await createProject(path.join(run, 'Zoom entry'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const printed = (await engrave(initial)).pages[0]
    const rest = printed.anchors.find(a => a.a === 'n:melody.8:2' && a.role === 'rest')
    assert.ok(rest)
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(12500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    const resize = width => app.evaluate(({ BrowserWindow }, w) =>
      BrowserWindow.getAllWindows()[0].setContentSize(w, 850), width)
    await resize(1180)
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const zoom = page.locator('#zoomPreset')
    const image = page.locator('#pages .paper > img').first()
    const ring = page.locator('#pages .noteRing')
    const caret = page.locator('#pages .noteCaret')
    const frame = () => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))))
    const ready = async (last, next) => {
      await page.waitForFunction(([last, next]) => document.querySelector('#status[data-state=ready]') &&
        document.querySelector('#editStrip[aria-busy=false]') && document.querySelector('#pages .paper > img')?.naturalWidth > 0 &&
        document.querySelector('#pages .noteRing')?.dataset.anchor === last &&
        document.querySelector('#pages .noteCaret')?.dataset.anchor === next, [last, next])
      await frame()
      assert.equal(await page.evaluate(() => document.activeElement?.id), 'pages')
    }
    // Playwright's isVisible() is true even for an element outside a scrolling viewport.
    const inside = async locator => {
      const box = await locator.boundingBox()
      const view = await page.locator('#pages').evaluate(el => {
        const { x, y } = el.getBoundingClientRect()
        return { x, y, width: el.clientWidth, height: el.clientHeight }
      })
      assert.ok(box.x >= view.x && box.x + box.width <= view.x + view.width &&
        box.y >= view.y && box.y + box.height <= view.y + view.height, JSON.stringify({ box, view }))
      return box
    }

    await page.locator('#editToggle').click()
    await ring.waitFor()
    await zoom.selectOption('100')
    await frame()
    const paper = await image.boundingBox()
    await page.mouse.click(paper.x + paper.width * (rest.left + rest.width / 2),
      paper.y + paper.height * (rest.top + rest.height / 2))
    assert.equal(await ring.getAttribute('data-anchor'), rest.a)
    for (const key of ['n', '6', 'e']) await page.keyboard.press(key)
    await ready('n:melody.8:2/h0', 'n:melody.9:0/h0')
    const eighth = initial.replace("melody.8 = { e'4 r4 r2 }", "melody.8 = { e'4 r4 e'2 }")
    assert.equal(await source(), eighth)
    const last = await inside(ring), next = await inside(caret)
    assert.ok(last.x > next.x + paper.width / 2 && next.y > last.y + last.height, 'Input crosses a system break')

    const before = await fs.stat(doc.path)
    const url = await image.getAttribute('src')
    await zoom.selectOption('200')
    await ready('n:melody.8:2/h0', 'n:melody.9:0/h0')
    assert.ok(Math.abs((await image.boundingBox()).width - paper.width * 2) < 1)
    await inside(caret)
    assert.equal(await image.getAttribute('src'), url)
    assert.equal((await fs.stat(doc.path)).mtimeMs, before.mtimeMs)
    assert.equal(await source(), eighth)

    // Continue immediately, without clicking the next system or scrolling to it.
    await page.keyboard.press('5')
    await page.keyboard.press('f')
    await ready('n:melody.9:0/h0', 'n:melody.9:1')
    await inside(caret)
    assert.equal(await zoom.inputValue(), '200')
    const ninth = eighth.replace("melody.9 = { e'4 r4 r2 }", "melody.9 = { f'4 r4 r2 }")
    assert.equal(await source(), ninth)

    // Fit-width zoom also changes the paper scale when resizing the window.
    // Its horizontal position is constrained, but the caret's height can stay fixed.
    await resize(920)
    await zoom.selectOption('width')
    await ready('n:melody.9:0/h0', 'n:melody.9:1')
    const caretY = async () => {
      const box = await inside(caret)
      return box.y + box.height / 2 - (await page.locator('#pages').boundingBox()).y
    }
    const y = await caretY(), narrow = (await image.boundingBox()).width
    await resize(1180)
    await page.waitForFunction(w => document.querySelector('#pages .paper').clientWidth > w + 100, narrow)
    await frame()
    assert.ok(Math.abs(await caretY() - y) < 2, 'The caret stays on the same line in the viewport')
    assert.equal(await source(), ninth)
    assert.deepEqual(errors, [])
  })
