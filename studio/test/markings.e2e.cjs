'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')

const score = music => emptyScore('empty', 'Markings').replace('R1', music)
const initial = score("c'8 d'8 e'8 f'8 r2")
const written = score("c'8^\"dolce\" d'8 e'8 f'8 r2")
const revised = written.replace('dolce', 'con brio')
const moved = score("c'8 d'8^\"con brio\" e'8 f'8 r2")
const marked = score("c'8-. d'8-.^\"con brio\" e'8 f'8 r2")
const paired = score("c'8[-. d'8]-.^\"con brio\" e'8 f'8 r2")
const id = (event, slot) => 'n:melody.1:' + event + '/' + slot
const center = a => [a.left + a.width / 2, a.top + a.height / 2]

test('markings · edit and move staff text, mark a phrase and restore automatic beaming from the printed beam',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-markings-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Markings'), initial)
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
    const field = page.locator('#staffText')
    const tool = name => page.locator('[data-tool="' + name + '"]')
    const press = key => page.keyboard.press(key)
    const { makeIndex } = await import('../renderer/notation.js')
    const summary = await inspect(initial)

    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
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

    // The text moves to another event and later changes its /m slot. Read
    // fresh anchors after each save and click through the normal page image.
    async function geometry() {
      const text = await source()
      const [layout, events] = await Promise.all([engrave(text), listEvents(text)])
      const index = makeIndex({ ...layout, summary }, events)
      return {
        anchor(event, slot) {
          const a = layout.pages[0].anchors.find(a => a.a === id(event, slot))
          assert.ok(a, 'Expected engraved anchor ' + id(event, slot))
          return a
        },
        beam: index.marks[0].find(m => m.role === 'beam' && m.event.index === 0),
      }
    }
    async function click([x, y], shift = false) {
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      if (shift) await page.keyboard.down('Shift')
      try { await page.mouse.click(rect.x + x * rect.width, rect.y + y * rect.height) }
      finally { if (shift) await page.keyboard.up('Shift') }
    }
    async function selected(a) {
      const box = page.locator('#pages .markBox')
      await box.waitFor()
      const bounds = await box.boundingBox()
      const rect = await image.boundingBox()
      const [x, y] = center(a)
      assert.ok(Math.hypot(bounds.x + bounds.width / 2 - rect.x - x * rect.width,
        bounds.y + bounds.height / 2 - rect.y - y * rect.height) < 2, 'Expected selection at ' + a.a)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await click(center((await geometry()).anchor(0, 'h0')))
    await page.locator('#pages .noteRing[data-anchor="' + id(0, 'h0') + '"]').waitFor()
    await press(process.platform === 'darwin' ? 'Meta+t' : 'Control+t')
    await field.fill('dolce')
    await save(() => press('Enter'), written)

    const text = (await geometry()).anchor(0, 'm0')
    assert.equal(text.role, 'text')
    await click(center(text))
    await selected(text)
    await tool('changeText').click()
    assert.equal(await field.inputValue(), 'dolce')
    await field.fill('con brio')
    await save(() => press('Enter'), revised)
    await selected((await geometry()).anchor(0, 'm0'))
    await save(() => press('ArrowRight'), moved)
    const phrase = await geometry()
    await selected(phrase.anchor(1, 'm0'))

    await click(center(phrase.anchor(0, 'h0')))
    await click(center(phrase.anchor(1, 'h0')), true)
    await page.locator('#pages .phraseBand').waitFor()
    await tool('phraseMarkings').click()
    const staccato = page.locator('#modal button[data-marking="-."]')
    await page.waitForFunction(() => document.querySelector('#modal button[data-marking="-."] img')?.naturalWidth > 0)
    assert.equal(await staccato.getAttribute('aria-pressed'), 'false')
    await save(() => staccato.click(), marked)
    await tool('phraseBeams').click()
    await save(() => page.locator('#modal [data-beam=beam]').click(), paired)

    // The engraver also draws the following automatic pair. Target the
    // manual beam at the midpoint of its sloped polygon, away from stems.
    const group = await geometry()
    assert.equal(group.anchor(1, 'm1').role, 'text')
    assert.ok(group.beam?.manual)
    assert.equal(group.beam.last.index, 1)
    await click(group.beam.curve[1])
    await page.locator('#markTools').waitFor()
    await selected(group.beam.anchor)
    assert.equal(await page.locator('#pages .spanGrip').count(), 0)
    await save(() => press('Backspace'), marked)
    const restored = await geometry()
    assert.equal(restored.beam?.manual, false)
    assert.equal(restored.beam.last.index, 3)
    assert.deepEqual((await check(await source())).errors, [])
    assert.deepEqual(errors, [])
  })
