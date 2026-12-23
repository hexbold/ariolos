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

// Keep a plain text instruction on the same note, and a second chord symbol
// outside the selection. Only slot m1 of the first note may be transposed.
const score = (note, name) => emptyScore('empty', 'Harmony transpose').replace('R1',
  note + '4^"dolce"^\\markup { \\bold "' + name + '" } g\'4^\\markup { \\bold "G7" } r2')
const initial = score("c'", 'Cmaj7/E')
const headID = 'n:melody.1:0/h0'

test('harmony · compare diatonic and fixed slash bass transposition, keep symbols on request and undo',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-harmony-transpose-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Harmony transpose'), initial)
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
    const modal = page.locator('#modal')
    const option = modal.locator('#transposeHarmony')
    const choose = (id, value) => modal.locator('#setting-' + id).selectOption(value)
    const comparison = page.locator('#modal.rebarPreview')
    const { makeIndex } = await import('../renderer/notation.js')
    const { parseMidi } = await import('../renderer/player-midi.js')
    const summary = await inspect(initial)
    const original = (await engrave(initial)).pages[0]
    const head = original.anchors.find(a => a.a === headID)
    assert.ok(head)
    const beforeIndex = makeIndex({ pages: [original], summary }, await listEvents(initial))
    const tempo = beforeIndex.marks[0].find(m => m.role === 'tempo')
    assert.ok(tempo?.anchor)

    async function open(method, include) {
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (head.left + head.width / 2) * rect.width,
        rect.y + (head.top + head.height / 2) * rect.height)
      await page.locator('#pages .noteRing[data-anchor="' + headID + '"]').waitFor()
      await page.keyboard.press('Shift+Enter')
      await modal.locator('[data-passage=interval]').click()
      await option.waitFor()
      assert.ok(await option.isChecked(), 'Chord symbols should be included by default')
      await choose('transposeBy', method)
      await choose('direction', 'up')
      await choose('interval', '1')
      if (method === 'fixed') await choose('quality', '2')
      if (!include) await option.uncheck()
      assert.equal(await option.isChecked(), include)
    }

    async function preview() {
      await modal.locator('#passagePreview').click()
      await comparison.waitFor()
      const clips = []
      for (const id of ['#rebarBefore', '#rebarAfter']) {
        const figure = comparison.locator(id)
        const img = figure.locator('img')
        await img.waitFor()
        assert.ok(await img.evaluate(async element => {
          await element.decode()
          return element.currentSrc.startsWith('blob:') && element.naturalWidth > 0 && element.naturalHeight > 0
        }))
        const crop = figure.locator('.rebarClip')
        if (id === '#rebarBefore') {
          // Tempo sits above both the expression and the chord symbol.
          const box = await crop.boundingBox()
          const sheet = await img.boundingBox()
          const top = sheet.y + sheet.height * tempo.anchor.top
          assert.ok(top > box.y + 2, 'The entire metronome mark should be visible')
        }
        clips.push(await crop.screenshot())
      }
      assert.ok(!clips[0].equals(clips[1]), 'The preview must show the changed music')
      assert.ok(await comparison.locator('#rebarApply').isEnabled())
      assert.equal(await source(), initial, 'Preview must leave score.ly unchanged')
      return clips[1]
    }

    async function save(button, expected) {
      const previous = await image.getAttribute('src')
      await page.locator(button).click()
      await modal.waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const text = await source()
      assert.equal(text, expected)
      assert.deepEqual((await check(text)).errors, [])
      return text
    }

    async function transpose(method, include, expectedName) {
      await open(method, include)
      const clip = await preview()
      if (!include) {
        await comparison.locator('#rebarBack').click()
        await option.waitFor()
        assert.equal(await option.isChecked(), false)
        assert.equal(await modal.locator('#setting-transposeBy').inputValue(), method)
        assert.equal(await modal.locator('#setting-interval').inputValue(), '1')
        await preview()
      }
      const text = await save('#rebarApply', score("d'", expectedName))
      const [layout, events, { midi, bar_map }] = await Promise.all([engrave(text), listEvents(text), playback(text)])
      const index = makeIndex({ ...layout, summary }, events)
      const marks = index.marks[0].filter(m => m.role === 'text' || m.role === 'harmony')
      assert.equal(marks.length, 3)
      for (const [event, slot, role, value] of [[0, 0, 'text', 'dolce'], [0, 1, 'harmony', expectedName],
        [1, 0, 'harmony', 'G7']]) {
        const id = 'n:melody.1:' + event + '/m' + slot
        const m = marks.find(m => m.anchor.a === id)
        assert.ok(m?.editable && m.anchor.role === 'text', id)
        assert.deepEqual([m.event.index, m.markIndex, m.role, m.value], [event, slot, role, value])
      }
      assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => n.key), [62, 67])
      await save('[data-cmd=undo]:enabled', initial)
      return clip
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const diatonic = await transpose('diatonic', true, 'Dmaj7/F')
    const fixed = await transpose('fixed', true, 'Dmaj7/F#')
    const unchanged = await transpose('diatonic', false, 'Cmaj7/E')
    // All three previews have D4 at the first beat. Only the printed
    // chord can distinguish the chromatic bass and the unchecked option.
    assert.ok(!diatonic.equals(fixed))
    assert.ok(!diatonic.equals(unchanged))
    assert.deepEqual(errors, [])
  })
