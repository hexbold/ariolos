'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const execFile = require('node:util').promisify(require('node:child_process').execFile)
const { paths } = require('../start.cjs')
const { createProject, readScore } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const initial = emptyScore('piano', 'Stimmen 🎵')
  .replace('upper.1 = { R1 }', '% 🎵 Melodie\nupper.1 = { R1 } % Triolenstimme')
  .replace('lower.1 = { R1 }', 'lower.1 = { c4\\p g,4 a,4 f,4 } % Begleitung')
const score = (...lines) => initial.replace('R1', lines.length === 1 ? lines[0] :
  '<< ' + lines.map(line => '{ ' + line + ' }').join(' \\\\ ') + ' >>')
const phrase = "\\tuplet 3/2 { c'8 d'8 e'8 } f'8 r8 r2"
const corrected = phrase.replace("d'8", "ds'8")
const unison = score(corrected, 'g1', 'g4 r4 r2', 'r1')
const changed = score(corrected, 'g1', 'gs4 r4 r2', 'r1')
const final = score(corrected, 'g1', 'gs4 r4 r2')
const id = (index, note = true, staff = 'upper') => 'n:' + staff + '.1:' + index + (note ? '/h0' : '')

async function timing(source, third = false) {
  const { midi, bar_map } = await playback(source)
  const beat = bar_map.ppq
  assert.equal(bar_map.bars.length, 1)
  assert.equal(bar_map.duration_ticks, 4 * beat)
  const tick = time => Math.round(time * 4 * beat / bar_map.duration_seconds)
  const notes = parseMidi(midi, bar_map).notes.map(n => [n.key, tick(n.time), tick(n.end)])
  assert.deepEqual(notes.sort((a, b) => a[0] - b[0]), [
    [41, 3 * beat, 4 * beat], [43, beat, 2 * beat], [45, 2 * beat, 3 * beat], [48, 0, beat],
    [55, 0, 4 * beat], ...(third ? [[56, 0, beat]] : []),
    [60, 0, beat / 3], [63, beat / 3, 2 * beat / 3], [64, 2 * beat / 3, beat], [65, beat, 1.5 * beat],
  ])
}

test('voices · enter a triplet, correct its middle tone, edit only voice 3 of a unison and match CLI events to print',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-voices-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Stimmen'), initial)
    const read = () => fs.readFile(doc.path, 'utf8')
    const env = { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile }
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env,
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(12500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    const image = page.locator('#pages .paper > img')
    const voice = page.locator('select#voice')
    const feedback = page.locator('#editFeedback')
    const g3 = page.locator('#pianoKeys [data-midi="55"]')
    const press = async (...keys) => {
      for (const key of keys) await page.keyboard.press(key)
    }
    async function selected(anchor, number, name) {
      await page.locator('#pages .noteRing[data-anchor="' + anchor + '"]').waitFor()
      assert.equal(await voice.inputValue(), String(number))
      if (name) assert.equal(await page.locator('#noteName strong').innerText(), name)
    }
    async function save(gesture, expected, anchor, number, name) {
      const previous = await image.getAttribute('src')
      await gesture()
      await page.waitForFunction(({ previous, anchor }) => {
        const q = selector => document.querySelector(selector)
        const img = q('#pages .paper > img')
        return q('#editStrip[aria-busy=false]') && (!q('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
            q('#status[data-state=ready]') && q('#pages .noteRing')?.dataset.anchor === anchor))
      }, { previous, anchor })
      if (await feedback.isVisible()) {
        // The whole note reaches the end of voice 2. There is no next caret.
        assert.equal(number, 2, await feedback.textContent())
        assert.match(await feedback.textContent(), /Keine weitere Eingabestelle|No further input position/)
      }
      assert.equal(await read(), expected)
      await selected(anchor, number, name)
    }
    async function pick(anchor) {
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (anchor.left + anchor.width / 2) * rect.width,
        rect.y + (anchor.top + anchor.height / 2) * rect.height)
    }
    async function compare(expected, count) {
      const current = await readScore(doc.directory)
      assert.equal(current.source, expected)
      const [{ stdout }, { pages }] = await Promise.all([
        execFile(process.execPath, [path.join(__dirname, '../ariolos'), '--json', 'events', doc.directory], { env }),
        engrave(current.source),
      ])
      const { hash, events } = JSON.parse(stdout)
      assert.equal(hash, current.hash)
      const upper = events.filter(e => e.stream === 'upper')
      const lower = events.filter(e => e.stream === 'lower')
      assert.deepEqual(upper.map(e => e.voice), [1, 1, 1, 1, 1, 1, 2, 3, 3, 3, ...(count === 4 ? [4] : [])])
      assert.deepEqual(upper.map(e => e.voiceIndex), [0, 1, 2, 3, 4, 5, 0, 0, 1, 2, ...(count === 4 ? [0] : [])])
      assert.ok(upper.every(e => e.voiceCount === count))
      assert.deepEqual(upper.filter(e => e.tuplet).map(e => e.index), [0, 1, 2])
      assert.deepEqual([upper[3].duration, upper[3].onset], ['8', 128])
      assert.deepEqual(lower.map(e => e.pitches[0]), ['c', 'g,', 'a,', 'f,'])
      assert.equal(pages.length, 1)
      // Some rests in voices 1 and 3 share the exact same rectangle. Follow
      // each voice by arrow from its first printed head to disambiguate them.
      for (const line of [upper, lower]) {
        for (const [i, event] of line.entries()) {
          assert.equal(event.index, i)
          assert.equal(event.bar, '1')
          const anchor = id(i, event.pitches.length, event.stream)
          const mark = pages[0].anchors.find(a => a.a === anchor)
          assert.ok(mark, anchor)
          assert.deepEqual([mark.line, mark.col], [event.line, event.col])
          if (event.pitches.length || event.voice === 4) await pick(mark)
          else await press('ArrowRight')
          await selected(anchor, event.voice || 1)
        }
      }
      assert.equal(await read(), expected)
      return upper
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.locator('#pages').focus()
    await press('n', '5')
    await selected(id(0, false), 1)
    await save(() => press(process.platform === 'darwin' ? 'Meta+3' : 'Control+3'),
      score('\\tuplet 3/2 { r8 r8 r8 } r4 r2'), id(0, false), 1)
    await save(() => press('c', 'd', 'e', 'f'), score(phrase), id(3), 1, 'F4')
    assert.equal(await page.locator('#noteValues [aria-pressed=true]').getAttribute('data-value'), '8')
    assert.equal(await page.locator('[data-tool=tuplet]').getAttribute('aria-pressed'), 'false')
    await press('Escape')
    await page.locator('[data-tool=select][aria-pressed=true]').waitFor()
    const first = (await engrave(await read())).pages[0].anchors.find(a => a.a === id(0))
    await pick(first)
    await selected(id(0), 1, 'C4')
    await save(() => press('Alt+2'), score(phrase, 'r1'), id(6, false), 2)
    await press('7')
    await save(() => g3.click(), score(phrase, 'g1'), id(6), 2, 'G3')
    await press('Escape', 'Alt+1', 'ArrowRight')
    await selected(id(1), 1, 'D4')
    await save(() => press('ArrowUp'), score(corrected, 'g1'), id(1), 1, 'D♯4')
    await timing(await read())

    await press('Alt+2')
    await selected(id(6), 2, 'G3')
    await press('v')
    await page.locator('#graceApply').waitFor()
    assert.match(await page.locator('#modalTitle').textContent(), /Stimme 2|Voice 2/)
    await save(() => page.locator('#graceApply').click(), score(corrected, '\\acciaccatura { a8 } g1'), id(7), 2, 'G3')
    assert.ok(await page.locator('[data-tool=tie]').isDisabled())
    await press('v')
    await save(() => page.locator('#graceRemove').click(), score(corrected, 'g1'), id(6), 2, 'G3')
    await save(() => press('Alt+3'), score(corrected, 'g1', 'r1'), id(7, false), 3)
    await press('5')
    await save(() => g3.click(), score(corrected, 'g1', 'g4 r4 r2'), id(7), 3, 'G3')
    await press('Escape')
    await save(() => press('Alt+4'), unison, id(10, false), 4)
    assert.equal(await voice.locator('option[value=addVoice]').count(), 0)
    await press('Escape')
    await page.locator('[data-tool=select][aria-pressed=true]').waitFor()
    const four = await compare(unison, 4)
    assert.deepEqual(four.slice(6, 8).map(e => [e.onset, e.pitches[0], e.duration]), [[0, 'g', '1'], [0, 'g', '4']])
    await pick((await engrave(unison)).pages[0].anchors.find(a => a.a === id(7)))
    await selected(id(7), 3, 'G3')
    await save(() => press('ArrowUp'), changed, id(7), 3, 'G♯3')
    await press('Alt+4')
    await selected(id(10, false), 4)
    await save(() => voice.selectOption('removeVoice'), final, id(0), 1, 'C4')
    const three = await compare(final, 3)
    assert.deepEqual(three.slice(6, 8).map(e => e.pitches[0]), ['g', 'gs'])
    assert.deepEqual((await check(await read())).errors, [])
    await timing(await read(), true)
    assert.deepEqual(errors, [])
  })
