'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { checkLayout } = require('./check-editor-layout.cjs')

const score = (first, dot = '-.', second = "c'' f'' a''") => emptyScore('empty', 'Placement')
  .replace('R1', '<' + first + '>2' + dot + ' <' + second + '>2')
const initial = score("c'' e'' g''")
const digits = "c''-1 e''-3 g''-5"
const swapped = score("c''-1 e''_5 g''-3")
const moved = score("c''-1 e'' g''-3", '-.', "c'' f''_5 a''")
const exchanged = score("c''-1 e'' g''_5", '-.', "c'' f''-3 a''")
const id = (event, slot) => 'n:melody.1:' + event + '/' + slot

test('placement · descend through chord heads, flip signs, exchange digits and drag a digit onto a new head',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-placement-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Placement'), initial)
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
    const box = page.locator('#pages .markBox')
    const placement = page.locator('#markSide')
    const target = page.locator('#fingerTarget')
    const press = key => page.keyboard.press(key)
    const ring = (event, head) => page.locator('#pages .noteRing[data-anchor="' +
      id(event, 'h' + head) + '"]').waitFor()
    let printed = (await engrave(initial)).pages[0]

    function glyph(event, slot) {
      const a = printed.anchors.find(item => item.a === id(event, slot))
      assert.ok(a?.width > 0 && a.height > 0, id(event, slot))
      return a
    }
    async function point(event, slot) {
      const a = glyph(event, slot)
      const rect = await image.boundingBox()
      return [rect.x + (a.left + a.width / 2) * rect.width, rect.y + (a.top + a.height / 2) * rect.height]
    }
    async function selected(event, slot, side, head) {
      await box.waitFor()
      const bounds = await box.boundingBox()
      const [x, y] = await point(event, slot)
      assert.ok(Math.hypot(bounds.x + bounds.width / 2 - x, bounds.y + bounds.height / 2 - y) < 2,
        'Expected selection at ' + id(event, slot))
      assert.equal(await placement.inputValue(), side)
      const a = glyph(event, slot)
      const above = side !== 'down'
      const anchor = glyph(event, above ? 'h2' : 'h0')
      assert.equal(a.top < anchor.top, above, 'The printed side must follow the chosen placement')
      if (head != null) {
        await target.waitFor()
        assert.equal(await target.inputValue(), String(head))
        assert.equal(await page.locator('#markValue').inputValue(), '5')
      } else assert.ok(await target.isHidden())
    }
    async function save(gesture, expected) {
      const previous = await source()
      await gesture()
      // The page may look the same afterwards and then keeps its picture.
      const deadline = Date.now() + 12_500
      while (await source() === previous && await feedback.isHidden()) {
        assert.ok(Date.now() < deadline, 'The change was not saved.')
        await new Promise(resolve => setTimeout(resolve, 25))
      }
      await page.waitForFunction(() => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      })
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const text = await source()
      assert.equal(text, expected)
      printed = (await engrave(text)).pages[0]
    }
    async function drag(from, to, occupied = false) {
      const before = await source()
      await page.mouse.move(...from)
      await page.mouse.down()
      try {
        await page.mouse.move(...to, { steps: 10 })
        if (occupied) {
          const warning = page.locator('#pages.dragging .dropGhost.blocked')
          await warning.waitFor()
          assert.match(await warning.textContent(), /Alt/)
          assert.equal(await page.locator('#pages .dropHalo').count(), 0)
          await page.keyboard.down('Alt')
          await page.mouse.move(to[0] + 1, to[1])
        }
        await page.locator('#pages.dragging .dropHalo').waitFor()
        assert.equal(await source(), before, 'A drag must wait for release before saving')
      } finally {
        await page.mouse.up()
        if (occupied) await page.keyboard.up('Alt')
      }
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
    await page.mouse.click(...await point(0, 'h0'))
    await ring(0, 0)
    await press('Alt+ArrowUp')
    await ring(0, 1)
    await press('Alt+ArrowUp')
    await ring(0, 2)
    await press('i')
    await page.locator('#fingerScope [data-tool=perHead][aria-pressed=true]').waitFor()
    await save(() => press('5'), score("c'' e'' g''-5"))
    await ring(0, 1)
    await save(() => press('3'), score("c'' e''-3 g''-5"))
    await ring(0, 0)
    await save(() => press('1'), score(digits))
    await ring(1, 2)
    await press('Shift+Space')
    await ring(0, 0)
    await press('Space')
    await ring(1, 2)
    assert.equal(await source(), score(digits))
    await press('Escape')
    await page.locator('#fingerTools').waitFor({ state: 'hidden' })

    // Three head signs precede the event-level staccato in the native /mN
    // slots. Flipping the dot must leave all three digits in place.
    await page.mouse.click(...await point(0, 'm3'))
    await selected(0, 'm3', 'auto')
    await save(() => press('x'), score(digits, '_.'))
    await selected(0, 'm3', 'down')
    await save(() => placement.selectOption('up'), score(digits, '^.'))
    await selected(0, 'm3', 'up')
    await save(() => placement.selectOption('auto'), score(digits))
    await selected(0, 'm3', 'auto')

    await page.mouse.click(...await point(0, 'm2'))
    await selected(0, 'm2', 'auto', 2)
    await save(() => press('x'), score("c''-1 e''-3 g''_5"))
    await selected(0, 'm2', 'down', 2)
    for (let n = 0; n < 2; n++) {
      await checkLayout(page)
      assert.match(await target.locator('option[value="1"]').textContent(), /tausch|swap|exchange/i)
      await page.locator('#lang').click()
    }
    await save(() => target.selectOption('1'), swapped)
    await selected(0, 'm1', 'down', 1)
    await save(async () => drag(await point(0, 'm1'), await point(1, 'h1')), moved)
    await selected(1, 'm0', 'down', 1)
    await save(async () => drag(await point(1, 'm0'), await point(0, 'h2'), true), exchanged)
    await selected(0, 'm1', 'down', 2)
    assert.deepEqual((await check(await source())).errors, [])
    assert.deepEqual((await playback(await source())).midi, (await playback(initial)).midi)
    await save(() => page.locator('[data-cmd=undo]:enabled').click(), moved)
    await save(() => page.locator('[data-cmd=undo]:enabled').click(), swapped)
    assert.deepEqual(errors, [])
  })
