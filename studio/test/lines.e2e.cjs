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
const { parseMidi } = require('../renderer/player-midi.js')
const { listEvents } = require('../edit.cjs')

const initial = emptyScore('empty', 'Lines')
  .replace('melody.1 = { R1 }', "melody.1 = { d'4 a'4 f'4 r4 }\nmelody.2 = { <c' e' g'>2 d'4 a'4 }")
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const id = (bar, index) => 'n:melody.' + bar + ':' + index
const center = a => [a.left + a.width / 2, a.top + a.height / 2]

test('lines · edit the printed phrase, trill and pedal, then combine and remove individual playing signs',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-lines-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Lines'), initial)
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
    const feedback = page.locator('#editFeedback')
    const grips = page.locator('#pages .spanGrip')
    const boxes = page.locator('#pages .markBox')
    const press = key => page.keyboard.press(key)
    const { makeIndex } = await import('../renderer/notation.js')
    const summary = await inspect(initial)

    // Both the placement and the /mN slots can change after a save. Always
    // click geometry from a fresh native engraving of the actual score.ly.
    async function geometry(text) {
      const [layout, events] = await Promise.all([engrave(text), listEvents(text)])
      return makeIndex({ ...layout, summary }, events)
    }
    let index = await geometry(initial)
    function sign(role, bar, event) {
      const m = index.marks[0].find(m => m.role === role && m.event.id === id(bar, event))
      assert.ok(m?.editable, 'Expected editable ' + role + ' at ' + id(bar, event))
      return m
    }
    async function click(bar, [u, v], shift = false) {
      await page.locator('#pages .bar').nth(bar - 1).scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      if (shift) await page.keyboard.down('Shift')
      try { await page.mouse.click(rect.x + u * rect.width, rect.y + v * rect.height) }
      finally { if (shift) await page.keyboard.up('Shift') }
    }
    async function note(bar, event, shift = false) {
      const anchor = index.byID.get(id(bar, event)).heads[0]
      await click(bar, center(anchor), shift)
      if (shift) await page.locator('#pages .phraseBand').waitFor()
      else await page.locator('#pages .noteRing[data-anchor="' + anchor.a + '"]').waitFor()
    }
    async function select(role, bar, event, line = false) {
      const m = sign(role, bar, event)
      await click(bar, m.curve?.[Math.floor(m.curve.length / 2)] || center(m.anchor))
      await page.locator('#markTools').waitFor()
      await boxes.first().waitFor()
      assert.equal(await grips.count(), line ? 2 : 0, 'Unexpected grips for ' + role)
    }
    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.locator('#modal').waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const written = await source()
      assert.equal(written, expected)
      index = await geometry(written)
    }
    async function remove(expected) {
      await save(() => press('Delete'), expected)
      assert.equal(await boxes.count(), 0)
      assert.equal(await grips.count(), 0)
    }
    async function marking(value, expected) {
      await page.locator('[data-tool=markings]').click()
      const choice = page.locator('.markingPalette button[data-marking="' + value + '"]')
      await save(() => choice.click(), expected)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    for (const [role, on, off, end] of [
      ['pedal', '\\sustainOn', '\\sustainOff', 2],
      ['phraseSlur', '\\(', '\\)', 1],
      ['trillSpan', '\\startTrillSpan', '\\stopTrillSpan', 1],
    ]) {
      const written = stop => initial.replace("d'4 a'4 f'4 r4",
        ["d'4" + on, "a'4", "f'4", 'r4'].map((note, i) => i === stop ? note + off : note).join(' '))
      await note(1, 0)
      await note(1, end, true)
      await page.locator('[data-tool=phraseLines]').click()
      await save(() => page.locator('.linePalette button[data-line="' + role + '"]').click(), written(end))
      await select(role, 1, 0, true)
      assert.equal(sign(role, 1, 0).last.index, end)
      // The next event after F is a rest. Sustain must release there,
      // without jumping to the next sounding note in the second bar.
      await save(() => press('ArrowRight'), written(end + 1))
      assert.equal(sign(role, 1, 0).last.id, id(1, end + 1))
      assert.equal(await grips.count(), 2)
      if (role === 'pedal') {
        const { midi, bar_map } = await playback(await source())
        const restTime = bar_map.bars[0].end_seconds * 3 / 4
        assert.deepEqual(midi.toString('hex').match(/b040../g), ['b0407f', 'b04000'])
        assert.deepEqual(parseMidi(midi, bar_map).notes.slice(0, 3).map(n => n.end),
          [restTime, restTime, restTime])
        await remove(initial)
        assert.ok(!index.marks[0].some(m => m.role === 'pedal'))
        assert.deepEqual((await playback(await source())).midi, (await playback(initial)).midi)
        // Start again from a selection which ends on the rest itself.
        await note(1, 0)
        await note(1, 3, true)
        await page.locator('[data-tool=phraseLines]').click()
        await save(() => page.locator('.linePalette button[data-line=pedal]').click(), written(3))
        await select(role, 1, 0, true)
      }
      await save(() => press('ArrowLeft'), written(end))
      assert.equal(await grips.count(), 2)
      await remove(initial)
      assert.ok(!index.marks[0].some(m => m.role === role))
    }

    // Tremolo occupies the first mark slot even after two more commands
    // have been added to the same chord. Delete just the middle symbol.
    await note(2, 0)
    const repeated = initial.replace('>2', '>2:32')
    const ringing = repeated.replace(':32', ':32\\laissezVibrer')
    const rolled = ringing.replace(':32', ':32\\arpeggio')
    await marking('32', repeated)
    await marking('laissezVibrer', ringing)
    await marking('arpeggio', rolled)
    await select('arpeggio', 2, 0)
    await remove(ringing)
    await select('tremolo', 2, 0)
    await remove(ringing.replace(':32', ''))
    await select('laissezVibrer', 2, 0)
    await remove(initial)

    await note(1, 0)
    const slide = initial.replace("d'4", "d'4\\glissando")
    const breath = slide.replace("a'4", "a'4 \\breathe")
    await marking('glissando', slide)
    await note(1, 1)
    await marking('breathe', breath)
    await marking('caesura', breath.replace('\\breathe', '\\caesura'))
    await select('breath', 1, 1)
    await remove(slide)
    await select('glissando', 1, 0)
    await remove(initial)
    assert.deepEqual((await check(await source())).errors, [])
    assert.deepEqual(errors, [])
  })
