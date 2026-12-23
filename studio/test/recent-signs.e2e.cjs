'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave } = require('../engine.cjs')

const initial = emptyScore('piano', 'Recent markings')
  .replace('upper.1 = { R1 }', "upper.1 = { c'4\\p^\"dolce\" d'4 e'4 f'4 }")
  .replace('lower.1 = { R1 }', 'lower.1 = { c2 g2-3 }')
const forte = initial.replace('\\p^', '\\f^')
const revised = forte.replace('dolce', 'con brio')
const fingered = revised.replace('g2-3', 'g2-4')
const erased = fingered.replace('\\f^', '^')
const head = 'n:upper.1:0/h0'
const dynamic = 'n:upper.1:0/m0'
const text = 'n:upper.1:0/m1'
const digit = 'n:lower.1:1/m0'
const older = 'Alt+Shift+ArrowLeft', newer = 'Alt+Shift+ArrowRight'

test('recent markings · distinguish two signs on one note and recover the right sign after deletion and undo',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-recent-signs-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Recent signs'), initial)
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
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    page.setDefaultTimeout(12500)
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setContentSize(920, 720))
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const image = page.locator('#pages .paper > img')
    const dialog = page.locator('#modal.navigateDialog')
    const value = page.locator('#markValue')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    let printed = (await engrave(initial)).pages[0]
    async function center(id) {
      const a = printed.anchors.find(item => item.a === id)
      assert.ok(a, id)
      const r = await image.boundingBox()
      return [r.x + (a.left + a.width / 2) * r.width, r.y + (a.top + a.height / 2) * r.height]
    }
    async function selected(id, expected) {
      const box = page.locator('#pages .markBox')
      if (id === head) {
        await page.locator('.noteRing[data-anchor="' + head + '"]').waitFor()
        assert.ok(await box.isHidden())
        return
      }
      await box.waitFor()
      const b = await box.boundingBox()
      const [x, y] = await center(id)
      assert.ok(Math.hypot(b.x + b.width / 2 - x, b.y + b.height / 2 - y) < 2, id)
      const name = await page.locator('#markName').textContent()
      if (expected === 'dolce' || expected === 'con brio') {
        assert.ok(await page.locator('[data-tool=changeText]').isVisible())
        assert.equal(name.split(' · ').at(-1), expected)
      } else {
        assert.match(name, id === digit ? /^(Fingering|Fingersatz)\b/ : /^(Dynamics|Dynamik)\b/)
        assert.ok(await value.isVisible())
        assert.equal(await value.inputValue(), expected)
      }
    }
    async function pick(id, expected) {
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      await page.mouse.click(...await center(id))
      await selected(id, expected)
    }
    async function save(change, expected) {
      const previous = await image.getAttribute('src')
      await change()
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      const feedback = page.locator('#editFeedback')
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
      printed = (await engrave(expected)).pages[0]
    }
    const undo = expected => save(() => click('[data-cmd=undo]:enabled'), expected)
    async function jump(key, id, expected) {
      await press(key)
      await selected(id, expected)
    }
    async function list(ids) {
      await press('ControlOrMeta+g')
      await dialog.locator('#navigateQuery').waitFor()
      const recent = dialog.locator('#navigateRecent')
      if (ids.length) await recent.click()
      else assert.ok(await recent.isHidden() || await recent.isDisabled())
      const rows = dialog.locator('[data-navigate-edit]')
      assert.deepEqual(await rows.evaluateAll(items => items.map(el => el.dataset.navigateEdit)), ids)
    }
    async function choose(id, expected) {
      await dialog.locator('[data-navigate-edit="' + id + '"]').click()
      await dialog.waitFor({ state: 'hidden' })
      await selected(id, expected)
    }

    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    await pick(dynamic, 'p')
    await save(() => value.selectOption('f'), forte)
    await selected(dynamic, 'f')
    await pick(text, 'dolce')
    await click('[data-tool=changeText]')
    const field = page.locator('#staffText')
    assert.equal(await field.inputValue(), 'dolce')
    await field.fill('con brio')
    await save(() => press('Enter'), revised)
    await selected(text, 'con brio')
    await pick(digit, '3')
    await save(() => value.selectOption('4'), fingered)
    await selected(digit, '4')

    const before = await snapshot()
    await jump(older, text, 'con brio')
    await jump(older, dynamic, 'f')
    await jump(newer, text, 'con brio')
    await jump(newer, digit, '4')
    await list([digit, text, dynamic])
    await choose(dynamic, 'f')
    await list([digit, text, dynamic])
    await choose(text, 'con brio')
    await jump('ControlOrMeta+Shift+g', digit, '4')
    await list([digit, text, dynamic])
    await choose(dynamic, 'f')
    assert.deepEqual(await snapshot(), before)

    // The text takes over the deleted f's /m0 slot. The deletion itself
    // belongs to the note head, separately from the surviving staff text.
    await save(() => press('Backspace'), erased)
    const after = await snapshot()
    const movedText = 'n:upper.1:0/m0'
    await list([head, digit, movedText])
    await choose(movedText, 'con brio')
    await jump(newer, digit, '4')
    await jump(newer, head)
    assert.deepEqual(await snapshot(), after)

    await undo(fingered)
    await list([digit, text, dynamic])
    await choose(digit, '4')
    await jump(older, text, 'con brio')
    await jump(older, dynamic, 'f')
    await undo(revised)
    await list([text, dynamic])
    await choose(text, 'con brio')
    await undo(forte)
    await list([dynamic])
    await choose(dynamic, 'f')
    await undo(initial)
    await list([])
    await press('Escape')
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.equal(await source(), initial)
    assert.deepEqual(errors, [])
  })
