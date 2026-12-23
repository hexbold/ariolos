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

const first = "c'4\\p-1 d'4(\\< e'4^\"dolce\"", last = "f'4-. g'4)\\f"
const initial = emptyScore('empty', 'Rebar')
  .replace('\\time 4/4', '\\time 5/4')
  .replace('R1', first + ' ' + last)
  .replace('\\melody.1 |', '\\mark \\default \\melody.1 |')
const expected = initial
  .replace('\\time 5/4', '\\time 3/4')
  .replace(first + ' ' + last, first + ' }\nmelody.2 = { ' + last + ' r4')
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')

test('rebar · compare both engravings, go back, cancel, apply 3/4, follow G4 to bar two and undo once',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-rebar-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Rebar'), initial)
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
    const meter = modal.locator('#setting-localMeter')
    const comparison = page.locator('#modal.rebarPreview')
    const apply = comparison.locator('#rebarApply')
    const cancel = comparison.locator('#rebarCancel')
    const back = comparison.locator('#rebarBack')
    const undo = page.locator('[data-cmd=undo]')
    const { makeIndex } = await import('../renderer/notation.js')
    const { parseMidi } = await import('../renderer/player-midi.js')

    async function ready(count, previous = null) {
      await page.waitForFunction(({ count, previous }) => {
        const img = document.querySelector('#pages .paper > img')
        return img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
          document.querySelectorAll('#pages .bar').length === count &&
          document.querySelector('#status[data-state=ready]') && !document.querySelector('#editStrip[aria-busy=true]')
      }, { count, previous })
    }
    async function selected(bar, index) {
      await page.locator('#pages .noteRing[data-anchor="n:melody.' + bar + ':' + index + '/h0"]').waitFor()
      assert.equal(await page.locator('#noteName strong').innerText(), 'G4')
      assert.ok(await page.locator('#editFeedback').isHidden(), await page.locator('#editFeedback').textContent())
    }
    async function chooseMeter() {
      await selected(1, 4)
      await page.locator('[data-tool=changes]').click()
      await modal.locator('[data-change=meterChange]').click()
      assert.equal(await meter.inputValue(), '5/4')
      await meter.selectOption('3/4')
    }
    async function excerpt(id, signature) {
      const figure = comparison.locator(id)
      const img = figure.locator('img')
      await img.waitFor()
      assert.equal(await figure.locator('.rebarMeter').innerText(), signature)
      const loaded = await img.evaluate(async element => {
        await element.decode()
        return element.complete && element.naturalWidth > 0 && element.naturalHeight > 0 &&
          element.currentSrc.startsWith('blob:')
      })
      assert.ok(loaded, 'Expected a decoded native page for ' + signature)
      const doc = id === '#rebarBefore' ? initial : expected
      const [layout, summary, events] = await Promise.all([engrave(doc), inspect(doc), listEvents(doc)])
      const signs = makeIndex({ ...layout, summary }, events).marks[0]
      const clip = await figure.locator('.rebarClip').boundingBox(), paper = await img.boundingBox()
      for (const role of ['dynamic', 'rehearsal', 'tempo', 'hairpin', 'text']) {
        const selected = signs.filter(m => m.role === role)
        assert.ok(selected.length, role)
        for (const { anchor: a } of selected) {
          assert.ok(paper.y + a.top * paper.height >= clip.y + 2, role + ' cropped at top')
          assert.ok(paper.y + (a.top + a.height) * paper.height <= clip.y + clip.height - 2, role + ' cropped at bottom')
        }
      }
      // Capture only the music, excluding the label and the figure border.
      // Distinct blob URLs alone would also pass for two copies of one page.
      return figure.locator('.rebarClip').screenshot()
    }
    async function preview() {
      await meter.waitFor()
      assert.equal(await modal.locator('[data-change=meterChange]').getAttribute('aria-pressed'), 'true')
      assert.equal(await meter.inputValue(), '3/4')
      await modal.locator('.settingControls button[type=submit]').click()
      await comparison.waitFor()
      await apply.waitFor()
      await cancel.waitFor()
      await back.waitFor()
      const before = await excerpt('#rebarBefore', '5/4')
      const after = await excerpt('#rebarAfter', '3/4')
      assert.ok(!before.equals(after), 'Before and after must show different music')
      assert.ok(await apply.isEnabled())
      assert.equal(await source(), initial, 'A preview must not save the new bar layout')
      assert.ok(await undo.isDisabled())
    }

    await ready(1)
    await page.evaluate(() => document.fonts.ready)
    const [layout, summary, events] = await Promise.all([engrave(initial), inspect(initial), listEvents(initial)])
    const index = makeIndex({ ...layout, summary }, events)
    const head = index.byID.get('n:melody.1:4').heads[0]
    await page.locator('#pages .bar').scrollIntoViewIfNeeded()
    const rect = await image.boundingBox()
    await page.mouse.click(rect.x + (head.left + head.width / 2) * rect.width,
      rect.y + (head.top + head.height / 2) * rect.height)
    await chooseMeter()
    await preview()
    await back.click()
    await meter.waitFor()
    assert.equal(await meter.inputValue(), '3/4')
    assert.equal(await source(), initial)
    assert.ok(await undo.isDisabled())
    await preview()
    await cancel.click()
    await modal.waitFor({ state: 'hidden' })
    await ready(1)
    assert.equal(await source(), initial)
    assert.ok(await undo.isDisabled())

    await chooseMeter()
    await preview()
    const firstPage = await image.getAttribute('src')
    await apply.click()
    await modal.waitFor({ state: 'hidden' })
    await ready(2, firstPage)
    await selected(2, 1)
    const result = await source()
    assert.equal(result.replace(/\s+/g, ' '), expected.replace(/\s+/g, ' '))
    assert.deepEqual((await check(result)).errors, [])
    const anchors = (await engrave(result)).pages[0].anchors.map(a => a.a)
    assert.ok(anchors.includes('n:melody.2:1/h0') && anchors.includes('n:melody.2:2'))
    assert.ok(!anchors.includes('n:melody.1:4/h0'))

    // The final rest extends the playback map without changing a single
    // attack, pitch or release of the five notes, including at the added barline.
    const before = await playback(initial)
    const after = await playback(result)
    const notes = ({ midi, bar_map }) => parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
    assert.deepEqual(notes(before).map(n => n[0]), [60, 62, 64, 65, 67])
    assert.deepEqual(notes(after), notes(before))
    assert.deepEqual(after.bar_map.measures.map(m => m.time), ['3/4', '3/4'])
    assert.deepEqual(after.bar_map.bars.map(b => [b.tick, b.end_tick]), [[0, 2880], [2880, 5760]])
    assert.ok(after.midi.includes(Buffer.from('ff58040302', 'hex')))

    const twoBars = await image.getAttribute('src')
    await undo.click()
    await ready(1, twoBars)
    await selected(1, 4)
    assert.equal(await source(), initial)
    await page.locator('[data-cmd=undo]:disabled').waitFor()
    assert.deepEqual(errors, [])
  })
