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

const initial = emptyScore('empty', 'Changes')
  .replace('melody.1 = { R1 }', "melody.1 = { c'4 d'4 e'4 f'4 }\nmelody.2 = { g4 a4 b4 c'4 }")
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const atBarTwo = instructions => initial.replace('\\melody.2 |', instructions + ' \\melody.2 |')
const andante = '\\tempo "Andante" 4 = 84'
const flats = andante + ' \\key bf \\major'
const all = flats + ' \\clef bass'
const faster = all.replace('"Andante" 4 = 84', '"Più mosso" 4 = 108')
const sharps = faster.replace('\\key bf', '\\key d')
const alto = sharps.replace('\\clef bass', '\\clef alto')

test('changes · add three changes in bar two, edit each printed sign with Enter and delete the local tempo',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-changes-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Changes'), initial)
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
    const ring = page.locator('#pages .noteRing[data-anchor="n:melody.2:0/h0"]')
    const box = page.locator('#pages .markBox')
    const grips = page.locator('#pages .spanGrip')
    const feedback = page.locator('#editFeedback')
    const modal = page.locator('#modal')
    const tab = role => modal.locator('[data-change="' + role + '"]')
    const field = name => modal.locator('#setting-local' + name)
    const submit = modal.locator('.settingControls button[type=submit]')
    const { makeIndex } = await import('../renderer/notation.js')
    const summary = await inspect(initial)

    // Tempo text and key glyphs change the spacing. Recompute click
    // positions from the actual engraving after every successful edit.
    async function geometry() {
      const current = await source()
      const [layout, events] = await Promise.all([engrave(current), listEvents(current)])
      const index = makeIndex({ ...layout, summary }, events)
      const note = index.byID.get('n:melody.2:0')
      return {
        head: note.heads[0],
        signs: index.marks[0].filter(m => m.event === note && m.signature),
      }
    }
    async function center(anchor) {
      const rect = await image.boundingBox()
      return [rect.x + (anchor.left + anchor.width / 2) * rect.width,
        rect.y + (anchor.top + anchor.height / 2) * rect.height]
    }
    async function click(anchor) {
      await page.locator('#pages .bar').nth(1).scrollIntoViewIfNeeded()
      await page.mouse.click(...await center(anchor))
    }
    async function selectSign(role, alreadySelected = false) {
      const { signs } = await geometry()
      const mark = signs.find(m => m.role === role)
      assert.ok(mark?.editable && mark.removable, 'Expected editable ' + role + ' in bar 2')
      if (!alreadySelected) await click(mark.anchor)
      await page.locator('[data-tool=changeSignature]').waitFor()
      await box.waitFor()
      const rect = await box.boundingBox()
      const [x, y] = await center(mark.anchor)
      assert.ok(Math.hypot(rect.x + rect.width / 2 - x, rect.y + rect.height / 2 - y) < 2,
        'Expected selection at ' + mark.anchor.a)
      assert.equal(await grips.count(), 0)
    }
    async function open(role, fromSign = false) {
      if (fromSign) {
        await selectSign(role)
        await page.keyboard.press('Enter')
      } else {
        await ring.waitFor()
        await page.locator('[data-tool=changes]').click()
        await tab(role).click()
      }
      await modal.waitFor()
      assert.equal(await tab(role).getAttribute('aria-pressed'), 'true')
      assert.match(await page.locator('#modalTitle').innerText(), /\b2\b/)
      await field({ tempo: 'Tempo', keyChange: 'Key', clef: 'Clef' }[role]).waitFor()
    }
    async function save(expected, gesture = () => submit.click()) {
      const previous = await image.getAttribute('src')
      await gesture()
      await modal.waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            !document.querySelector('#editStrip[aria-busy=true]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), atBarTwo(expected))
      assert.equal(await grips.count(), 0)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await click((await geometry()).head)
    await open('tempo')
    assert.equal(await field('Tempo').inputValue(), '96')
    await field('Tempo').fill('84')
    await field('TempoLabel').fill('Andante')
    await save(andante)
    await open('keyChange')
    assert.equal(await field('Key').inputValue(), 'c/major')
    await field('Key').selectOption('bf/major')
    await save(flats)
    await open('clef')
    assert.equal(await field('Clef').inputValue(), 'treble')
    await field('Clef').selectOption('bass')
    await save(all)

    await open('tempo', true)
    assert.equal(await field('Tempo').inputValue(), '84')
    assert.equal(await field('TempoLabel').inputValue(), 'Andante')
    await field('TempoLabel').fill('Più mosso')
    await field('Tempo').fill('108')
    await save(faster)
    await selectSign('tempo', true)
    await open('keyChange', true)
    assert.equal(await field('Key').inputValue(), 'bf/major')
    await field('Key').selectOption('d/major')
    await save(sharps)
    await selectSign('keyChange', true)
    await open('clef', true)
    assert.equal(await field('Clef').inputValue(), 'bass')
    await field('Clef').selectOption('alto')
    await save(alto)
    await selectSign('clef', true)

    await selectSign('tempo')
    await save('\\key d \\major \\clef alto', () => page.keyboard.press('Delete'))
    await ring.waitFor()
    assert.equal(await box.count(), 0)
    assert.ok(await page.locator('#markTools').isHidden())
    assert.deepEqual((await geometry()).signs.map(m => m.role).sort(), ['barline', 'clef', 'keyChange'])
    const final = await source()
    assert.deepEqual((await check(final)).errors, [])
    const originalPlayback = await playback(initial)
    assert.deepEqual((await playback(final)).bar_map.bars, originalPlayback.bar_map.bars)
    assert.deepEqual(errors, [])
  })
