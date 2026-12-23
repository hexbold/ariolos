'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave } = require('../engine.cjs')

// The same tokens occur earlier in a comment. A second emoji on the
// actual music line also changes the UTF-16 column within that line.
const initial = emptyScore('piano', 'Linien 🎼')
  .replace('upper.1 = { R1 }', [
    "% 🎹 <c'' fs'' a''>4 d''4. r8",
    "upper.1 = { a'4^\"Hör 🎵\" <c'' fs'' a''>4\\p d''4.-> r8\\f } % 🎶 d''4. r8",
  ].join('\n'))
  .replace('lower.1 = { R1 }', 'lower.1 = { <c, ef, g,>2-1 g,4-. r4 }')
  .replaceAll('\n', '\r\n')
const display = initial.replaceAll('\r\n', '\n')
const edited = initial.replace('g,4-.', 'a,4-.')
const draft = edited.replaceAll('\r\n', '\n')
const upper = display.indexOf('upper.1 = ')
const lower = display.indexOf('lower.1 = ')
const sharp = 'n:upper.1:1/h1', flat = 'n:lower.1:0/h1'
const note = 'n:upper.1:2/h0', rest = 'n:upper.1:3'

test('source · jump between exact printed heads and CRLF text, protect comments and unsaved edits',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-source-nav-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Piano'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await source(), history: await listHistory(doc.directory),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
    })
    const { pages } = await engrave(initial)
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
    const area = page.locator('#sourceText')
    const show = page.locator('#sourceShow')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const close = () => area.waitFor({ state: 'hidden' })
    async function ring(id) {
      await page.locator('#pages .noteRing[data-anchor="' + id + '"]').waitFor()
      assert.equal(await page.locator('#pages .noteRing').count(), 1)
      assert.ok(await page.locator('#editFeedback').isHidden())
    }
    async function pick(id) {
      const a = pages[0].anchors.find(item => item.a === id)
      assert.ok(a, id)
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const r = await image.boundingBox()
      await page.mouse.click(r.x + (a.left + a.width / 2) * r.width, r.y + (a.top + a.height / 2) * r.height)
      await ring(id)
    }
    async function open(token, from = upper) {
      await click('#sourceToggle')
      await area.waitFor()
      assert.equal(await area.inputValue(), display)
      const start = display.indexOf(token, from)
      assert.ok(start >= from)
      const selection = await area.evaluate(a => [a.selectionStart, a.selectionEnd,
        a.value.slice(a.selectionStart, a.selectionEnd)])
      assert.deepEqual(selection, [start, start + token.length, token])
      await show.waitFor()
      assert.ok(await show.isEnabled())
      assert.ok(await page.locator('#modal .sourceControls').evaluate(el =>
        el.scrollWidth <= el.clientWidth + 1 && [...el.querySelectorAll('button')].every(b =>
          b.scrollWidth <= b.clientWidth + 1 && b.getBoundingClientRect().bottom <= innerHeight)))
    }
    async function caret(at, enabled) {
      assert.ok(at >= 0)
      await area.evaluate((a, pos) => {
        a.focus()
        a.setSelectionRange(pos, pos)
      }, at)
      await page.locator('#sourceShow:' + (enabled ? 'enabled' : 'disabled')).waitFor()
      assert.deepEqual(await area.evaluate(a => [a.selectionStart, a.selectionEnd]), [at, at])
    }
    async function jump(id, keyboard = false) {
      if (keyboard) await press('Alt+Enter')
      else await show.click()
      await close()
      await ring(id)
      assert.deepEqual(await snapshot(), before)
    }
    async function save(button, expected) {
      const previous = await image.getAttribute('src')
      await click(button)
      await close()
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
          document.querySelector('#status[data-state=ready]') && !document.querySelector('#editStrip[aria-busy=true]')
      }, previous)
      const current = await source()
      assert.equal(current, expected)
      assert.deepEqual((await check(current)).errors, [])
    }

    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    // Opening a project records its initial revision. Only subsequent
    // navigation is expected to leave the existing history untouched.
    const before = await snapshot()
    assert.equal(before.source, initial)
    assert.equal(before.history.length, 1)
    await pick(sharp)
    await open("fs''")
    await caret(display.indexOf("fs''") + 2, false)
    await caret(display.indexOf('ef,', lower) + 2, true)
    await jump(flat)
    await open('ef,', lower)
    await caret(display.indexOf("a''>", upper) + 1, true)
    await jump('n:upper.1:1/h2', true)
    const language = await page.locator('html').getAttribute('lang')
    await click('#lang')
    assert.notEqual(await page.locator('html').getAttribute('lang'), language)

    // Include duration and dot on a single note, exclude the following
    // accent. The duration of the rest is also a valid jump target.
    await pick(note)
    await open("d''4.")
    await caret(display.lastIndexOf('r8') + 1, false)
    await caret(display.indexOf('r8', upper) + 1, true)
    await jump(rest, true)
    await pick(rest)
    await open('r8')
    await caret(display.indexOf("d''4.", upper) + 4, true)
    await jump(note)

    // The dynamic and the accent are distinct objects on the page.
    // Reopening the source must select the sign itself in either direction.
    await open("d''4.")
    for (const token of ['\\p', '->', '\\f', '^"Hör 🎵"']) {
      await caret(display.indexOf(token, upper) + 1, true)
      await press('Alt+Enter')
      await close()
      await page.locator('#markTools').waitFor()
      assert.equal(await page.locator('#pages .markBox').count(), 1)
      await open(token)
    }
    await caret(display.indexOf("d''4.", upper), true)
    await jump(note)

    // A one-letter edit leaves every offset intact. The previous anchors stay
    // unsafe until the revised text has been checked and engraved.
    await open("d''4.")
    await area.fill(draft)
    await caret(draft.indexOf("fs''", upper) + 1, false)
    await press('Alt+Enter')
    assert.ok(await area.isVisible())
    assert.equal(await area.inputValue(), draft)
    assert.ok(await show.isDisabled())
    await press('Escape')
    assert.match(await page.locator('#sourceError').innerText(), /Ungespeicherte Änderungen|Unsaved edits/)
    await press('Escape')
    await close()
    await ring(note)
    assert.deepEqual(await snapshot(), before)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())

    await open("d''4.")
    await area.fill(draft)
    await save('#sourceSave', edited)
    assert.equal((await listHistory(doc.directory)).length, 2)
    await save('[data-cmd=undo]:enabled', initial)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())

    // Saving in an external editor invalidates the open text-to-ink map,
    // even if the change is outside the selected event.
    await pick(note)
    await open("d''4.")
    const previous = await image.getAttribute('src')
    await fs.writeFile(doc.path, edited)
    await page.waitForFunction(src => document.querySelector('#pages .paper > img')?.getAttribute('src') !== src &&
      document.querySelector('#status[data-state=ready]'), previous)
    assert.ok(await show.isDisabled())
    await press('Alt+Enter')
    assert.ok(await area.isVisible())
    assert.equal(await area.inputValue(), display)
    await press('Escape')
    await close()
    assert.equal(await source(), edited)
    assert.deepEqual(errors, [])
  })
