'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')

const initial = emptyScore('piano', 'Meter')
  .replace('lower.1 = { R1 }', [
    'lower.1 = { R1 }', 'upper.2 = { R1 }', 'lower.2 = { R1 }', 'upper.3 = { R1 }', 'lower.3 = { R1 }',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, '\\$1.1 | \\$1.2 | \\$1.3 |')
const changeAtTwo = (meter, rest) => initial
  .replace(/((?:upper|lower)\.[23] = \{ )R1/g, '$1' + rest)
  .replace(/\\(upper|lower)\.2 \|/g, '\\time ' + meter + ' \\$1.2 |')
const five = changeAtTwo('5/4', 'R1*5/4')
const three = changeAtTwo('3/4', 'R2.')

test('meter · resize both piano staves, enter a fifth beat, undo and edit the printed time signature',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-meter-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Meter'), initial)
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
    const feedback = page.locator('#editFeedback')
    const ring = page.locator('#pages .noteRing[data-anchor="n:upper.2:0"]')
    const box = page.locator('#pages .markBox')
    const modal = page.locator('#modal')
    const tab = modal.locator('[data-change=meterChange]')
    const meter = modal.locator('select#localMeter, select#setting-localMeter')
    const submit = modal.locator('.settingControls button[type=submit]')
    const press = key => page.keyboard.press(key)
    const { makeIndex } = await import('../renderer/notation.js')

    // Both the measure widths and the rest position depend on the meter.
    // Always use the current engraving, including after a history restore.
    async function geometry() {
      const current = await source()
      const [layout, summary, events] = await Promise.all([engrave(current), inspect(current), listEvents(current)])
      const index = makeIndex({ ...layout, summary }, events)
      const event = index.byID.get('n:upper.2:0')
      assert.ok(event?.fullRest, 'Expected a whole-bar rest on the upper staff in bar 2')
      const signs = index.marks[0].filter(m => m.event.bar === event.bar && m.role === 'meterChange')
      return {
        rest: event.heads[0],
        signs,
        sign: signs.find(m => m.event === event),
      }
    }
    async function center(anchor) {
      const rect = await image.boundingBox()
      return [rect.x + (anchor.left + anchor.width / 2) * rect.width,
        rect.y + (anchor.top + anchor.height / 2) * rect.height]
    }
    async function click(anchor) {
      await page.locator('#pages .bar').nth(1).scrollIntoViewIfNeeded()
      await page.mouse.click(...await center(anchor))
    }
    async function selectSign(alreadySelected = false) {
      const { sign, signs } = await geometry()
      // The engraver shares the same ID across both staves. A single
      // combined hit box would select the space between the two signatures.
      assert.deepEqual(signs.map(m => m.event.stream).sort(), ['lower', 'upper'])
      assert.ok(sign?.editable && sign.removable, 'Expected an editable time signature in bar 2')
      assert.ok(sign.anchor.top + sign.anchor.height < signs.find(m => m.event.stream === 'lower').anchor.top)
      if (!alreadySelected) await click(sign.anchor)
      await page.locator('[data-tool=changeSignature]').waitFor()
      await box.waitFor()
      const rect = await box.boundingBox()
      const [x, y] = await center(sign.anchor)
      assert.ok(Math.hypot(rect.x + rect.width / 2 - x, rect.y + rect.height / 2 - y) < 2)
    }
    async function save(expected, gesture) {
      const previous = await source()
      await gesture()
      await modal.waitFor({ state: 'hidden' })
      // The page may look the same afterwards and then keeps its picture.
      const deadline = Date.now() + 12_500
      while (await source() === previous && await feedback.isHidden()) {
        assert.ok(Date.now() < deadline, 'The change was not saved.')
        await new Promise(resolve => setTimeout(resolve, 25))
      }
      await page.waitForFunction(() => {
        const q = selector => document.querySelector(selector)
        const img = q('#pages .paper > img')
        return !q('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && q('#status[data-state=ready]') && !q('#editStrip[aria-busy=true]'))
      })
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
    }
    async function change(before, after, expected) {
      await meter.waitFor()
      assert.equal(await tab.getAttribute('aria-pressed'), 'true')
      assert.equal(await meter.inputValue(), before)
      await meter.selectOption(after)
      await save(expected, () => submit.click())
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await click((await geometry()).rest)
    await ring.waitFor()
    await page.locator('[data-tool=changes]').click()
    await tab.click()
    await change('4/4', '5/4', five)

    // A scaled whole-bar rest has 640 units. The last quarter starts at
    // 512, beyond the duration suggested by the printed whole-rest glyph.
    await ring.waitFor()
    await press('n')
    await press('5')
    await page.locator('#noteValues [data-value="4"][aria-pressed=true]').waitFor()
    const offset = page.locator('select#restOffset')
    await offset.selectOption('512')
    assert.equal(await offset.inputValue(), '512')
    assert.equal(await source(), five)
    const fifthBeat = five.replace('upper.2 = { R1*5/4 }', "upper.2 = { r1 c'4 }")
    await save(fifthBeat, () => page.locator('#pianoKeys [data-midi="60"]').click())
    await page.locator('#pages .noteRing[data-anchor="n:upper.2:1/h0"]').waitFor()
    await press('Escape')
    await page.locator('[data-tool=input][aria-pressed=false]').waitFor()
    await save(five, () => page.locator('[data-cmd=undo]:enabled').click())

    await selectSign()
    await press('Enter')
    await change('5/4', '3/4', three)
    await selectSign(true)
    await save(initial, () => page.locator('[data-tool=eraseMark]').click())
    await ring.waitFor()
    assert.equal(await box.count(), 0)
    assert.equal((await geometry()).signs.length, 0)

    // Silent bars look the same under any beat grouping. Check the saved
    // commands and that the reopened signature keeps it after a fresh parse.
    const groups = modal.locator('#setting-meterGroups')
    const pattern = async () => (await groups.inputValue()).replaceAll(' ', '')
    async function applyGroups(value, expected) {
      await modal.locator('[data-groups="' + value + '"]').click()
      assert.equal(await pattern(), value)
      assert.ok(await submit.isEnabled())
      await save(changeAtTwo(expected, 'R2..'), () => submit.click())
    }
    async function reopenGroups(value, selected) {
      await selectSign(selected)
      await press('Enter')
      await groups.waitFor()
      assert.equal(await meter.inputValue(), '7/8')
      assert.equal(await pattern(), value)
    }
    await page.locator('[data-tool=changes]').click()
    await tab.click()
    await meter.selectOption('7/8')
    for (const invalid of ['2+2+2', '2+0+5', '7']) {
      await groups.fill(invalid)
      assert.ok(await submit.isDisabled(), 'Invalid 7/8 grouping must block Apply: ' + invalid)
    }
    assert.equal(await source(), initial)
    await applyGroups('2+2+3', '2,2,3 7/8')
    await reopenGroups('2+2+3', false)
    await applyGroups('3+2+2', '3,2,2 7/8')
    await reopenGroups('3+2+2', true)
    await applyGroups('', '7/8')
    await selectSign(true)
    assert.deepEqual((await check(await source())).errors, [])
    assert.deepEqual(errors, [])
  })
