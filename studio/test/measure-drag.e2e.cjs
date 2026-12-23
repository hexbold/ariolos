'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { makeIndex } = require('../renderer/notation.js')

const measures = [
  ["g'4 a'4 b'4 c''4", 'c1'], ['R1', 'R1'], ['R1', 'R1'],
  ["e'2 f'2", 'd4 e4 f4 g4'], ['R1', 'R1'], ['R1', 'R1'],
]
const initial = emptyScore('piano', 'Measure drag')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', measures.map(([up, low], i) =>
    'upper.' + (i + 1) + ' = { ' + up + ' }\nlower.' + (i + 1) + ' = { ' + low + ' }').join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => measures.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))

const bars = (start, end, rows = ['upper', 'lower']) =>
  rows.flatMap(row => Array.from({ length: end - start + 1 }, (_, i) => row + '.' + (start + i))).sort()

test('measures · drag through both piano staves at zoom, release on a note and cancel without changing the selection',
  { timeout: 60000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-measure-drag-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Measure drag'), initial)
    const index = makeIndex({ ...await engrave(initial), summary: await inspect(initial) }, await listEvents(initial))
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
    const svg = await image.getAttribute('src')
    const history = await listHistory(doc.directory)
    const time = (await fs.stat(doc.path, { bigint: true })).mtimeNs
    async function unchanged() {
      assert.equal(await fs.readFile(doc.path, 'utf8'), initial)
      assert.equal((await fs.stat(doc.path, { bigint: true })).mtimeNs, time)
      assert.deepEqual(await listHistory(doc.directory), history)
      assert.equal(await image.getAttribute('src'), svg)
      assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
      assert.ok(await page.locator('#editFeedback').isHidden())
      assert.deepEqual(errors, [])
    }

    // Measure both the staff space and the note endpoints in the native
    // engraving. Re-read the on-screen paper after every zoom or scroll.
    async function point(id, note) {
      const rect = await image.boundingBox()
      const { box, staff } = index.barCells.get(id)
      const a = note == null ? null : index.byID.get('n:' + id + ':' + note).heads[0]
      return [
        rect.x + (a ? a.left + a.width / 2 : box.left + box.width * .2) * rect.width,
        rect.y + (a ? a.top + a.height / 2 : staff.y + 2 * staff.space) * rect.height,
      ]
    }
    async function start(id) {
      await page.mouse.move(...await point(id))
      const [row, bar] = id.split('.')
      await page.locator('.measureHover[data-stream=' + row + '][data-bar="' + bar + '"]').waitFor()
      await page.mouse.down()
    }
    const move = async (id, note) => page.mouse.move(...await point(id, note), { steps: 6 })
    async function state(selection, draft = []) {
      const actual = await page.evaluate(async () => {
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))
        function cells(selector) {
          return [...document.querySelectorAll(selector)].map(node => {
            const r = node.getBoundingClientRect()
            return r.width && r.height ? node.dataset.stream + '.' + node.dataset.bar : 'invisible'
          }).sort()
        }
        return {
          note: document.querySelector('.noteRing')?.dataset.anchor ?? null,
          bands: cells('.measureBand'), draft: cells('.measureDraft'),
          tools: !document.querySelector('#measureTools').hidden,
        }
      })
      const range = Array.isArray(selection)
      assert.deepEqual(actual, {
        note: range ? null : selection, bands: range ? selection : [], draft, tools: range,
      })
    }
    async function zoom(percent) {
      await page.locator('#zoomPreset').selectOption(String(percent))
      await page.locator('#pages .bar').nth(2).evaluate(el => el.scrollIntoView({ block: 'center', inline: 'center' }))
      assert.equal(await page.locator('#scale').textContent(), percent + '%')
    }
    await page.locator('#editToggle').click()
    await page.locator('.noteRing').waitFor()
    await zoom(125)
    const original = 'n:upper.1:1/h0'
    await page.mouse.click(...await point('upper.1', 1))
    await state(original)
    await start('upper.2')
    await move('upper.3')
    await state(original, bars(2, 3, ['upper']))
    await move('lower.4', 2)
    const forward = bars(2, 4)
    await state(original, forward)
    await page.mouse.up()
    await state(forward)
    await unchanged()

    await zoom(150)
    await start('lower.5')
    await move('upper.1', 2)
    const backward = bars(1, 5)
    await state(forward, backward)
    await page.mouse.up()
    await state(backward)
    await unchanged()

    // Escape keeps the prior block even when the pointer is released over
    // a printed head later. The next ordinary click must still work.
    await start('upper.3')
    await move('lower.4', 1)
    await state(backward, bars(3, 4))
    await page.keyboard.press('Escape')
    await state(backward)
    await page.mouse.up()
    await state(backward)
    await page.mouse.click(...await point('lower.4', 1))
    await state('n:lower.4:1/h0')
    await unchanged()

    // Hide the endpoint beyond the right edge. Hold the mouse still at the
    // edge until the target is on screen, then move to the actual notehead.
    await zoom(400)
    const view = page.locator('#pages')
    const edge = await view.evaluate(el => el.getBoundingClientRect().right)
    const [x] = await point('lower.4', 3)
    await view.evaluate((el, dx) => { el.scrollLeft += dx }, x - edge - 100)
    const [target, y] = await point('lower.4', 3)
    assert.ok(target > edge)
    const left = await view.evaluate(el => el.scrollLeft)
    await start('upper.2')
    await page.mouse.move(edge - 10, y)
    await page.waitForFunction(left => document.querySelector('#pages').scrollLeft > left + 180, left)
    await page.mouse.move(edge - 80, y)
    await move('lower.4', 3)
    await state('n:lower.4:1/h0', forward)
    await page.mouse.up()
    await state(forward)
    await unchanged()
  })
