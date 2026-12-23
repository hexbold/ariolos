'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')

const initial = emptyScore('empty', 'Rehearsal')
  .replace('melody.1 = { R1 }', [
    "melody.1 = { c'4 d'4 e'4 f'4 }",
    "melody.2 = { g'4 a'4 b'4 c''4 }",
    "melody.3 = { f'4 g'4 a'4 b'4 }",
  ].join('\n'))
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 | \\melody.3 |')
const first = initial.replace('\\melody.2 |', '\\mark \\default \\melody.2 |')
const both = first.replace('\\melody.3 |', '\\mark \\default \\melody.3 |')
const refrain = first.replace('\\melody.3 |', '\\sectionLabel "Refrain" \\melody.3 |')

test('rehearsal · add A and B, rename B on the page, navigate by both names and delete the label',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-rehearsal-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Rehearsal'), initial)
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
    const box = page.locator('#pages .markBox')
    const feedback = page.locator('#editFeedback')
    const modal = page.locator('#modal')
    const tab = modal.locator('[data-change=rehearsal]')
    const mode = modal.locator('#setting-localRehearsal')
    const label = modal.locator('#setting-localRehearsalLabel')
    const submit = modal.locator('.settingControls button[type=submit]')
    const query = modal.locator('#navigateQuery')
    const press = key => page.keyboard.press(key)
    const { makeIndex } = await import('../renderer/notation.js')
    const summary = await inspect(initial)

    async function geometry() {
      const current = await source()
      const [layout, events] = await Promise.all([engrave(current), listEvents(current)])
      const index = makeIndex({ ...layout, summary }, events)
      const marks = index.marks.flat().filter(m => m.role === 'rehearsal')
      return { notes: index.byID, marks }
    }
    async function click(bar, anchor) {
      await page.locator('#pages .bar').nth(bar - 1).scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (anchor.left + anchor.width / 2) * rect.width,
        rect.y + (anchor.top + anchor.height / 2) * rect.height)
    }
    async function selected(bar, index) {
      await page.locator('#pages .noteRing[data-anchor="n:melody.' + bar + ':' + index + '/h0"]').waitFor()
      await page.locator('[data-tool=input][aria-pressed=false]').waitFor()
      assert.equal(await box.count(), 0)
    }
    async function chooseNote(bar, index) {
      const event = (await geometry()).notes.get('n:melody.' + bar + ':' + index)
      await click(bar, event.heads[0])
      await selected(bar, index)
    }
    async function chooseMark(bar, text) {
      const mark = (await geometry()).marks.find(m => m.event.bar === String(bar))
      assert.ok(mark?.editable && mark.removable)
      assert.equal(mark.value, text)
      assert.equal(mark.anchor.a, 'm:' + bar + '/mark')
      await click(bar, mark.anchor)
      await box.waitFor()
      await page.locator('[data-tool=changeSignature]').waitFor()
      assert.equal(await page.locator('#pages .spanGrip').count(), 0)
    }
    async function save(expected, names, gesture = () => submit.click()) {
      const previous = await image.getAttribute('src')
      await gesture()
      await modal.waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            !document.querySelector('#editStrip[aria-busy=true]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
      const { marks } = await geometry()
      assert.deepEqual(marks.map(m => [m.event.bar, m.value]), names)
    }
    async function addLetter(bar, expected, names) {
      // Start on beat two. The sign still belongs to the barline.
      await chooseNote(bar, 1)
      await page.locator('[data-tool=changes]').click()
      await tab.click()
      await mode.selectOption('auto')
      assert.ok(await label.isHidden())
      await save(expected, names)
    }
    async function search(text) {
      await press(process.platform === 'darwin' ? 'Meta+g' : 'Control+g')
      await query.waitFor()
      await query.fill(text)
    }
    async function jump(text, bar) {
      await search(text)
      const target = modal.locator('#navigateResults [role=option][aria-selected=true]')
      assert.equal(await target.getAttribute('data-navigate-marker'), text)
      assert.equal(await target.getAttribute('data-bar'), String(bar))
      await press('Enter')
      await modal.waitFor({ state: 'hidden' })
      await selected(bar, 0)
      assert.equal(await source(), refrain)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await addLetter(2, first, [['2', 'A']])
    await addLetter(3, both, [['2', 'A'], ['3', 'B']])
    await chooseMark(3, 'B')
    await press('Enter')
    await mode.waitFor()
    assert.equal(await tab.getAttribute('aria-pressed'), 'true')
    assert.equal(await mode.inputValue(), 'auto')
    await mode.selectOption('text')
    await label.fill('Refrain')
    await save(refrain, [['2', 'A'], ['3', 'Refrain']])

    // The exact letter A must win over the same letter inside Refrain.
    await chooseNote(1, 2)
    await jump('A', 2)
    await jump('Refrain', 3)
    await search('A')
    await press('Escape')
    await modal.waitFor({ state: 'hidden' })
    await selected(3, 0)
    assert.equal(await source(), refrain)

    await chooseMark(3, 'Refrain')
    await save(first, [['2', 'A']], () => press('Delete'))
    await selected(3, 0)
    await search('Refrain')
    assert.ok(await modal.locator('#navigateGo').isDisabled())
    assert.equal(await modal.locator('[data-navigate-marker]').count(), 0)
    await modal.locator('#navigateCancel').click()
    await modal.waitFor({ state: 'hidden' })
    assert.equal(await source(), first)
    assert.deepEqual((await check(first)).errors, [])
    assert.deepEqual(await playback(first), await playback(initial))
    assert.deepEqual(errors, [])
  })
