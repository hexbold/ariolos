'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { editEnsemble, projectPart } = require('../ensemble.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { checkLayout } = require('./check-editor-layout.cjs')

test('linked part · edit flute, undo and redo in the part, export it and return to the intact piano score',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-linked-part-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    const piano = emptyScore('piano', 'Duo 🎵')
      .replace('upper.1 = { R1 }', "upper.1 = { c'2 d'2 } % rechte Hand")
      .replace('lower.1 = { R1 }', 'lower.1 = { g,1 } % linke Hand')
    const { source: initial } = await editEnsemble(piano, {
      action: 'ensemble', parts: [{ id: 'upper' }, { instrument: 'flute', name: 'Flöte' }],
    })
    const inserted = initial.replace('flutePart.1 = { R1 }', "flutePart.1 = { g'4 r4 r2 }")
    const changed = inserted.replace("flutePart.1 = { g'4", "flutePart.1 = { gs'4")
    assert.deepEqual((await check(initial)).errors, [])
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Duo'), initial)
    const read = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await read(),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
      history: await listHistory(doc.directory),
    })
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
    const image = page.locator('#pages .paper > img').first()
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    const ring = id => page.locator('.noteRing[data-anchor="' + id + '"]').waitFor()
    const feedback = page.locator('#editFeedback')
    const flute = 'flutePart'
    const head = 'n:flutePart.1:0/h0'
    async function ready(id, previous) {
      await page.waitForFunction(({ id, previous }) => {
        const img = document.querySelector('#pages .paper > img')
        return document.querySelector('#scoreView').dataset.partId === id &&
          document.querySelector('#status[data-state=ready]') && img?.naturalWidth > 0 &&
          img.getAttribute('src') !== previous && !document.querySelector('#editStrip[aria-busy=true]')
      }, { id, previous })
    }
    async function choose(id) {
      const state = await snapshot()
      const previous = await image.getAttribute('src')
      const current = await page.locator('#partView').getAttribute('data-part')
      await click('#partView')
      await page.locator('#modal.partSwitcher').waitFor()
      await page.locator('#modal [data-part="' + current + '"][aria-current=true]').waitFor()
      if (id) {
        await page.locator('#partSearch').fill('Flöte')
        await click('#partList button[data-part="' + id + '"]')
      } else await click('#partFullScore[data-part=""]')
      await ready(id, previous)
      assert.equal(await page.locator('#partView').getAttribute('data-part'), id)
      assert.deepEqual(await snapshot(), state)
    }
    async function save(change, expected) {
      const previous = await image.getAttribute('src')
      await change()
      await ready(flute, previous)
      // The entire score is authoritative, down to both piano comments.
      assert.equal(await read(), expected)
      assert.deepEqual((await check(expected)).errors, [])
      assert.ok(await feedback.isHidden(), await feedback.textContent())
    }
    async function at(source, id) {
      const { pages } = await engrave(source)
      const anchor = pages[0].anchors.find(a => a.a === id)
      assert.ok(anchor, id)
      const bounds = await image.boundingBox()
      const x = bounds.x + bounds.width * (anchor.left + anchor.width / 2)
      const y = bounds.y + bounds.height * (anchor.top + anchor.height / 2)
      await page.mouse.click(x, y)
      await ring(id)
      const selected = await page.locator('.noteRing[data-anchor="' + id + '"]').boundingBox()
      assert.ok(Math.abs(selected.x + selected.width / 2 - x) < 3, id)
      assert.ok(Math.abs(selected.y + selected.height / 2 - y) < 3, id)
    }
    await ready('')
    await choose(flute)
    assert.equal(await page.locator('#partView .partViewName').innerText(), 'Flöte')
    await click('#editToggle')
    await at((await projectPart(initial, flute)).source, 'n:flutePart.1:0')
    await checkLayout(page)
    await click('#lang')
    await checkLayout(page)
    await click('#lang')
    await page.locator('#pages').focus()
    await save(async () => {
      await press('n')
      await press('5')
      await press('g')
    }, inserted)
    await page.locator('.noteCaret[data-anchor="n:flutePart.1:1"]').waitFor()
    await press('Escape')
    await at((await projectPart(inserted, flute)).source, head)
    await save(() => press('ArrowUp'), changed)
    await ring(head)
    await save(() => click('[data-cmd=undo]:enabled'), inserted)
    await save(() => click('[data-cmd=redo]:enabled'), changed)
    await at((await projectPart(changed, flute)).source, head)

    // Source line numbers in the extracted part differ from the full score.
    const state = await snapshot()
    await click('#sourceToggle')
    const area = page.locator('#sourceText')
    assert.equal(await area.inputValue(), changed)
    assert.equal(await area.evaluate(a => a.value.slice(a.selectionStart, a.selectionEnd)), "gs'4")
    await press('Escape')
    await area.waitFor({ state: 'hidden' })
    await click('header [data-cmd=export]')
    assert.match(await page.locator('#modal.exportDialog').innerText(), /Flöte/)
    assert.equal(await page.locator('#saveTake').count(), 0)
    await click('#modal [data-format=midi]')
    await page.locator('#busy').waitFor({ state: 'hidden' })
    const out = path.join(doc.directory, 'exports')
    const files = await fs.readdir(out)
    assert.deepEqual(files.map(f => f.normalize()), ['Duo - Flöte.mid'])
    const { notes } = parseMidi(await fs.readFile(path.join(out, files[0])))
    assert.deepEqual(notes.map(n => [n.program, n.key]), [[73, 68]])
    assert.deepEqual(await snapshot(), state)

    await choose('')
    await at(changed, head)
    await at(changed, 'n:upper.1:0/h0')
    await at(changed, 'n:lower.1:0/h0')
    // Beat three is a half rest in the flute and a second half note on
    // the piano. Changing views must not take us back to beat one.
    await at(changed, 'n:upper.1:1/h0')
    const switchByKey = async (label, id) => {
      const previous = await image.getAttribute('src')
      await page.locator('#pages').focus()
      await press('ControlOrMeta+Shift+p')
      await page.locator('#partSearch').fill(label)
      await press('Enter')
      await ready(id, previous)
      assert.equal(await page.locator('#part option').count(), 1)
      assert.equal(await page.locator('#part').inputValue(), '0')
    }
    await switchByKey('Flöte', flute)
    await ring('n:flutePart.1:2')
    await switchByKey('upper', 'upper')
    await ring('n:upper.1:1/h0')
    await choose('')
    await ring('n:upper.1:1/h0')
    assert.equal(await page.locator('#part').inputValue(), '')
    const { midi, bar_map } = await playback(await read())
    assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => n.key).sort((a, b) => a - b), [43, 60, 62, 68])
    assert.deepEqual(await snapshot(), state)
    assert.deepEqual(errors, [])
  })
