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
const { checkLayout } = require('./check-editor-layout.cjs')

// The final sounding note makes the next target after the empty third
// measure observable, without relying on any end-of-score messages.
const initial = emptyScore('empty', 'Step modes')
  .replace('melody.1 = { R1 }', [
    'melody.1 = { R1 }', "melody.2 = { c'4~ c'4 r4 d'4 }",
    'melody.3 = { R1 }', "melody.4 = { e'1 }",
  ].join('\n'))
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 | \\melody.3 | \\melody.4 |')
const rest = (bar, index = 0) => 'n:melody.' + bar + ':' + index
const head = (bar, index = 0) => rest(bar, index) + '/h0'

test('rhythm input writes values immediately, repitch keeps their lengths and skips tied continuations and rests',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-step-modes-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    assert.deepEqual((await check(initial)).errors, [])
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Step modes'), initial)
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
    const image = page.locator('#pages .paper > img').first()
    const feedback = page.locator('#editFeedback')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const caret = id => page.locator('.noteCaret[data-anchor="' + id + '"]').waitFor()
    const ring = id => page.locator('.noteRing[data-anchor="' + id + '"]').waitFor()
    const piano = midi => click('#pianoKeys [data-midi="' + midi + '"]')
    const keys = async sequence => {
      // Do not wait for a save or a fresh page between these keystrokes.
      for (const key of sequence) await press(key)
    }

    async function point(id) {
      const { pages } = await engrave(await source())
      const a = pages[0].anchors.find(item => item.a === id)
      assert.ok(a, id)
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (a.left + a.width / 2) * rect.width, rect.y + (a.top + a.height / 2) * rect.height)
      await ring(id)
    }

    async function choose(mode, target) {
      const languages = new Set()
      for (let i = 0; i < 2; i++) {
        languages.add(await page.locator('html').getAttribute('lang'))
        await click('[data-tool=inputOptions]')
        const choices = page.locator('#modal .inputChoices')
        await choices.waitFor()
        for (const id of ['inputMode', 'insertInputMode', 'rhythmInputMode', 'repitchInputMode'])
          assert.ok(await choices.locator('#' + id).isVisible(), id)
        assert.ok(await choices.evaluate(list => [...list.querySelectorAll('button')]
          .every(button => button.scrollWidth <= button.clientWidth + 1)))
        if (!i) {
          await press('Escape')
          await choices.waitFor({ state: 'hidden' })
          await click('#lang')
        } else await click('#' + mode + 'InputMode')
      }
      assert.deepEqual(languages, new Set(['de', 'en']))
      await caret(target)
      await checkLayout(page)
      await click('#lang')
      await checkLayout(page)
      await page.locator('#pages').focus()
    }

    async function save(gesture, expected, selected, next) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(({ previous, selected, next }) => {
        const q = selector => document.querySelector(selector)
        const img = q('#pages .paper > img')
        return !q('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
            q('#status[data-state=ready]') && q('#editStrip[aria-busy=false]') &&
            q('#pages .noteRing')?.dataset.anchor === selected && q('#pages .noteCaret')?.dataset.anchor === next)
      }, { previous, selected, next }).catch(async error => {
        assert.deepEqual(errors, [])
        assert.equal(await source(), expected)
        const cursor = await page.evaluate(() => ({
          selected: document.querySelector('#pages .noteRing')?.dataset.anchor,
          next: document.querySelector('#pages .noteCaret')?.dataset.anchor,
        }))
        assert.deepEqual(cursor, { selected, next })
        throw error
      })
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
      assert.deepEqual((await check(expected)).errors, [])
      assert.equal(await page.locator('[data-tool=input]').getAttribute('aria-pressed'), 'true')
    }
    async function leave() {
      await press('Escape')
      await page.locator('[data-tool=input][aria-pressed=false]').waitFor()
      assert.ok(await page.locator('.noteCaret').isHidden())
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await click('#editToggle')
    await ring(rest(1))
    await choose('rhythm', rest(1))
    assert.equal(await source(), initial)
    const rhythm = initial.replace('R1', "b'8 b'8 b'4 b'2")
    await save(() => keys('4456'), rhythm, head(1, 3), head(2))
    const beforeHalf = rhythm.replace("b'2 }", 'r2 }')
    await save(() => click('[data-cmd=undo]:enabled'), beforeHalf, head(1, 2), rest(1, 3))
    await save(() => click('[data-cmd=redo]:enabled'), rhythm, head(1, 3), head(2))

    await leave()
    await point(head(1))
    await choose('repitch', head(1))
    assert.equal(await source(), rhythm)
    const melody = rhythm.replace("b'8 b'8 b'4 b'2", "c'8 d'8 e'4 f'2")
    await save(() => keys('cdef'), melody, head(1, 3), head(2))

    await leave()
    await point(head(2))
    await press('Alt+Shift+p')
    await caret(head(2))
    const tied = melody.replace("c'4~ c'4", "f'4~ f'4")
    await save(() => piano(65), tied, head(2), head(2, 3))
    const corrected = tied.replace("r4 d'4", "r4 g'4")
    await save(() => piano(67), corrected, head(2, 3), head(4))

    await leave()
    await point(rest(3))
    await press('Alt+Shift+r')
    await caret(rest(3))
    const withRest = corrected.replace('R1', "b'4 r4 b'2")
    await save(() => keys('50506'), withRest, head(3, 2), head(4))
    await leave()
    assert.deepEqual(errors, [])
  })
