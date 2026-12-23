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
const { listEvents } = require('../edit.cjs')

test('rhythm · enter a triplet, correct its third note, protect the group and write a second voice',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-rhythm-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const initial = emptyScore('empty', 'Rhythm')
    const score = music => initial.replace('R1', music)
    const doc = await createProject(path.join(run, 'Rhythm'), initial)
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
    const voice = page.locator('select#voice')
    const feedback = page.locator('#editFeedback')
    const press = async (...keys) => {
      for (const key of keys) await page.keyboard.press(key)
    }

    // Let queued edits finish. A fresh image alone can be an intermediate
    // save: the selection ring and the next input caret must also agree.
    async function selected(index, pitch, caret, voiceNumber = 1) {
      const ringID = 'n:melody.1:' + index + (pitch ? '/h0' : '')
      const caretID = caret == null ? null : 'n:melody.1:' + caret
      await page.waitForFunction(({ ringID, caretID, pitch }) => {
        const q = s => document.querySelector(s)
        return !q('#editFeedback').hidden ||
          (q('#pages .paper > img')?.naturalWidth > 0 && q('#status[data-state=ready]') &&
            !q('#editStrip[aria-busy=true]') && q('#pages .noteRing')?.dataset.anchor === ringID &&
            (q('#pages .noteCaret')?.dataset.anchor ?? null) === caretID &&
            (!pitch || q('#noteName strong')?.textContent === pitch))
      }, { ringID, caretID, pitch })
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await voice.inputValue(), String(voiceNumber))
      assert.equal(await page.locator('[data-tool=input]').getAttribute('aria-pressed'), String(caret != null))
      assert.equal(await page.evaluate(() => document.activeElement?.id), 'pages', 'Keyboard focus stays on the score')
    }
    async function value(duration, grouped) {
      assert.equal(await page.locator('#noteValues [aria-pressed=true]').getAttribute('data-value'), duration)
      assert.equal(await page.locator('[data-tool=tuplet]').getAttribute('aria-pressed'), String(grouped))
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await page.locator('#pages').focus()
    await press('n', '5')
    await selected(0, null, 0)
    await value('4', false)
    await press(process.platform === 'darwin' ? 'Meta+3' : 'Control+3')
    await page.locator('[data-tool=tuplet][aria-pressed=true], #editFeedback:not([hidden])').waitFor()
    await selected(0, null, 0)
    await value('8', true)
    assert.equal(await source(), score('\\tuplet 3/2 { r8 r8 r8 } r4 r2'))

    await press('c', 'd', 'e')
    await selected(2, 'E4', 3)
    await value('8', false)
    const triplet = "\\tuplet 3/2 { c'8 d'8 e'8 }"
    assert.equal(await source(), score(triplet + ' r4 r2'))
    await press('f')
    await selected(3, 'F4', 4)
    await value('8', false)
    const phrase = triplet + " f'8 r8 r2"
    assert.equal(await source(), score(phrase))

    await press('Escape', 'ArrowLeft')
    await selected(2, 'E4', null)
    await value('8', true)
    await press('ArrowDown')
    await selected(2, 'E♭4', null)
    const corrected = phrase.replace("e'8", "ef'8")
    assert.equal(await source(), score(corrected))

    // Click the printed 3 at its native anchor, not the toolbar shortcut.
    const layout = await engrave(score(corrected))
    const digit = layout.pages[0].anchors.find(a => a.role === 'tuplet' && a.a === 'n:melody.1:0/tuplet')
    assert.ok(digit)
    await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
    const digitCenter = async () => {
      const rect = await image.boundingBox()
      return [rect.x + (digit.left + digit.width / 2) * rect.width, rect.y + (digit.top + digit.height / 2) * rect.height]
    }
    await page.mouse.click(...await digitCenter())
    const box = page.locator('#pages .markBox')
    await box.waitFor()
    const bounds = await box.boundingBox()
    const [x, y] = await digitCenter()
    assert.ok(Math.hypot(bounds.x + bounds.width / 2 - x, bounds.y + bounds.height / 2 - y) < 2)
    assert.match(await page.locator('#markName').innerText(), /^(Triole|Triplet)\b/)
    const previous = await image.getAttribute('src')
    await page.locator('[data-tool=untuplet]').click()
    await feedback.waitFor()
    assert.match(await feedback.textContent(), /freie Pausen|unmarked rests/i)
    assert.equal(await source(), score(corrected))
    assert.equal(await image.getAttribute('src'), previous)
    assert.ok(await box.isVisible())

    await press('Escape')
    await feedback.waitFor({ state: 'hidden' })
    await selected(0, 'C4', null)
    await press('n')
    await selected(0, 'C4', '0/h0')
    await voice.selectOption('addVoice')
    await selected(6, null, 6, 2)
    const twoVoices = second => score('<< { ' + corrected + ' } \\\\ { ' + second + ' } >>')
    assert.equal(await source(), twoVoices('r1'))
    await press('5', 'g', 'a')
    await selected(7, 'A4', 8, 2)
    await value('4', false)
    const final = twoVoices("g'4 a'4 r2")
    assert.equal(await source(), final)

    // The second beat is F4 in the first voice and A4 in the second.
    await press('Escape')
    await selected(7, 'A4', null, 2)
    await voice.selectOption('1')
    await selected(3, 'F4', null)
    await voice.selectOption('2')
    await selected(7, 'A4', null, 2)
    await press('ArrowLeft')
    await selected(6, 'G4', null, 2)
    await voice.selectOption('1')
    await selected(0, 'C4', null)
    await value('8', true)
    const actual = await source()
    assert.equal(actual, final, 'Switching voices must not alter either branch')
    const result = await check(actual)
    assert.deepEqual(result.errors, [])
    assert.equal(result.engravable, true)
    const { bar_map } = await playback(actual)
    assert.equal(bar_map.duration_ticks, bar_map.ppq * 4)
    const events = await listEvents(actual)
    assert.deepEqual(events.map(e => e.voice), [1, 1, 1, 1, 1, 1, 2, 2, 2])
    assert.deepEqual(events.filter(e => e.tuplet).map(e => e.index), [0, 1, 2])
    assert.deepEqual(errors, [])
  })
