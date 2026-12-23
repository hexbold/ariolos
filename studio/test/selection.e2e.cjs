'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave } = require('../engine.cjs')

const initial = emptyScore('empty', 'Zwei Stimmen').replace('R1', "<< { c'2\\p~ c'2 } \\\\ { c'2\\f~ c'2 } >>")

test('selection · choose a voice, tie or dynamic at coincident heads and edit only that anchor',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-pick-object-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Zwei Stimmen'), initial)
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
    const dialog = page.locator('#modal.selectionMenu')
    const press = key => page.keyboard.press(key)
    const choice = (role, voice) => dialog.locator('[data-kind="' + role + '"][data-voice="' + voice + '"]')
    const ring = voice => page.locator('.noteRing[data-anchor="n:melody.1:' + (voice === 1 ? 0 : 2) + '/h0"]')
    const feedback = page.locator('#editFeedback')
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)

    async function point() {
      const printed = (await engrave(await source())).pages[0]
      const a = printed.anchors.find(a => a.a === 'n:melody.1:0/h0')
      const b = printed.anchors.find(a => a.a === 'n:melody.1:2/h0')
      assert.equal(a.left, b.left)
      assert.equal(a.top, b.top)
      const rect = await image.boundingBox()
      return [rect.x + (a.left + a.width / 2) * rect.width, rect.y + (a.top + a.height / 2) * rect.height]
    }
    const show = async () => {
      await page.mouse.click(...await point(), { button: 'right' })
      await dialog.waitFor()
      const box = await dialog.boundingBox()
      const { w, h } = await page.evaluate(() => ({ w: innerWidth, h: innerHeight }))
      assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.width <= w && box.y + box.height <= h)
      for (const voice of [1, 2]) {
        assert.equal(await choice('note', voice).count(), 1)
        assert.equal(await choice('tie', voice).count(), 1)
        assert.equal(await choice('dynamic', voice).count(), 1)
      }
    }
    async function erase(expected) {
      const previous = await image.getAttribute('src')
      await press('Backspace')
      await page.waitForFunction(src => document.querySelector('#pages .paper > img')?.getAttribute('src') !== src &&
        document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'), previous)
      assert.equal(await source(), expected)
      assert.deepEqual((await check(expected)).errors, [])
      assert.ok(await feedback.isHidden(), await feedback.textContent())
    }

    await page.locator('#editToggle').click()
    await ring(1).waitFor()
    await press('n')
    await page.locator('[data-tool=input][aria-pressed=true]').waitFor()
    await show()
    await choice('note', 2).hover()
    await page.locator('.selectionPreview[data-anchor="n:melody.1:2/h0"]').waitFor()
    await press('Escape')
    await dialog.waitFor({ state: 'hidden' })
    assert.equal(await page.locator('.selectionPreview').count(), 0)
    assert.equal(await page.locator('[data-tool=input]').getAttribute('aria-pressed'), 'true')
    assert.equal(await source(), initial)
    await show()
    await choice('note', 2).click()
    await ring(2).waitFor()
    assert.equal(await page.locator('[data-tool=select]').getAttribute('aria-pressed'), 'true')
    await press('Alt+ArrowRight')
    await dialog.waitFor()
    assert.equal(await dialog.locator('.objectRows button').count(), 2)
    assert.equal(await choice('tie', 2).count(), 1)
    await choice('dynamic', 2).click()
    assert.equal(await page.locator('#markValue').inputValue(), 'f')
    await press('Alt+ArrowLeft')
    await page.waitForFunction(() => document.getElementById('markValue').value === 'p')
    await press('Alt+ArrowRight')
    await page.waitForFunction(() => document.getElementById('markValue').value === 'f')
    await press('Escape')
    await ring(2).waitFor()
    await press('Shift+F10')
    await dialog.waitFor()
    assert.match(await dialog.locator('.positionLabel').innerText(), /Stimme 2|Voice 2/)
    assert.match(await dialog.locator('.positionLabel').innerText(), /Zählzeit 1|Beat 1/)
    await press('ArrowDown')
    await press('Home')
    await press('Enter')
    await dialog.waitFor({ state: 'hidden' })
    await ring(2).waitFor()
    assert.equal(await source(), initial)
    await page.locator('#noteName').click()
    await choice('tie', 2).click()
    await page.locator('#markName').waitFor()
    await page.locator('#markName').click()
    await choice('dynamic', 2).click()
    assert.equal(await page.locator('#markValue').inputValue(), 'f')
    const withoutF = initial.replace('\\f~', '~')
    await erase(withoutF)
    await ring(2).waitFor()
    await press('Alt+ArrowRight')
    await page.locator('[data-tool=editTie]').waitFor()
    assert.equal(await dialog.isVisible(), false)
    await press('Escape')
    await ring(2).waitFor()
    await press('Shift+F10')
    await choice('tie', 2).click()
    await erase(withoutF.replace("c'2~", "c'2"))
    await ring(2).waitFor()
    assert.deepEqual(errors, [])
  })
