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

const score = (above = '', below = '') => {
  const top = above ? '^' + JSON.stringify(above) : ''
  const bottom = '_"rit."'
  return emptyScore('empty', 'Staff text').replace('R1', "<c' e' g'>2" +
    (below === 'chord' ? bottom : '') + top + ' r4' + (below === 'rest' ? bottom : '') + " a'4")
}
const upper = 'poco dolce'
const quoted = 'poco "dolce"'
const id = (index, slot = '') => 'n:melody.1:' + index + (slot ? '/' + slot : '')

test('staff text · move only rit. to a rest and back, quote the upper text, delete the lower text and undo',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-staff-text-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Staff text'), score())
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
    const field = page.locator('#modal.textDialog #staffText')
    const side = page.locator('#modal.textDialog .staffTextRow select')
    const press = key => page.keyboard.press(key)
    const { makeIndex } = await import('../renderer/notation.js')
    const summary = await inspect(score())
    let anchors

    // Both marks can change /mN slots after a move. Match each slot with
    // the native text anchor and its decoded source value after every save.
    async function verify(above = '', below = '') {
      const saved = await source()
      assert.equal(saved, score(above, below))
      const layout = await engrave(saved)
      anchors = new Map(layout.pages[0].anchors.map(a => [a.a, a]))
      const index = makeIndex({ ...layout, summary }, await listEvents(saved))
      const texts = index.marks[0].filter(m => m.role === 'text')
      const expected = []
      if (above) expected.push([id(0, below === 'chord' ? 'm1' : 'm0'), above, 'up'])
      if (below) expected.push([id(below === 'chord' ? 0 : 1, 'm0'), 'rit.', 'down'])
      assert.deepEqual(texts.map(m => [m.anchor.a, m.value, m.direction]).sort(), expected.sort())
      assert.equal(layout.pages[0].anchors.filter(a => a.role === 'text').length, expected.length)
      for (const mark of texts) {
        assert.ok(mark.editable)
        const base = anchors.get(mark.event.index === 1 ? id(1) : id(0, mark.direction === 'up' ? 'h2' : 'h0'))
        if (mark.direction === 'up') assert.ok(mark.anchor.top + mark.anchor.height < base.top)
        else assert.ok(mark.anchor.top > base.top + base.height)
      }
    }
    async function save(gesture, above, below) {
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
      await verify(above, below)
    }
    async function point(key) {
      const a = anchors.get(key)
      assert.ok(a?.width > 0 && a.height > 0, 'Expected printed anchor ' + key)
      const rect = await image.boundingBox()
      return [rect.x + rect.width * (a.left + a.width / 2), rect.y + rect.height * (a.top + a.height / 2)]
    }
    async function selectChord() {
      await page.mouse.click(...await point(id(0, 'h1')))
      await page.locator('#pages .noteRing[data-anchor="' + id(0, 'h1') + '"]').waitFor()
    }
    async function selected(key) {
      const box = page.locator('#pages .markBox')
      await box.waitFor()
      const bounds = await box.boundingBox()
      const [x, y] = await point(key)
      assert.ok(Math.hypot(bounds.x + bounds.width / 2 - x, bounds.y + bounds.height / 2 - y) < 2,
        'Expected text selection at ' + key)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
    await verify()
    await selectChord()
    await press(process.platform === 'darwin' ? 'Meta+t' : 'Control+t')
    await field.fill(upper)
    assert.equal(await side.inputValue(), 'up')
    await save(() => press('Enter'), upper)
    await selectChord()
    await page.locator('[data-tool=text]').click()
    assert.equal(await field.inputValue(), '')
    await field.fill('rit.')
    await side.selectOption('down')
    await save(() => press('Enter'), upper, 'chord')

    await save(async () => {
      await page.mouse.move(...await point(id(0, 'm0')))
      await page.mouse.down()
      try {
        const [x, y] = await point(id(1))
        await page.mouse.move(x, y, { steps: 10 })
        await page.locator('#pages.dragging .dropHalo').waitFor()
        assert.equal(await source(), score(upper, 'chord'))
      } finally { await page.mouse.up() }
    }, upper, 'rest')
    await selected(id(1, 'm0'))
    await save(() => press('ArrowLeft'), upper, 'chord')
    await selected(id(0, 'm0'))

    await page.mouse.click(...await point(id(0, 'm1')))
    await selected(id(0, 'm1'))
    await press('Enter')
    assert.equal(await field.inputValue(), upper)
    assert.equal(await side.inputValue(), 'up')
    await field.fill(quoted)
    await save(() => press('Enter'), quoted, 'chord')
    await selected(id(0, 'm1'))
    // Ariolos performs rit. as a tempo change. Undo must restore playback
    // as well as the two strings and their placement.
    const { parseMidi } = await import('../renderer/player-midi.js')
    const before = (await playback(await source())).midi
    await page.mouse.click(...await point(id(0, 'm0')))
    await selected(id(0, 'm0'))
    await save(() => press('Backspace'), quoted)
    assert.equal(await page.locator('#pages .markBox').count(), 0)
    const removed = (await playback(await source())).midi
    assert.ok(parseMidi(before).duration > parseMidi(removed).duration)
    assert.deepEqual(removed, (await playback(score())).midi)
    await save(() => page.locator('[data-cmd=undo]:enabled').click(), quoted, 'chord')
    const final = await source()
    assert.deepEqual((await check(final)).errors, [])
    assert.deepEqual((await playback(final)).midi, before)
    assert.deepEqual(errors, [])
  })
