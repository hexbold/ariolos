'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave } = require('../engine.cjs')
const { guitarPitches } = require('../renderer/guitar-shapes.js')
const { checkLayout } = require('./check-editor-layout.cjs')

// A7 belongs to voice two. It must neither interrupt G7 nor play over it.
const chord = value => '^\\markup { \\bold "' + value + '" }'
const melody = "g'4" + chord('G7') + " b'4 r4" + chord('Dm7') + " f'4"
const initial = emptyScore('empty', 'Chord playback')
  .replace('R1', '<< { ' + melody + " } \\\\ { c'4 f2." + chord('A7') + ' } >>')
const g7 = [55, 59, 62, 65], dm7 = [50, 53, 57, 60]
const points = [{ measure: 0, onset: 0, keys: g7 }, { measure: 0, onset: 256, keys: dm7 }]
const backing = [...g7.map(k => [k, 0, 1.25]), ...dm7.map(k => [k, 1.25, 2.5])]
const original = [[60, 0, .625], [67, 0, .625], [53, .625, 2.5], [71, .625, 1.25], [65, 1.875, 2.5]]

test('harmony · audition piano and guitar, play along with one voice and restore the original playback',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-harmony-audio-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Harmony audio'), initial)
    const snapshot = async () => ({
      source: await fs.readFile(doc.path, 'utf8'),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
      history: await listHistory(doc.directory),
    })
    const first = (await engrave(initial)).pages[0].anchors.find(a => a.a === 'n:melody.1:0/h0')
    assert.ok(first)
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
    await page.waitForFunction(() => innerWidth === 920 && document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const before = await snapshot()
    assert.equal(before.source, initial)

    // Observe the actual Web Audio scheduling calls, including the instrument
    // selected for each preview. Playback and sample loading run as usual.
    await page.evaluate(async () => {
      const { Player } = await import(new URL('./player.js', location.href).href)
      const { setHarmonies, schedule } = Player.prototype
      window.runs = []
      window.preview = []
      Player.prototype.setHarmonies = function (points) {
        const ok = setHarmonies.call(this, points)
        window.runs.push({ ok, points, score: [], chords: [] })
        return ok
      }
      Player.prototype.schedule = function (note, ...args) {
        const { key, time, end, program } = note
        if (this.playing) window.runs.at(-1)[note.harmony ? 'chords' : 'score'].push([key, time, end])
        else window.preview.push([key, program])
        return schedule.call(this, note, ...args)
      }
    })
    const click = selector => page.locator(selector).click()
    const press = key => page.keyboard.press(key)
    const dialog = page.locator('#modal.harmonyDialog')
    const shape = dialog.locator('#harmonyDiagram svg[role=img]')
    const toggle = dialog.locator('#harmonyBacking')
    async function field(index, value) {
      await page.waitForFunction(({ index, value }) => {
        const f = document.activeElement
        return f.id === 'harmonyInput' && f.value === value && f.dataset.anchor === 'n:melody.1:' + index
      }, { index, value })
    }
    async function preview(gesture, keys, program) {
      await page.evaluate(() => { window.preview = [] })
      await gesture()
      await page.waitForFunction(() => window.preview.length > 0)
      assert.deepEqual(await page.evaluate(() => window.preview), keys.map(k => [k, program]))
    }
    async function layout() {
      assert.ok(await dialog.evaluate(d => {
        const r = d.getBoundingClientRect()
        return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight &&
          d.scrollWidth <= d.clientWidth + 1 && d.scrollHeight <= d.clientHeight + 1 &&
          [...d.querySelectorAll('button')].every(b => b.scrollWidth <= b.clientWidth + 1)
      }))
    }

    const languages = new Set()
    for (const enabled of [true, false]) {
      const lang = await page.locator('html').getAttribute('lang')
      languages.add(lang)
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const rect = await page.locator('#pages .paper > img').boundingBox()
      await page.mouse.click(rect.x + (first.left + first.width / 2) * rect.width,
        rect.y + (first.top + first.height / 2) * rect.height)
      await page.locator('#pages .noteRing[data-anchor="n:melody.1:0/h0"]').waitFor()
      await checkLayout(page)
      await press(process.platform === 'darwin' ? 'Meta+k' : 'Control+k')
      await field(0, 'G7')
      assert.equal(await toggle.isChecked(), !enabled)
      assert.equal(await dialog.locator('#harmonyHear').innerText(), lang === 'de' ? 'Hören' : 'Listen')
      await preview(() => click('#harmonyHear'), g7, 0)
      await click('#harmonyGuitar')
      await shape.waitFor()
      assert.equal(await shape.getAttribute('aria-label'), '3 2 0 0 0 1')
      await layout()
      await preview(() => click('#harmonyStrum'), [43, 47, 50, 55, 59, 65], 24)
      await click('#harmonyGripNext')
      const other = await shape.getAttribute('aria-label')
      assert.notEqual(other, '3 2 0 0 0 1')
      const keys = guitarPitches(other.split(' ').map(value => value === '×' ? -1 : Number(value)))
      await preview(() => click('#harmonyStrum'), keys, 24)
      await click('#harmonyGripPrev')
      assert.equal(await shape.getAttribute('aria-label'), '3 2 0 0 0 1')
      await press('Space')
      await field(1, '')
      assert.ok(await dialog.locator('#harmonyHear').isDisabled())
      await press('Space')
      await field(2, 'Dm7')
      await layout()
      assert.equal(await shape.getAttribute('aria-label'), '× × 0 2 1 1')
      await preview(() => press('Alt+Space'), dm7, 0)
      await field(2, 'Dm7')
      await preview(() => click('#harmonyStrum'), [50, 57, 60, 65], 24)
      await toggle.setChecked(enabled)
      await press('Escape')
      await dialog.waitFor({ state: 'hidden' })
      await click('[data-cmd=stop]')
      await click('[data-cmd=play]')
      await page.waitForFunction(() => Number(document.querySelector('#seek').value) >= 2)
      await click('[data-cmd=stop]')
      const runs = await page.evaluate(() => window.runs)
      assert.equal(runs.length, enabled ? 1 : 2)
      assert.deepEqual(runs.at(-1), {
        ok: true, points: enabled ? points : [], score: original, chords: enabled ? backing : [],
      })
      assert.deepEqual(await snapshot(), before)
      assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
      if (enabled) await click('#lang')
    }
    assert.deepEqual(languages, new Set(['de', 'en']))
    assert.deepEqual(errors, [])
  })
