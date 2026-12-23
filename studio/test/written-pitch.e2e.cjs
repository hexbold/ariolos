'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { projectPart } = require('../ensemble.cjs')
const { check, playback, exportScore } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { checkLayout } = require('./check-editor-layout.cjs')

test('written pitch · the second Bb clarinet plays in concert pitch and keeps its written SVG and view',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-written-pitch-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const initial = emptyScore('orchestra', 'Orchester 🎵')
      .replace('clarinetOne.1 = { R1 }', "clarinetOne.1 = { g'1 } % erste Klarinette")
    const concertC = initial.replace('clarinetTwo.1 = { R1 }', "clarinetTwo.1 = { c'4 r4 r2 }")
    const concertSharp = concertC.replace("clarinetTwo.1 = { c'4", "clarinetTwo.1 = { cs'4")
    assert.deepEqual((await check(initial)).errors, [])
    const doc = await createProject(path.join(run, 'Orchester'), initial)
    const marker = folder => path.join(folder, 'Project.ariolos')
    const read = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await read(),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
      history: await listHistory(doc.directory),
    })
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', marker(doc.directory)],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(12500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    t.after(() => { if (errors.length) console.log('renderer errors', errors) })
    const previous = () => page.locator('#pages .paper > img').first().getAttribute('src')
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const clarinet = 'clarinetTwo'
    const name = page.locator('#noteName')
    const feedback = page.locator('#editFeedback')
    const ring = anchor => page.locator('.noteRing[data-anchor="' + anchor + '"]').waitFor()
    async function ready(id, written, before) {
      await page.waitForFunction(({ id, written, before }) => {
        const img = document.querySelector('#pages .paper > img')
        const view = document.querySelector('#partView').dataset
        return document.querySelector('#scoreView').dataset.partId === id && view.part === id &&
          view.written === written && img?.naturalWidth > 0 && img.getAttribute('src') !== before &&
          document.querySelector('#status[data-state=ready]') && document.querySelector('#busy').hidden &&
          !document.querySelector('#editStrip[aria-busy=true]')
      }, { id, written, before })
    }
    async function selectPart(id, written) {
      const state = await snapshot(), before = await previous()
      await click('#partView')
      if (id) {
        await page.locator('#partSearch').fill(id)
        await click('#partList [data-part="' + id + '"]')
      } else await click('#partFullScore')
      await ready(id, written, before)
      assert.deepEqual(await snapshot(), state)
    }
    async function tune(value) {
      const state = await snapshot(), before = await previous()
      await click('#partView')
      const field = page.locator('#writtenPitch')
      await field.waitFor()
      assert.equal(await field.inputValue(), await page.locator('#partView').getAttribute('data-written'))
      await field.selectOption(value)
      await ready(clarinet, value, before)
      assert.deepEqual(await snapshot(), state)
    }
    async function save(change, expected) {
      const before = await previous()
      await change()
      await ready(clarinet, 'bb', before)
      // The exact score includes every neighbouring staff, directive and comment.
      assert.equal(await read(), expected)
      assert.deepEqual((await check(expected)).errors, [])
      assert.ok(await feedback.isHidden(), await feedback.textContent())
    }
    async function note(pitch, sounds, stream = clarinet) {
      await ring('n:' + stream + '.1:0/h0')
      assert.equal(await name.locator('strong').innerText(), pitch)
      if (!sounds) assert.equal(await name.locator('small').count(), 0)
      else {
        assert.equal(await name.locator('small').innerText(), 'klingt ' + sounds)
        assert.equal(await name.evaluate(button => {
          const box = button.getBoundingClientRect()
          if (getComputedStyle(button, '::after').gridColumnStart !== '2') return false
          return [...button.children].every(c => {
            const r = c.getBoundingClientRect()
            return r.left >= box.left - 1 && r.right <= box.right + 1 && r.top >= box.top - 1 && r.bottom <= box.bottom + 1
          })
        }), true, 'Both written and sounding pitches fit the button')
      }
    }
    await ready('')
    if (await page.locator('html').getAttribute('lang') !== 'de') await click('#lang')
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setContentSize(920, 720))
    await page.waitForFunction(() => window.innerWidth === 920)
    await selectPart(clarinet, '')
    await tune('bb')
    assert.equal(await page.locator('#partView[data-written=bb] .partViewPitch').innerText(), 'B')
    await click('#editToggle')
    await ring('n:clarinetTwo.1:0')
    await save(async () => {
      await press('n')
      await press('5')
      await press('d')
    }, concertC)
    await page.locator('.noteCaret[data-anchor="n:clarinetTwo.1:1"]').waitFor()
    await press('Escape')
    await note('D4', 'C4')
    await save(() => press('ArrowUp'), concertSharp)
    await note('D♯4', 'C♯4')
    await checkLayout(page)
    await tune('')
    await note('C♯4')
    await tune('bb')
    await note('D♯4', 'C♯4')
    await save(() => click('[data-cmd=undo]:enabled'), concertC)
    await note('D4', 'C4')
    await save(() => click('[data-cmd=redo]:enabled'), concertSharp)
    await note('D♯4', 'C♯4')

    const state = await snapshot()
    await selectPart('')
    await note('C♯4')
    const { midi, bar_map } = await playback(await read())
    assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => [n.channel, n.program, n.key]),
      [[6, 71, 67], [7, 71, 61]])
    await selectPart('clarinetOne', '')
    await note('G4', null, 'clarinetOne')
    await selectPart(clarinet, 'bb')
    await note('D♯4', 'C♯4')
    for (const format of ['midi', 'svg']) {
      await click('header [data-cmd=export]')
      const dialog = page.locator('#modal.exportDialog')
      await dialog.waitFor()
      assert.match(await dialog.innerText(), /Clarinet 2/)
      await click('#modal [data-format=' + format + ']')
      await page.locator('#busy').waitFor({ state: 'hidden' })
    }
    const out = path.join(doc.directory, 'exports')
    const files = (await fs.readdir(out)).sort()
    assert.deepEqual(files, ['Orchester - Clarinet 2 - Bb.svg', 'Orchester - Clarinet 2.mid'])
    const notes = parseMidi(await fs.readFile(path.join(out, files[1]))).notes
    assert.deepEqual(notes.map(n => [n.program, n.key]), [[71, 61]])
    const { source } = await projectPart(concertSharp, clarinet)
    const expected = source.replace('\\key c \\major', '\\key d \\major').replace("cs'4", "ds'4")
    assert.ok((await fs.readFile(path.join(out, files[0]))).equals(await exportScore(expected, 'svg')))
    assert.deepEqual(await snapshot(), state)

    // A project containing the same stream names starts at concert pitch.
    const other = await createProject(path.join(run, 'Zweites'), initial)
    await app.evaluate(({ dialog }, file) => {
      dialog.showOpenDialog = async () => ({ canceled: false, filePaths: [file] })
    }, marker(other.directory))
    const before = await previous()
    if (await page.locator('#sidebar').isHidden()) await click('[data-cmd=sidebar]')
    await click('#sidebar [data-cmd=open]')
    await ready('', undefined, before)
    assert.equal(await page.locator('#projectName').innerText(), 'Zweites')
    await selectPart(clarinet, '')
    assert.equal(await fs.readFile(other.path, 'utf8'), initial)
    assert.deepEqual(await snapshot(), state)
    // A standalone staff has no list of other players. The footer opens
    // directly on the pitch selector and can return to ordinary editing.
    const soloSource = emptyScore('empty', 'Solo').replace('melody.1 = { R1 }', "melody.1 = { c'1 }")
    const solo = await createProject(path.join(run, 'Solo'), soloSource)
    await app.evaluate(({ dialog }, file) => {
      dialog.showOpenDialog = async () => ({ canceled: false, filePaths: [file] })
    }, marker(solo.directory))
    const old = await previous()
    if (await page.locator('#sidebar').isHidden()) await click('[data-cmd=sidebar]')
    await click('#sidebar [data-cmd=open]')
    await ready('', '', old)
    await click('#editToggle')
    await note('C4', null, 'melody')
    for (const [tuning, pitch] of [['f', 'G4'], ['', 'C4']]) {
      const was = await previous()
      await click('#partView')
      assert.equal(await page.locator('#partSearch').count(), 0)
      await page.locator('#writtenPitch').selectOption(tuning)
      await ready(tuning ? 'melody' : '', tuning, was)
      await note(pitch, tuning ? 'C4' : null, 'melody')
    }
    assert.equal(await fs.readFile(solo.path, 'utf8'), soloSource)
    assert.deepEqual(errors, [])
  })
