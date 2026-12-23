'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')

const initial = emptyScore('empty', 'Fingering')
  .replace('melody.1 = { R1 }', "melody.1 = { r8 e'8-.\\p r8 g'8 r2 }\n" +
    "melody.2 = { <e' cs'' e''>4 <f'-1 cs''-3 f''-5>4 <g'-1 cs''-4 g''-5>4 r4 }")
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const onFirst = initial.replace("e'8-.", "e'8-2-.")
const moved = initial.replace("g'8", "g'8-2")
const triad = heads => moved.replace("<e' cs'' e''>", '<' + heads + '>')
const fingered = triad("e'-1 cs''-3 e''-5")
const corrected = triad("e'-1 cs''-2 e''-5")
const tied = corrected.replace("cs''-2", "cs''-2~").replace("cs''-3", "cs''-3~")
const respelled = tied.replaceAll("cs''", "df''")
const warned = respelled.replace("df''-4", "df''?-4")
const id = (bar, index, slot) => 'n:melody.' + bar + ':' + index + '/' + slot

test('fingering and accidentals · drag one digit across a rest, retouch a triad and respell three tied inner heads',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-fingering-accidental-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Fingering'), initial)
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
    const press = key => page.keyboard.press(key)
    const image = page.locator('#pages .paper > img')
    const feedback = page.locator('#editFeedback')
    const markValue = page.locator('#markValue')
    const ring = (bar, index, head = 0) => page.locator('#pages .noteRing[data-anchor="' +
      id(bar, index, 'h' + head) + '"]').waitFor()
    let print = (await engrave(initial)).pages[0]

    async function point(anchor) {
      const a = print.anchors.find(item => item.a === anchor)
      assert.ok(a?.width > 0 && a.height > 0, 'Missing engraved anchor ' + anchor)
      const rect = await image.boundingBox()
      return [rect.x + rect.width * (a.left + a.width / 2), rect.y + rect.height * (a.top + a.height / 2)]
    }
    async function pick(bar, index, head = 0) {
      await page.mouse.click(...await point(id(bar, index, 'h' + head)))
      await ring(bar, index, head)
    }
    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const saved = await source()
      assert.equal(saved, expected)
      print = (await engrave(saved)).pages[0]
    }
    const digit = (value, expected) => save(() => press(value), expected)
    const anchors = role => print.anchors.filter(a => a.role === role).map(a => a.a).sort()
    const accidentals = () => [...print.svg.matchAll(/<use href="#([^"]+)"[^>]*data-role="accidental" data-a="([^"]+)"/g)]
      .map(([, glyph, anchor]) => [anchor, glyph])

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()

    // Both the staccato and the digit have the native role "articulation".
    // Finger entry skips a rest. Dragging only the digit reindexes the dot and p.
    await pick(1, 1)
    await press('i')
    await page.locator('#fingerTools').waitFor()
    await digit('2', onFirst)
    await ring(1, 3)
    await press('Escape')
    await page.locator('#fingerTools').waitFor({ state: 'hidden' })
    assert.deepEqual(anchors('dynamic'), [id(1, 1, 'm2')])
    await save(async () => {
      await page.mouse.move(...await point(id(1, 1, 'm0')))
      await page.mouse.down()
      try {
        const [x, y] = await point(id(1, 3, 'h0'))
        await page.mouse.move(x, y, { steps: 10 })
        await page.locator('#pages.dragging .dropHalo').waitFor()
        assert.equal(await source(), onFirst)
      } finally { await page.mouse.up() }
    }, moved)
    await page.locator('#pages .markBox').waitFor()
    assert.equal(await markValue.inputValue(), '2')
    assert.deepEqual(anchors('dynamic'), [id(1, 1, 'm1')])
    assert.deepEqual(anchors('articulation').filter(a => a.startsWith('n:melody.1:')),
      [id(1, 1, 'm0'), id(1, 3, 'm0')])
    assert.deepEqual((await playback(moved)).midi, (await playback(initial)).midi)

    await pick(2, 0)
    await press('i')
    await page.locator('#fingerScope [data-tool=perHead][aria-pressed=true]').waitFor()
    await digit('1', triad("e'-1 cs'' e''"))
    await ring(2, 0, 1)
    await digit('3', triad("e'-1 cs''-3 e''"))
    await ring(2, 0, 2)
    await digit('5', fingered)
    await ring(2, 1)
    await press('Escape')
    await page.locator('#fingerTools').waitFor({ state: 'hidden' })
    await page.mouse.click(...await point(id(2, 0, 'm1')))
    await page.locator('#pages .markBox').waitFor()
    assert.equal(await markValue.inputValue(), '3')
    await digit('2', corrected)
    assert.equal(await markValue.inputValue(), '2')
    await press('Escape')
    await ring(2, 0, 1)

    await press('Shift+ArrowRight')
    await press('Shift+ArrowRight')
    await page.locator('[data-tool=commonTies]:enabled').waitFor()
    await save(() => press('t'), tied)
    const ties = [id(2, 0, 't1'), id(2, 1, 't1')]
    assert.deepEqual(anchors('tie'), ties)
    const before = (await playback(tied)).midi
    const { parseMidi } = await import('../renderer/player-midi.js')
    const held = parseMidi(before).notes.filter(note => note.key === 73)
    assert.deepEqual(held.map(n => [n.time, n.end]), [[2.5, 4.375]])
    await page.locator('[data-tool=collapse]').click()
    await pick(2, 1, 1)
    await save(() => press('j'), respelled)
    await ring(2, 1, 1)
    assert.deepEqual(anchors('tie'), ties)
    const [[first, flat]] = accidentals()
    assert.deepEqual(accidentals(), [[id(2, 0, 'h1'), flat]])
    await pick(2, 2, 1)
    await page.locator('[data-tool=alterations]').click()
    await save(() => page.locator('#modal [data-accidental=cautionary]').click(), warned)
    await ring(2, 2, 1)
    assert.deepEqual(anchors('tie'), ties)
    const last = id(2, 2, 'h1')
    const signs = accidentals()
    assert.deepEqual(signs.map(([anchor]) => anchor), [first, last, last, last])
    assert.equal(signs[2][1], flat)
    assert.equal(new Set(signs.map(([, glyph]) => glyph)).size, 3)
    const final = await source()
    assert.deepEqual((await check(final)).errors, [])
    assert.deepEqual((await playback(final)).midi, before)
    const chords = (await listEvents(final)).filter(e => e.chord)
    assert.deepEqual(chords.map(c => c.headMarks.map(h => h.fingering).join('')), ['125', '135', '145'])
    assert.deepEqual(chords.map(c => c.headMarks.map(h => h.suffix).join('')), ['', '', '?'])
    assert.deepEqual(errors, [])
  })
