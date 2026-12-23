'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { makeIndex } = require('../renderer/notation.js')

const first = "<d' f'>4\\p(\\< r4 g'4 a'4"
const second = "g'4 f'4 e'4 d'4)\\ff"
function piano(third = 'R1', fourth = 'R1') {
  const upper = [first, second, 'R1', 'R1']
  const lower = ["a4 b4 c'2", 'R1', third, fourth]
  const defs = upper.map((music, i) => 'upper.' + (i + 1) + ' = { ' + music + ' } % upper 🎶\n' +
    'lower.' + (i + 1) + ' = { ' + lower[i] + ' } % lower').join('\n')
  let score = emptyScore('piano', 'Passage').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
    .replace('\\clef bass', '\\clef treble')
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score
}

const id = (stream, bar, index) => 'n:' + stream + '.' + bar + ':' + index
const center = a => [a.left + a.width / 2, a.top + a.height / 2]

test('paste · protect occupied music, then independently drag both ends of a copied slur and crescendo',
  { timeout: 90000 }, async t => {
    const initial = piano()
    // The editor can offer a preview with an explicit replacement. Ordinary
    // paste must reject this destination before any save or confirmation.
    await assert.rejects(editScore(initial, {
      action: 'range', operation: 'place', stream: 'upper', bar: '1', index: 0,
      end: { bar: '2', index: 3 }, to: { stream: 'lower', bar: '1', index: 0 },
    }), /destination contains music or markings/)
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-paste-grips-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Passage'), initial)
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
    const grips = page.locator('#pages .markBox .spanGrip')
    const mod = process.platform === 'darwin' ? 'Meta+' : 'Control+'
    const press = key => page.keyboard.press(key)
    const summary = await inspect(initial)
    async function geometry(text) {
      const [layout, events] = await Promise.all([engrave(text), listEvents(text)])
      assert.equal(layout.pages.length, 1)
      return makeIndex({ ...layout, summary }, events)
    }
    let index = await geometry(initial)
    async function point([x, y]) {
      const rect = await image.boundingBox()
      return [rect.x + x * rect.width, rect.y + y * rect.height]
    }
    function head(stream, bar, n) {
      return index.byID.get(id(stream, bar, n)).heads[0]
    }
    async function note(stream, bar, n, extend = false) {
      const a = head(stream, bar, n)
      if (extend) await page.keyboard.down('Shift')
      try { await page.mouse.click(...await point(center(a))) }
      finally { if (extend) await page.keyboard.up('Shift') }
      if (extend) await page.locator('#pages .phraseBand').first().waitFor()
      else await page.locator('#pages .noteRing[data-anchor="' + a.a + '"]').waitFor()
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
      const written = await source()
      assert.equal(written, expected)
      index = await geometry(written)
    }
    function span(role, start, end) {
      const signs = stream => index.marks[0].filter(m => m.event.stream === stream && m.role === role)
      const original = signs('upper'), copy = signs('lower')
      assert.deepEqual(original.map(m => [m.event.id, m.last.id]), [[id('upper', 1, 0), id('upper', 2, 3)]])
      assert.deepEqual(copy.map(m => [m.event.id, m.last.id]), [[id('lower', 3, start), id('lower', 4, end)]])
      assert.ok(copy[0].editable)
      return copy[0]
    }
    async function selected(mark) {
      await page.locator('#markTools').waitFor()
      assert.equal(await grips.count(), 2)
      const rect = await page.locator('#pages .markBox').boundingBox()
      const [x, y] = await point(center(mark.anchor))
      assert.ok(Math.hypot(rect.x + rect.width / 2 - x, rect.y + rect.height / 2 - y) < 2,
        'The selection must follow the copied ' + mark.role)
    }
    async function select(mark) {
      const p = mark.curve ? mark.curve[Math.floor(mark.curve.length / 2)] : center(mark.anchor)
      await page.mouse.click(...await point(p))
      await selected(mark)
    }
    async function drag(edge, n) {
      const grip = await page.locator('#pages .spanGrip[data-edge=' + edge + ']').boundingBox()
      const target = await point(center(head('lower', edge === 'start' ? 3 : 4, n)))
      await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2)
      await page.mouse.down()
      try {
        await page.mouse.move(...target, { steps: 10 })
        await page.locator('#pages.dragging .dropHalo').waitFor()
      } finally { await page.mouse.up() }
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await note('upper', 1, 0)
    await note('upper', 2, 3, true)
    await press(mod + 'c')
    await note('lower', 1, 0)
    await press(mod + 'v')
    await page.locator('#modal.rebarPreview .passageWarning').waitFor()
    assert.equal(await source(), initial)
    await press('Escape')
    await page.locator('#modal').waitFor({ state: 'hidden' })
    assert.equal(await source(), initial)

    await note('lower', 3, 0)
    await save(() => press(mod + 'v'), piano(first, second))
    await page.locator('#pages .phraseBand').first().waitFor()
    assert.deepEqual(index.byID.get(id('lower', 3, 0)).pitches, ["d'", "f'"])
    assert.deepEqual(index.byID.get(id('lower', 3, 1)).pitches, [])
    assert.equal(index.byID.get(id('lower', 4, 3)).dynamic, 'ff')
    span('slur', 0, 3)
    await select(span('hairpin', 0, 3))

    // The ff stays on the final D when the crescendo moves away from it.
    const short = "g'4 f'4 e'4\\! d'4)\\ff"
    const late = "<d' f'>4\\p( r4 g'4\\< a'4"
    await save(() => drag('end', 2), piano(first, short))
    await selected(span('hairpin', 0, 2))
    await save(() => drag('start', 2), piano(late, short))
    await selected(span('hairpin', 2, 2))
    await select(span('slur', 0, 3))

    const curved = "<d' f'>4\\p r4 g'4\\<( a'4"
    await save(() => drag('start', 2), piano(curved, short))
    await selected(span('slur', 2, 3))
    await save(() => drag('end', 1), piano(curved, "g'4 f'4) e'4\\! d'4\\ff"))
    await selected(span('slur', 2, 1))
    span('hairpin', 2, 2)
    assert.equal((await playback(await source())).bar_map.bars.length, 4)
    assert.deepEqual(errors, [])
  })
