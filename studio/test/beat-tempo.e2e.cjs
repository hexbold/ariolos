'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { makeIndex, hitObject } = require('../renderer/notation.js')
const { parseMidi } = require('../renderer/player-midi.js')

const initial = emptyScore('empty', 'Tempo 🎵')
  .replace('melody.1 = { R1 }', "melody.1 = { c'4 d'4 e'4\\p f'4 } % Taktmitte\nmelody.2 = { g'1 }")
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const andante = initial.replace("e'4\\p", "\\tempo \"Andante\" 4 = 60 e'4\\p")
const allegro = andante.replace('"Andante" 4 = 60', '"Allegro" 4 = 120')
const noteId = 'n:melody.1:2', beatId = 'm:1/tempo.0', barId = 'm:1/tempo'

async function score(source) {
  const [layout, summary, events, status, { midi, bar_map }] = await Promise.all([
    engrave(source), inspect(source), listEvents(source), check(source), playback(source),
  ])
  assert.deepEqual(status.errors, [])
  const index = makeIndex({ ...layout, summary }, events)
  const { svg } = layout.pages[0]
  const marks = index.marks.flat()
  const bar = marks.find(m => m.anchor.a === barId)
  assert.ok(bar?.editable)
  assert.equal(bar.event.id, 'n:melody.1:0')
  assert.ok(svg.includes('data-role="tempo" data-a="' + barId + '"'))
  const beat = marks.find(m => m.anchor.a === beatId)
  const local = source !== initial
  assert.equal(svg.includes('data-role="tempo" data-a="' + beatId + '"'), local)
  assert.equal(!!beat, local)
  if (local) {
    assert.ok(beat.editable && beat.removable)
    assert.equal(beat.event.id, noteId)
    assert.ok(beat.anchor.left > bar.anchor.left)
  }
  // The first two quarters stay at 96 bpm. The local change starts on E,
  // affects the next onset and is still in effect across the barline.
  const step = source === andante ? 1 : source === allegro ? .5 : .625
  const song = parseMidi(midi, bar_map)
  assert.deepEqual(song.notes.map(n => [n.key, n.time]), [
    [60, 0], [62, .625], [64, 1.25], [65, 1.25 + step], [67, 1.25 + 2 * step],
  ])
  assert.equal(song.duration, 1.25 + 6 * step)
  return { index, beat, head: index.byID.get(noteId).heads[0] }
}

test('tempo · add a change at the third quarter, edit the printed mark and remove only the beat tempo',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-beat-tempo-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Tempo'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await source(), history: await listHistory(doc.directory),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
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
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const image = page.locator('#pages .paper > img')
    const modal = page.locator('#modal')
    const tab = modal.locator('[data-change=tempo]')
    const placement = modal.locator('#setting-localTempoPlacement')
    const label = modal.locator('#setting-localTempoLabel')
    const bpm = modal.locator('#setting-localTempo')
    const unit = modal.locator('#setting-localUnit')
    const submit = modal.locator('.settingControls button[type=submit]')
    const feedback = page.locator('#editFeedback')
    const click = selector => page.locator(selector).click()
    const press = key => page.keyboard.press(key)
    const undo = () => click('[data-cmd=undo]:enabled')
    async function point(anchor) {
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      const x = anchor.left + anchor.width / 2, y = anchor.top + anchor.height / 2
      return { x, y, rect, mouse: [rect.x + rect.width * x, rect.y + rect.height * y] }
    }
    async function openNote({ head }) {
      await page.mouse.click(...(await point(head)).mouse)
      await page.locator('.noteRing[data-anchor="' + noteId + '/h0"]').waitFor()
      await click('[data-tool=changes]')
      await tab.click()
    }
    async function selectBeat({ index, beat }) {
      const { x, y, rect, mouse } = await point(beat.anchor)
      assert.equal(hitObject(index, beat.page, x, y, rect.width, rect.height)?.mark, beat)
      await page.mouse.click(...mouse)
      await page.locator('[data-tool=changeSignature]').waitFor()
      // Changing the active inspector can move the page within the window.
      const current = await image.boundingBox()
      const box = await page.locator('#pages .markBox').boundingBox()
      const dx = box.x + box.width / 2 - (current.x + x * current.width)
      const dy = box.y + box.height / 2 - (current.y + y * current.height)
      assert.ok(Math.hypot(dx, dy) < 2, 'Tempo highlight offset ' + [dx, dy])
    }
    async function values(where, text, number, length = '4') {
      await placement.waitFor()
      assert.equal(await tab.getAttribute('aria-pressed'), 'true')
      assert.equal(await placement.inputValue(), where)
      assert.equal(await label.inputValue(), text)
      assert.equal(await bpm.inputValue(), String(number))
      assert.equal(await unit.inputValue(), length)
      assert.ok(await modal.evaluate(dialog => {
        const bounds = dialog.getBoundingClientRect()
        return bounds.left >= 0 && bounds.top >= 0 && bounds.right <= innerWidth && bounds.bottom <= innerHeight &&
          dialog.scrollWidth <= dialog.clientWidth + 1 &&
          [...dialog.querySelectorAll('button, input, select, .settingHint')].every(node => {
            const r = node.getBoundingClientRect()
            return !r.height || (r.left >= bounds.left && r.right <= bounds.right &&
              r.top >= bounds.top && r.bottom <= bounds.bottom && node.scrollWidth <= node.clientWidth + 1)
          })
      }), 'All tempo controls must fit the 920 × 720 window')
    }
    async function save(expected, gesture = () => submit.click()) {
      const previous = await image.getAttribute('src')
      await gesture()
      await modal.waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') && !document.querySelector('#editStrip[aria-busy=true]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const current = await source()
      assert.equal(current, expected)
      return score(current)
    }

    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    const first = await snapshot()
    await openNote(await score(initial))
    await values('bar', '', 96)
    await placement.selectOption('beat')
    await label.fill('Andante')
    await bpm.fill('60')
    // Keep a separate unsaved draft at the barline. Only the active
    // placement can be committed, including its own beat unit.
    await placement.selectOption('bar')
    await values('bar', '', 96)
    await label.fill('Moderato')
    await unit.selectOption('8.')
    await bpm.fill('110')
    await placement.selectOption('beat')
    await values('beat', 'Andante', 60)
    await placement.selectOption('bar')
    await values('bar', 'Moderato', 110, '8.')
    await placement.selectOption('beat')
    await values('beat', 'Andante', 60)
    assert.deepEqual(await snapshot(), first)
    const slower = await save(andante)

    // Both the note and the printed tempo reopen the same local value.
    const saved = await snapshot()
    await openNote(slower)
    await values('beat', 'Andante', 60)
    await placement.selectOption('bar')
    await values('bar', '', 96)
    await press('Escape')
    await modal.waitFor({ state: 'hidden' })
    assert.deepEqual(await snapshot(), saved)
    const language = await page.locator('html').getAttribute('lang')
    await click('#lang')
    assert.notEqual(await page.locator('html').getAttribute('lang'), language)
    await selectBeat(slower)
    await press('Enter')
    await values('beat', 'Andante', 60)
    await label.fill('Allegro')
    await bpm.fill('120')
    const faster = await save(allegro)
    await selectBeat(faster)
    await save(initial, () => press('Delete'))
    assert.equal(await page.locator('#pages .markBox').count(), 0)
    await save(allegro, undo)
    await save(andante, undo)
    await save(initial, undo)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.deepEqual(errors, [])
  })
