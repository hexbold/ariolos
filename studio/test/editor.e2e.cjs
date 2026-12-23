'use strict'

// The production renderer gets real pointer events. Native engraving supplies
// coordinates for this fixture, never a hard-coded screen size or editor command.
const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')

const initial = emptyScore('empty', 'Editor')
  .replace('melody.1 = { R1 }', "melody.1 = { d'8~ d'8 r4 e'4\\p f'4 }\nmelody.2 = { g'4\\< a'4 b'4\\! c''4 }")
  .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
const untied = initial.replace('~', '')
const moved = untied.replace("e'4\\p f'4", "e'4 f'4\\p")
const extended = moved.replace("b'4\\! c''4", "b'4 c''4\\!")
const later = extended.replace("g'4\\< a'4", "g'4 a'4\\<")
const chord = extended.replace("d'8 d'8", "<d' fs'>8 d'8")

function longSlur() {
  const bars = Array.from({ length: 16 }, (_, i) => 'melody.' + (i + 1))
  return emptyScore('empty', 'Systems')
    .replace('melody.1 = { R1 }', bars.map((bar, i) =>
      bar + " = { c'4" + (i === 0 ? '(' : '') + " d'4 e'4 f'4" + (i === bars.length - 1 ? ')' : '') + " }").join('\n'))
    .replace('\\melody.1 |', bars.map(bar => '\\' + bar + ' |').join(' '))
}

async function geometry(source) {
  const [{ makeIndex }, layout, summary, events] = await Promise.all([
    import('../renderer/notation.js'), engrave(source), inspect(source), listEvents(source),
  ])
  assert.equal(layout.pages.length, 1)
  const { marks, byID } = makeIndex({ ...layout, summary }, events)
  const center = a => [a.left + a.width / 2, a.top + a.height / 2]
  return {
    note: (bar, index) => center(byID.get('n:melody.' + bar + ':' + index).heads[0]),
    mark: (role, onCurve = false, segment = null) => {
      const match = marks[0].filter(m => m.role === role)
      if (segment == null) assert.equal(match.length, 1, 'Expected one ' + role)
      else assert.ok(match.length > 1, 'Expected a ' + role + ' crossing a system break')
      const { anchor, curve } = match.at(segment ?? 0)
      return onCurve ? curve[Math.floor(curve.length / 2)] : center(anchor)
    },
  }
}

test('editor · delete a tie, move a dynamic and both crescendo grips, enter a chord on the piano',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-editor-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Editor'), initial)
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
    const markBox = page.locator('#pages .markBox')
    const right = markBox.locator('.spanGrip[data-edge="end"]')
    const left = markBox.locator('.spanGrip[data-edge="start"]')
    const feedback = page.locator('#editFeedback')
    const key = midi => page.locator('#pianoKeys [data-midi="' + midi + '"]')
    const fullSource = () => fs.readFile(doc.path, 'utf8')
    const point = async ([u, v]) => {
      const r = await image.boundingBox()
      return [r.x + u * r.width, r.y + v * r.height]
    }
    const center = async locator => {
      const r = await locator.boundingBox()
      assert.ok(r, 'Expected a visible selection or grip')
      return [r.x + r.width / 2, r.y + r.height / 2]
    }
    async function selected(label, location) {
      await page.locator('#markName').waitFor()
      assert.match(await page.locator('#markName').innerText(), label)
      const [x, y] = await center(markBox)
      const [a, b] = await point(location)
      assert.ok(Math.hypot(x - a, y - b) < 2, 'The selection must follow the engraved marking')
    }
    async function drag(from, to) {
      await page.mouse.move(...from)
      await page.mouse.down()
      try {
        await page.mouse.move(...to, { steps: 10 })
        await page.locator('#pages.dragging .dropHalo').waitFor()
      } finally { await page.mouse.up() }
    }
    async function save(gesture, expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      // The stale image and selection can stay visible while the CLI checks
      // the edit. Wait for a fresh page AND completed focus.
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      assert.equal(await feedback.textContent(), '')
      assert.equal(await fullSource(), expected)
      return geometry(expected)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await page.locator('#editToggle').click()
    await page.locator('.noteRing').waitFor()
    await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
    assert.equal(await page.locator('#pianoKeys button').count(), 88)
    assert.equal(await key(62).getAttribute('aria-pressed'), 'true')

    const first = await geometry(initial)
    await page.mouse.click(...await point(first.mark('tie', true)))
    await selected(/^(Tie|Haltebogen)\b/, first.mark('tie'))
    const second = await save(() => page.locator('[data-tool=eraseMark]').click(), untied)
    assert.equal(await markBox.count(), 0)
    assert.ok(await page.locator('#markTools').isHidden())

    await page.mouse.click(...await point(second.mark('dynamic')))
    await selected(/^(Dynamics|Dynamik)\b/, second.mark('dynamic'))
    const third = await save(async () => drag(await center(markBox), await point(second.note(1, 4))), moved)
    await selected(/^(Dynamics|Dynamik)\b/, third.mark('dynamic'))
    assert.equal(await page.locator('#markValue').inputValue(), 'p')

    await page.mouse.click(...await point(third.mark('hairpin')))
    await selected(/^Crescendo\b/, third.mark('hairpin'))
    const end = await center(right)
    const fourth = await save(async () => drag(end, await point(third.note(2, 3))), extended)
    await selected(/^Crescendo\b/, fourth.mark('hairpin'))
    assert.ok((await center(right))[0] > end[0], 'The right grip must follow the new endpoint')

    const start = await center(left)
    const delayed = await save(async () => drag(start, await point(fourth.note(2, 1))), later)
    await selected(/^Crescendo\b/, delayed.mark('hairpin'))
    assert.ok((await center(left))[0] > start[0], 'The left grip must follow the new start')
    const restored = await save(() => page.keyboard.press('Shift+ArrowLeft'), extended)
    await selected(/^Crescendo\b/, restored.mark('hairpin'))
    assert.ok(Math.abs((await center(left))[0] - start[0]) < 2)

    // Without Shift the same shortcut still moves the end, not the start.
    const shorter = await save(() => page.keyboard.press('ArrowLeft'), moved)
    await selected(/^Crescendo\b/, shorter.mark('hairpin'))
    const longer = await save(() => page.keyboard.press('ArrowRight'), extended)
    await selected(/^Crescendo\b/, longer.mark('hairpin'))

    await page.mouse.click(...await point(longer.note(1, 0)))
    await page.locator('.noteRing').waitFor()
    await key(66).click()
    assert.equal(await fullSource(), extended, 'Preview must not change the score')
    await save(() => key(66).click({ modifiers: ['Shift'] }), chord)
    assert.equal(await key(62).getAttribute('aria-pressed'), 'true')
    assert.equal(await key(66).getAttribute('aria-pressed'), 'true')
    assert.equal(await page.locator('#pianoKeys [aria-pressed=true]').count(), 2)

    // Enter digits faster than the CLI can engrave. The intervening quarter
    // rest must survive, and 0 is an open string, never a rest in this mode.
    const digits = chord.replace("d'8 r4 e'4", "d'8-2 r4 e'4-0")
    const keyboard = await geometry(chord)
    await page.mouse.click(...await point(keyboard.note(1, 1)))
    await page.keyboard.press('i')
    await page.locator('#fingerTools').waitFor()
    await page.keyboard.press('2')
    await page.keyboard.press('0')
    await page.locator('.noteRing[data-anchor="n:melody.1:4/h0"]').waitFor()
    assert.equal(await fullSource(), digits)
    await page.keyboard.press('ArrowLeft')
    assert.equal(await page.locator('[data-finger="0"]').getAttribute('aria-pressed'), 'true')
    const one = digits.replace("e'4-0", "e'4")
    const step = await save(() => page.keyboard.press('Backspace'), one)
    await page.keyboard.press('Escape')
    await page.locator('#noteTools').waitFor()
    await page.mouse.click(...await point(step.mark('fingering')))
    await selected(/^(Fingering|Fingersatz)\b/, step.mark('fingering'))
    const corrected = one.replace("d'8-2", "d'8-3")
    const changed = await save(() => page.keyboard.press('3'), corrected)
    await selected(/^(Fingering|Fingersatz)\b/, changed.mark('fingering'))
    const shifted = chord.replace("e'4", "e'4-3")
    const after = await save(() => page.keyboard.press('ArrowRight'), shifted)
    await selected(/^(Fingering|Fingersatz)\b/, after.mark('fingering'))
    await save(() => page.keyboard.press('Backspace'), chord)
    assert.equal(await markBox.count(), 0)

    // Replacing the score externally drops the index. The continuation
    // of a long slur opens the same inspector as its start on another system.
    const long = longSlur()
    const split = await geometry(long)
    await fs.writeFile(doc.path, long)
    await page.locator('#pages .bar').nth(15).waitFor()
    await page.locator('.noteRing').waitFor()
    await page.locator('#pages .bar').nth(15).scrollIntoViewIfNeeded()
    await page.mouse.click(...await point(split.mark('slur', true, -1)))
    await page.locator('#markName').waitFor()
    assert.match(await page.locator('#markName').innerText(), /^(Slur|Legatobogen)\b/)
    assert.ok(await markBox.count() > 1)
    assert.equal(await left.count(), 1)
    assert.equal(await right.count(), 1)
    assert.equal(await markBox.first().locator('.spanGrip[data-edge=start]').count(), 1)
    assert.equal(await markBox.last().locator('.spanGrip[data-edge=end]').count(), 1)
    await save(() => page.keyboard.press('Shift+ArrowRight'), long.replace("c'4( d'4", "c'4 d'4("))
    assert.ok(await markBox.count() > 1)
    assert.equal(await left.count(), 1)
    assert.equal(await right.count(), 1)
    assert.deepEqual(errors, [])
  })
