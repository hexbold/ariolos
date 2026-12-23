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

const score = music => emptyScore('empty', 'Chords').replace('R1', music)
const initial = score("<c' e' g'>2 <g' c' f'>2")
const fingered = score("<c'-1 e'-3 g'-5>2 <g' c' f'>2")
const corrected = fingered.replace("e'-3", "e'-2")
const lowerTie = corrected.replace("c'-1", "c'-1~")
const bothTies = pitch => score("<c'-1~ e'-2 " + pitch + '-5~>2 <' + pitch + " c' f'>2")
const id = (event, slot) => 'n:melody.1:' + event + '/' + slot
const center = a => [a.left + a.width / 2, a.top + a.height / 2]

test('chord · finger individual heads, erase one of two ties, respell both ends and undo',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-chord-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Chords'), initial)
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
    const feedback = page.locator('#editFeedback')
    const image = page.locator('#pages .paper > img')
    const press = key => page.keyboard.press(key)
    const { makeIndex } = await import('../renderer/notation.js')
    const summary = await inspect(initial)

    // Click through the normal score surface. Derive fresh points from the
    // current engraving because each added sign can shift both chords.
    async function point([x, y]) {
      const rect = await image.boundingBox()
      return [rect.x + x * rect.width, rect.y + y * rect.height]
    }
    async function ring(event, head) {
      await page.locator('#pages .noteRing[data-anchor="' + id(event, 'h' + head) + '"]').waitFor()
      assert.ok(await feedback.isHidden(), await feedback.textContent())
    }
    async function pick(event, slot) {
      const text = await source()
      const [layout, events] = await Promise.all([engrave(text), listEvents(text)])
      const a = layout.pages[0].anchors.find(a => a.a === id(event, slot))
      assert.ok(a, 'Expected engraved anchor ' + id(event, slot))
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const curve = a.role === 'tie' && makeIndex({ ...layout, summary }, events).marks[0]
        .find(m => m.anchor.a === a.a)?.curve
      if (a.role === 'tie') assert.ok(curve, 'Expected the printed tie curve')
      await page.mouse.click(...await point(curve ? curve[Math.floor(curve.length / 2)] : center(a)))
      if (slot.startsWith('h')) return ring(event, Number(slot.slice(1)))
      const box = page.locator('#pages .markBox')
      await box.waitFor()
      const bounds = await box.boundingBox()
      const [x, y] = await point(center(a))
      assert.ok(Math.hypot(bounds.x + bounds.width / 2 - x, bounds.y + bounds.height / 2 - y) < 2,
        'The selected mark must match ' + a.a)
    }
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

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await page.locator('#editToggle').click()
    await page.locator('#pages .noteRing').waitFor()
    await pick(0, 'h2')
    await pick(0, 'h0')
    await press('i')
    await page.locator('#fingerScope [data-tool=perHead][aria-pressed=true]').waitFor()
    await save(() => press('1'), score("<c'-1 e' g'>2 <g' c' f'>2"))
    await ring(0, 1)
    await save(() => press('3'), score("<c'-1 e'-3 g'>2 <g' c' f'>2"))
    await ring(0, 2)
    await save(() => press('5'), fingered)
    await press('Escape')
    await page.locator('#fingerTools').waitFor({ state: 'hidden' })

    await pick(0, 'm1')
    assert.match(await page.locator('#markName').innerText(), /^(Fingering|Fingersatz)\b/)
    assert.equal(await page.locator('#markValue').inputValue(), '3')
    await save(() => press('2'), corrected)
    assert.equal(await page.locator('#markValue').inputValue(), '2')
    await press('Escape')
    await ring(0, 1)

    // The upper G is /h2 at the onset and /h0 at the destination. Removing
    // its curve must leave the separate lower C tie and all digits intact.
    await pick(0, 'h0')
    await save(() => press('Shift+t'), lowerTie)
    await pick(0, 'h2')
    await save(() => press('Shift+t'), bothTies("g'"))
    await pick(0, 't2')
    assert.match(await page.locator('#markName').innerText(), /^(Tie|Haltebogen)\b/)
    await save(() => press('Backspace'), lowerTie)
    await ring(0, 2)
    await save(() => press('Shift+t'), bothTies("g'"))

    // Correct the continuation. G sharp, A flat and A double sharp each
    // change the written spelling at both ends in a single saved edit.
    await pick(1, 'h0')
    await save(() => press('ArrowUp'), bothTies("gs'"))
    await ring(1, 0)
    await save(() => press('j'), bothTies("af'"))
    await ring(1, 0)
    await page.locator('[data-tool=alterations]').click()
    await save(() => page.locator('#modal [data-accidental=ss]').click(), bothTies("ass'"))
    await page.locator('#modal').waitFor({ state: 'hidden' })
    await ring(1, 0)
    await save(() => page.locator('[data-cmd=undo]:enabled').click(), bothTies("af'"))
    await page.locator('[data-cmd=redo]:enabled').waitFor()
    const final = await source()
    assert.deepEqual((await check(final)).errors, [])
    const ties = (await engrave(final)).pages[0].anchors.filter(a => a.role === 'tie').map(a => a.a)
    assert.deepEqual(ties.sort(), [id(0, 't0'), id(0, 't2')])
    assert.deepEqual(errors, [])
  })
