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

// Different pitches make each visit to a measure audible in the MIDI stream.
const bars = '\\melody.1 | \\melody.2 | \\melody.3 | \\melody.4 |'
const initial = emptyScore('empty', 'Form')
  .replace('melody.1 = { R1 }', [
    "melody.1 = { c'1 }", "melody.2 = { d'1 }", "melody.3 = { e'1 }", "melody.4 = { f'1 }",
  ].join('\n'))
  .replace('\\melody.1 |', bars)
const double = initial.replace('\\melody.2 |', '\\melody.2 | \\bar "||"')
const repeated = initial.replace(bars,
  '\\repeat volta 2 { \\melody.1 | \\melody.2 | } \\alternative { { \\melody.3 | } { \\melody.4 | } }')

test('form · pick a double barline and a volta bracket on the page, remove and undo with both endings audible',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-form-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Form'), initial)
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
    const modal = page.locator('#modal')
    const feedback = page.locator('#editFeedback')
    const { makeIndex, hitObject } = await import('../renderer/notation.js')
    const { parseMidi } = await import('../renderer/player-midi.js')

    async function geometry(bar) {
      const current = await source()
      const [layout, summary, events] = await Promise.all([engrave(current), inspect(current), listEvents(current)])
      await page.locator('#pages .bar').nth(bar - 1).scrollIntoViewIfNeeded()
      return { index: makeIndex({ ...layout, summary }, events), rect: await image.boundingBox() }
    }
    async function openForm(bar, kind) {
      const { index, rect } = await geometry(bar)
      const id = 'n:melody.' + bar + ':0'
      const head = index.byID.get(id).heads[0]
      await page.mouse.click(rect.x + (head.left + head.width / 2) * rect.width,
        rect.y + (head.top + head.height / 2) * rect.height)
      await page.locator('#pages .noteRing[data-anchor="' + id + '/h0"]').waitFor()
      await page.locator('[data-tool=bars]').click()
      await page.locator('[data-form=' + kind + ']').click()
    }
    async function chooseMark(bar, role, id, removable = true) {
      const { index, rect } = await geometry(bar)
      const mark = index.marks.flat().find(m => m.role === role && m.anchor.a === id)
      assert.ok(mark?.editable, 'Missing editable mark ' + id)
      assert.equal(mark.removable, removable)
      const a = mark.anchor, x = a.left + a.width / 2, y = a.top + a.height / 2
      assert.equal(hitObject(index, mark.page, x, y, rect.width, rect.height)?.mark, mark)
      await page.mouse.click(rect.x + x * rect.width, rect.y + y * rect.height)
      await page.locator('#pages .markBox').first().waitFor()
    }
    async function save(expected, gesture = () => modal.locator('#formApply').click()) {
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
    }
    async function played(order) {
      const { midi, bar_map } = await playback(await source())
      assert.deepEqual(bar_map.bars.map(b => b.measure + 1), order)
      const keys = [60, 62, 64, 65]
      assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => n.key), order.map(bar => keys[bar - 1]))
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    // The pickup goes before bar 1, even when requested from bar 3.
    // The first keystroke must write its exact duration and no other bar.
    const pickup = music => initial.replace('melody.1 =', 'melody.0 = { ' + music + ' }\nmelody.1 =')
      .replace('\\melody.1 |', '\\partial 4.. \\melody.0 | \\melody.1 |')
    const undo = () => page.locator('[data-cmd=undo]:enabled').click()
    const doubleDot = page.locator('[data-tool=doubleDot]')
    await openForm(3, 'pickup')
    await modal.locator('[data-pickup="4.."]').click()
    await save(pickup('r4..'), () => modal.locator('#pickupApply').click())
    await page.locator('#pages .noteRing[data-anchor="n:melody.0:0"]').waitFor()
    assert.equal(await doubleDot.getAttribute('aria-pressed'), 'true')
    await page.keyboard.press('Alt+Period')
    await page.locator('[data-tool=doubleDot][aria-pressed=false]').waitFor()
    await doubleDot.click()
    await page.locator('[data-tool=doubleDot][aria-pressed=true]').waitFor()
    await save(pickup("c'4.."), () => page.keyboard.press('c'))
    await page.locator('#pages .noteCaret[data-anchor="n:melody.1:0/h0"]').waitFor()
    await page.keyboard.press('Escape')
    await save(pickup("c'4. r16"), () => page.locator('[data-tool=dot]').click())
    await save(pickup("c'4.."), () => page.keyboard.press('Alt+Period'))
    await page.locator('[data-tool=bars]').click()
    await modal.locator('[data-form=pickup]').click()
    assert.equal(await modal.locator('#removePickup').count(), 0)
    assert.ok(await modal.locator('[data-pickup="4"]').isDisabled())
    await page.keyboard.press('Escape')
    await save(pickup("c'4. r16"), undo)
    await save(pickup("c'4.."), undo)
    await save(pickup('r4..'), undo)
    await save(initial, undo)
    await page.locator('#pages .noteRing[data-anchor="n:melody.3:0/h0"]').waitFor()
    await openForm(2, 'barline')
    await modal.locator('[data-barline="||"]').click()
    await save(double)
    await played([1, 2, 3, 4])
    await chooseMark(2, 'barline', 'm:2/bar')
    await save(initial, () => page.keyboard.press('Backspace'))

    await openForm(1, 'repeat')
    await modal.locator('#repeatStart').fill('1')
    await modal.locator('#repeatEnd').fill('')
    await modal.locator('#repeatEndings').check()
    assert.ok(await modal.locator('#formApply').isDisabled())
    await modal.locator('#repeatEnd').fill('4')
    assert.equal(await modal.locator('#endingTwo').inputValue(), '4')
    assert.equal(await modal.locator('#endingOne').inputValue(), '3')
    await modal.locator('#addEnding').click()
    assert.equal(await modal.locator('#repeatCount').inputValue(), '3')
    assert.equal((await modal.locator('#repeatOrder').textContent()).replace(/\s+/g, ' '), '1 → 2 · 1 → 3 · 1 → 4')
    await modal.locator('#removeEnding').click()
    await modal.locator('#repeatCount').fill('2')
    await modal.locator('#endingOne').fill('2')
    await modal.locator('#repeatEnd').fill('3')
    await modal.locator('#repeatEnd').fill('4')
    assert.equal(await modal.locator('#endingOne').inputValue(), '2')
    await modal.locator('#endingTwo').fill('4')
    await modal.locator('#endingOne').fill('4')
    assert.ok(await modal.locator('#formApply').isDisabled())
    await modal.locator('#endingOne').fill('3')
    assert.equal((await modal.locator('#repeatOrder').textContent()).replace(/\s+/g, ' '), '1–2 → 3 · 1–2 → 4')
    await save(repeated)
    await played([1, 2, 3, 1, 2, 4])
    await chooseMark(1, 'barline', 'm:1/bar', false)
    await page.keyboard.press('Enter')
    await modal.locator('[data-barline="||"]').click()
    const inside = repeated.replace('\\melody.1 |', '\\melody.1 | \\bar "||"')
    await save(inside)
    await played([1, 2, 3, 1, 2, 4])
    await chooseMark(1, 'barline', 'm:1/bar')
    await save(repeated, () => page.keyboard.press('Backspace'))
    await played([1, 2, 3, 1, 2, 4])
    await chooseMark(3, 'repeat', 'r:0/e0')
    assert.match(await page.locator('#markName').innerText(), /1\. Klammer · Takt 3|Ending 1 · Bar 3/)
    assert.match(await page.locator('[data-tool=eraseMark]').getAttribute('aria-label'), /allen Klammern|all endings/)
    await save(initial, () => page.keyboard.press('Backspace'))
    await played([1, 2, 3, 4])
    await save(repeated, () => page.locator('[data-cmd=undo]:enabled').click())
    await played([1, 2, 3, 1, 2, 4])
    assert.deepEqual((await check(await source())).errors, [])
    assert.deepEqual(errors, [])
  })
