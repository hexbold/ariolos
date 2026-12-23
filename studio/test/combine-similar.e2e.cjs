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
const { check, engrave } = require('../engine.cjs')
const { checkLayout } = require('./check-editor-layout.cjs')

async function duo() {
  const { source } = await editEnsemble(emptyScore('piano', 'Duo'), {
    action: 'ensemble', parts: [{ id: 'upper' }, { instrument: 'flute', name: 'Flöte' }],
  })
  return source
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }\nflutePart.1 = { R1 }', [
      "upper.1 = { c'4\\p d'4-. e'2 } % Piano",
      "lower.1 = { c2 c'2 }",
      "flutePart.1 = { g'4 d'4\\f c'2 }",
      "upper.2 = { e'4\\f c'4 f'2 }",
      "lower.2 = { g,2\\p a,2 }",
      "flutePart.2 = { d'2 a'4\\p g'4 } % Flöte",
    ].join('\n'))
    .replace(/\\(upper|lower|flutePart)\.1 \|/g, (_, s) => '\\' + s + '.1 | \\' + s + '.2 |')
}

test('similar · combine checked notes and dynamics across parts, subtract, preview and undo each batch once',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-combine-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const initial = await duo()
    const doc = await createProject(path.join(run, 'Duo'), initial)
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
    const dialog = page.locator('#modal.similarDialog')
    const matches = dialog.locator('.similarRow input')
    const click = selector => page.locator(selector).click()
    const choose = (key, value) => dialog.locator('#setting-' + key).selectOption(value)
    const scope = value => choose('scope', value)
    const filter = value => choose('similarValue', value)
    const language = () => page.locator('html').getAttribute('lang')
    async function open(id, selected) {
      const a = printed.anchors.find(item => item.a === id)
      assert.ok(a, id)
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (a.left + a.width / 2) * rect.width, rect.y + (a.top + a.height / 2) * rect.height)
      await page.locator(selected).waitFor()
      await checkLayout(page)
      await page.keyboard.press('ControlOrMeta+f')
      await dialog.waitFor()
    }
    async function rows(total, checked = total) {
      assert.equal(await matches.count(), total)
      assert.equal(await dialog.locator('.similarRow input:checked').count(), checked)
      assert.ok(await dialog.evaluate(el => {
        const r = el.getBoundingClientRect()
        return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight &&
          el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1 &&
          [...el.querySelectorAll('button')].every(b => b.scrollWidth <= b.clientWidth + 1) &&
          [...el.querySelectorAll('.settingControls button, .similarCombine button')].every(b => {
            const box = b.getBoundingClientRect()
            return !box.height || (box.top >= r.top && box.bottom <= r.bottom)
          })
      }))
    }
    async function pianoRows() {
      await rows(4)
      const [upper, lower] = await language() === 'de' ? ['Piano oben', 'Piano unten'] : ['Piano upper', 'Piano lower']
      const labels = await dialog.locator('.similarRow label').allInnerTexts()
      assert.deepEqual(labels.map(text => text.split(' · ')[0]), [upper, lower, 'Flöte', upper])
    }
    async function save(button, expected) {
      const previous = await image.getAttribute('src')
      await click(button)
      await page.waitForFunction(src => document.querySelector('#pages .paper > img')?.getAttribute('src') !== src &&
        document.querySelector('#pages .paper > img').naturalWidth > 0 &&
        document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'), previous)
      const actual = await source()
      assert.equal(actual, expected)
      assert.deepEqual((await check(actual)).errors, [])
      assert.ok(await page.locator('#editFeedback').isHidden())
    }
    async function preview(before) {
      await click('#similarPreview')
      await page.locator('#modal.rebarPreview').waitFor()
      await page.waitForFunction(() => ['rebarBefore', 'rebarAfter'].every(id =>
        document.querySelector('#' + id + ' img')?.naturalWidth > 0))
      assert.deepEqual(await snapshot(), before)
    }
    async function applyAndUndo(expected) {
      await save('#rebarApply', expected)
      await save('[data-cmd=undo]:enabled', initial)
      assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    }

    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    const firstLanguage = await language()
    const before = await snapshot()
    await open('n:upper.1:0/h0', '.noteRing[data-anchor="n:upper.1:0/h0"]')
    await pianoRows()
    await click('#similarAdd')
    await rows(0)
    assert.ok(await dialog.locator('#similarConfirm').isDisabled())
    await scope('part:1')
    await filter("pitch:d'")
    await rows(2)
    await page.keyboard.press('Escape')
    await rows(4)
    assert.equal(await dialog.locator('#setting-scope').inputValue(), 'score')
    assert.equal(await dialog.locator('#setting-similarValue').inputValue(), 'exact')
    await scope('part:0')
    await rows(3)
    await matches.nth(1).uncheck() // leave the lower piano staff alone
    await click('#similarAdd')
    await scope('part:0')
    await filter('exact')
    await rows(1) // only the unchecked C remains eligible
    await click('#similarBack')
    await rows(3, 2)
    assert.ok(!await matches.nth(1).isChecked())
    await click('#similarAdd')
    await scope('part:1')
    await filter("pitch:d'")
    await rows(2)
    await click('#similarConfirm')
    await rows(4)
    await click('#similarSubtract')
    await scope('score')
    await filter('exact')
    await rows(2) // the other Cs were never included
    await matches.first().uncheck()
    await click('#similarConfirm')
    await rows(3)
    await choose('replacement', 'mark:->')
    await preview(before)
    assert.match(await page.locator('.rebarInfo').innerText(), /3 × (Akzent|Accent)/)
    await click('#rebarBack')
    assert.equal(await dialog.locator('#setting-replacement').inputValue(), 'mark:->')
    await choose('replacement', '1')
    await preview(before)
    await click('#rebarBack')
    await rows(3)
    await preview(before)
    await applyAndUndo(initial.replace("c'4\\p", "cs'4\\p").replace("d'4\\f", "ds'4\\f").replace("d'2 a'4", "ds'2 a'4"))

    await click('#lang')
    assert.notEqual(await language(), firstLanguage)
    const restored = await snapshot()
    await open('n:upper.1:0/h0', '.noteRing[data-anchor="n:upper.1:0/h0"]')
    await pianoRows()
    await page.check('#sameDuration')
    await rows(2)
    await click('#similarAdd')
    await scope('part:1')
    await filter("pitch:d'")
    await rows(1)
    await click('#similarConfirm')
    await rows(3)
    await click('#similarReset')
    assert.ok(!await page.locator('#sameDuration').isChecked())
    assert.equal(await dialog.locator('#setting-scope').inputValue(), 'score')
    assert.equal(await dialog.locator('#setting-similarValue').inputValue(), 'exact')
    await pianoRows()
    await filter("pitch:d'")
    await rows(3)
    await choose('replacement', 'mark:-.')
    await preview(restored)
    assert.match(await page.locator('.rebarInfo').innerText(), /2 × Staccato/)
    await applyAndUndo(initial.replace("d'4\\f", "d'4-.\\f").replace("d'2 a'4", "d'2-. a'4"))
    await dialog.waitFor({ state: 'hidden' })
    const afterArticulation = await snapshot()
    await open('n:upper.1:0/m0', '#markTools')
    await rows(3)
    await scope('part:0')
    await rows(2)
    await click('#similarAdd')
    await scope('part:1')
    await filter('f')
    await rows(1)
    await click('#similarConfirm')
    await rows(3)
    await click('#similarReset')
    assert.equal(await dialog.locator('#setting-scope').inputValue(), 'score')
    assert.equal(await dialog.locator('#setting-similarValue').inputValue(), 'p')
    await rows(3)
    await scope('part:0')
    await filter('p')
    await rows(2)
    await click('#similarAdd')
    await scope('part:1')
    await filter('f')
    await click('#similarConfirm')
    await rows(3)
    await click('#similarSubtract')
    await scope('bar')
    await filter('p')
    await rows(1)
    await click('#similarConfirm')
    await rows(2)
    const printedValues = await dialog.locator('.similarRow label').allInnerTexts()
    assert.deepEqual(printedValues.map(text => text.split(' · ')[0]), ['f', 'p'])
    await choose('replacement', 'mf')
    await preview(afterArticulation)
    await applyAndUndo(initial.replace("d'4\\f", "d'4\\mf").replace('g,2\\p', 'g,2\\mf'))
    assert.deepEqual(errors, [])
  })
