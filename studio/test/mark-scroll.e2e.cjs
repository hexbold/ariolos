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

const repeated = "g'4 g'4 g'4 g'4"
const initial = emptyScore('empty', 'Dynamics')
  .replace('melody.1 = { R1 }', [
    "melody.1 = { e'4 f'4 g'4\\mp a'4 } % dolce",
    "melody.2 = { b'4 c''4 b'4 a'4 }",
    'melody.3 = { ' + repeated + ' }',
    "melody.4 = { f'2 e'2 }",
  ].join('\n'))
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 | \\melody.3 | \\melody.4 |')
const moved = initial.replace("g'4\\mp", "g'4").replace(repeated, "g'4 g'4 g'4\\mp g'4")

test('marks · scroll while dragging a dynamic, identify the beat on repeated notes, cancel, drop and undo',
  { timeout: 60000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-mark-scroll-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Dynamics'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await source(),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
      history: await listHistory(doc.directory),
    })
    const { anchors } = (await engrave(initial)).pages[0]
    const dynamic = anchors.find(a => a.a === 'n:melody.1:2/m0')
    assert.equal(dynamic.role, 'dynamic')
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
    const view = page.locator('#pages')
    const ghost = page.locator('#pages .dropGhost')
    const halo = page.locator('#pages .dropHalo')
    const click = selector => page.locator(selector).click()
    async function point(anchor) {
      const rect = await image.boundingBox()
      return [rect.x + (anchor.left + anchor.width / 2) * rect.width, rect.y + (anchor.top + anchor.height / 2) * rect.height]
    }
    const beat = n => point(anchors.find(a => a.a === 'n:melody.3:' + (n - 1) + '/h0'))
    async function centered(locator, [x, y]) {
      await locator.waitFor()
      const r = await locator.boundingBox()
      assert.ok(Math.hypot(r.x + r.width / 2 - x, r.y + r.height / 2 - y) < 2)
    }
    async function visiblePrompt() {
      const state = await view.evaluate(el => {
        const view = el.getBoundingClientRect()
        const prompt = el.querySelector('.dropGhost')?.getBoundingClientRect()
        return { prompt: prompt?.toJSON(), left: view.left, top: view.top,
          right: view.left + el.clientWidth, bottom: view.top + el.clientHeight, cls: el.className }
      })
      const { prompt, left, top, right, bottom } = state
      assert.ok(prompt?.width > 0 && prompt.height > 0 && prompt.left >= left && prompt.right <= right &&
        prompt.top >= top && prompt.bottom <= bottom, JSON.stringify(state))
    }
    async function drag() {
      // Bring the dynamic into view, with the third G still off the page
      // viewport. Only the application's edge scrolling can reveal it.
      await page.locator('#pages .bar').first().evaluate(el => el.scrollIntoView({ block: 'center', inline: 'center' }))
      const edge = await view.evaluate(el => el.getBoundingClientRect().right)
      const [x] = await beat(3)
      await view.evaluate((el, dx) => { el.scrollLeft += dx }, x - edge - 130)
      await page.mouse.click(...await point(dynamic))
      await centered(page.locator('#pages .markBox'), await point(dynamic))
      const [target, y] = await beat(3)
      assert.ok(target > edge)
      const left = await view.evaluate(el => el.scrollLeft)
      await page.mouse.move(...await point(dynamic))
      await page.mouse.down()
      // The overlay scrollbar may cover the last few pixels of the page.
      await page.mouse.move(edge - 10, y)
      await visiblePrompt()
      await page.waitForFunction(left => document.querySelector('#pages').scrollLeft > left + 365, left)
      await visiblePrompt()
      await page.mouse.move(edge - 240, y)
      const de = await page.locator('html').getAttribute('lang') === 'de'
      for (const n of [2, 3]) {
        const head = await beat(n)
        await page.mouse.move(...head, { steps: 4 })
        await centered(halo, head)
        const prompt = await ghost.innerText()
        assert.ok(prompt.includes(de ? 'Takt 3' : 'Bar 3'), prompt)
        assert.ok(prompt.includes((de ? 'Zählzeit ' : 'Beat ') + n), prompt)
        await visiblePrompt()
      }
    }
    async function save(change, expected, anchor) {
      const previous = await image.getAttribute('src')
      await change()
      await page.waitForFunction(src => document.querySelector('#pages .paper > img')?.getAttribute('src') !== src &&
        document.querySelector('#pages .paper > img').naturalWidth > 0 &&
        document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'), previous)
      assert.ok(await page.locator('#editFeedback').isHidden())
      assert.equal(await source(), expected)
      assert.deepEqual((await check(expected)).errors, [])
      const printed = (await engrave(expected)).pages[0].anchors.filter(a => a.role === 'dynamic')
      assert.deepEqual(printed.map(a => a.a), [anchor])
      return printed[0]
    }
    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    await page.locator('#zoomPreset').selectOption('400')
    const before = await snapshot()
    const language = await page.locator('html').getAttribute('lang')
    await drag()
    await page.keyboard.press('Escape')
    assert.equal(await ghost.count(), 0)
    assert.equal(await halo.count(), 0)
    await page.mouse.up()
    await centered(page.locator('#pages .markBox'), await point(dynamic))
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.deepEqual(await snapshot(), before)

    await click('#lang')
    assert.notEqual(await page.locator('html').getAttribute('lang'), language)
    await drag()
    assert.deepEqual(await snapshot(), before)
    const drop = await save(() => page.mouse.up(), moved, 'n:melody.3:2/m0')
    await centered(page.locator('#pages .markBox'), await point(drop))
    assert.equal(await page.locator('#markValue').inputValue(), 'mp')
    assert.equal(await ghost.count(), 0)
    assert.equal(await halo.count(), 0)
    await save(() => click('[data-cmd=undo]:enabled'), initial, dynamic.a)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.deepEqual(errors, [])
  })
