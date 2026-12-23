'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory, readSnapshot } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { makeIndex, hitObject } = require('../renderer/notation.js')
const { checkLayout } = require('./check-editor-layout.cjs')

const bars = [
  "c'4\\mp r4 d'4 e'4", "f'4\\< g'4 a'4\\! r4",
  "g'4\\p\\< a'4 b'4\\f\\> c''4", "d''4 e''4\\p r2",
]
const initial = emptyScore('empty', 'Dynamik 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
const resting = initial.replace("c'4\\mp r4", "c'4 r4\\mp")
const moved = resting.replace("r4\\mp d'4", "r4 d'4\\mp")
const extended = moved.replace("a'4\\! r4", "a'4 r4\\!")
const reversed = moved.replace("g'4\\p\\<", "g'4\\p\\>")
const removed = reversed.replace("b'4\\f\\>", "b'4\\f")

async function geometry(source) {
  const [layout, summary, events] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  assert.equal(layout.pages.length, 1)
  const index = makeIndex({ ...layout, summary }, events)
  const marks = index.marks[0]
  function sign(id, role, end) {
    const mark = marks.find(m => m.anchor.a === 'n:melody.' + id)
    assert.ok(mark?.editable, id)
    assert.equal(mark.role, role)
    if (end) assert.equal(mark.last?.id, 'n:melody.' + end)
    const a = mark.anchor
    const hit = hitObject(index, 0, a.left + a.width / 2, a.top + a.height / 2, 1040, 1471)
    assert.ok(hit?.mark === mark, id + ' is independently clickable')
    return a
  }
  return {
    sign,
    head: id => index.byID.get('n:melody.' + id).heads[0],
    rest: id => {
      const event = index.byID.get('n:melody.' + id)
      assert.equal(event.heads[0].role, 'rest')
      return event.heads[0]
    },
    hairpins: marks.filter(m => m.role === 'hairpin').map(m => [m.anchor.a, m.operation, m.last?.id]),
    levels: marks.filter(m => m.role === 'dynamic').map(m => [m.anchor.a, m.value]),
  }
}

test('hairpins · snap dynamics and grips to rests, then change each side of a shared forte independently',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-hairpins-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    assert.deepEqual((await check(initial)).errors, [])
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Dynamik'), initial)
    const read = () => fs.readFile(doc.path, 'utf8')
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(12500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    t.after(() => { if (errors.length) console.log('renderer errors', errors) })
    const image = page.locator('#pages .paper > img')
    const selection = page.locator('#pages .markBox')
    const grip = selection.locator('.spanGrip[data-edge=end]')
    const feedback = page.locator('#editFeedback')
    const click = selector => page.locator(selector).click()
    const press = key => page.keyboard.press(key)
    async function point(anchor) {
      const box = await image.boundingBox()
      return [box.x + box.width * (anchor.left + anchor.width / 2), box.y + box.height * (anchor.top + anchor.height / 2)]
    }
    async function center(element) {
      const box = await element.boundingBox()
      assert.ok(box)
      return [box.x + box.width / 2, box.y + box.height / 2]
    }
    async function selected(anchor, label) {
      await page.locator('#markName').waitFor()
      assert.match(await page.locator('#markName').innerText(), label)
      const [x, y] = await point(anchor), [u, v] = await center(selection)
      assert.ok(Math.hypot(x - u, y - v) < 2, 'The selection must track ' + anchor.a)
    }
    async function pick(anchor, label) {
      await page.mouse.click(...await point(anchor))
      await selected(anchor, label)
    }
    async function dragMark(element, anchor, hint = /Pause|Rest/) {
      const [x, y] = await point(anchor)
      await page.mouse.move(...await center(element))
      await page.mouse.down()
      try {
        await page.mouse.move(x, y, { steps: 12 })
        const halo = page.locator('#pages.dragging .dropHalo')
        await halo.waitFor()
        const [u, v] = await center(halo)
        assert.ok(Math.hypot(x - u, y - v) < 2, anchor.a)
        assert.match(await page.locator('#pages.dragging .dropGhost').innerText(), hint)
      } finally { await page.mouse.up() }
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
      return geometry(expected)
    }
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await click('#editToggle')
    await page.locator('.noteRing').waitFor()
    const first = await geometry(initial)
    const dynamic = /^(Dynamics|Dynamik)\b/
    await pick(first.sign('1:0/m0', 'dynamic'), dynamic)
    const paused = await save(() => dragMark(selection, first.rest('1:1')), resting)
    await selected(paused.sign('1:1/m0', 'dynamic'), dynamic)
    assert.equal(await page.locator('#markValue').inputValue(), 'mp')
    const next = await save(() => press('ArrowRight'), moved)
    await selected(next.sign('1:2/m0', 'dynamic'), dynamic)

    await pick(next.sign('2:0/m0', 'hairpin', '2:2'), /^Crescendo\b/)
    const [before] = await center(grip)
    const longer = await save(() => dragMark(grip, next.rest('2:3')), extended)
    await selected(longer.sign('2:0/m0', 'hairpin', '2:3'), /^Crescendo\b/)
    assert.ok((await center(grip))[0] > before)
    const shorter = await save(() => press('ArrowLeft'), moved)
    await selected(shorter.sign('2:0/m0', 'hairpin', '2:2'), /^Crescendo\b/)
    assert.ok(Math.abs((await center(grip))[0] - before) < 2)

    // Both sides use /m1. The forte at /m0 is the first span's implicit
    // stop, and must remain the opening dynamic of the next span.
    await pick(shorter.sign('3:2/m0', 'dynamic'), dynamic)
    const detached = moved.replace("b'4\\f\\>", "b'4")
    const peak = detached.replace("d''4", "d''4\\f\\>")
    const earlier = detached.replace("c''4", "c''4\\f\\>")
    const shifted = await save(() => dragMark(selection, shorter.head('4:0'), /beide Gabeln|both hairpins/), peak)
    await selected(shifted.sign('4:0/m0', 'dynamic'), dynamic)
    shifted.sign('3:0/m1', 'hairpin', '4:0')
    shifted.sign('4:0/m1', 'hairpin', '4:1')
    const returned = await save(() => press('ArrowLeft'), earlier)
    await selected(returned.sign('3:3/m0', 'dynamic'), dynamic)
    await save(() => click('[data-cmd=undo]:enabled'), peak)
    await save(() => click('[data-cmd=undo]:enabled'), moved)
    await pick(shorter.sign('3:0/m1', 'hairpin', '3:2'), /^Crescendo\b/)
    const turned = await save(() => click('[data-tool=reverse]'), reversed)
    await selected(turned.sign('3:0/m1', 'hairpin', '3:2'), /^Decrescendo\b/)
    assert.deepEqual(turned.levels, next.levels)
    await pick(turned.sign('3:2/m1', 'hairpin', '4:1'), /^Decrescendo\b/)
    const erased = await save(() => press('Backspace'), removed)
    assert.deepEqual(erased.hairpins, [
      ['n:melody.2:0/m0', 'crescendo', 'n:melody.2:2'],
      ['n:melody.3:0/m1', 'decrescendo', 'n:melody.3:2'],
    ])
    assert.deepEqual(erased.levels, next.levels)
    assert.equal(await selection.count(), 0)
    await pick(erased.sign('3:2/m0', 'dynamic'), dynamic)
    assert.equal(await page.locator('#markValue').inputValue(), 'f')
    const undo = text => save(() => click('[data-cmd=undo]:enabled'), text)
    const redo = text => save(() => click('[data-cmd=redo]:enabled'), text)
    assert.deepEqual((await undo(reversed)).hairpins, turned.hairpins)
    assert.deepEqual((await undo(moved)).hairpins, next.hairpins)
    await redo(reversed)
    assert.deepEqual((await redo(removed)).hairpins, erased.hairpins)
    // Start from a rest without making a range. Set both dynamic levels
    // directly on the selected shape and keep its grips when /m0 becomes /m1.
    await page.mouse.click(...await point(erased.rest('1:1')))
    await page.locator('.noteRing[data-anchor="n:melody.1:1"]').waitFor()
    const simple = removed.replace("r4 d'4\\mp", "r4\\< d'4\\mp")
    const created = await save(() => press('Shift+Comma'), simple)
    await selected(created.sign('1:1/m0', 'hairpin', '1:2'), /^Crescendo\b/)
    const from = page.locator('#hairpinFrom'), to = page.locator('#hairpinTo')
    assert.equal(await from.inputValue(), '')
    assert.equal(await to.inputValue(), 'mp')
    const start = simple.replace("r4\\<", "r4\\p\\<")
    const soft = await save(() => from.selectOption('p'), start)
    await selected(soft.sign('1:1/m1', 'hairpin', '1:2'), /^Crescendo\b/)
    const louder = start.replace("d'4\\mp", "d'4\\ff")
    const loud = await save(() => to.selectOption('ff'), louder)
    await selected(loud.sign('1:1/m1', 'hairpin', '1:2'), /^Crescendo\b/)
    assert.equal(await from.inputValue(), 'p')
    assert.equal(await to.inputValue(), 'ff')
    await checkLayout(page)
    await click('#lang')
    await checkLayout(page)
    await click('#lang')
    const noEnd = louder.replace("d'4\\ff", "d'4\\!")
    const withoutLevel = await save(() => to.selectOption(''), noEnd)
    await selected(withoutLevel.sign('1:1/m1', 'hairpin', '1:2'), /^Crescendo\b/)
    assert.equal(await to.inputValue(), '')
    const resized = noEnd.replace("d'4\\! e'4", "d'4 e'4\\!")
    const longerAgain = await save(() => press('ArrowRight'), resized)
    await selected(longerAgain.sign('1:1/m1', 'hairpin', '1:3'), /^Crescendo\b/)
    const history = await listHistory(doc.directory)
    const versions = await Promise.all(history.map(item => readSnapshot(doc.directory, item.id)))
    for (const text of [initial, resting, moved, extended, reversed, removed]) assert.ok(versions.includes(text))
    assert.deepEqual(errors, [])
  })
