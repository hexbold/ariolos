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

// The chords deliberately use different source orders. Their vertical
// position on the staff decides which /h slots should be picked.
const initial = emptyScore('piano', 'Filter 🎶')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
    "upper.1 = { << { <g'' c'' e''>4\\p a''4 r2 } \\\\ { <e' g' c'>2 d'2 } >> } % Voice two",
    'lower.1 = { <c e g>4 f4 r2 }',
    "upper.2 = { <a' d' f' c''>4-> g'4 r2 }",
    'lower.2 = { c2 r2 }',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, (_, s) => '\\' + s + '.1 | \\' + s + '.2 |')
const dotted = initial.replace('>4\\p', '>4-.\\p').replace('>4->', '>4-.->')

test('head filter · select by staff, voice and chord position and articulate each selected attack once',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-head-filter-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Piano'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await source(), history: await listHistory(doc.directory),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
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
    const dialog = page.locator('#headFilter')
    const position = dialog.locator('#headPosition')
    const singles = dialog.locator('#headSingles')
    const apply = dialog.locator('#headApply')
    const feedback = page.locator('#editFeedback')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const staff = id => dialog.locator('input[name=filterStaff][value="' + id + '"]')
    const voice = n => dialog.locator('input[name=filterVoice][value="' + n + '"]')
    const bands = page.locator('#pages .measureBand')
    const filter = page.locator('[data-tool=barFilter]')
    async function selectedBars() {
      await filter.waitFor()
      assert.deepEqual(await bands.evaluateAll(items => items.map(el =>
        el.dataset.stream + '.' + el.dataset.bar).sort()), ['lower.1', 'lower.2', 'upper.1', 'upper.2'])
      assert.equal(await page.locator('#pages .pickedItem').count(), 0)
    }
    async function total(count) {
      const text = await dialog.locator('#headTotal').innerText()
      assert.equal(Number(text.match(/\d+/)?.[0]), count, text)
      assert.equal(await apply.isEnabled(), count > 0)
    }
    async function open(keyboard) {
      if (keyboard) {
        await page.locator('#pages').focus()
        await press('ControlOrMeta+f')
      } else await filter.click()
      await dialog.waitFor()
      for (const box of [staff('upper'), staff('lower'), voice(1), voice(2), singles])
        assert.ok(await box.isChecked())
      assert.equal(await position.inputValue(), 'all')
      await total(18)
      assert.ok(await page.locator('#modal').evaluate(el => {
        const r = el.getBoundingClientRect()
        return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight &&
          el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1
      }))
    }
    async function picked(ids) {
      await page.locator('#pickTools').waitFor()
      const anchors = await page.locator('#pages .pickedItem:visible').evaluateAll(nodes =>
        nodes.map(n => n.dataset.anchor).sort())
      assert.deepEqual(anchors, [...ids].sort())
      assert.equal(await bands.count(), 0)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
    }
    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const actual = await source()
      assert.equal(actual, expected)
      assert.deepEqual((await check(actual)).errors, [])
    }

    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    const before = await snapshot()
    await press('ControlOrMeta+a')
    await selectedBars()
    await checkLayout(page)
    await open(false)
    await voice(1).uncheck()
    await total(4)
    await staff('upper').uncheck()
    await total(0)
    await press('Escape')
    await dialog.waitFor({ state: 'hidden' })
    await selectedBars()
    assert.deepEqual(await snapshot(), before)

    const language = await page.locator('html').getAttribute('lang')
    await click('#lang')
    assert.notEqual(await page.locator('html').getAttribute('lang'), language)
    await selectedBars()
    await checkLayout(page)
    await open(true)
    await singles.uncheck()
    await total(13)
    await voice(2).uncheck()
    await total(10)
    await position.selectOption('top')
    await total(3)
    await apply.click()
    await picked(['n:upper.1:0/h0', 'n:upper.2:0/h3', 'n:lower.1:0/h2'])
    await press('Escape')
    await page.locator('#pickTools').waitFor({ state: 'hidden' })
    await press('ControlOrMeta+a')
    await selectedBars()
    await open(false)
    await staff('lower').uncheck()
    await total(13)
    await voice(2).uncheck()
    await total(9)
    await singles.uncheck()
    await total(7)
    for (const value of ['bottom', 'second', 'top']) {
      await position.selectOption(value)
      await total(2)
    }
    await position.selectOption('inner')
    await total(3)
    await apply.click()
    const middle = ['n:upper.1:0/h2', 'n:upper.2:0/h0', 'n:upper.2:0/h2']
    await picked(middle)
    assert.deepEqual(await snapshot(), before)
    await save(() => press('Shift+s'), dotted)
    await picked(middle)
    const { pages } = await engrave(await source())
    assert.deepEqual(pages[0].anchors.filter(a => a.role === 'articulation').map(a => a.a).sort(),
      ['n:upper.1:0/m0', 'n:upper.2:0/m0', 'n:upper.2:0/m1'])
    assert.equal((await listHistory(doc.directory)).length, 2)
    await save(() => click('[data-cmd=undo]:enabled'), initial)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.deepEqual(errors, [])
  })
