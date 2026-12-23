'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { checkLayout } = require('./check-editor-layout.cjs')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave } = require('../engine.cjs')

const initial = emptyScore('empty', 'Rest input')
  .replace('melody.1 = { R1 }', 'melody.1 = { R1 }\nmelody.2 = { R1 }')
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const id = (bar, index) => 'n:melody.' + bar + ':' + index

test('rest input · start on beat three from the piano, continue by letter and step to the second eighth in the next bar',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-rest-input-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Rest input'), initial)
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
    const offset = page.locator('select#restOffset')
    const middleC = page.locator('#pianoKeys [data-midi="60"]')
    const feedback = page.locator('#editFeedback')
    const press = key => page.keyboard.press(key)

    // The second whole-bar rest can shift as the first bar fills up.
    async function start(bar, key, duration) {
      const { pages } = await engrave(await source())
      const rest = pages[0].anchors.find(a => a.a === id(bar, 0) && a.role === 'rest')
      assert.ok(rest, 'Expected a printed rest in bar ' + bar)
      await page.locator('#pages .bar').nth(bar - 1).scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (rest.left + rest.width / 2) * rect.width,
        rect.y + (rest.top + rest.height / 2) * rect.height)
      await page.locator('#pages .noteRing[data-anchor="' + rest.a + '"]').waitFor()
      await press('n')
      await press(key)
      await page.locator('#noteValues [data-value="' + duration + '"][aria-pressed=true]').waitFor()
      await offset.waitFor()
      assert.equal(await offset.inputValue(), '0')
    }

    // A completed edit keeps the written note selected and advances the orange
    // caret to the next free event, even if it is in another measure.
    async function save(gesture, expected, note, caret) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(({ previous, note, caret }) => {
        const q = selector => document.querySelector(selector)
        const img = q('#pages .paper > img')
        return !q('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
            q('#status[data-state=ready]') && q('#editStrip[aria-busy=false]') &&
            q('#pages .noteRing')?.dataset.anchor === note + '/h0' &&
            q('#pages .noteCaret')?.dataset.anchor === caret)
      }, { previous, note, caret })
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
      assert.equal(await page.locator('[data-tool=input]').getAttribute('aria-pressed'), 'true')
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    // A single undo must remove both tied quarters and keep the first three attacks.
    await start(1, '5', '4')
    // At normal desktop widths the entry picker must not push the bar
    // controls onto another line each time the caret reaches a longer rest.
    await checkLayout(page)
    const first = initial.replace('R1', "c'4 d'4 e'4 r4")
    const tied = first.replace('r4 }', "f'4~ }").replace('R1', "f'4 r4 r2")
    const continued = tied.replace("f'4 r4 r2", "f'4 g'2 r4")
    for (const key of ['c', 'd', 'e', '6']) await press(key)
    await page.locator('#pages .noteCaret[data-position*="2"]').waitFor()
    assert.equal(await source(), first)
    await save(() => press('f'), tied, id(2, 0), id(2, 1))
    await checkLayout(page)
    await save(() => press('g'), continued, id(2, 1), id(2, 2))
    async function undo(expected) {
      const previous = await image.getAttribute('src')
      await page.locator('[data-cmd=undo]:enabled').click()
      await page.waitForFunction(previous => {
        const img = document.querySelector('#pages .paper > img')
        return img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
          document.querySelector('#status[data-state=ready]') && document.querySelector('#pages .noteRing')
      }, previous)
      assert.equal(await source(), expected)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
    }
    await undo(tied)
    await page.locator('#pages .noteCaret[data-anchor="n:melody.2:1"]').waitFor()
    await undo(first)
    await page.locator('#pages .noteCaret[data-anchor="n:melody.1:3"][data-position*="2"]').waitFor()
    await undo(initial.replace('R1', "c'4 d'4 r2"))
    await undo(initial.replace('R1', "c'4 r4 r2"))
    await undo(initial)
    await press('Escape')
    await page.locator('[data-tool=input][aria-pressed=false]').waitFor()
    await start(1, '5', '4')
    assert.deepEqual(await offset.evaluate(s => Array.from(s.options, o => o.value)), ['0', '128', '256', '384'])
    await offset.selectOption('256')
    assert.equal(await offset.inputValue(), '256')
    assert.equal(await source(), initial, 'Selecting a beat must not alter score.ly')
    const third = initial.replace('R1', "r2 c'4 r4")
    await save(() => middleC.click(), third, id(1, 1), id(1, 2))
    assert.equal(await middleC.getAttribute('aria-pressed'), 'true')
    const fourth = third.replace("c'4 r4", "c'4 d'4")
    await save(() => press('d'), fourth, id(1, 2), id(2, 0))

    await press('Escape')
    await page.locator('[data-tool=input][aria-pressed=false]').waitFor()
    await start(2, '4', '8')
    await press('Alt+ArrowRight')
    await page.waitForFunction(() => document.querySelector('#restOffset')?.value === '64')
    assert.equal(await source(), fourth)
    const final = fourth.replace('R1', "r8 e'8 r4 r2")
    await save(() => press('e'), final, id(2, 1), id(2, 2))
    assert.deepEqual((await check(await source())).errors, [])
    assert.deepEqual(errors, [])
  })
