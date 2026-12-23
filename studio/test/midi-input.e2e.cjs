'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const initial = emptyScore('empty', 'MIDI input')
const chord = initial.replace('R1', "<c' e' g'>4 r4 r2")
const melody = chord.replace(' r4 r2', " d'4 r2")

// Runs in the disposable renderer. Even a late packet from a closed port
// reaches stale listeners, so a missing disconnect is observable.
function virtualKeyboard() {
  const access = new EventTarget()
  class Input extends EventTarget {
    constructor(id, name) {
      super()
      Object.assign(this, { id, name, type: 'input', state: 'connected', connection: 'closed', opens: 0 })
    }
    async open() { this.opens++; this.connection = 'open'; return this }
    async close() { this.connection = 'closed'; return this }
    send(bytes) {
      this.dispatchEvent(Object.assign(new Event('midimessage'), { data: Uint8Array.from(bytes) }))
    }
  }
  const keys = new Input('keys', 'Virtual keyboard'), other = new Input('other', 'Other controller')
  access.inputs = new Map([[other.id, other], [keys.id, keys]])
  access.outputs = new Map()
  window.testMidi = {
    keys, other, requests: 0, sounds: 0,
    close(unplug = false) {
      if (unplug) {
        keys.state = 'disconnected'
        access.inputs.delete(keys.id)
      }
      keys.connection = 'closed'
      access.dispatchEvent(Object.assign(new Event('statechange'), { port: keys }))
    },
  }
  Object.defineProperty(navigator, 'requestMIDIAccess', {
    value: async options => {
      if (options?.sysex) throw new Error('Unexpected MIDI system exclusive access')
      window.testMidi.requests++
      return access
    },
  })
  // Observe both the sampled piano and the built-in synth with audio muted.
  for (const prototype of [AudioBufferSourceNode.prototype, OscillatorNode.prototype]) {
    const start = prototype.start
    prototype.start = function (...args) {
      window.testMidi.sounds++
      return Reflect.apply(start, this, args)
    }
  }
}

test('MIDI · audition, filter, queue a chord and a note, undo each step and release held keys',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-midi-input-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Keyboard'), initial)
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
    const dock = page.locator('#pianoDock')
    const connected = state => page.locator('#midiSetup[aria-pressed=' + state + ']').waitFor()
    const caret = index => page.locator('.noteCaret[data-anchor="n:melody.1:' + index + '"]').waitFor()
    const held = () => page.locator('#pianoKeys [data-midi].held').evaluateAll(keys => keys.map(k => +k.dataset.midi))
    const send = (messages, port = 'keys') => page.evaluate(({ messages, port }) => {
      for (const bytes of messages) window.testMidi[port].send(bytes)
    }, { messages, port })
    async function connect(channelNumber = '2', windowMs = '65') {
      await click('#midiSetup')
      await page.locator('#midiPort').selectOption('keys')
      const channel = page.locator('#midiChannel')
      assert.deepEqual(await channel.evaluate(el => Array.from(el.options, o => +o.value)),
        Array.from({ length: 17 }, (_, i) => i))
      if (windowMs === '65') assert.equal(await page.locator('#midiWindow').inputValue(), '65')
      else await page.locator('#midiWindow').selectOption(windowMs)
      await channel.selectOption(channelNumber)
      await click('#midiConnect')
      await connected(true)
      await page.locator('#modal').waitFor({ state: 'hidden' })
      assert.equal(await page.evaluate(() => window.testMidi.keys.connection), 'open')
      await page.locator('#pages').focus()
    }
    async function ignored(status = 0x91, port = 'keys') {
      const before = await image.getAttribute('src')
      await caret(0)
      await send([[status, 71, 100]], port)
      assert.deepEqual(await held(), [])
      // Let the entire 65 ms chord window elapse with the key still down.
      await page.waitForTimeout(130)
      await send([[status, 71, 0]], port)
      assert.deepEqual(await held(), [])
      assert.equal(await image.getAttribute('src'), before)
      assert.equal(await source(), initial)
    }
    async function save(gesture, expected, next) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(({ previous, next }) => {
        const q = selector => document.querySelector(selector)
        const img = q('#pages .paper > img')
        return (next !== null && !q('#editFeedback').hidden) || (img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
          q('#status[data-state=ready]') && q('#editStrip[aria-busy=false]') &&
          (next === null ? !q('.noteCaret')?.getClientRects().length : q('.noteCaret')?.dataset.anchor === 'n:melody.1:' + next))
      }, { previous, next }).catch(async error => {
        assert.deepEqual(errors, [])
        assert.equal(await source(), expected)
        throw error
      })
      if (next === null) assert.match(await feedback.textContent(), /Keine weitere Eingabestelle|No further input position/)
      else assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
      assert.deepEqual((await check(expected)).errors, [])
      assert.deepEqual(await held(), [])
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(virtualKeyboard)
    await click('#editToggle')
    await page.locator('.noteRing[data-anchor="n:melody.1:0"]').waitFor()
    if (await dock.isVisible()) {
      await press('k')
      await dock.waitFor({ state: 'hidden' })
    }
    await press('k')
    await connected(false)
    assert.equal(await page.evaluate(() => window.testMidi.requests), 0)
    await assert.rejects(page.evaluate(() => window.studio.midiDiscovery(true)), /MIDI input picker/)
    await page.evaluate(() => document.getElementById('midiSetup').click())
    await page.locator('#modal .midiNotice').waitFor()
    await press('Escape')
    assert.equal(await page.evaluate(() => window.testMidi.requests), 0)
    await connect('0')
    const sounds = await page.evaluate(() => window.testMidi.sounds)
    await send([[0x9f, 69, 100]])
    assert.deepEqual(await held(), [69])
    await page.waitForFunction(n => window.testMidi.sounds > n, sounds)
    await send([[0x8f, 69, 20]])
    assert.deepEqual(await held(), [])
    assert.equal(await source(), initial)
    assert.ok(await page.locator('.noteCaret').isHidden())
    await send([[0x91, 72, 90]])
    assert.deepEqual(await held(), [72])
    await click('#midiSetup')
    await page.locator('#midiDisconnect').waitFor()
    assert.deepEqual(await held(), [])
    await press('Escape')
    await page.locator('#modal').waitFor({ state: 'hidden' })
    await connected(true)
    await send([[0x91, 65, 98]])
    assert.deepEqual(await held(), [65])
    await press('k')
    await dock.waitFor({ state: 'hidden' })
    assert.deepEqual(await held(), [])
    await press('k')
    await connected(false)
    await connect()
    // The device is still listed, but the operating system closes the port.
    await send([[0x91, 69, 90]])
    assert.deepEqual(await held(), [69])
    await page.evaluate(() => window.testMidi.close())
    await connected(false)
    assert.deepEqual(await held(), [])
    await connect()

    await press('n')
    await press('5')
    await caret(0)
    await page.locator('#noteValues [data-value="4"][aria-pressed=true]').waitFor()
    await ignored(0x90)
    await ignored(0x91, 'other')
    await press('k')
    await dock.waitFor({ state: 'hidden' })
    await ignored()
    await press('k')
    await connected(false)
    await connect()
    await click('#midiSetup')
    await page.locator('#midiDisconnect').waitFor()
    await ignored()
    await click('#midiDisconnect')
    await connected(false)
    await page.waitForFunction(() => window.testMidi.keys.connection === 'closed')
    await ignored()
    assert.equal(await page.evaluate(() => window.testMidi.other.opens), 0)

    // Switch devices while the first open() is still pending. Its eventual
    // resolution must neither replace the chosen input nor leave the first one open.
    await page.evaluate(() => {
      const { other } = window.testMidi
      const open = other.open.bind(other)
      other.open = async () => {
        other.connection = 'pending'
        await new Promise(resolve => { window.testMidi.finishOpen = resolve })
        return open()
      }
    })
    await click('#midiSetup')
    const port = page.locator('#midiPort')
    await port.selectOption('other')
    await click('#midiConnect')
    await page.waitForFunction(() => window.testMidi.other.connection === 'pending')
    await port.selectOption('keys')
    await click('#midiConnect')
    await connected(true)
    await page.evaluate(() => window.testMidi.finishOpen())
    await page.waitForFunction(() => window.testMidi.other.connection === 'closed')
    assert.equal(await page.evaluate(() => window.testMidi.keys.connection), 'open')
    await connected(true)
    await ignored(0x91, 'other')
    await caret(0)

    // Both steps arrive in one renderer task, before the first save completes.
    await save(() => send([
      [0x91, 67, 110], [0x91, 60, 94], [0x91, 64, 87],
      [0x81, 60, 0], [0x91, 64, 0], [0x81, 67, 0],
      [0x91, 62, 95], [0x91, 62, 0],
    ]), melody, 2)
    const { midi, bar_map } = await playback(await source())
    assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end]), [
      [60, 0, .625], [64, 0, .625], [67, 0, .625], [62, .625, 1.25],
    ])
    const undo = () => click('[data-cmd=undo]:enabled')
    const redo = () => click('[data-cmd=redo]:enabled')
    await save(undo, chord, 1)
    await save(undo, initial, 0)
    await save(redo, chord, 1)
    await save(redo, melody, 2)

    await save(undo, chord, 1)
    await save(undo, initial, 0)
    await connect('2', '160')
    async function attackBefore(key) {
      // Inject the attack on capture, immediately before the editor receives
      // the real shortcut. Even a slow test runner stays inside the window.
      await page.evaluate(() => window.addEventListener('keydown', () => {
        window.testMidi.keys.send([0x91, 60, 100])
      }, { capture: true, once: true }))
      await press(key)
      await send([[0x81, 60, 0]])
    }
    const quarter = initial.replace('R1', "c'4 r4 r2")
    await press('5')
    await save(() => attackBefore('4'), quarter, 1)
    await page.locator('#noteValues [data-value="8"][aria-pressed=true]').waitFor()
    await save(() => send([[0x91, 62, 95], [0x81, 62, 0]]), quarter.replace('r4', "d'8 r8"), 2)
    await save(undo, quarter, 1)
    await save(undo, initial, 0)
    await page.locator('#pages').focus()
    await press('5')
    // The existing second beat is already a quarter rest. It still consumes
    // one step, even though its source text need not change.
    await save(() => attackBefore('0'), quarter, 2)
    await press('6')
    const full = quarter.replace('r2', "g'2")
    await save(() => send([[0x91, 67, 94], [0x81, 67, 0]]), full, null)
    await click('[data-tool=chord]')
    await page.locator('[data-tool=chord][aria-pressed=true]').waitFor()
    const final = full.replace("g'2", "<g' b'>2")
    await save(() => send([[0x91, 71, 92], [0x81, 71, 0]]), final, null)
    await page.locator('.noteRing[data-anchor="n:melody.1:2/h1"]').waitFor()

    await page.locator('#pages').focus()
    await press('Escape')
    await page.locator('#pianoInput[aria-pressed=false]').waitFor()
    await send([[0x91, 65, 98]])
    assert.deepEqual(await held(), [65])
    await page.evaluate(() => window.testMidi.close(true))
    await connected(false)
    assert.deepEqual(await held(), [])
    assert.equal(await source(), final)
    assert.equal(await page.evaluate(() => window.testMidi.other.opens), 1)
    assert.deepEqual(errors, [])
  })
