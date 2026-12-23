'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { listEvents } = require('../edit.cjs')
const { checkLayout } = require('./check-editor-layout.cjs')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')

const initial = emptyScore('empty', 'Tied chords')
  .replace('melody.1 = { R1 }', 'melody.1 = { R1 }\nmelody.2 = { R1 }')
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const id = (bar, index) => 'n:melody.' + bar + ':' + index

test('tied chords · add by key and piano, select one printed tie, untie a phrase and resize the whole chord',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-tied-chords-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Tied chords'), initial)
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
    const press = key => page.keyboard.press(key)
    const tool = id => page.locator('[data-tool="' + id + '"]')
    const ring = (bar, index, head = 0) => page.locator('.noteRing[data-anchor="' +
      id(bar, index) + '/h' + head + '"]').waitFor()
    const { makeIndex } = await import('../renderer/notation.js')
    const { parseMidi } = await import('../renderer/player-midi.js')

    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
    }

    async function clickArc(n) {
      const text = await source()
      const [layout, events, summary] = await Promise.all([engrave(text), listEvents(text), inspect(text)])
      const curve = makeIndex({ ...layout, summary }, events).marks[0]
        .find(m => m.anchor.a === id(1, 3) + '/t' + n)?.curve
      assert.ok(curve?.length)
      const [x, y] = curve[Math.floor(curve.length / 2)]
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + rect.width * x, rect.y + rect.height * y)
      await tool('editTie').waitFor()
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const score = (start, end) => initial.replace('R1', "c'4 d'4 e'4 " + start).replace('R1', end)
    const triad = "<f' a' c''>"
    const whole = score(triad + '4~', triad + '4 r4 r2')
    const partial = score("<f'~ a' c''~>4", triad + '4 r4 r2')
    const undo = () => page.locator('[data-cmd=undo]:enabled').click()
    for (const key of ['n', '5', 'c', 'd', 'e', '6', 'f', 'Shift+a']) await press(key)
    await ring(2, 0, 1)
    assert.equal(await source(), score("<f' a'>4~", "<f' a'>4 r4 r2"))
    assert.equal(await tool('tieScope').getAttribute('aria-pressed'), 'true')
    await save(() => page.locator('#pianoKeys [data-midi="72"]').click({ modifiers: ['Shift'] }), whole)
    await ring(2, 0, 2)
    await page.locator('.noteCaret[data-anchor="n:melody.2:1"]').waitFor()
    await checkLayout(page)
    await page.locator('#lang').click()
    await checkLayout(page)
    await press('Alt+ArrowDown')
    await ring(2, 0, 1)
    assert.equal(await source(), whole)
    await tool('tieScope').click()
    await save(() => press('Backspace'), score("<f'~ a' c''~>4", "<f' c''>4 r4 r2"))
    await save(undo, whole)
    await press('Escape')
    await tool('select').and(page.locator('[aria-pressed=true]')).waitFor()
    await clickArc(1)
    assert.match(await page.locator('#markName').innerText(), /A4/)
    await save(() => press('Backspace'), partial)
    await ring(1, 3, 1)
    await press('Shift+ArrowRight')
    await tool('commonTies').waitFor()
    await checkLayout(page)
    await save(() => press('t'), whole)
    await save(() => tool('commonTies').click(), score(triad + '4', triad + '4 r4 r2'))
    await tool('collapse').click()
    await save(undo, whole)
    await save(undo, partial)
    await save(undo, whole)
    await clickArc(1)
    await press('Enter')
    const dialog = page.locator('#modal.tieDialog')
    await dialog.waitFor()
    assert.equal(await dialog.locator('output').innerText(), '1/2')
    assert.equal(await dialog.locator('[data-tie-head][aria-pressed=true]').count(), 3)
    await dialog.locator('[data-dots="1"]').click()
    assert.equal(await dialog.locator('output').innerText(), '1/2 → 3/4')
    const longer = score(triad + '4~', triad + '2 r2')
    await save(() => dialog.locator('.primary').click(), longer)
    await ring(1, 3, 1)
    assert.deepEqual((await check(longer)).errors, [])
    const { midi, bar_map } = await playback(longer)
    assert.deepEqual(parseMidi(midi, bar_map).notes.slice(3).map(n => [n.key, n.time, n.end]),
      [[65, 1.875, 3.75], [69, 1.875, 3.75], [72, 1.875, 3.75]])
    await press('ArrowRight')
    await ring(2, 0)
    await tool('tieOptions').click()
    await dialog.locator('[data-base="4"]').click()
    await dialog.locator('[data-dots="0"]').click()
    await save(() => dialog.locator('.primary').click(), score(triad + '4', 'R1'))
    await save(undo, longer)
    await ring(2, 0)
    assert.deepEqual(errors, [])
  })
