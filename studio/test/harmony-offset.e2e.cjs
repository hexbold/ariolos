'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave, playback } = require('../engine.cjs')
const mark = chord => '^\\markup { \\bold "' + chord + '" }'
const score = music => emptyScore('empty', 'Later chords').replace('R1', music)
const first = mark('Cmaj7'), second = mark('Dm7'), third = mark('G7')
const initial = score("c'1" + first)
const two = score("c'4~" + first + " c'2." + second)
const three = score("c'4~" + first + " c'4~" + second + " c'2" + third)

test('chord onset · explicitly split and tie a held whole note for Cmaj7, Dm7, G7 on successive beats',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-harmony-offset-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Later chords'), initial)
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

    const press = key => page.keyboard.press(key)
    const input = page.locator('#harmonyInput')
    const offset = page.locator('#harmonyOffset')
    const enter = page.locator('#harmonyConfirm')
    const dialog = page.locator('#modal.harmonyDialog')
    const feedback = page.locator('#editFeedback')
    const label = async () => input.inputValue()
    async function later(value) {
      await offset.selectOption('128')
      assert.equal(await label(), '')
      assert.ok(await enter.isDisabled())
      assert.ok(await dialog.locator('.harmonySplit').isVisible())
      assert.ok(await page.locator('#harmonyNext').isDisabled())
      await input.fill(value)
      assert.ok(await enter.isEnabled())
      assert.ok(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth))
    }
    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(old => {
        const q = s => document.querySelector(s)
        return !q('#editFeedback').hidden ||
          (q('#pages .paper img')?.getAttribute('src') !== old &&
            q('#status[data-state=ready]') && q('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
      assert.deepEqual((await playback(expected)).midi, (await playback(initial)).midi)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.locator('#editToggle').click()
    await page.locator('.noteRing').waitFor()
    await page.locator('[data-tool=harmony]').click()
    await input.waitFor()
    assert.equal(await label(), 'Cmaj7')
    await later('Dm7')
    await offset.selectOption('0')
    assert.equal(await label(), 'Cmaj7')
    await later('Am')
    await press('Escape')
    await dialog.waitFor({ state: 'hidden' })
    assert.equal(await source(), initial)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())

    await press('Enter')
    await later('Dm7')
    await save(() => press('Enter'), two)
    await dialog.waitFor({ state: 'hidden' })
    await page.locator('[data-tool=changeHarmony]').waitFor()
    await press('Enter')
    await input.waitFor()
    assert.equal(await label(), 'Dm7')
    assert.equal(await input.getAttribute('data-anchor'), 'n:melody.1:1')
    await later('G7')
    await save(() => enter.click(), three)
    await dialog.waitFor({ state: 'hidden' })
    const anchors = (await engrave(three)).pages[0].anchors
    assert.equal(anchors.filter(a => a.role === 'tie').length, 2)
    assert.equal(anchors.filter(a => a.role === 'text').length, 3)
    await save(() => page.locator('[data-cmd=undo]').click(), two)
    await save(() => page.locator('[data-cmd=undo]').click(), initial)
    await save(() => page.locator('[data-cmd=redo]').click(), two)
    assert.deepEqual(errors, [])
  })
