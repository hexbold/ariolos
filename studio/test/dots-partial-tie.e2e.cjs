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

const score = (first = 'R1', second = 'R1') => emptyScore('empty', 'Dots and ties')
  .replace('melody.1 = { R1 }', 'melody.1 = { ' + first + ' }\nmelody.2 = { ' + second + ' }')
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const dotted = "c'4. d'4. e'4"
const shortened = "c'4. d'4 r8 e'4"
const chord = pitch => score(shortened, "<c' " + pitch + "~ g'>4 " + pitch + '4 r2')

async function verifyTie(text, pitch, key) {
  assert.equal(text, chord(pitch))
  assert.deepEqual((await check(text)).errors, [])
  const [start, end, rest] = (await listEvents(text)).filter(e => e.bar === '2')
  assert.equal(start.tied, false)
  assert.deepEqual(start.headMarks.map(h => h.tied), [false, true, false])
  assert.deepEqual(start.pitches, ["c'", pitch, "g'"])
  assert.deepEqual(end.pitches, [start.pitches[1]])
  assert.equal(end.tied, false)
  assert.equal(rest.freeRest, true)
  const { pages } = await engrave(text)
  const anchors = pages.flatMap(p => p.anchors)
  assert.deepEqual(anchors.filter(a => a.role === 'tie').map(a => a.a), ['n:melody.2:0/t1'])
  for (const id of ['n:melody.2:0/h1', 'n:melody.2:1/h0']) {
    assert.ok(anchors.some(a => a.role === 'note_head' && a.a === id), id)
  }
  // At 96 bpm C and G release after one beat. The middle pitch has just
  // one attack across both beats, even after editing its continuation.
  const { parseMidi } = await import('../renderer/player-midi.js')
  const { midi, bar_map } = await playback(text)
  assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end]), [
    [60, 0, 0.9375], [62, 0.9375, 1.5625], [64, 1.875, 2.5],
    [60, 2.5, 3.125], [key, 2.5, 3.75], [67, 2.5, 3.125],
  ])
}

test('dots and ties · change input dots, shorten D and tie only the middle chord head into a rest',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-dots-tie-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Dots'), score())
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
    const feedback = page.locator('#editFeedback')
    const image = page.locator('#pages .paper > img')
    const ring = id => page.locator('#pages .noteRing[data-anchor="' + id + '"]').waitFor()
    const tool = (id, pressed) => page.locator('[data-tool=' + id + '][aria-pressed=' + pressed + ']').waitFor()
    const press = async (...keys) => {
      for (const key of keys) await page.keyboard.press(key)
    }

    async function pick(id) {
      const { pages } = await engrave(await source())
      const a = pages[0].anchors.find(a => a.a === id)
      assert.ok(a, 'Missing printed anchor ' + id)
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const r = await image.boundingBox()
      await page.mouse.click(r.x + (a.left + a.width / 2) * r.width, r.y + (a.top + a.height / 2) * r.height)
      await ring(id)
    }

    async function save(key, expected) {
      const previous = await image.getAttribute('src')
      await press(key)
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            !document.querySelector('#editStrip[aria-busy=true]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await source(), expected)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await page.locator('#editToggle').click()
    await ring('n:melody.1:0')
    await press('n', '5', '.')
    await tool('dot', true)
    await save('c', score("c'4. r8 r2"))
    await save('d', score("c'4. d'4. r4"))
    await press('.')
    await tool('dot', false)
    await save('e', score(dotted))
    await press('.')
    await tool('dot', true)
    await press('Escape')
    await tool('input', false)
    assert.equal(await source(), score(dotted))

    await pick('n:melody.1:1/h0')
    await tool('dot', true)
    await save('.', score(shortened))
    await tool('dot', false)
    await ring('n:melody.1:1/h0')
    await pick('n:melody.2:0')
    await press('n', '5')
    await save('c', score(shortened, "c'4 r4 r2"))
    await save('Shift+e', score(shortened, "<c' e'>4 r4 r2"))
    await save('Shift+g', score(shortened, "<c' e' g'>4 r4 r2"))
    await press('Escape')
    await tool('input', false)
    await pick('n:melody.2:0/h1')
    await save('Shift+t', chord("e'"))
    await ring('n:melody.2:1/h0')
    await verifyTie(await source(), "e'", 64)
    await save('ArrowUp', chord("f'"))
    await ring('n:melody.2:1/h0')
    await verifyTie(await source(), "f'", 65)
    assert.deepEqual(errors, [])
  })
