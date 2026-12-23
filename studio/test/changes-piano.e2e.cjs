'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')

test('piano miniature · alto clef at E, B-flat and dotted Andante at G, remove only the shared key',
  { timeout: 90000 }, async t => {
    const initial = await fs.readFile(path.join(__dirname, '../templates/score.ly'), 'utf8')
    const alto = initial.replace("upper.2 = { g'4( e'8", "upper.2 = { g'4( \\clef alto e'8")
    const flats = alto.replace('\\upper.2 |', '\\key bf \\major \\upper.2 |')
      .replace('\\lower.2 |', '\\key bf \\major \\lower.2 |')
    const andante = text => text.replace('\\upper.2 |', '\\tempo "Andante" 4. = 72 \\upper.2 |')
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-piano-changes-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Piano'), initial)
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
    const modal = page.locator('#modal')
    const field = name => modal.locator('#setting-local' + name)
    const ring = (stream, index) => page.locator('#pages .noteRing[data-anchor="n:' + stream + '.2:' + index + '/h0"]')
    const { makeIndex } = await import('../renderer/notation.js')
    const { parseMidi } = await import('../renderer/player-midi.js')
    const summary = await inspect(initial)
    const original = await playback(initial)
    const pitches = events => events.map(e => [e.stream, e.bar, e.index, e.pitches])
    const written = pitches(await listEvents(initial))
    const notes = sound => parseMidi(sound.midi).notes
    const keys = sound => notes(sound).map(n => [n.key, n.velocity])
    let index

    async function readScore(expected) {
      const saved = await source()
      assert.equal(saved, expected)
      const events = await listEvents(saved)
      assert.deepEqual(pitches(events), written)
      const layout = await engrave(saved)
      index = makeIndex({ ...layout, summary }, events)
    }
    async function center(anchor) {
      assert.ok(anchor?.width > 0 && anchor.height > 0)
      const rect = await image.boundingBox()
      return [rect.x + (anchor.left + anchor.width / 2) * rect.width,
        rect.y + (anchor.top + anchor.height / 2) * rect.height]
    }
    async function open(change) {
      await ring('upper', 1).waitFor()
      await page.locator('[data-tool=changes]').click()
      const tab = modal.locator('[data-change="' + change + '"]')
      await tab.click()
      assert.equal(await tab.getAttribute('aria-pressed'), 'true')
    }
    async function save(expected, gesture = () => modal.locator('.settingControls button[type=submit]').click()) {
      const previous = await image.getAttribute('src')
      await gesture()
      await modal.waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      await readScore(expected)
    }
    const event = (stream, i) => index.byID.get('n:' + stream + '.2:' + i)
    function verifyChanges(hasKey, hasTempo) {
      const g = event('upper', 0), e = event('upper', 1), a = event('lower', 0)
      assert.deepEqual(g.pitches, ["g'"])
      assert.deepEqual(e.pitches, ["e'"])
      assert.equal(g.clef, 'treble')
      assert.deepEqual(e.clefChange, { value: 'alto', placement: 'inline', removable: true })
      assert.equal(e.clef, 'alto')
      assert.equal(a.clef, 'bass')
      const signs = index.marks[0].filter(m => m.event.bar === '2' && m.signature && m.role !== 'barline')
      const expected = ['m:2/clef@0.0']
      if (hasKey) expected.push('m:2/key@0', 'm:2/key@1')
      if (hasTempo) expected.push('m:2/tempo')
      assert.deepEqual(signs.map(m => m.anchor.a).sort(), expected)
      assert.ok(signs.every(m => m.editable && m.removable))
      const clef = signs.find(m => m.role === 'clef')
      assert.equal(clef.event, e)
      assert.ok(g.heads[0].left < clef.anchor.left && clef.anchor.left < e.heads[0].left)
      for (const first of [g, a]) {
        assert.deepEqual(first.keyChange, hasKey ? { key: 'bf', mode: 'major' } : undefined)
        const mark = signs.find(m => m.role === 'keyChange' && m.event === first)
        if (hasKey) assert.ok(mark.anchor.left < first.heads[0].left)
        if (hasTempo) assert.deepEqual(first.tempo, { label: 'Andante', bpm: 72, unit: '4.', explicit: true })
      }
      if (hasTempo) assert.equal(signs.find(m => m.role === 'tempo').event, g)
      return signs
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await page.locator('#pages .bar').nth(1).scrollIntoViewIfNeeded()
    await readScore(initial)
    await page.mouse.click(...await center(event('upper', 1).heads[0]))
    await open('clef')
    assert.equal(await field('Clef').inputValue(), 'treble')
    await field('Clef').selectOption('alto')
    await save(alto)
    verifyChanges(false, false)
    await open('keyChange')
    assert.equal(await field('Key').inputValue(), 'c/major')
    await field('Key').selectOption('bf/major')
    await save(flats)
    verifyChanges(true, false)
    // Key signatures change MIDI metadata while both hands sound the same.
    assert.deepEqual(notes(await playback(await source())), notes(original))

    await open('tempo')
    assert.equal(await field('Tempo').inputValue(), '92')
    await field('TempoLabel').fill('Andante')
    await field('Unit').selectOption('4.')
    await field('Tempo').fill('72')
    await save(andante(flats))
    const signs = verifyChanges(true, true)
    const faster = await playback(await source())
    assert.deepEqual(keys(faster), keys(original))
    const bars = faster.bar_map.bars
    assert.equal(bars[1].seconds, original.bar_map.bars[1].seconds)
    // At 72 dotted quarters per minute, four quarters last 240/108 s.
    for (const bar of bars.slice(1)) assert.ok(Math.abs(bar.end_seconds - bar.seconds - 240 / 108) < 0.00001)

    // Select the printed lower signature to remove the key in both hands.
    const lower = signs.find(m => m.role === 'keyChange' && m.event.stream === 'lower')
    const [x, y] = await center(lower.anchor)
    await page.mouse.click(x, y)
    const box = page.locator('#pages .markBox')
    await box.waitFor()
    const bounds = await box.boundingBox()
    assert.ok(Math.hypot(bounds.x + bounds.width / 2 - x, bounds.y + bounds.height / 2 - y) < 2)
    await save(andante(alto), () => page.keyboard.press('Delete'))
    await ring('lower', 0).waitFor()
    assert.equal(await box.count(), 0)
    verifyChanges(false, true)
    const final = await source()
    assert.deepEqual((await check(final)).errors, [])
    assert.deepEqual(notes(await playback(final)), notes(faster))
    assert.deepEqual(errors, [])
  })
