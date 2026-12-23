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
const { instrumentAnchors } = require('../renderer/credits.js')

const { checkLayout } = require('./check-editor-layout.cjs')
const { readEnsemble } = require('../ensemble.cjs')
const initial = emptyScore('piano', 'Duo').replace('upper.1 = { R1 }', "upper.1 = { c'2 d'2 }")

test('ensemble · move piano above flute, preview, cancel, write on new staff and protect occupied piano',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-ensemble-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    assert.deepEqual((await check(initial)).errors, [])
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Ensemble'), initial)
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
    const image = page.locator("#pages .paper > img").first()
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const tool = id => click('[data-tool=' + id + ']')
    const feedback = page.locator('#editFeedback')
    const preview = page.locator('#modal.rebarPreview')
    async function layout() {
      await checkLayout(page)
      await click('#lang')
      await checkLayout(page)
      await click('#lang')
      await page.locator('#pages').focus()
    }
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)

    async function save(change, expected) {
      const previous = await image.getAttribute('src')
      await change()
      await page.waitForFunction(src => document.querySelector('#pages .paper > img')?.getAttribute('src') !== src &&
        document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'), previous)
      const actual = await source()
      assert.deepEqual((await check(actual)).errors, [])
      if (typeof expected === 'string') assert.equal(actual, expected)
      else assert.match(actual, expected)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      return actual
    }
    const undo = text => save(() => click('[data-cmd=undo]:enabled'), text)
    const apply = text => save(() => click('#rebarApply'), text)
    async function beforeAfter() {
      await preview.waitFor()
      await page.waitForFunction(() => ['rebarBefore', 'rebarAfter'].every(id =>
        document.querySelector('#' + id + ' img')?.naturalWidth > 0))
      assert.ok(await page.locator('#rebarApply').isEnabled())
    }
    t.after(async () => { if (errors.length) console.log('renderer errors', errors) })

    const open = () => tool('ensemble')
    const pick = id => click('#ensembleParts [data-id=' + id + ']')
    const field = (id, value) => page.locator('#ensemble' + id).fill(value)
    const ring = id => page.locator('.noteRing[data-anchor="' + id + '"]').waitFor()
    const previewParts = async () => { await click('#ensemblePreview'); await beforeAfter() }
    const label = () => page.locator('#ensembleName').inputValue()
    const flute = async () => {
      await field('Search', 'Floete')
      await click('#ensembleCatalog [data-instrument=flute]')
      await field('Name', 'Flöte')
      await field('Short', 'Fl.')
      await click('#ensembleUp')
    }
    async function printed(text, stream) {
      const [{ pages }, summary] = await Promise.all([engrave(text), inspect(text)])
      const anchor = instrumentAnchors(pages[0].svg, summary).find(a => a.stream === stream)
      assert.ok(anchor)
      const point = await image.evaluate((img, a) => {
        const r = img.getBoundingClientRect()
        return [r.left + r.width * (a.left + a.width / 2), r.top + r.height * (a.top + a.height / 2)]
      }, anchor)
      await page.mouse.move(...point)
      await page.locator('.noteHover[data-instrument="' + stream + '"]').waitFor()
      await page.mouse.click(...point)
      await page.locator('#ensembleParts [aria-selected=true][data-id="' + stream + '"]').waitFor()
    }
    await printed(initial, 'upper')
    await click('#ensembleCancel')
    await click('#editToggle')
    await ring('n:upper.1:0/h0')
    await layout()
    await open()
    await flute()
    await pick('upper')
    await click('#ensembleUp')
    await previewParts()
    assert.equal(await source(), initial)
    await click('#rebarBack')
    assert.equal(await label(), 'Piano')
    await click('#ensembleParts [data-instrument=flute]')
    assert.equal(await label(), 'Flöte')
    await click('#ensembleJoin')
    await previewParts()
    await click('#rebarCancel')
    assert.equal(await source(), initial)
    await page.locator('#pages').focus()
    await press('Shift+i')
    await flute()
    await previewParts()
    const duo = await apply(/flutePart\.1 = \{ R1 \}/)
    await ring('n:flutePart.1:0')
    assert.deepEqual((await readEnsemble(duo)).map(p => [p.id, p.name]), [['flutePart', 'Flöte'], ['upper', 'Piano']])
    await save(async () => { await press('n'); await press('5'); await press('c') }, /flutePart\.1 = \{ c'4 /)
    await undo(duo)
    await ring('n:flutePart.1:0')
    await press('Escape')
    await printed(duo, 'upper')
    await click('#ensembleRemove')
    await click('#ensemblePreview')
    await page.locator('.ensembleActions .errorText').waitFor()
    assert.equal(await source(), duo)
    await click('#ensembleRestore')
    assert.equal(await label(), 'Piano')
    await pick('flutePart')
    await click('#ensembleRemove')
    await previewParts()
    await apply(initial)
    await undo(duo)
    await undo(initial)
    await ring('n:upper.1:0/h0')
    assert.deepEqual(errors, [])
  })
