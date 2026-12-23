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
const { parseMidi } = require('../renderer/player-midi.js')

const initial = emptyScore('jazz', 'MIDI drums')
const beat = initial.replace('\\drummode { R1 }', '\\drummode { <bd hh>8 <sn hho>8 r4 r2 }')
const combined = beat.replace('upper.1 = { R1 }', "upper.1 = { c'4 r4 r2 }")
const on = key => [0x99, key, 100]
const off = key => [0x89, key, 0]

function virtualInput() {
  const port = Object.assign(new EventTarget(), {
    id: 'kit', name: 'Virtual controller', type: 'input', state: 'connected', connection: 'closed',
    async open() { this.connection = 'open'; return this },
    async close() { this.connection = 'closed'; return this },
  })
  const access = Object.assign(new EventTarget(), { inputs: new Map([[port.id, port]]), outputs: new Map() })
  Object.defineProperty(navigator, 'requestMIDIAccess', {
    value: async options => {
      if (options?.sysex) throw new Error('Unexpected MIDI system exclusive access')
      return access
    },
  })
  window.sendMidi = messages => {
    if (port.connection !== 'open') throw new Error('Virtual controller disconnected')
    for (const data of messages)
      port.dispatchEvent(Object.assign(new Event('midimessage'), { data: Uint8Array.from(data) }))
  }
}

test('MIDI · switch from keys to drum pads and back, preserving the port and clearing held lights',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-drum-midi-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'MIDI drums'), initial)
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
    const image = page.locator('#pages .paper > img'), feedback = page.locator('#editFeedback')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const send = (...messages) => page.evaluate(bytes => window.sendMidi(bytes), messages)
    const held = () => page.locator('#pianoDock [data-midi].held')
      .evaluateAll(keys => keys.map(k => +k.dataset.midi).sort((a, b) => a - b))
    async function selectRest(stream) {
      const { pages } = await engrave(await source())
      const id = 'n:' + stream + '.1:0'
      const anchor = pages[0].anchors.find(a => a.a === id && a.role === 'rest')
      assert.ok(anchor, id)
      const { x, y } = await image.evaluate((img, a) => {
        const view = img.closest('#pages'), box = view.getBoundingClientRect()
        const r = img.getBoundingClientRect(), delta = r.height * (a.top + a.height / 2)
        view.scrollBy({ top: r.y + delta - box.y - box.height / 2, behavior: 'instant' })
        return { x: r.x + r.width * (a.left + a.width / 2), y: img.getBoundingClientRect().y + delta }
      }, anchor)
      await page.mouse.click(x, y)
      await page.locator('.noteRing[data-anchor="' + id + '"]').waitFor()
      assert.equal(await page.locator('#midiSetup').getAttribute('aria-pressed'), 'true')
      assert.deepEqual(await held(), [])
    }
    async function save(gesture, expected, next) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(({ previous, next }) => {
        const q = selector => document.querySelector(selector)
        const img = q('#pages .paper > img')
        return !q('#editFeedback').hidden || (img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
          q('#status[data-state=ready]') && q('#editStrip[aria-busy=false]') && q('.noteCaret')?.dataset.anchor === next)
      }, { previous, next }).catch(async error => {
        assert.deepEqual(errors, [])
        assert.equal(await source(), expected)
        throw error
      })
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
      assert.deepEqual(await held(), [])
      assert.deepEqual((await check(expected)).errors, [])
      const { midi, bar_map } = await playback(expected)
      const notes = parseMidi(midi, bar_map).notes
      assert.deepEqual(notes.filter(n => n.drum).map(n => [n.channel, n.key, n.time, n.end]), [
        [9, 36, 0, .3125], [9, 42, 0, .3125], [9, 38, .3125, .625], [9, 46, .3125, .625],
      ])
      assert.deepEqual(notes.filter(n => !n.drum).map(n => [n.program, n.key, n.time, n.end]),
        expected === combined ? [[0, 60, 0, .625]] : [])
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(virtualInput)
    await click('#editToggle')
    await page.locator('.noteRing[data-anchor="n:trumpetPart.1:0"]').waitFor()
    await click('#midiSetup')
    await page.locator('#midiPort').selectOption('kit')
    await page.locator('#midiChannel').selectOption('10')
    await click('#midiConnect')
    await page.locator('#midiSetup[aria-pressed=true]').waitFor()
    await send(on(60))
    await page.locator('#pianoKeys [data-midi="60"].held').waitFor()
    await selectRest('drumPart')
    assert.ok(await page.locator('#pianoKeys').isHidden())
    await send(off(60), on(42), on(36))
    await page.locator('#drumPads [data-drum=bd].held').waitFor()
    await page.locator('#drumPads [data-drum=hh].held').waitFor()
    assert.deepEqual(await held(), [36, 42])
    await send(off(36), [0x99, 42, 0])
    assert.deepEqual(await held(), [])
    assert.equal(await source(), initial)

    await press('n')
    await press('4')
    await page.locator('.noteCaret[data-anchor="n:drumPart.1:0"]').waitFor()
    // Reject the whole chord if one key is outside the General MIDI kit.
    await send(on(38), on(82), off(38), off(82))
    await feedback.waitFor()
    assert.match(await feedback.textContent(), /35.*81/)
    assert.equal(await source(), initial)
    await press('Escape')
    await press('n')
    await press('4')
    await page.locator('#noteValues [data-value="8"][aria-pressed=true]').waitFor()
    await save(() => send(
      [0x90, 40, 100], [0x80, 40, 0],
      on(42), on(36), off(42), off(36),
      on(46), on(38), off(46), off(38),
    ), beat, 'n:drumPart.1:2')
    await page.locator('#drumPads [data-drum=sn].head[aria-pressed=true]').waitFor()
    await page.locator('#drumPads [data-drum=hho][aria-pressed=true]').waitFor()

    await press('Escape')
    await send(on(46))
    await page.locator('#drumPads [data-drum=hho].held').waitFor()
    await selectRest('upper')
    assert.ok(await page.locator('#drumPads').isHidden())
    await send(off(46), on(60))
    await page.locator('#pianoKeys [data-midi="60"].held').waitFor()
    await send(off(60))
    assert.equal(await source(), beat)
    await press('n')
    await press('5')
    await page.locator('.noteCaret[data-anchor="n:upper.1:0"]').waitFor()
    await save(() => send(on(60), off(60)), combined, 'n:upper.1:1')
    await save(() => click('[data-cmd=undo]:enabled'), beat, 'n:upper.1:0')
    await save(() => click('[data-cmd=redo]:enabled'), combined, 'n:upper.1:1')
    assert.deepEqual(errors, [])
  })
