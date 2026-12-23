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
const initial = emptyScore('piano', 'Input')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }',
    "upper.1 = { c'8 d'8 e'4 f'4 r4 }\nlower.1 = { R1 }\n" +
    "upper.2 = { c'4 d'4 e'4 f'4 }\nlower.2 = { c1 }\n" +
    "upper.3 = { g'4 r2. }\nlower.3 = { R1 }")
  .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => [1, 2, 3].map(n => '\\' + stream + '.' + n + ' |').join(' '))

test('step entry · keep a beat across staves, insert by piano or keyboard and preserve following notes',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-insert-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    assert.deepEqual((await check(initial)).errors, [])
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Step input'), initial)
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
    const image = page.locator("#pages .paper > img").first()
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const tool = id => click('[data-tool=' + id + ']')
    const feedback = page.locator('#editFeedback')
    const mod = process.platform === 'darwin' ? 'Meta+' : 'Control+'
    async function layout() {
      await checkLayout(page)
      await click('#lang')
      await checkLayout(page)
      await click('#lang')
      await page.locator('#pages').focus()
    }
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)

    async function save(change, expected) {
      const previous = await image.getAttribute('src')
      await change()
      await page.waitForFunction(src => document.querySelector('#pages .paper > img')?.getAttribute('src') !== src &&
        document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'), previous)
      const actual = await source()
      assert.deepEqual((await check(actual)).errors, [])
      if (typeof expected === 'string') assert.equal(actual, expected)
      else assert.match(actual, expected)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      return actual
    }
    const undo = text => save(() => click('[data-cmd=undo]:enabled'), text)
    const go = async (n, i = 0, stream = 'upper') => {
      const printed = (await engrave(await source())).pages[0]
      const id = 'n:' + stream + '.' + n + ':' + i
      const a = printed.anchors.find(item => item.a === id + '/h0' || item.a === id)
      assert.ok(a)
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (a.left + a.width / 2) * rect.width, rect.y + (a.top + a.height / 2) * rect.height)
      await page.locator('.noteRing[data-anchor^="' + id + '"]').waitFor()
    }
    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    const ring = anchor => page.locator('.noteRing[data-anchor="' + anchor + '"]').waitFor()
    const caret = anchor => page.locator('.noteCaret[data-anchor="' + anchor + '"]').waitFor()
    const active = page.locator('[data-tool=input].inserting')
    const pianoC = page.locator('#pianoKeys [data-midi="60"]')
    const offset = page.locator('#restOffset')
    const down = () => press('Alt+Shift+ArrowDown')
    const up = () => press('Alt+Shift+ArrowUp')

    // The second eighth starts halfway through the regular quarter-note grid.
    await go(1, 1)
    await down()
    await ring('n:lower.1:0')
    await up()
    await ring('n:upper.1:1/h0')
    await down()
    await press('n')
    await caret('n:lower.1:0')
    assert.equal(await offset.inputValue(), '64')
    await layout()
    await save(() => pianoC.click(), /lower\.1 = \{ r8 c'4 /)
    await press('Escape')
    await go(3)
    await press(mod + 'Shift+g')
    await ring('n:lower.1:1/h0')
    await undo(initial)

    // In a sustained bass note, navigation is allowed. Writing at the
    // earlier attack by accident must be impossible.
    await go(2, 2)
    await down()
    await ring('n:lower.2:0/h0')
    await press('n')
    await feedback.waitFor()
    assert.ok(await page.locator('.noteCaret').isHidden())
    assert.equal(await source(), initial)
    await up()
    await ring('n:upper.2:2/h0')

    await go(1, 2)
    await tool('inputOptions')
    assert.ok(await page.locator('.inputChoices').evaluate(list =>
      [...list.querySelectorAll('button')].every(b => b.scrollWidth <= b.clientWidth + 1)))
    await click('#insertInputMode')
    await active.waitFor()
    await layout()
    const inserted = await save(() => pianoC.click(), /upper\.1 = \{ c'8 d'8 c'4 e'4 f'4 \}/)
    await caret('n:upper.1:3/h0')
    assert.match(inserted, /upper\.2 = \{ c'4 d'4 e'4 f'4 \}/)
    await undo(initial)
    await active.waitFor()
    await caret('n:upper.1:2/h0')
    await tool('inputOptions')
    await click('#inputMode')
    assert.equal(await active.count(), 0)
    await save(() => pianoC.click(), /upper\.1 = \{ c'8 d'8 c'4 f'4 r4 \}/)
    await undo(initial)

    await press('Escape')
    await go(2, 1)
    await press('Shift+n')
    await active.waitFor()
    const moved = await save(() => press('c'), /upper\.2 = \{ c'4 c'4 d'4 e'4 \}/)
    assert.match(moved, /upper\.3 = \{ f'4 g'4 /)
    assert.match(moved, /lower\.2 = \{ c1 \}/)
    await caret('n:upper.2:2/h0')
    await save(() => press('0'), /upper\.2 = \{ c'4 c'4 r4 d'4 \}/)
    await undo(moved)
    await undo(initial)
    await press('Escape')
    await go(3)
    await press('Shift+n')
    await press('7')
    await press('a')
    await feedback.waitFor()
    assert.equal(await source(), initial)
    await active.waitFor()
    assert.deepEqual(errors, [])
  })
