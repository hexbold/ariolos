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
const { checkLayout } = require('./check-editor-layout.cjs')

const initial = emptyScore('jazz', 'Drum entry')
const groove = initial.replace('\\drummode { R1 }', '\\drummode { <bd hh>8 hh8 <sn hh>8 hho8 r2 }')
const tom = groove.replace('hho8', 'tomml8')
const snare = groove.replace('hho8', 'sn8')
const removed = groove.replace('<sn hh>8', 'sn8')
const rest = index => 'n:drumPart.1:' + index
const head = (index, h = 0) => rest(index) + '/h' + h

async function verifyMusic(text) {
  const [status, { pages }, { midi, bar_map }] = await Promise.all([check(text), engrave(text), playback(text)])
  assert.deepEqual(status.errors, [])
  const last = text === tom ? 47 : text === snare ? 38 : 46
  const strokes = [[36, 42], [42], text === removed ? [38] : [38, 42], [last]]
  const notes = parseMidi(midi, bar_map).notes
  assert.ok(notes.every(n => n.channel === 9 && n.drum))
  assert.deepEqual(notes.map(n => [n.key, n.time, n.end]), strokes.flatMap((keys, i) =>
    keys.map(key => [key, i * .3125, (i + 1) * .3125])))

  const heads = pages[0].anchors.filter(a => a.role === 'note_head')
  assert.deepEqual(heads.map(a => a.a), strokes.flatMap((keys, i) => keys.map((_, h) => head(i, h))))
  const at = (index, h) => heads.find(a => a.a === head(index, h))
  assert.equal(at(0).left, at(0, 1).left)
  assert.ok(at(0).top > at(2).top && at(2).top > at(0, 1).top)
  if (text !== removed) {
    assert.equal(at(2).left, at(2, 1).left)
    assert.equal(at(2, 1).top, at(1).top)
  }
  // Open hi-hat uses the same staff line as the closed one, plus its own circle.
  assert.equal(at(3).top === at(1).top, last === 46)
  assert.equal(pages[0].svg.includes('data-role="articulation" data-a="' + rest(3) + '/m0"'), last === 46)
}

test('drums · stack eighths, change one instrument, preview a pad and remove only the clicked hi-hat',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-drum-input-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Drums'), initial)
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
    const pad = drum => page.locator('#drumPads button[data-drum="' + drum + '"]')
    const undo = () => click('[data-cmd=undo]:enabled')
    const redo = () => click('[data-cmd=redo]:enabled')
    const ring = id => page.locator('.noteRing[data-anchor="' + id + '"]').waitFor()
    async function select(id) {
      const { pages } = await engrave(await source())
      const anchor = pages[0].anchors.find(a => a.a === id)
      assert.ok(anchor, id)
      const point = await image.evaluate((img, a) => {
        const view = img.closest('#pages'), box = view.getBoundingClientRect()
        const center = () => {
          const r = img.getBoundingClientRect()
          return { x: r.x + r.width * (a.left + a.width / 2), y: r.y + r.height * (a.top + a.height / 2) }
        }
        const { x, y } = center()
        view.scrollBy({ left: x - box.x - box.width / 2, top: y - box.y - box.height / 2, behavior: 'instant' })
        return center()
      }, anchor)
      await page.mouse.click(point.x, point.y)
      await ring(id)
    }
    async function save(gesture, expected, target) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(({ previous, target }) => {
        const q = selector => document.querySelector(selector)
        const img = q('#pages .paper > img')
        return !q('#editFeedback').hidden || (img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
          q('#status[data-state=ready]') && q('#editStrip[aria-busy=false]') &&
          (!target || q('.noteRing')?.dataset.anchor === target))
      }, { previous, target }).catch(async error => {
        assert.deepEqual(errors, [])
        assert.equal(await source(), expected)
        throw error
      })
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      const actual = await source()
      assert.equal(actual, expected)
      await verifyMusic(actual)
    }
    async function layout() {
      await checkLayout(page)
      const overflow = await page.evaluate(() => {
        const view = document.querySelector('#scoreView'), saved = view.getAttribute('style')
        const clipped = []
        try {
          for (const width of [390, 445, 446, 625, 626, 650, 745, 746, 760, 841, 1024, 1120, 1300]) {
            view.style.width = width + 'px'
            view.style.minWidth = view.style.maxWidth = width + 'px'
            for (const element of view.querySelectorAll('#pianoHeader, #drumControls, #drumPads, #drumPads button')) {
              if (element.scrollWidth > element.clientWidth + 1 ||
                  (element.dataset.drum && element.scrollHeight > element.clientHeight + 1))
                clipped.push([width, element.id || element.dataset.drum])
            }
          }
        } finally {
          if (saved == null) view.removeAttribute('style')
          else view.setAttribute('style', saved)
        }
        return clipped
      })
      assert.deepEqual(overflow, [])
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    await page.locator('#zoomPreset').selectOption('125')
    await select(rest(0))
    await pad('sn').waitFor()
    assert.equal(await pad('sn').getAttribute('data-midi'), '38')
    await save(async () => {
      for (const key of ['n', '4', 'a', 'Shift+c', 'c', 'b', 'Shift+c', 'd']) await press(key)
    }, groove, head(3))
    await page.locator('.noteCaret[data-anchor="' + rest(4) + '"]').waitFor()
    await press('Escape')
    await page.locator('[data-tool=select][aria-pressed=true]').waitFor()
    await save(() => press('ArrowUp'), tom, head(3))
    await save(() => press('ArrowDown'), groove, head(3))

    await layout()
    await click('#lang')
    await layout()
    await click('#lang')
    await select(head(3))
    await page.locator('#drumReplace[aria-pressed=false]').waitFor()
    await page.locator('#drumGroup').selectOption('metal')
    assert.ok(await pad('sn').isHidden())
    assert.ok(await pad('cymrb').isVisible())
    const search = page.locator('#drumSearch')
    await search.fill('38')
    assert.equal(await page.locator('#drumPads button:visible').count(), 1)
    assert.ok(await pad('sn').isVisible())
    await press('Escape')
    assert.equal(await search.inputValue(), '')
    assert.equal(await page.locator('#drumGroup').inputValue(), 'all')
    await ring(head(3))
    assert.equal(await source(), groove)
    // Both samples and the fallback percussion synth use buffer sources.
    await page.evaluate(() => {
      const start = AudioBufferSourceNode.prototype.start
      window.padSounds = 0
      AudioBufferSourceNode.prototype.start = function (...args) {
        window.padSounds++
        return Reflect.apply(start, this, args)
      }
    })
    await pad('sn').click()
    await page.waitForFunction(() => window.padSounds > 0)
    assert.equal(await source(), groove)
    await ring(head(3))
    await click('#drumReplace')
    await page.locator('#drumReplace[aria-pressed=true]').waitFor()
    await save(() => pad('sn').click(), snare, head(3))
    await save(undo, groove)

    await select(head(2, 1))
    await page.locator('#drumPads [data-drum=hh].head[aria-pressed=true]').waitFor()
    assert.equal(await pad('sn').getAttribute('aria-pressed'), 'true')
    await save(() => press('Backspace'), removed, head(2))
    await page.locator('#drumPads [data-drum=sn].head[aria-pressed=true]').waitFor()
    assert.equal(await pad('hh').getAttribute('aria-pressed'), 'false')
    await save(undo, groove)
    await save(redo, removed)
    assert.deepEqual(errors, [])
  })
