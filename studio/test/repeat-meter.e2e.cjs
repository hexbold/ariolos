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

const initial = emptyScore('piano', 'Taktwechsel 🎶')
  .replace('lower.1 = { R1 }', [
    'lower.1 = { R1 }', 'upper.2 = { R1 }', 'lower.2 = { R1 }', 'upper.3 = { R1 }', 'lower.3 = { R1 }',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, '\\repeat volta 2 { \\$1.1 | \\$1.2 | \\$1.3 | }')
const three = initial
  .replace(/((?:upper|lower)\.[23] = \{ )R1/g, '$1R2.')
  .replace(/\\(upper|lower)\.2 \|/g, '\\time 3/4 \\$1.2 |')
const occupied = initial.replace('upper.3 = { R1 }', "upper.3 = { c'1 }")

async function printedAndPlayed(source) {
  const [layout, summary, events, status, { midi, bar_map }] = await Promise.all([
    engrave(source), inspect(source), listEvents(source), check(source), playback(source),
  ])
  assert.deepEqual(status.errors, [])
  const index = makeIndex({ ...layout, summary }, events)
  const marks = index.marks.flat()
  assert.deepEqual(marks.filter(m => m.role === 'repeat').map(m =>
    [m.event.stream, m.event.bar, m.anchor.a]).sort(), [['lower', '3', 'r:0/end'], ['upper', '3', 'r:0/end']])
  const signs = marks.filter(m => m.role === 'meterChange' && m.event.bar === '2')
  assert.deepEqual(signs.map(m => m.event.stream).sort(), source === three ? ['lower', 'upper'] : [])
  for (const stream of ['upper', 'lower']) {
    for (const bar of ['1', '2', '3']) {
      const event = index.byID.get('n:' + stream + '.' + bar + ':0')
      assert.equal(event.meter.meter, source === three && bar !== '1' ? '3/4' : '4/4')
      if (source !== occupied || bar !== '3' || stream !== 'upper') assert.ok(event.fullRest)
    }
  }
  // Decode the MIDI itself as well as the map. The silent measures must
  // still occupy the right duration on both passes, including the jump.
  const order = [1, 2, 3, 1, 2, 3]
  const starts = source === three ? [0, 2.5, 4.375, 6.25, 8.75, 10.625] : [0, 2.5, 5, 7.5, 10, 12.5]
  assert.deepEqual(bar_map.bars.map(b => b.n), order)
  assert.deepEqual(bar_map.bars.map(b => b.measure + 1), order)
  assert.deepEqual(bar_map.bars.map(b => b.seconds), starts)
  const audio = parseMidi(midi)
  assert.deepEqual(audio.bars.map(b => b.time), starts)
  assert.equal(audio.duration, source === three ? 12.5 : 15)
  assert.deepEqual(audio.notes.map(n => [n.key, n.time, n.end]), source === occupied
    ? [[60, 5, 7.5], [60, 12.5, 15]] : [])
  return { index, signs }
}

test('meter · resize silent bars inside a piano repeat, erase the printed change and protect occupied repeats',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-repeat-meter-')))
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
    const modal = page.locator('#modal')
    const meter = modal.locator('select#setting-localMeter')
    const submit = modal.locator('.settingControls button[type=submit]')
    const feedback = page.locator('#editFeedback')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    async function point(anchor, bar) {
      await page.locator('#pages .bar').nth(bar - 1).scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      const x = anchor.left + anchor.width / 2, y = anchor.top + anchor.height / 2
      return { x, y, rect, mouse: [rect.x + rect.width * x, rect.y + rect.height * y] }
    }
    async function rest(index, stream, bar) {
      const id = 'n:' + stream + '.' + bar + ':0'
      const { mouse } = await point(index.byID.get(id).heads[0], bar)
      await page.mouse.click(...mouse)
      await page.locator('.noteRing[data-anchor="' + id + '"]').waitFor()
    }
    async function chooseMeter(index) {
      await rest(index, 'lower', 2)
      await click('[data-tool=changes]')
      await click('[data-change=meterChange]')
      await meter.waitFor()
      assert.equal(await meter.inputValue(), '4/4')
      await meter.selectOption('3/4')
    }
    async function save(expected, gesture) {
      const previous = await image.getAttribute('src')
      await gesture()
      await modal.waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
          document.querySelector('#status[data-state=ready]') && !document.querySelector('#editStrip[aria-busy=true]')
      }, previous)
      // Filling the final measure in step input can show the end-of-score hint.
      if (expected === occupied && await feedback.isVisible())
        assert.match(await feedback.textContent(), /Keine weitere Eingabestelle|No further input position/)
      else assert.ok(await feedback.isHidden(), await feedback.textContent())
      const current = await source()
      assert.equal(current, expected)
      return printedAndPlayed(current)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const before = await printedAndPlayed(await source())
    await chooseMeter(before.index)
    assert.ok(await submit.isEnabled())
    const changed = await save(three, () => submit.click())
    const sign = changed.signs.find(m => m.event.stream === 'upper')
    assert.ok(sign.editable && sign.removable)
    const { x, y, rect, mouse } = await point(sign.anchor, 2)
    assert.equal(hitObject(changed.index, sign.page, x, y, rect.width, rect.height)?.mark, sign)
    await page.mouse.click(...mouse)
    await page.locator('[data-tool=changeSignature]').waitFor()
    await page.locator('#pages .markBox').waitFor()
    const restored = await save(initial, () => click('[data-tool=eraseMark]'))

    // A real note in the other hand, one bar beyond the selected rest,
    // blocks a length change. The two visits must still play the same C4.
    await rest(restored.index, 'upper', 3)
    await press('n')
    await press('7')
    await page.locator('#noteValues [data-value="1"][aria-pressed=true]').waitFor()
    const played = await save(occupied, () => click('#pianoKeys [data-midi="60"]'))
    await press('Escape')
    await page.locator('[data-tool=input][aria-pressed=false]').waitFor()
    const unchanged = await snapshot()
    await chooseMeter(played.index)
    assert.ok(await submit.isDisabled())
    const hint = modal.locator('.changePanel:visible .settingHint')
    assert.match(await hint.innerText(), /Wiederhol|repeat/i)
    await press('Enter')
    assert.ok(await meter.isVisible())
    await meter.selectOption('2/2')
    assert.ok(await submit.isEnabled())
    assert.doesNotMatch(await hint.innerText(), /Wiederhol|repeat/i)
    await press('Escape')
    await modal.waitFor({ state: 'hidden' })
    assert.deepEqual(await snapshot(), unchanged)
    await save(initial, () => click('[data-cmd=undo]:enabled'))
    assert.deepEqual(errors, [])
  })
