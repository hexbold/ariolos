'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { makeIndex } = require('../renderer/notation.js')

const initial = emptyScore('empty', 'Overlapping curves').replace('R1', "c'4( \\( d'4 e'4 f'4\\) )")
const shorter = initial.replace("e'4 f'4\\)", "e'4\\) f'4")
const legatoOnly = initial.replace('\\(', '').replace('\\)', '')
const midpoint = mark => mark.curve[Math.floor(mark.curve.length / 2)]

test('slurs · choose between overlapping arcs at 67% and directly select the legato slur at 400%',
  { timeout: 60000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-slurs-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Slurs'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await source(),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
      history: await listHistory(doc.directory),
    })
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(12500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const image = page.locator('#pages .paper > img')
    const menu = page.locator('#modal.selectionMenu')
    const box = page.locator('#pages .markBox')
    const grips = page.locator('#pages .spanGrip')
    const press = key => page.keyboard.press(key)
    const undo = text => save(() => page.locator('[data-cmd=undo]:enabled').click(), text)
    async function curves(text) {
      const [layout, summary, events] = await Promise.all([engrave(text), inspect(text), listEvents(text)])
      const index = makeIndex({ ...layout, summary }, events)
      const marks = index.marks[0].filter(m => m.role === 'slur' || m.role === 'phraseSlur')
      assert.deepEqual(marks.map(m => [m.role, m.last.index]).sort(), text === legatoOnly
        ? [['slur', 3]] : [['phraseSlur', text === shorter ? 2 : 3], ['slur', 3]])
      assert.ok(marks.every(m => m.editable && m.curve.length))
      return Object.fromEntries(marks.map(m => [m.role, m]))
    }
    async function zoom(percent) {
      await page.locator('#zoomPreset').selectOption(String(percent))
      await page.locator('#pages .bar').evaluate(el => el.scrollIntoView({ block: 'center', inline: 'center' }))
      assert.equal(await page.locator('#scale').textContent(), percent + '%')
      return image.boundingBox()
    }
    async function selected(mark) {
      await page.locator('#markTools').waitFor()
      await box.waitFor()
      assert.ok(await menu.isHidden())
      assert.deepEqual(await grips.evaluateAll(nodes => nodes.map(n => n.dataset.edge).sort()), ['end', 'start'])
      assert.match(await page.locator('#markName').innerText(),
        mark.role === 'phraseSlur' ? /^(Phrasing slur|Phrasierungsbogen) · / : /^(Slur|Legatobogen) · /)
      const a = mark.anchor, rect = await image.boundingBox(), bounds = await box.boundingBox()
      assert.ok(Math.hypot(
        bounds.x + bounds.width / 2 - rect.x - (a.left + a.width / 2) * rect.width,
        bounds.y + bounds.height / 2 - rect.y - (a.top + a.height / 2) * rect.height
      ) < 1, a.a)
      const trace = await box.evaluate(node => getComputedStyle(node, '::before').clipPath)
      assert.match(trace, /^polygon\(/)
      for (const [edge, i] of [['start', 0], ['end', -1]]) {
        const [u, v] = mark.curve.at(i)
        const handle = await box.locator('[data-edge=' + edge + ']').boundingBox()
        assert.ok(Math.hypot(handle.x + handle.width / 2 - rect.x - u * rect.width,
          handle.y + handle.height / 2 - rect.y - v * rect.height) < 1, edge)
      }
    }
    async function save(change, expected) {
      const previous = await image.getAttribute('src')
      await change()
      await page.waitForFunction(src => document.querySelector('#pages .paper > img')?.getAttribute('src') !== src &&
        document.querySelector('#pages .paper > img').naturalWidth > 0 &&
        document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'), previous)
      assert.ok(await page.locator('#editFeedback').isHidden())
      const actual = await source()
      assert.equal(actual, expected)
      assert.deepEqual((await check(actual)).errors, [])
      return curves(actual)
    }

    await page.locator('#editToggle').click()
    await page.locator('.noteRing').waitFor()
    const before = await snapshot()
    const { slur, phraseSlur } = await curves(initial)
    const [a, b] = [midpoint(slur), midpoint(phraseSlur)]
    const small = await zoom(67)
    assert.ok(Math.abs(a[1] - b[1]) * small.height < 3)
    // Click halfway between the actual curves, without a modifier key.
    await page.mouse.click(small.x + (a[0] + b[0]) * small.width / 2, small.y + (a[1] + b[1]) * small.height / 2)
    await menu.waitFor()
    const option = menu.locator('[data-kind=phraseSlur]')
    await option.hover()
    const preview = page.locator('#pages .selectionPreview.curveTrace')
    assert.match(await preview.evaluate(node => getComputedStyle(node, '::before').clipPath), /^polygon\(/)
    assert.match(await menu.locator('.positionLabel').innerText(), /→ (Zählzeit|Beat) 4/)
    assert.equal(await menu.locator('[data-kind=slur]').count(), 1)
    assert.equal(await menu.locator('[data-kind=phraseSlur]').count(), 1)
    await menu.locator('[data-kind=phraseSlur]').click()
    await selected(phraseSlur)
    assert.deepEqual(await snapshot(), before)
    const shortened = await save(() => press('ArrowLeft'), shorter)
    await selected(shortened.phraseSlur)
    await save(() => press('Backspace'), legatoOnly)
    assert.equal(await grips.count(), 0)
    await undo(shorter)
    const restored = await undo(initial)

    const after = await snapshot()
    const large = await zoom(400)
    const [x, y] = midpoint(restored.slur)
    assert.ok(Math.abs(y - midpoint(restored.phraseSlur)[1]) * large.height > 10)
    await page.mouse.click(large.x + x * large.width, large.y + y * large.height)
    await selected(restored.slur)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.deepEqual(await snapshot(), after)
    assert.deepEqual(errors, [])
  })
