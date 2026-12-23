'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { projectPart } = require('../ensemble.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { makeIndex, hitObject } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')
const { checkLayout } = require('./check-editor-layout.cjs')

const command = '\\tempo "Andante" 4 = 60'
const original = emptyScore('quartet', 'Tempo 🎵')
  .replace('violinOne.1 = { R1 }', [
    '% 🎻 ' + command + " g'4 a'4",
    "violinOne.1 = { c''4 d''4 " + command + " e''4 f''4 }",
  ].join('\n'))
  .replace('violinTwo.1 = { R1 }', "violinTwo.1 = { e'4 f'4 g'4 a'4 }")
const changed = original.replace(command + " e''4", "\\tempo \"Allegro\" 4 = 120 e''4")
const second = 'violinTwo'
const beatID = 'm:1/tempo.0'
const head = index => 'n:violinTwo.1:' + index + '/h0'

async function anchors(source, owner) {
  const [layout, summary, events] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  const index = makeIndex({ ...layout, summary }, events)
  const beat = index.marks.flat().find(m => m.anchor.a === beatID)
  assert.equal(beat?.event.id, 'n:' + owner + '.1:2')
  assert.equal(beat.event.onset, 256)
  return { index, beat, notes: layout.pages[0].anchors }
}

test('part tempo · navigate a shared beat to its source, then edit it only in the full score',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-part-tempo-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    assert.deepEqual((await check(original)).errors, [])
    const part = await projectPart(original, second)
    const projected = await anchors(part.source, second)
    const full = await anchors(original, 'violinOne')
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Quartett'), original)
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
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setContentSize(920, 720))
    const image = page.locator('#pages .paper > img').first()
    const modal = page.locator('#modal')
    const placement = modal.locator('#setting-localTempoPlacement')
    const bpm = modal.locator('#setting-localTempo')
    const label = modal.locator('#setting-localTempoLabel')
    const remove = modal.locator('.settingControls .danger')
    const apply = modal.locator('.settingControls button[type=submit]')
    const erase = page.locator('#markTools [data-tool=eraseMark]')
    const feedback = page.locator('#editFeedback')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const blocked = async node => assert.ok(await node.isHidden() || await node.isDisabled(), String(node))
    const ring = id => page.locator('.noteRing[data-anchor="' + id + '"]').waitFor()
    async function ready(id, previous) {
      await page.waitForFunction(({ id, previous }) => {
        const img = document.querySelector('#pages .paper > img')
        return document.querySelector('#scoreView').dataset.partId === id &&
          document.querySelector('#status[data-state=ready]') && img?.naturalWidth > 0 &&
          img.getAttribute('src') !== previous && !document.querySelector('#editStrip[aria-busy=true]')
      }, { id, previous })
      assert.equal(await page.locator('#partView').getAttribute('data-part'), id)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
    }
    async function choose(id) {
      const previous = await image.getAttribute('src')
      await click('#partView')
      await page.locator('#modal.partSwitcher').waitFor()
      await click(id ? '#partList button[data-part="' + id + '"]' : '#partFullScore[data-part=""]')
      await ready(id, previous)
    }
    async function point(anchor) {
      const rect = await image.boundingBox()
      const x = anchor.left + anchor.width / 2, y = anchor.top + anchor.height / 2
      return { x, y, rect, mouse: [rect.x + rect.width * x, rect.y + rect.height * y] }
    }
    async function selected({ beat }) {
      await page.locator('#markTools').waitFor()
      const box = page.locator('#pages .markBox')
      await box.waitFor()
      const [x, y] = (await point(beat.anchor)).mouse
      const bounds = await box.boundingBox()
      assert.ok(Math.hypot(bounds.x + bounds.width / 2 - x, bounds.y + bounds.height / 2 - y) < 2)
      assert.match(await page.locator('#markTools [data-tool=changeSignature]').innerText(), /Andante.*60/)
    }
    async function selectBeat(score) {
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const { beat, index } = score
      const { x, y, rect, mouse } = await point(beat.anchor)
      assert.equal(hitObject(index, beat.page, x, y, rect.width, rect.height)?.mark, beat)
      await page.mouse.click(...mouse)
      await selected(score)
      await checkLayout(page)
    }
    async function showSource(token, stream) {
      await click('#sourceToggle')
      const area = modal.locator('#sourceText')
      await area.waitFor()
      assert.equal(await area.inputValue(), original)
      const start = original.indexOf(token, original.indexOf(stream + '.1 ='))
      assert.ok(start > 0)
      assert.deepEqual(await area.evaluate(a => [a.selectionStart, a.selectionEnd,
        a.value.slice(a.selectionStart, a.selectionEnd)]), [start, start + token.length, token])
      await click('#sourceShow:enabled')
      await area.waitFor({ state: 'hidden' })
      assert.equal(await page.locator('#partView').getAttribute('data-part'), second)
    }
    async function beatDialog(locked) {
      await placement.waitFor()
      assert.equal(await placement.inputValue(), 'beat')
      assert.equal(await label.inputValue(), 'Andante')
      assert.equal(await bpm.inputValue(), '60')
      assert.equal(await bpm.isDisabled(), locked)
      assert.equal(await label.isDisabled(), locked)
      assert.equal(await modal.locator('#setting-localUnit').isDisabled(), locked)
      if (locked) {
        assert.ok(await remove.isHidden())
        await blocked(apply)
      }
      assert.ok(await modal.evaluate(d => {
        const bounds = d.getBoundingClientRect()
        return bounds.left >= 0 && bounds.top >= 0 && bounds.right <= innerWidth && bounds.bottom <= innerHeight &&
          d.scrollWidth <= d.clientWidth + 1 &&
          [...d.querySelectorAll('button, input, select, .settingHint')].every(node => {
            const r = node.getBoundingClientRect()
            return !r.height || (r.left >= bounds.left && r.right <= bounds.right &&
              r.top >= bounds.top && r.bottom <= bounds.bottom && node.scrollWidth <= node.clientWidth + 1)
          })
      }), 'Tempo controls should fit the 920 × 720 window')
    }

    await ready('')
    await page.evaluate(() => document.fonts.ready)
    const before = await snapshot()
    assert.equal(before.source, original)
    await choose(second)
    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    await selectBeat(projected)
    assert.match(await page.locator('#markHint').textContent(), /^(In der Partitur ändern|Edit in full score)$/)
    await blocked(erase)
    await press('Enter')
    await beatDialog(true)
    await placement.selectOption('bar')
    assert.equal(await bpm.inputValue(), '96')
    assert.ok(await bpm.isEnabled())
    await bpm.fill('110')
    assert.ok(await apply.isEnabled())
    await placement.selectOption('beat')
    await beatDialog(true)
    await press('Escape')
    await modal.waitFor({ state: 'hidden' })

    // The part only borrows the sign. Jump to its actual source in violin I,
    // then back to the same printed beat over violin II without changing view.
    await showSource(command, 'violinOne')
    await selected(projected)
    await blocked(erase)
    await click('#markTools [data-tool=toNote]')
    await ring(head(2))
    await showSource("g'4", second)
    await ring(head(2))
    const next = projected.notes.find(a => a.a === head(3))
    await page.mouse.click(...(await point(next)).mouse)
    await ring(head(3))
    await showSource("a'4", second)
    await ring(head(3))
    await checkLayout(page)
    await choose('')
    assert.deepEqual(await snapshot(), before)

    await selectBeat(full)
    assert.ok(await erase.isVisible() && await erase.isEnabled())
    await press('Enter')
    await beatDialog(false)
    assert.ok(await remove.isVisible() && await remove.isEnabled())
    await label.fill('Allegro')
    await bpm.fill('120')
    const previous = await image.getAttribute('src')
    await apply.click()
    await modal.waitFor({ state: 'hidden' })
    await ready('', previous)
    const result = await snapshot()
    assert.equal(result.source, changed)
    assert.equal(result.history.length, before.history.length + 1)
    const { midi, bar_map } = await playback(result.source)
    assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => n.time), [0, 0, .625, .625, 1.25, 1.25, 1.75, 1.75])
    await checkLayout(page)
    assert.deepEqual(errors, [])
  })
