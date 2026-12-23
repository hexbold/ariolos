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
const { checkLayout } = require('./check-editor-layout.cjs')

const symbol = value => value ? '^\\markup { \\bold "' + value + '" }' : ''
const score = ([a, b, rest, g] = []) => emptyScore('empty', 'Harmony 🎵')
  .replace('melody.1 = { R1 }', [
    "melody.1 = { c'4" + symbol(a) + '^"dolce" d\'4' + symbol(b) + ' r4' + symbol(rest) + " f'4 }",
    "melody.2 = { g'2" + symbol(g) + " a'2 }",
  ].join('\n'))
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const positions = ['n:melody.1:0', 'n:melody.1:1', 'n:melody.1:2', 'n:melody.2:0']
const initial = score()
const first = 'Cmaj7/E', raised = 'Dmaj7/F#'
const pair = [first, 'Dm7'], progression = [...pair, '', 'G7']
const transposed = [raised, 'Dm7', '', 'G7']
const onRest = [raised, '', 'Dm7', 'G7']

test('harmony · enter chords across a rest and barline, transpose the bass and move printed symbols',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-harmony-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Harmony'), initial)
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
    const input = modal.locator('#harmonyInput')
    const mod = process.platform === 'darwin' ? 'Meta+' : 'Control+'
    const press = key => page.keyboard.press(key)
    const undo = () => page.locator('[data-cmd=undo]:enabled').click()
    const redo = () => page.locator('[data-cmd=redo]:enabled').click()
    const { makeIndex } = await import('../renderer/notation.js')
    const summary = await inspect(initial)
    const midi = (await playback(initial)).midi

    // Both instructions print as text. Resolve each /mN through its source
    // slot and actual native anchor, even when dolce changes from m1 to m0.
    async function read(values = []) {
      const text = await source()
      assert.equal(text, score(values))
      const [gate, layout, events] = await Promise.all([check(text), engrave(text), listEvents(text)])
      assert.deepEqual(gate.errors, [])
      const index = makeIndex({ ...layout, summary }, events)
      const printed = layout.pages[0].anchors.filter(a => a.role === 'text' && /\/m\d+$/.test(a.a))
      const marks = index.marks[0].filter(m => m.role === 'text' || m.role === 'harmony')
      assert.equal(printed.length, values.filter(Boolean).length + 1)
      assert.equal(marks.length, printed.length)
      const lines = text.split('\n')
      function anchor(at, role, value) {
        const event = index.byID.get(positions[at])
        const slot = event.postMarks.findIndex(m => m?.kind === role && m.value === value)
        assert.ok(slot >= 0, 'Missing ' + value + ' at ' + event.id)
        const id = event.id + '/m' + slot
        const a = printed.find(a => a.a === id)
        assert.ok(a?.width > 0 && a.height > 0, id)
        const token = Array.from(lines[a.line - 1]).slice(a.col).join('')
        assert.ok(token.startsWith(role === 'text' ? '^"dolce"' : symbol(value)), token)
        const mark = marks.find(m => m.anchor.a === id)
        assert.ok(mark?.editable && mark.event === event, id)
        assert.equal(mark.markIndex, slot)
        assert.equal(mark.role, role)
        assert.equal(mark.value, value)
        return a
      }
      return { head: index.byID.get(positions[0]).heads[0], text: anchor(0, 'text', 'dolce'),
        signs: values.map((value, i) => value && anchor(i, 'harmony', value)) }
    }

    let current = await read()
    async function click(a) {
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (a.left + a.width / 2) * rect.width,
        rect.y + (a.top + a.height / 2) * rect.height)
    }
    async function selected(a) {
      await page.locator('#markTools').waitFor()
      const box = page.locator('#pages .markBox')
      await box.waitFor()
      const bounds = await box.boundingBox(), rect = await image.boundingBox()
      assert.ok(Math.hypot(bounds.x + bounds.width / 2 - rect.x - (a.left + a.width / 2) * rect.width,
        bounds.y + bounds.height / 2 - rect.y - (a.top + a.height / 2) * rect.height) < 2, a.a)
    }
    const ring = i => page.locator('#pages .noteRing[data-anchor="' +
      positions[i] + (i === 2 ? '' : '/h0') + '"]').waitFor()
    async function field(value, i) {
      await input.waitFor()
      await page.waitForFunction(({ value, id }) => {
        const field = document.querySelector('#modal #harmonyInput')
        return field && field === document.activeElement && field.value === value && field.dataset.anchor === id
      }, { value, id: positions[i] })
    }
    async function save(gesture, expected, next) {
      const previous = await image.getAttribute('src')
      await gesture()
      if (next !== undefined) await field('', next)
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      if (next === undefined) await modal.waitFor({ state: 'hidden' })
      else await ring(next)
      current = await read(expected)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const languages = new Set()
    for (let n = 0; n < 2; n++) {
      await click(current.head)
      await ring(0)
      languages.add(await page.locator('html').getAttribute('lang'))
      await checkLayout(page)
      if (n) await press(mod + 'k')
      else await page.locator('[data-tool=harmony]').click()
      await field('', 0)
      assert.ok(await modal.evaluate(dialog => dialog.scrollWidth <= dialog.clientWidth + 1 &&
        [...dialog.querySelectorAll('button')].every(b => b.scrollWidth <= b.clientWidth + 1)))
      if (!n) {
        await input.fill('Am')
        await press('Escape')
        await modal.waitFor({ state: 'hidden' })
        assert.equal(await source(), initial)
        await page.locator('#lang').click()
      }
    }
    assert.deepEqual(languages, new Set(['de', 'en']))
    await input.fill(first)
    await save(() => press('Space'), [first], 1)
    await input.fill('Dm7')
    await save(() => press('Space'), pair, 2)
    await press('Shift+Space')
    await field('Dm7', 1)
    await press(mod + 'ArrowRight')
    await field('', 3)
    await ring(3)
    assert.equal(await source(), score(pair))
    await input.fill('G7')
    await save(() => press('Enter'), progression)
    await selected(current.signs[3])
    await save(() => press('Backspace'), pair)
    assert.equal(await page.locator('#pages .markBox').count(), 0)
    await save(undo, progression)

    await click(current.signs[0])
    await selected(current.signs[0])
    await press('Enter')
    await field(first, 0)
    const up = modal.locator('#harmonyRaise')
    await up.click()
    await up.click()
    assert.equal(await input.inputValue(), raised)
    assert.equal(await source(), score(progression))
    await save(() => input.press('Enter'), transposed)
    await selected(current.signs[0])
    await checkLayout(page)
    assert.ok(await page.locator('[data-tool=markNext]').isDisabled(), 'Dm7 already occupies the next note')
    await press('ArrowRight')
    await page.locator('#editStrip[aria-busy=false]').waitFor()
    await selected(current.signs[0])
    assert.equal(await source(), score(transposed))

    await click(current.signs[1])
    await selected(current.signs[1])
    await save(() => press('ArrowRight'), onRest)
    await selected(current.signs[2])
    await click(current.signs[0])
    await selected(current.signs[0])
    await save(() => press('ArrowRight'), ['', raised, 'Dm7', 'G7'])
    await selected(current.signs[1])
    assert.deepEqual((await playback(await source())).midi, midi)
    await click(current.text)
    await selected(current.text)
    await press('Enter')
    assert.equal(await modal.locator('#staffText').inputValue(), 'dolce')
    await press('Escape')
    await modal.waitFor({ state: 'hidden' })
    await save(undo, onRest)
    await save(undo, transposed)
    await save(undo, progression)
    // The G7 deletion is undone before the transposition. Undo must follow
    // the active history branch back through the earlier entries.
    await save(undo, pair)
    await save(undo, [first])
    await save(redo, pair)
    await save(redo, progression)

    // Keep typing while the native engraving and the project saves are
    // still pending. Every Space must target the next written event once.
    await click(current.head)
    await press(mod + 'k')
    await field(first, 0)
    await save(async () => {
      await page.keyboard.type('F7 Bbmaj7 A7')
      await press('Enter')
    }, ['F7', 'Bbmaj7', 'A7', 'G7'])
    await selected(current.signs[2])
    await save(undo, ['F7', 'Bbmaj7', '', 'G7'])
    assert.deepEqual((await playback(await source())).midi, midi)
    assert.deepEqual(errors, [])
  })
