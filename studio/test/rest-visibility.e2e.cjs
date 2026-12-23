'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { checkLayout } = require('./check-editor-layout.cjs')

const initial = emptyScore('empty', 'Rest visibility')
  .replace('melody.1 = { R1 }', "melody.1 = { c'4 r4 d'2 } % s4\nmelody.2 = { R1 }")
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const hiddenQuarter = initial.replace(' r4 ', ' s4 ')
const hiddenBar = initial.replace('{ R1 }', '{ s1 }')
const quarter = 'n:melody.1:1', whole = 'n:melody.2:0'
const first = 'n:melody.1:0/h0', last = 'n:melody.1:2/h0'

test('rests · hide with V, reveal by beat from Shift V or the toolbar and preserve the music through undo',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-rest-visibility-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Rests'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const { midi } = await playback(initial)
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
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const undo = () => click('[data-cmd=undo]:enabled')
    const redo = () => click('[data-cmd=redo]:enabled')
    const ring = id => page.locator('#pages .noteRing[data-anchor="' + id + '"]').waitFor()
    async function select(id) {
      const { pages } = await engrave(await source())
      const anchor = pages[0].anchors.find(a => a.a === id)
      assert.ok(anchor, id)
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (anchor.left + anchor.width / 2) * rect.width,
        rect.y + (anchor.top + anchor.height / 2) * rect.height)
      await ring(id)
    }
    async function layout() {
      await checkLayout(page)
      await click('#lang')
      await checkLayout(page)
      await click('#lang')
      await page.locator('#pages').focus()
    }
    async function save(gesture, expected, focus, hiding = false) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(src => {
        const q = selector => document.querySelector(selector)
        const img = q('#pages .paper > img')
        return img?.naturalWidth > 0 && img.getAttribute('src') !== src && q('#status[data-state=ready]') &&
          q('#pages .noteRing') && q('#editStrip[aria-busy=false]')
      }, previous)
      if (hiding) assert.match(await feedback.textContent(), /^(Pause ausgeblendet|Rest hidden) · ⇧ V/)
      else assert.ok(await feedback.isHidden(), await feedback.textContent())
      const actual = await source()
      assert.equal(actual, expected)
      await ring(focus)
      const [validation, audio, { pages }] = await Promise.all([check(actual), playback(actual), engrave(actual)])
      assert.deepEqual(validation.errors, [])
      assert.deepEqual(audio.midi, midi)
      const ids = pages[0].anchors.filter(a => a.role === 'rest').map(a => a.a)
      assert.deepEqual(ids, expected === hiddenQuarter ? [whole] : expected === hiddenBar ? [quarter] : [quarter, whole])
    }
    async function restore(id, before) {
      const button = page.locator('#hiddenRests button[data-rest="' + id + '"]')
      await button.waitFor()
      assert.equal(await page.locator('#hiddenRests button[data-rest]').count(), 1)
      assert.match(await button.locator('strong').textContent(), id === whole ? /Ganzer Takt|Full bar/ : /^1\/4$/)
      assert.match(await button.locator('span').textContent(), id === whole
        ? /(Takt|Bar) 2 · (Zählzeit|Beat) 1/ : /(Takt|Bar) 1 · (Zählzeit|Beat) 2/)
      assert.equal(await source(), before)
      await save(() => button.click(), initial, id)
      await button.waitFor({ state: 'hidden' })
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await click('#editToggle')
    await ring(first)
    await select(quarter)
    await layout()
    await save(() => press('v'), hiddenQuarter, last, true)
    await layout()
    await save(undo, initial, quarter)
    await save(redo, hiddenQuarter, last)
    await page.locator('#pages').focus()
    await press('Shift+v')
    await restore(quarter, hiddenQuarter)
    await select(whole)
    await save(() => press('v'), hiddenBar, last, true)
    await select(first)
    await layout()
    await click('button[data-tool=restVisibility]')
    await restore(whole, hiddenBar)
    await save(undo, hiddenBar, first)
    await save(redo, initial, whole)
    assert.deepEqual(errors, [])
  })
