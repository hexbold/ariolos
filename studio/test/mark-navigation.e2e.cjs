'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave } = require('../engine.cjs')
const { checkLayout } = require('./check-editor-layout.cjs')

function score(size = 80) {
  const bars = Array.from({ length: size }, (_, i) => i + 1)
  const definitions = bars.flatMap(n => {
    const upper = n === 1 ? "<< { c''4\\p d''4 e''4\\mf f''4 } \\\\ { c'4 d'4\\f e'4 f'4 } >>"
      : n === 2 ? "g'4( a'4 b'4 c''4)" : n === 3 ? 'R1' : "c''4 b'4 a'4 g'4"
    const lower = n === 1 ? 'c4\\mp d4-. e4 f4'
      : n === 2 ? 'r4\\pp g4 a4 g4' : n === size ? 'g4 e4 d4 c4\\p' : 'c4 e4 g4 e4'
    return ['upper.' + n + ' = { ' + upper + ' }', 'lower.' + n + ' = { ' + lower + ' }']
  })
  return emptyScore('piano', 'Dynamik 🎵')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', definitions.join('\n'))
    .replaceAll(/\\(upper|lower)\.1 \|/g, (_, stream) => bars.map(n => '\\' + stream + '.' + n + ' |').join(' '))
}

// Written order differs from both voice order and the order in the SVG.
// The lower mp shares beat 1 with the p. The f is in the second voice.
const sequence = [
  ['n:upper.1:0/m0', 'p'],
  ['n:lower.1:0/m0', 'mp'],
  ['n:upper.1:5/m0', 'f'],
  ['n:upper.1:2/m0', 'mf'],
  ['n:lower.2:0/m0', 'pp'],
  ['n:lower.80:3/m0', 'p'],
]
const all = sequence.map((_, i) => i + 1)

test('marks · browse dynamics by beat, staff and voice across pages, then move one and undo',
  { timeout: 60000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-mark-navigation-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const source = score()
    const { pages } = await engrave(source)
    assert.ok(pages.length > 1)
    const anchors = new Map(pages.flatMap((page, i) => page.anchors.map(a => [a.a, { ...a, page: i }])))
    assert.equal(anchors.get(sequence.at(-1)[0]).page, pages.length - 1)
    const doc = await createProject(path.join(run, 'Dynamics'), source)
    const read = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({ source: await read(), history: await listHistory(doc.directory),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs })
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    page.setDefaultTimeout(10000)
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setContentSize(920, 720))
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    const images = page.locator('#pages .paper > img')
    const browse = page.locator('#markBrowse')
    const counter = page.locator('#markRank'), options = page.locator('#markOptions')
    const scope = options.locator('#markScope'), exact = options.locator('#markExact')
    const prev = page.locator('[data-tool=likePrev]'), next = page.locator('[data-tool=likeNext]')
    const press = key => page.keyboard.press(key)
    async function pick(id, bar) {
      const a = anchors.get(id)
      await page.locator('#pages .bar').nth(bar - 1).evaluate(el => el.scrollIntoView({ block: 'center', inline: 'center' }))
      const rect = await images.nth(a.page).boundingBox()
      await page.mouse.click(rect.x + (a.left + a.width / 2) * rect.width, rect.y + (a.top + a.height / 2) * rect.height)
    }
    async function open(where, same = false) {
      await counter.click()
      await options.waitFor()
      assert.equal(await scope.inputValue(), where)
      assert.equal(await exact.isChecked(), same)
      const bounds = await options.evaluate(el => {
        const r = el.getBoundingClientRect(), anchor = document.querySelector('#markRank').getBoundingClientRect()
        return { width: r.width, left: r.left, right: r.right, bottom: r.bottom, gap: r.top - anchor.bottom,
          center: anchor.left + anchor.width / 2, windowWidth: innerWidth, windowHeight: innerHeight,
          fits: el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1 }
      })
      assert.ok(bounds.fits && bounds.left >= 0 && bounds.right <= bounds.windowWidth &&
        bounds.bottom <= bounds.windowHeight && bounds.gap >= 0 && bounds.gap < 20 &&
        bounds.center > bounds.left && bounds.center < bounds.right, JSON.stringify(bounds))
    }
    async function count(expected) {
      assert.ok(await options.isVisible())
      assert.equal((await counter.innerText()).replace(/\s/g, ''), expected)
    }
    async function escape() {
      await press('Escape')
      await options.waitFor({ state: 'hidden' })
      assert.ok(await page.locator('#markTools').isVisible())
    }
    async function selected(slot, order = all) {
      const [id, value] = sequence[slot - 1]
      const rank = order.indexOf(slot) + 1
      assert.ok(rank)
      const a = anchors.get(id)
      await browse.waitFor()
      await page.waitForFunction(text => document.querySelector('#markRank')?.textContent.replace(/\s/g, '') === text,
        rank + '/' + order.length)
      assert.equal(await page.inputValue('#markValue'), value)
      assert.equal(await prev.isDisabled(), rank === 1)
      assert.equal(await next.isDisabled(), rank === order.length)
      // No Playwright scrolling here. The selected box must already be
      // visible and centered on the native anchor on the correct page.
      await page.waitForFunction(a => {
        const view = document.querySelector('#pages'), rect = view.getBoundingClientRect()
        const paper = view.querySelectorAll('.paper')[a.page]
        const img = paper.querySelector('img').getBoundingClientRect()
        const box = paper.querySelector('.markBox')?.getBoundingClientRect()
        return box?.width > 0 && box.left >= rect.left - 1 && box.top >= rect.top - 1 &&
          box.right <= rect.left + view.clientWidth + 1 && box.bottom <= rect.top + view.clientHeight + 1 &&
          Math.abs(box.left + box.width / 2 - img.left - (a.left + a.width / 2) * img.width) < 2 &&
          Math.abs(box.top + box.height / 2 - img.top - (a.top + a.height / 2) * img.height) < 2
      }, a)
      assert.equal(await page.locator('#pages .markBox').count(), 1)
    }

    await page.locator('#editToggle').click()
    await page.locator('.noteRing').waitFor()
    const before = await snapshot()
    // In entry mode these shortcuts still select the beat inside a rest.
    await pick('n:upper.3:0', 3)
    await page.waitForSelector('.noteRing[data-anchor="n:upper.3:0"]')
    await press('n')
    await press('5')
    await press('Alt+ArrowRight')
    await page.waitForFunction(() => document.querySelector('#restOffset')?.value === '128')
    await press('Alt+ArrowLeft')
    await page.waitForFunction(() => document.querySelector('#restOffset')?.value === '0')
    assert.ok(await browse.isHidden())
    await press('Escape')
    await page.waitForSelector('[data-tool=input][aria-pressed=false]')

    await pick(sequence[0][0], 1)
    await selected(1)
    await checkLayout(page)
    // Staff includes the second voice's f. Voice one skips it and the
    // simultaneous mp on the lower staff. Escape only closes the popover.
    await open('score')
    await scope.selectOption('staff')
    await count('1/3')
    await scope.selectOption('voice')
    await count('1/2')
    await escape()
    await selected(1, [1, 4])
    await press('Alt+ArrowRight')
    await selected(4, [1, 4])
    await open('voice')
    await scope.selectOption('staff')
    await count('3/3')
    await escape()
    await press('Alt+ArrowLeft')
    await selected(3, [1, 3, 4])
    await open('staff')
    await scope.selectOption('voice')
    await count('1/1')
    await escape()
    await selected(3, [3])
    for (const key of ['Alt+ArrowLeft', 'Alt+ArrowRight']) {
      await press(key)
      await selected(3, [3])
    }
    await open('voice')
    await scope.selectOption('score')
    await count('3/6')
    await escape()
    await press('Alt+ArrowLeft')
    await selected(2)
    await press('Alt+ArrowLeft')
    await selected(1)

    // Only the two p markings match, on different staves and pages.
    await open('score')
    await exact.check()
    await count('1/2')
    await escape()
    await press('Alt+ArrowRight')
    await selected(6, [1, 6])
    await open('score', true)
    await scope.selectOption('staff')
    await count('1/1')
    await exact.uncheck()
    await count('3/3')
    await escape()
    await press('Alt+ArrowLeft')
    await selected(5, [2, 5, 6])
    await open('staff')
    await exact.check()
    await count('1/1')
    await escape()
    await selected(5, [5])
    // A staccato belongs to a different family. Neither of the two active
    // filters may carry into the next selection of a dynamic.
    await pick('n:lower.1:1/m0', 1)
    assert.equal(await page.inputValue('#markValue'), '-.')
    await pick(sequence[0][0], 1)
    await selected(1)
    await open('score')
    await escape()
    const language = await page.locator('html').getAttribute('lang')
    await page.locator('#lang').click()
    assert.notEqual(await page.locator('html').getAttribute('lang'), language)
    await checkLayout(page)
    await open('score')
    const reset = options.locator('#markReset')
    assert.ok(await reset.isDisabled())
    await scope.selectOption('staff')
    await exact.check()
    await count('1/1')
    await reset.click()
    await options.waitFor({ state: 'hidden' })
    await selected(1)
    await open('score')
    await escape()
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.deepEqual(await snapshot(), before)

    await press('Alt+ArrowLeft')
    await selected(1)
    await press('Alt+ArrowRight')
    await selected(2)
    await next.click()
    await selected(3)
    await prev.click()
    await selected(2)
    for (let rank = 3; rank <= sequence.length; rank++) {
      await press('Alt+ArrowRight')
      await selected(rank)
    }
    await press('Alt+ArrowRight')
    await selected(6)
    await press('Alt+ArrowLeft')
    await selected(5)
    await press('Alt+ArrowRight')
    await selected(6)
    assert.ok(await page.locator('[data-cmd=undo]').isDisabled())
    assert.deepEqual(await snapshot(), before)

    // Without Alt, an arrow must still move the chosen marking by one note.
    await press('ArrowLeft')
    await page.waitForSelector('[data-cmd=undo]:enabled')
    await page.waitForSelector('#editStrip[aria-busy=false]')
    assert.equal(await read(), source.replace('d4 c4\\p', 'd4\\p c4'))
    assert.equal((await listHistory(doc.directory)).length, before.history.length + 1)
    await press(process.platform === 'darwin' ? 'Meta+z' : 'Control+z')
    await page.waitForSelector('[data-cmd=redo]:enabled')
    assert.equal(await read(), source)
    assert.deepEqual(errors, [])
  })
