'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { editEnsemble } = require('../ensemble.cjs')
const { check } = require('../engine.cjs')

// Bar 25 falls on different pages in the full score and the flute part.
async function duo() {
  const { source } = await editEnsemble(emptyScore('piano', 'Duo'), {
    action: 'ensemble', parts: [{ id: 'upper' }, { instrument: 'flute', name: 'Flöte' }],
  })
  const bars = Array.from({ length: 48 }, (_, i) => i + 1)
  const melody = "d''16 f''16 e''16 g''16 f''16 a''16 g''16 b''16 a''16 g''16 f''16 e''16 d''16 c''16 b'16 a'16"
  return source
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }\nflutePart.1 = { R1 }', bars.map(n =>
      "upper." + n + " = { a'4 g'4 f'4 e'4 }\nlower." + n + " = { d2 c2 }\nflutePart." + n + ' = { ' + melody + ' }'
    ).join('\n'))
    .replace(/\\(upper|lower|flutePart)\.1 \|/g, (_, stream) => bars.map(n => '\\' + stream + '.' + n + ' |').join(' '))
}

test('part navigation · keep the musical location, range anchor and zoom when reading differently paginated parts',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-part-navigation-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const initial = await duo()
    assert.deepEqual((await check(initial)).errors, [])
    const doc = await createProject(path.join(run, 'Duo'), initial)
    const snapshot = async () => ({
      source: await fs.readFile(doc.path, 'utf8'),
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
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const bar = n => page.locator('#pages .bar[data-index="' + (n - 1) + '"]')
    const image = page.locator('#pages .paper > img').first()
    const zoom = page.locator('#zoomPreset')
    const flute = 'flutePart'
    async function ready(id, previous) {
      await page.waitForFunction(({ id, previous }) => {
        const img = document.querySelector('#pages .paper > img')
        return document.querySelector('#scoreView').dataset.partId === id &&
          document.querySelector('#status[data-state=ready]') && img?.naturalWidth > 0 &&
          img.getAttribute('src') !== previous && document.querySelector('#busy').hidden
      }, { id, previous })
      assert.equal(await page.locator('#partView').getAttribute('data-part'), id)
      assert.equal(await page.locator('#editToggle').getAttribute('aria-pressed'), 'false')
      assert.equal(await page.locator('#pages .bar').count(), 48)
      assert.ok(await page.locator('#pages .paper').count() > 1)
    }
    await ready('')
    const before = await snapshot()
    assert.equal(before.source, initial)
    await zoom.selectOption('150')
    const width = (await image.boundingBox()).width
    async function jump(n) {
      await press('ControlOrMeta+g')
      await page.locator('#navigateQuery').fill(String(n))
      await press('Enter')
      await page.locator('#modal').waitFor({ state: 'hidden' })
      await bar(n).and(page.locator('.chosen')).waitFor()
    }
    async function position(selection) {
      assert.equal(await zoom.inputValue(), '150')
      assert.equal(await page.locator('#scale').innerText(), '150%')
      assert.ok(Math.abs((await image.boundingBox()).width - width) < 1)
      const selected = await page.locator('#pages .bar.chosen').evaluateAll(nodes => nodes.map(n => +n.dataset.index + 1))
      assert.deepEqual(selected, selection)
      assert.equal(await page.locator('#selection').isVisible(), selection.length > 0)
      if (selection.length) assert.ok((await page.locator('#range').innerText()).endsWith(selection.join('–')))
      // Check clipping without scrolling the target into view as a side effect.
      const visible = await bar(25).evaluate(el => {
        const view = document.querySelector('#pages').getBoundingClientRect()
        const r = el.getBoundingClientRect()
        return r.left >= view.left - 1 && r.right <= view.right + 1 &&
          r.top >= view.top - 1 && r.bottom <= view.bottom + 1 &&
          Math.abs(r.top + r.height / 2 - view.top - view.height / 2) < 3
      })
      assert.ok(visible, 'Bar 25 must be visible and vertically centered')
      assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
      assert.deepEqual(await snapshot(), before)
      assert.deepEqual(errors, [])
      return bar(25).evaluate(el => [...document.querySelectorAll('#pages .paper')].indexOf(el.closest('.paper')))
    }
    async function choose(id, selection) {
      const previous = await image.getAttribute('src')
      await click('#partView')
      await page.locator('#modal.partSwitcher').waitFor()
      await click(id ? '#partList button[data-part="' + id + '"]' : '#partFullScore[data-part=""]')
      await ready(id, previous)
      return position(selection)
    }

    await jump(25)
    const fullPage = await position([25])
    assert.notEqual(await choose(flute, [25]), fullPage)
    assert.equal(await choose('', [25]), fullPage)

    // After extending backwards, crossing the anchor must yield 25–26:
    // the switch kept the fixed end of the range.
    await bar(24).click({ modifiers: ['Shift'] })
    await position([24, 25])
    await choose(flute, [24, 25])
    await bar(26).click({ modifiers: ['Shift'] })
    await position([25, 26])
    await choose('', [25, 26])
    await bar(24).click({ modifiers: ['Shift'] })
    await position([24, 25])

    // Leave the last explicit jump at bar one. Scroll to bar 25 by hand,
    // without setting a selection or moving the playback position there.
    await jump(1)
    await press('Escape')
    await page.locator('#selection').waitFor({ state: 'hidden' })
    const view = await page.locator('#pages').boundingBox()
    const target = await bar(25).boundingBox()
    const x = view.x + view.width / 2, y = view.y + view.height / 2
    await page.mouse.move(x, y)
    await page.mouse.wheel(target.x + target.width / 2 - x, target.y + target.height / 2 - y)
    await page.waitForFunction(() => {
      const v = document.querySelector('#pages').getBoundingClientRect()
      const b = document.querySelector('.bar[data-index="24"]').getBoundingClientRect()
      return Math.abs(b.x + b.width / 2 - v.x - v.width / 2) < 3 && Math.abs(b.y + b.height / 2 - v.y - v.height / 2) < 3
    })
    await position([])
    await choose(flute, [])
    await choose('', [])
  })
