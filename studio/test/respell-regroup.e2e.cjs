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

const sharps = "cs'4 ds'4 e'4 fs'4"
const flats = "df'4 ef'4 e'4 gf'4"
const initial = emptyScore('empty', 'Respell and group rests')
  .replace('melody.1 = { R1 }', 'melody.1 = { ' + sharps + " }\nmelody.2 = { r8 r8 r8 r8 c'8 d'8 e'8 f'8 }")
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const grouped = initial.replace('r8 r8 r8 r8', 'r2')

test('passages · respell with J, regroup rests with Shift Enter and retain the selection through undo',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-respell-regroup-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Passages'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const { midi } = await playback(initial)
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(12500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    const modal = page.locator('#modal')
    const image = page.locator('#pages .paper > img')
    const feedback = page.locator('#editFeedback')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const ring = id => page.locator('.noteRing[data-anchor="' + id + '"]').waitFor()
    async function selected(bar, count) {
      await ring('n:melody.' + bar + ':' + (count - 1) + '/h0')
      await page.locator('#phraseTools').waitFor()
      await page.locator('#pages .phraseBand').waitFor()
      assert.match(await page.textContent('#phraseName'),
        new RegExp('^(Takt|Bar) ' + bar + ' · ' + count + ' (Positionen|positions)$'))
    }
    async function preview(bar) {
      const original = await source()
      await click('#passagePreview')
      await page.locator('#modal.rebarPreview').waitFor()
      const images = []
      for (const id of ['#rebarBefore', '#rebarAfter']) {
        const figure = modal.locator(id)
        assert.match(await figure.locator('figcaption').textContent(), new RegExp('(Takt|Bar) ' + bar + '$'))
        await figure.locator('img').evaluate(img => img.decode())
        images.push(await figure.locator('.rebarClip').screenshot())
      }
      assert.ok(!images[0].equals(images[1]), 'Preview must show a visible change in the selected bar')
      assert.ok(await modal.locator('#rebarApply').isEnabled())
      assert.equal(await source(), original)
    }
    async function save(button, expected) {
      const former = await image.getAttribute('src')
      await click(button)
      await modal.waitFor({ state: 'hidden' })
      await page.waitForFunction(previous => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
            document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'))
      }, former)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const actual = await source()
      assert.equal(actual, expected)
      assert.deepEqual((await check(actual)).errors, [])
      assert.deepEqual((await playback(actual)).midi, midi)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await click('#editToggle')
    await ring('n:melody.1:0/h0')
    for (let i = 0; i < 3; i++) await press('Shift+ArrowRight')
    await selected(1, 4)
    for (const [mode, expected] of [['flats', initial.replace(sharps, flats)], ['sharps', initial]]) {
      await press('j')
      await modal.locator('[data-passage=respell][aria-pressed=true]').waitFor()
      const choice = modal.locator('#setting-spelling')
      await choice.selectOption(mode)
      await preview(1)
      if (mode === 'flats') {
        await click('#rebarBack')
        assert.equal(await choice.inputValue(), mode)
        await preview(1)
      }
      await save('#rebarApply', expected)
      await selected(1, 4)
    }

    await press('ArrowRight')
    await ring('n:melody.2:0')
    for (let i = 0; i < 7; i++) await press('Shift+ArrowRight')
    await selected(2, 8)
    await press('Shift+Enter')
    await click('[data-passage=regroupRests]')
    assert.equal(await modal.locator('[data-passage=regroupRests]').getAttribute('aria-pressed'), 'true')
    await preview(2)
    await save('#rebarApply', grouped)
    await selected(2, 5)
    const { pages } = await engrave(await source())
    assert.deepEqual(pages[0].anchors.filter(a => a.role === 'rest').map(a => a.a), ['n:melody.2:0'])
    await save('[data-cmd=undo]:enabled', initial)
    await selected(2, 8)
    await save('[data-cmd=redo]:enabled', grouped)
    await selected(2, 5)
    await save('[data-cmd=undo]:enabled', initial)
    await selected(2, 8)
    assert.deepEqual(errors, [])
  })
