'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')

test('voices · enter from beat three, undo to the backwards selection and add a single beat by menu',
  { timeout: 50000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-partial-voice-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const melody = "a4 b4 c'4 d'4"
    const source = emptyScore('piano', 'Counterpoint')
      .replace('upper.1 = { R1 }', 'upper.1 = { ' + melody + ' }')
      .replace('lower.1 = { R1 }', 'lower.1 = { f1 } % Keep bass')
    const doc = await createProject(path.join(run, 'Counterpoint'), source)
    const read = () => fs.readFile(doc.path, 'utf8')
    app = await _electron.launch({
      executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio', path.join(doc.directory, 'Project.ariolos')],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: profile },
    })
    const page = await app.firstWindow()
    page.setDefaultTimeout(7500)
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    const press = async (...keys) => { for (const key of keys) await page.keyboard.press(key) }
    const voice = page.locator('#voice')
    const photo = page.locator('#pages .paper > img')
    const undo = () => press(process.platform === 'darwin' ? 'Meta+z' : 'Control+z')
    const save = async gesture => {
      const old = await photo.getAttribute('src')
      await gesture()
      await page.waitForFunction(old => {
        const image = document.querySelector('#pages .paper > img')
        return document.querySelector('#editStrip[aria-busy=false]') && image?.naturalWidth &&
          image.getAttribute('src') !== old
      }, old)
      assert.deepEqual(errors, [])
    }
    const selected = index => page.locator('.noteRing[data-anchor^="n:upper.1:' + index + '"]').waitFor()
    const phrase = page.locator('#phraseTools:not([hidden])')
    await page.waitForSelector('#status[data-state=ready]')
    await page.click('#editToggle')
    await selected(0)
    await press('ArrowRight','ArrowRight','ArrowRight','Shift+ArrowLeft')
    await phrase.waitFor()
    assert.equal(await voice.isEnabled(), true)
    assert.match(await voice.locator('option[value=partialVoice]').textContent(), /Nur Auswahl|Selection only/)
    await save(() => press('Alt+2'))
    await selected(5)
    assert.equal(await voice.inputValue(), '2')
    const empty = await read()
    assert.equal(empty, source.replace(melody, '<< { ' + melody + ' } \\\\ { s2 r2 } >>'))
    await save(undo)
    await phrase.waitFor()
    assert.equal(await read(), source)
    await save(() => voice.selectOption('partialVoice'))
    assert.equal(await read(), empty)
    await save(() => press('5','f'))
    await save(() => press('g'))
    const result = await read()
    const upper = (await listEvents(result)).filter(e => e.stream === 'upper' && e.voice === 2)
    assert.deepEqual(upper.map(e => [e.onset, e.duration, e.pitches[0]?.[0]]), [[256,'4','f'],[384,'4','g']])
    assert.ok(result.includes(melody))
    assert.ok(result.includes('lower.1 = { f1 } % Keep bass'))
    await press('Escape','Alt+1')
    await selected(3)
    await press('ArrowLeft','ArrowLeft')
    await selected(1)
    await save(() => voice.selectOption('partialVoice'))
    assert.equal(await voice.inputValue(), '3')
    assert.ok((await read()).includes('{ s4 r4 s2 }'))
    await press('Escape')
    await save(() => voice.selectOption('removeVoice'))
    assert.equal(await read(), result)
  })
