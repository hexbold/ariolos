'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave } = require('../engine.cjs')
const { checkLayout } = require('./check-editor-layout.cjs')

// Extra occurrences of all three pitches and both levels must stay untouched.
const initial = emptyScore('piano', 'Auswahl 🎶')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
    "upper.1 = { <c' f' a'>4\\p d'4-. f'4 d'4 } % F inside the chord",
    'lower.1 = { c2 g2\\p }',
    "upper.2 = { d'4\\f <c' f' a'>4 g'2 }",
    'lower.2 = { c4 g4\\f d2 } % Bass',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, (_, s) => '\\' + s + '.1 | \\' + s + '.2 |')
const raised = initial.replace("<c' f' a'>4", "<c' fs' a'>4").replace("d'4-.", "ds'4-.").replace('g4\\f', 'gs4\\f')
const marked = initial.replace("a'>4\\p", "a'>4\\mf").replace('g4\\f', 'g4\\mf')
const chord = 'n:upper.1:0/h1', single = 'n:upper.1:1/h0', bass = 'n:lower.2:1/h0'
const soft = 'n:upper.1:0/m0', loud = 'n:lower.2:1/m0'

test('pick list · toggle individual heads across piano staves, raise together, preview selected dynamics and undo',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-pick-list-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Piano'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await source(),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
      history: await listHistory(doc.directory),
    })
    const printed = (await engrave(initial)).pages[0]
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(12500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setContentSize(920, 720))
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const image = page.locator('#pages .paper > img')
    const tools = page.locator('#pickTools')
    const picks = page.locator('#pages .pickedItem')
    const dialog = page.locator('#modal.similarDialog')
    const feedback = page.locator('#editFeedback')
    const click = selector => page.locator(selector).click()
    const press = key => page.keyboard.press(key)
    const modifier = process.platform === 'darwin' ? 'Meta' : 'Control'

    async function pick(id, extend = false) {
      const a = printed.anchors.find(item => item.a === id)
      assert.ok(a, id)
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const r = await image.boundingBox()
      if (extend) await page.keyboard.down(modifier)
      try {
        await page.mouse.click(r.x + (a.left + a.width / 2) * r.width, r.y + (a.top + a.height / 2) * r.height)
      } finally {
        if (extend) await page.keyboard.up(modifier)
      }
    }
    async function picked(...ids) {
      await tools.waitFor({ state: ids.length ? 'visible' : 'hidden' })
      assert.deepEqual(await picks.evaluateAll(items => items.map(el => el.dataset.anchor).sort()), ids.sort())
      assert.equal(await page.locator('#pages .pickedItem:visible').count(), ids.length)
      assert.equal(await page.locator('#pickList button').count(), ids.length)
      if (ids.length) {
        assert.equal(parseInt(await tools.locator('#pickCount').textContent(), 10), ids.length)
        const marks = ids[0].includes('/m')
        assert.equal(await tools.locator('[data-tool=pickUp]').isVisible(), !marks)
        assert.equal(await tools.locator('[data-tool=pickMarks]').isVisible(), !marks)
        assert.equal(await tools.locator('[data-tool=pickErase]').isVisible(), marks)
        assert.ok(await tools.locator('[data-tool=pickReview]').isEnabled())
      }
      assert.ok(await feedback.isHidden(), await feedback.textContent())
    }
    async function notes() {
      await pick(chord)
      await page.locator('.noteRing[data-anchor="' + chord + '"]').waitFor()
      await pick(single, true)
      await picked(chord, single)
      await pick(bass, true)
      await picked(chord, single, bass)
    }
    async function checkedLabels(count) {
      await dialog.waitFor()
      assert.equal(await dialog.locator('.similarRow input').count(), count)
      assert.equal(await dialog.locator('.similarRow input:checked').count(), count)
      return dialog.locator('.similarRow label').allInnerTexts()
    }
    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const actual = await source()
      assert.equal(actual, expected)
      assert.deepEqual((await check(actual)).errors, [])
    }
    async function undo() {
      await save(() => click('[data-cmd=undo]:enabled'), initial)
      assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    }

    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    const before = await snapshot()
    // Keep an entire phrase in the right hand while spanning two
    // additional notes backwards in the left hand.
    await pick(chord)
    await press('Shift+ArrowRight')
    await page.locator('#phraseTools').waitFor()
    await pick(bass, true)
    const first = ['n:upper.1:0/h0', chord, 'n:upper.1:0/h2', single]
    await picked(...first, bass)
    await page.keyboard.down('Shift')
    try { await pick('n:lower.2:0/h0') } finally { await page.keyboard.up('Shift') }
    await picked(...first, bass, 'n:lower.2:0/h0')
    await press('Escape')
    await picked()
    await notes()
    const last = page.locator('#pickList button').last()
    await last.hover()
    assert.equal(await page.locator('.pickedItem.identify').getAttribute('data-anchor'), bass)
    await last.click()
    await picked(chord, single)
    await pick(bass, true)
    await picked(chord, single, bass)
    await pick(bass, true)
    await picked(chord, single)
    await pick(bass, true)
    await picked(chord, single, bass)
    await checkLayout(page)
    assert.deepEqual(await snapshot(), before)
    await save(() => press('ArrowUp'), raised)
    await picked(chord, single, bass)
    assert.equal((await listHistory(doc.directory)).length, 2)
    await undo()

    const restored = await snapshot()
    await notes()
    await press('Enter')
    const pitches = await checkedLabels(3)
    assert.deepEqual(pitches.map(s => s.split(' · ').at(-1)), ['F4', 'D4', 'G3'])
    assert.match(pitches[2], /Piano (lower|unten).*?(Bar|Takt) 2.*?(Beat|Zählzeit) 2/)
    await press('Escape')
    await dialog.waitFor({ state: 'hidden' })
    assert.deepEqual(await snapshot(), restored)
    const language = await page.locator('html').getAttribute('lang')
    await click('#lang')
    assert.notEqual(await page.locator('html').getAttribute('lang'), language)
    await pick(soft)
    await page.locator('#markTools').waitFor()
    assert.equal(await page.inputValue('#markValue'), 'p')
    await pick(loud, true)
    await picked(soft, loud)
    await checkLayout(page)
    await press('Escape')
    await picked()
    await page.locator('#markTools').waitFor()
    assert.equal(await page.locator('#pages .markBox').count(), 1)
    assert.deepEqual(await snapshot(), restored)

    await pick(soft)
    await pick(loud, true)
    await picked(soft, loud)
    await press('Enter')
    const marks = await checkedLabels(2)
    assert.deepEqual(marks.map(s => s.split(' · ')[0]), ['p', 'f'])
    await dialog.locator('#setting-replacement').selectOption('mf')
    await click('#similarPreview')
    await page.locator('#modal.rebarPreview').waitFor()
    await page.waitForFunction(() => ['rebarBefore', 'rebarAfter'].every(id =>
      document.querySelector('#' + id + ' img')?.naturalWidth > 0))
    assert.deepEqual(await snapshot(), restored)
    await click('#rebarBack')
    assert.deepEqual(await checkedLabels(2), marks)
    assert.equal(await page.inputValue('#setting-replacement'), 'mf')
    await click('#similarPreview')
    await save(() => click('#rebarApply'), marked)
    await undo()
    // Three chord heads, a note with staccato and a disconnected bass
    // onset are three attacks. The existing staccato survives the fill.
    await pick(chord)
    await press('Shift+ArrowRight')
    await page.locator('#phraseTools').waitFor()
    await pick(bass, true)
    await picked(...first, bass)
    await click('[data-tool=pickMarks]')
    const dot = page.locator('#markingResults [data-marking="-."]')
    await dot.waitFor()
    assert.equal(await dot.getAttribute('aria-pressed'), 'mixed')
    assert.equal(await page.locator('#markingResults [data-action]:not([data-action=articulation])').count(), 0)
    const filled = initial.replace("a'>4\\p", "a'>4-.\\p").replace('g4\\f', 'g4-.\\f')
    await save(() => dot.click(), filled)
    await picked(...first, bass)
    await save(() => press('Shift+s'), initial.replace("d'4-.", "d'4"))
    await picked(...first, bass)
    await save(() => click('[data-cmd=undo]:enabled'), filled)
    await undo()
    assert.deepEqual(errors, [])
  })
