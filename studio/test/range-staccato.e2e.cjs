'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave } = require('../engine.cjs')

// Keep a staccato on either side of the selection. Only the E inside it
// already has a dot, explicitly placed above the staff.
const initial = emptyScore('empty', 'Staccato 🎵')
  .replace('R1', "b8-. <c'-1 e'-3 g'-5>8\\p r8 d'8_> e'8^\\staccato f'8-4 g'4-.\\f")
const filled = initial.replace('>8\\p', '>8-.\\p').replace("d'8_>", "d'8-._>").replace("f'8-4", "f'8-.-4")
const cleared = initial.replace('^\\staccato', '')

async function signs(source, dots) {
  const { pages } = await engrave(source)
  const anchors = pages[0].anchors
  assert.ok(anchors.some(a => a.a === 'n:melody.1:2' && a.role === 'rest'))
  // Fingerings have the same native role as articulation marks. Check the
  // actual source tokens behind the printed slots, including renumbering.
  const lines = source.split('\n')
  const printed = anchors.filter(a => /\/m\d+$/.test(a.a)).map(a => {
    const token = /^(?:-\.|\^\\staccato|_>|-[1-5]|\\[pf])/.exec(lines[a.line - 1].slice(a.col))
    assert.ok(token, a.a)
    return a.a.slice('n:melody.1:'.length) + ' ' + token[0]
  })
  const slot = source === filled ? 1 : 0
  assert.deepEqual(printed.sort(), [
    '0/m0 -.', '1/m0 -1', '1/m1 -3', '1/m2 -5', '1/m' + (3 + slot) + ' \\p',
    '3/m' + slot + ' _>', '5/m' + slot + ' -4', '6/m0 -.', '6/m1 \\f', ...dots,
  ].sort())
}

test('staccato · Shift+S twice fills then clears a mixed phrase, preserving its selection and other marks',
  { timeout: 60000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-staccato-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Staccato'), initial)
    const read = () => fs.readFile(doc.path, 'utf8')
    await signs(initial, ['4/m0 ^\\staccato'])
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
    const toggle = () => page.keyboard.press('Shift+s')
    const undo = () => page.locator('[data-cmd=undo]:enabled').click()
    async function selected() {
      await page.locator('#pages .noteRing[data-anchor="n:melody.1:5/h0"]').waitFor()
      await page.locator('#pages .phraseBand').waitFor()
      assert.match(await page.locator('#phraseName').innerText(), /^(Takt|Bar) 1 · 5 (Positionen|positions)$/)
    }
    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src && document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await read(), expected)
    }
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.locator('#editToggle').click()
    await page.locator('#pages .noteRing[data-anchor="n:melody.1:0/h0"]').waitFor()
    await page.keyboard.press('ArrowRight')
    for (let i = 0; i < 4; i++) await page.keyboard.press('Shift+ArrowRight')
    await selected()
    await save(toggle, filled)
    await selected()
    await signs(await read(), ['1/m3 -.', '3/m0 -.', '4/m0 ^\\staccato', '5/m0 -.'])
    await save(toggle, cleared)
    await selected()
    await signs(await read(), [])
    await save(undo, filled)
    await save(undo, initial)
    assert.deepEqual(errors, [])
  })
