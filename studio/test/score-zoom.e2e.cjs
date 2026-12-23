'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const initial = emptyScore('empty', 'Score zoom')

test('score zoom · pinch on the paper, keep the note under the pointer, type and play at different scales',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-zoom-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Score zoom'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(12500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    const image = page.locator('#pages .paper > img')

    const resize = height => app.evaluate(({ BrowserWindow }, h) => BrowserWindow.getAllWindows()[0].setContentSize(920, h), height)
    const select = page.locator('#zoomPreset')
    const view = page.locator('#pages')
    const press = key => page.keyboard.press(key)
    const center = async locator => {
      const r = await locator.boundingBox()
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 }
    }
    const turn = () => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))))
    await resize(720)
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await page.locator('#editToggle').click()
    const ring = page.locator('#pages .noteRing')
    await ring.waitFor()
    await turn()
    assert.equal(await page.locator('#zoomGroup button').count(), 0)
    assert.ok((await select.boundingBox()).width < 75)
    const toolbar = page.locator('.toolbar')
    const toolbarWidth = (await toolbar.boundingBox()).width
    assert.ok(await toolbar.evaluate(el => el.scrollWidth <= el.clientWidth))
    const s = await fs.stat(doc.path)
    const original = await image.getAttribute('src')
    const w = async () => (await image.boundingBox()).width
    const base = (await engrave(initial)).pages[0].width_mm * 96 / 25.4
    const fits = async () => {
      await turn()
      assert.equal(await select.inputValue(), 'page')
      const box = await image.boundingBox(), r = await view.boundingBox()
      assert.ok(Math.abs(box.y - r.y - 24) < 1)
      assert.ok(Math.abs(box.height - r.height + 48) < 1)
    }
    await select.selectOption('page')
    await fits()
    const small = await w()
    await resize(805)
    await fits()
    assert.ok(await w() > small)
    await resize(720)
    await select.selectOption('width')
    await turn()
    assert.ok(Math.abs(await w() - await view.evaluate(el => el.clientWidth - 48)) < 1)
    await ring.evaluate(el => el.scrollIntoView({ block: 'center', inline: 'center' }))
    const before = await center(ring), startWidth = await w()
    const cdp = await page.context().newCDPSession(page)
    await cdp.send('Input.synthesizePinchGesture', {
      x: Math.round(before.x), y: Math.round(before.y), scaleFactor: 1.65, gestureSourceType: 'mouse',
    })
    await turn()
    assert.ok(await w() > startWidth * 1.4, 'Pinch should enlarge the paper')
    const after = await center(ring)
    assert.ok(Math.hypot(before.x - after.x, before.y - after.y) < 3, JSON.stringify({ before, after }))
    assert.equal(await page.evaluate(() => visualViewport.scale), 1)
    assert.equal((await toolbar.boundingBox()).width, toolbarWidth)
    assert.equal(await page.locator('#scale').textContent(), Math.round(await w() * 100 / base) + '%')
    // A pinching motion in the other direction must zoom out as well.
    const magnified = await w()
    await cdp.send('Input.synthesizePinchGesture', {
      x: Math.round(after.x), y: Math.round(after.y), scaleFactor: .85, gestureSourceType: 'mouse',
    })
    await turn()
    const previous = await w()
    assert.ok(previous < magnified * .95)
    await page.mouse.move(after.x, after.y)
    await page.keyboard.down('Control')
    await page.mouse.wheel(0, 12)
    await page.keyboard.up('Control')
    await page.waitForFunction(old => document.querySelector('.paper').clientWidth < old - 5, previous)
    const top = await view.evaluate(el => el.scrollTop)
    const next = await w()
    await page.mouse.wheel(0, 42)
    await page.waitForFunction(top => document.querySelector('#pages').scrollTop > top, top)
    assert.equal(await w(), next)
    await select.selectOption('100')
    await press('Control+Shift+=')
    await turn()
    assert.equal(await select.inputValue(), '110')
    await press('Control+-')
    assert.equal(await select.inputValue(), '100')
    await press('Control+0')
    assert.equal(await select.inputValue(), 'width')
    assert.equal(await image.getAttribute('src'), original)
    assert.equal((await fs.stat(doc.path)).mtimeMs, s.mtimeMs)
    assert.equal(await source(), initial)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())

    // Observe the actual audition call without replacing the audio implementation.
    await page.evaluate(async () => {
      const { Player } = await import(new URL('./player.js', location.href).href)
      window.tones = []
      const original = Player.prototype.audition
      Player.prototype.audition = function (keys, ...args) {
        window.tones.push(...keys)
        return original.call(this, keys, ...args)
      }
    })
    const { makeIndex } = await import('../renderer/notation.js')
    const { ordered: [first] } = makeIndex({ ...await engrave(initial), summary: await inspect(initial) }, await listEvents(initial))
    const head = first.heads[0]
    await press('n')
    await press('5')
    await page.locator('[data-tool=input][aria-pressed=true]').waitFor()
    const enter = async (n, scale, action) => {
      await select.selectOption(String(scale))
      await turn()
      assert.ok(Math.abs(await w() - base * scale / 100) < 1)
      assert.equal(await page.evaluate(() => document.activeElement.id), 'pages')
      const old = await image.getAttribute('src')
      await page.evaluate(() => { window.tones = [] })
      await action()
      await page.waitForFunction(old => document.querySelector('#pages .paper img')?.getAttribute('src') !== old &&
        document.querySelector('#editStrip[aria-busy=false]') && document.querySelector('#status[data-state=ready]'), old)
      await ring.waitFor()
      assert.equal(await ring.getAttribute('data-anchor'), 'n:melody.1:' + n + '/h0')
      assert.equal(await page.locator('#pages .noteCaret').getAttribute('data-anchor'), 'n:melody.1:' + (n + 1))
      assert.equal(await page.locator('#pianoKeys [data-midi="64"]').getAttribute('aria-pressed'), 'true')
      assert.deepEqual(await page.evaluate(() => window.tones), [64])
      assert.equal(await select.inputValue(), String(scale))
      assert.equal(await source(), initial.replace('R1', ["e'4 r4 r2", "e'4 e'4 r2", "e'4 e'4 e'4 r4"][n]))
    }
    await enter(0, 150, async () => {
      await ring.evaluate(el => el.scrollIntoView({ block: 'center', inline: 'center' }))
      const box = await image.boundingBox()
      const x = box.x + (head.left + head.width / 2) * box.width
      const y = box.y + (first.staff.y + 4 * first.staff.space) * box.height
      await page.mouse.move(x, y)
      await page.locator('#pages .noteHover[data-pitch^=E4]').waitFor()
      await page.mouse.click(x, y)
    })
    await enter(1, 75, () => press('e'))
    await enter(2, 200, () => page.locator('#pianoKeys [data-midi="64"]').click())
    // A zoom between mouse-down and release would reinterpret a vertical
    // displacement in a different staff space and write the wrong pitch.
    await press('Escape')
    await page.locator('[data-tool=input][aria-pressed=false]').waitFor()
    const saved = await source()
    const revision = await image.getAttribute('src')
    for (const gesture of ['keys', 'wheel']) {
      await ring.evaluate(el => el.scrollIntoView({ block: 'center', inline: 'center' }))
      const { x, y } = await center(ring)
      const old = await w()
      await page.mouse.move(x, y)
      await page.mouse.down()
      await page.mouse.move(x, y - 25, { steps: 4 })
      await page.locator('#pages .dropGhost:not(.blocked)').waitFor()
      if (gesture === 'wheel') {
        await page.keyboard.down('Control')
        await page.mouse.wheel(0, -22)
        await page.keyboard.up('Control')
      } else await press('Control+Shift+=')
      await page.waitForFunction(old => document.querySelector('.paper').clientWidth > old + 4, old)
      assert.equal(await page.locator('#pages .dropGhost').count(), 0)
      await page.mouse.up()
      await turn()
      assert.equal(await ring.getAttribute('data-anchor'), 'n:melody.1:2/h0')
      assert.equal(await image.getAttribute('src'), revision)
      assert.equal(await source(), saved)
    }
    assert.deepEqual(errors, [])
  })
