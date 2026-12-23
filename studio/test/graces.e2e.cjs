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
const { parseMidi } = require('../renderer/player-midi.js')
const { listEvents } = require('../edit.cjs')

// Neither the preceding G nor the marks on the principal C should change
// when two /h0 anchors are inserted between them.
const initial = emptyScore('empty', 'Grace notes').replace('R1', "g4 c'4-.\\p f'4 r4")
const principal = 'n:melody.1:1'
const group = (notes, kind = 'acciaccatura') => initial.replace("c'4", '\\' + kind + " { " + notes + " } c'4")

test('graces · edit two printed grace notes individually while keeping the principal and its marks',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-graces-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Grace notes'), initial)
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
    const dialog = page.locator('#modal.graceDialog')
    const feedback = page.locator('#editFeedback')
    const press = key => page.keyboard.press(key)
    const button = selector => dialog.locator(selector).click()
    const active = i => dialog.locator('[data-grace-index="' + i + '"][aria-pressed=true]').waitFor()
    const { makeIndex } = await import('../renderer/notation.js')
    const summary = await inspect(initial)

    // Rebuild geometry from the saved file on every commit. A grace is an
    // editable mark on its principal, never an extra beat in the event list.
    async function geometry(text) {
      const [layout, events] = await Promise.all([engrave(text), listEvents(text)])
      const index = makeIndex({ ...layout, summary }, events)
      const main = index.byID.get(principal)
      assert.deepEqual(main.pitches, ["c'"])
      assert.deepEqual(index.ordered.map(e => [e.index, e.onset, e.duration]),
        [[0, 0, '4'], [1, 128, '4'], [2, 256, '4'], [3, 384, '4']])
      const signs = index.marks[0].filter(m => m.event === main)
      const grace = signs.filter(m => m.role === 'grace')
      assert.deepEqual(grace.map(m => m.markIndex), (main.grace?.notes || []).map((_, i) => i))
      assert.ok(grace.every(m => m.editable))
      assert.equal(main.heads[0].a, 'n:melody.1:' + (1 + grace.length) + '/h0')
      assert.ok(signs.some(m => m.role === 'dynamic' && m.value === 'p'))
      assert.ok(signs.some(m => m.role === 'articulation' && m.value === '-.'))
      return { main, grace }
    }
    let current = await geometry(initial)
    async function point(anchor) {
      const rect = await image.boundingBox()
      return [rect.x + (anchor.left + anchor.width / 2) * rect.width,
        rect.y + (anchor.top + anchor.height / 2) * rect.height]
    }
    async function click(anchor) {
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      await page.mouse.click(...await point(anchor))
    }
    async function selected(i) {
      await page.locator('#markTools').waitFor()
      await box.waitFor()
      const [x, y] = await point(current.grace[i].anchor)
      const r = await box.boundingBox()
      assert.ok(Math.hypot(r.x + r.width / 2 - x, r.y + r.height / 2 - y) < 2,
        'The selection must follow grace ' + (i + 1))
    }
    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.locator('#modal').waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const written = await source()
      assert.equal(written, expected)
      current = await geometry(written)
      // While a grace is selected the inspector shows its own pitch, but
      // the measure and logical position must remain those of the C.
      assert.match(await page.locator('#noteName').getAttribute('title'), /^melody\.1 · 2 · /)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await click(current.main.heads[0])
    await page.locator('#pages .noteRing[data-anchor="' + principal + '/h0"]').waitFor()
    await page.locator('[data-tool=graces]').click()
    await active(0)
    await button('[data-grace-kind=acciaccatura]')
    await button('#graceAdd')
    await active(1)
    await button('[data-grace-step=d]')
    await button('[data-grace-alter=s]')
    await button('[data-grace-duration="16"]')
    await button('[data-grace-dots="2"]')
    await save(() => button('#graceApply'), group("d'8 ds'16.."))

    // A canceled edit on the first printed note must leave both untouched.
    await click(current.grace[0].anchor)
    await selected(0)
    await press('Enter')
    await active(0)
    await button('[data-grace-kind=slashedGrace]')
    await button('#graceAdd')
    await active(1)
    await button('#graceDelete')
    assert.equal(await dialog.locator('[data-grace-index]').count(), 2)
    await button('#graceCancel')
    await page.locator('#modal').waitFor({ state: 'hidden' })
    assert.equal(await source(), group("d'8 ds'16.."))

    await click(current.grace[1].anchor)
    await selected(1)
    for (const [key, pitch] of [['ArrowUp', "e'"], ['ArrowUp', "f'"], ['ArrowDown', "e'"]]) {
      await save(() => press(key), group("d'8 " + pitch + '16..'))
      await selected(1)
    }
    await press('Enter')
    await active(1)
    await button('[data-grace-kind=grace]')
    await button('[data-grace-kind=appoggiatura]')
    await button('[data-grace-step=d]')
    await button('[data-grace-alter=natural]')
    await save(() => button('#graceApply'), group("d'8 d'16..", 'appoggiatura'))
    await click(current.grace[1].anchor)
    await selected(1)
    await save(() => press('Delete'), group("d'8", 'appoggiatura'))
    assert.equal(current.grace.length, 1)
    await click(current.grace[0].anchor)
    await selected(0)
    await press('Enter')
    await active(0)
    await save(() => button('#graceRemove'), initial)
    assert.equal(current.grace.length, 0)
    await page.locator('#pages .noteRing[data-anchor="' + principal + '/h0"]').waitFor()
    assert.equal(await page.locator('#noteName').getAttribute('title'), 'melody.1 · 2 · C4')
    assert.equal(await box.count(), 0)

    // Repeating from the keyboard moves only the second grace. Deleting it must keep the first.
    const original = await playback(initial)
    async function music(keys) {
      const { midi, bar_map } = await playback(await source())
      assert.deepEqual(bar_map.bars, original.bar_map.bars)
      const notes = parseMidi(midi, bar_map).notes
      assert.deepEqual(notes.map(n => n.key), keys)
      assert.equal(notes.at(-1).time, parseMidi(original.midi, original.bar_map).notes.at(-1).time)
    }
    await press('v')
    await active(0)
    await button('#graceAdd')
    await active(1)
    await button('[data-grace-step=e]')
    await save(() => button('#graceApply'), group("d'8 e'8"))
    await music([55, 62, 64, 60, 65])
    await click(current.grace[1].anchor)
    await selected(1)
    await save(() => press('ArrowUp'), group("d'8 f'8"))
    await selected(1)
    await music([55, 62, 65, 60, 65])
    await save(() => press('Delete'), group("d'8"))
    assert.equal(current.grace.length, 1)
    await music([55, 62, 60, 65])
    assert.deepEqual((await check(await source())).errors, [])
    assert.deepEqual(errors, [])
  })
