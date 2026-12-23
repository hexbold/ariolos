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

const initial = emptyScore('empty', 'Two-note tremolo')
  .replace('melody.1 = { R1 }', [
    "melody.1 = { b4\\p c'4 g'4 a4 } % keep this dynamic",
    "melody.2 = { <c' e'>4 <d' f'>4 r2 }",
    "melody.3 = { d'4.. e'4.. r8 }",
  ].join('\n'))
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 | \\melody.3 |')
const split = n => initial.replace("b4\\p c'4", "\\repeat tremolo " + n / 4 + " { b" + n + "\\p c'" + n + " }")
const chords = initial.replace("<c' e'>4 <d' f'>4", "\\repeat tremolo 2 { <c' e'>8 <d' f'>8 }")
const id = (bar, index) => 'n:melody.' + bar + ':' + index

test('two-note tremolo · choose a pair, edit the printed strokes and dissolve from either chord',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-alternating-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Tremolo'), initial)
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
    const palette = page.locator('#modal.markingPalette')
    const subdivision = page.locator('#markValue')
    const choice = value => palette.locator('button[data-action=alternating][data-alternating="' + value + '"]')
    const single = palette.locator('button[data-action=tremolo][data-marking="16"]')
    const { makeIndex } = await import('../renderer/notation.js')
    const { parseMidi } = await import('../renderer/player-midi.js')
    const summary = await inspect(initial)
    async function geometry(text) {
      const [layout, events] = await Promise.all([engrave(text), listEvents(text)])
      return makeIndex({ ...layout, summary }, events)
    }
    let index = await geometry(initial)
    async function click(bar, anchor, shift = false) {
      await page.locator('#pages .bar').nth(bar - 1).scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      if (shift) await page.keyboard.down('Shift')
      try {
        await page.mouse.click(rect.x + (anchor.left + anchor.width / 2) * rect.width,
          rect.y + (anchor.top + anchor.height / 2) * rect.height)
      } finally { if (shift) await page.keyboard.up('Shift') }
    }
    async function note(bar, event, head = 0, shift = false) {
      const anchor = index.byID.get(id(bar, event)).heads[head]
      await click(bar, anchor, shift)
      if (shift) await page.locator('#pages .phraseBand').waitFor()
      else await page.locator('#pages .noteRing[data-anchor="' + anchor.a + '"]').waitFor()
    }
    async function open(phrase = false) {
      await page.locator(phrase ? '[data-tool=phraseMarkings]' : '[data-tool=markings]').click()
      await palette.waitFor()
      assert.ok(await palette.locator('[data-marking="-."]').isEnabled())
      assert.ok(await palette.locator('.markChoices').evaluate(el => el.scrollWidth <= el.clientWidth + 1))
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
      index = await geometry(written)
    }
    async function printed(division) {
      const marks = index.marks[0].filter(m => m.event.id === id(1, 0))
      const sign = marks.find(m => m.role === 'alternating')
      assert.ok(sign?.editable)
      assert.equal(sign.anchor.role, 'beam')
      assert.equal(sign.anchor.a, id(1, 0) + '/m0')
      assert.ok(!marks.some(m => m.role === 'beam'))
      assert.equal(marks.find(m => m.role === 'dynamic').anchor.a, id(1, 0) + '/m1')
      const { midi, bar_map } = await playback(await source())
      const notes = parseMidi(midi, bar_map).notes
      const attacks = Array.from({ length: division / 2 }, (_, i) => i % 2 ? 60 : 59)
      assert.deepEqual(notes.slice(0, attacks.length + 2).map(n => n.key), [...attacks, 67, 57])
      await click(1, sign.anchor)
      await page.locator('#markTools').waitFor()
      await page.locator('#pages .markBox').first().waitFor()
      assert.equal(await subdivision.inputValue(), String(division))
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await note(1, 0)
    for (let language = 0; language < 2; language++) {
      await open()
      assert.ok(await single.isVisible())
      assert.match(await choice(16).locator('small').innerText(), /^8 /)
      if (!language) {
        await page.keyboard.press('Escape')
        await page.locator('#lang').click()
      }
    }
    await palette.locator('input[type=search]').fill('Wechsel 1/16')
    assert.ok(await single.isHidden())
    await save(() => choice(16).click(), split(16))
    await printed(16)
    await save(() => subdivision.selectOption('32'), split(32))
    await printed(32)
    await save(() => page.keyboard.press('Backspace'), initial)
    assert.equal(await page.locator('#pages .markBox').count(), 0)
    assert.ok(!index.marks[0].some(m => m.role === 'alternating'))
    assert.equal(index.marks[0].find(m => m.role === 'dynamic').anchor.a, id(1, 0) + '/m0')

    await note(2, 0)
    await note(2, 1, 1, true)
    await open(true)
    await save(() => choice(8).click(), chords)
    await note(2, 1, 1)
    await open()
    assert.equal(await single.count(), 0)
    assert.equal(await choice(8).getAttribute('aria-pressed'), 'true')
    await save(() => choice(8).click(), initial)
    await save(() => page.locator('[data-cmd=undo]:enabled').click(), chords)
    await save(() => page.locator('[data-cmd=redo]:enabled').click(), initial)

    // Each double-dotted quarter fits seven sixteenths but not a whole
    // number of eighths. The second note's neighbour is a rest.
    await note(3, 0)
    await open()
    assert.equal(await choice(8).count(), 0)
    assert.match(await choice(16).locator('small').innerText(), /^14 /)
    await page.keyboard.press('Escape')
    await note(3, 1)
    await open()
    assert.equal(await palette.locator('[data-alternating]').count(), 0)
    await page.keyboard.press('Escape')
    assert.equal(await source(), initial)
    assert.deepEqual((await check(await source())).errors, [])
    assert.deepEqual(errors, [])
  })
