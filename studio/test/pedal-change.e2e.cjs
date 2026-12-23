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
const { makeIndex } = require('../renderer/notation.js')

const initial = emptyScore('empty', 'Pedal change').replace('R1',
  "c'8\\sustainOn d'8 e'8\\sustainOff\\p\\sustainOn f'8 g'8 a'8\\sustainOff b'8 c''8")
const short = initial.replace("d'8 e'8\\sustainOff", "d'8\\sustainOff e'8")
const joined = initial.replace('\\sustainOff\\p\\sustainOn', '\\p\\sustainOff\\sustainOn')
const single = joined.replace("\\sustainOn f'8 g'8 a'8\\sustainOff", " f'8 g'8 a'8")
const id = index => 'n:melody.1:' + index

// Each line has two separately printed segments. When the release moves,
// the dynamic stays on E but its source slot changes from /m1 to /m0.
async function geometry(text) {
  const [layout, summary, events, { midi }] = await Promise.all([
    engrave(text), inspect(text), listEvents(text), playback(text),
  ])
  const marks = makeIndex({ ...layout, summary }, events).marks[0]
  const signs = marks.filter(m => m.role === 'dynamic')
  assert.deepEqual(signs.map(m => [m.anchor.a, m.value]), [[id(2) + (text === initial ? '/m1' : '/m0'), 'p']])
  const lines = marks.filter(m => m.role === 'pedal' && m.value === '(')
  assert.deepEqual(lines.map(m => [m.event.index, m.last.index]), text === single
    ? [[0, 2]] : [[0, text === short ? 1 : 2], [2, 5]])
  assert.ok(lines.every(m => m.editable && m.segments.length === 2))
  assert.deepEqual(midi.toString('hex').match(/b040../g), text === single
    ? ['b0407f', 'b04000'] : ['b0407f', 'b04000', 'b0407f', 'b04000'])
  return { lines, midi }
}

test('pedal change · select either side of a shared lift, shorten and rejoin, then erase only the second pedal line',
  { timeout: 60000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-pedal-change-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Pedal'), initial)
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
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    const image = page.locator('#pages .paper > img')
    const menu = page.locator('#modal.selectionMenu')
    const choices = menu.locator('[data-kind=pedal]')
    const grips = page.locator('#pages .spanGrip')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    async function selected(line) {
      await page.locator('#markTools').waitFor()
      assert.deepEqual(await grips.evaluateAll(nodes => nodes.map(n => n.dataset.edge).sort()), ['end', 'start'])
      const rect = await image.boundingBox(), boxes = page.locator('#pages .markBox')
      assert.equal(await boxes.count(), 2)
      for (const [i, { anchor: a }] of line.segments.entries()) {
        const r = await boxes.nth(i).boundingBox()
        assert.ok(Math.hypot(
          r.x + r.width / 2 - rect.x - (a.left + a.width / 2) * rect.width,
          r.y + r.height / 2 - rect.y - (a.top + a.height / 2) * rect.height
        ) < 2, a.a)
      }
    }
    async function notch({ lines }, index) {
      const history = await listHistory(doc.directory)
      const release = lines[0].segments.at(-1).anchor, attack = lines[1].anchor
      assert.ok(release.left + release.width > attack.left)
      const x = (release.left + release.width + attack.left) / 2
      const y = Math.max(release.top, attack.top) + .05 * Math.min(release.height, attack.height)
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + x * rect.width, rect.y + y * rect.height)
      await menu.waitFor()
      assert.deepEqual(await choices.evaluateAll(buttons => buttons.map(b => b.dataset.start).sort()), [id(0), id(2)])
      const option = start => menu.locator('[data-kind=pedal][data-start="' + id(start) + '"]')
      assert.match(await option(0).innerText(), /1 → 2/)
      assert.match(await option(2).innerText(), /2 → 3 \+ 1\/2/)
      await option(index).click()
      await menu.waitFor({ state: 'hidden' })
      await selected(lines.find(m => m.event.index === index))
      assert.deepEqual(await listHistory(doc.directory), history)
    }
    async function save(change, expected) {
      const previous = await image.getAttribute('src')
      await change()
      await page.waitForFunction(src => document.querySelector('#pages .paper > img')?.getAttribute('src') !== src &&
        document.querySelector('#pages .paper > img').naturalWidth > 0 &&
        document.querySelector('#status[data-state=ready]') && document.querySelector('#editStrip[aria-busy=false]'), previous)
      assert.ok(await page.locator('#editFeedback').isHidden())
      const text = await source()
      assert.equal(text, expected)
      assert.deepEqual((await check(text)).errors, [])
      return geometry(text)
    }
    const undo = text => save(() => click('[data-cmd=undo]:enabled'), text)
    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    await page.locator('#zoomPreset').selectOption('150')
    await page.locator('#pages .bar').evaluate(el => el.scrollIntoView({ block: 'center', inline: 'center' }))
    const before = await geometry(initial)
    await notch(before, 0)
    const shortened = await save(() => press('ArrowLeft'), short)
    await selected(shortened.lines[0])
    assert.notDeepEqual(shortened.midi, before.midi)
    const rejoined = await save(() => press('ArrowRight'), joined)
    await selected(rejoined.lines[0])
    assert.deepEqual(rejoined.midi, before.midi)
    await press('Escape')
    await grips.first().waitFor({ state: 'hidden' })
    await notch(rejoined, 2)
    await save(() => press('Backspace'), single)
    assert.equal(await grips.count(), 0)
    assert.deepEqual((await undo(joined)).midi, before.midi)
    await undo(short)
    assert.deepEqual((await undo(initial)).midi, before.midi)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.deepEqual(errors, [])
  })
