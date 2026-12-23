'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { engrave, playback } = require('../engine.cjs')
const { projectPart } = require('../ensemble.cjs')

// Keep the jazz template's StaffGroup, PianoStaff, bass and DrumStaff. All
// six staves have an attack on beat three, after the singer's eighth rest.
const initial = emptyScore('jazz', 'Club')
  .replaceAll('trumpetPart', 'vocals')
  .replace('"Trumpet"', '"Gesang"').replace('"Tpt."', '"Ges."').replace('"trumpet"', '"choir aahs"')
  .replace('vocals.1 = { R1 }', "vocals.1 = { c'4 d'8 r8 e'4 g'4 }")
  .replace('tenorSax.1 = { R1 }', "tenorSax.1 = { r4 g'4(\\mp f'4 e'4) } % Tenor 🎷")
  .replace('upper.1 = { R1 }', "upper.1 = { <e' g' b'>2 <d' f' a'>2 }")
  .replace('lower.1 = { R1 }', 'lower.1 = { c2 g,2 }')
  .replace('bassPart.1 = { R1 }', 'bassPart.1 = { c4 e4 g4 a4 }')
  .replace('\\drummode { R1 }', '\\drummode { <bd hh>8 hh8 <sn hh>8 hh8 <bd hh>8 hh8 <sn hh>8 hh8 }')
const written = initial.replace('vocals = {', 'verseOne = \\lyricmode { Heu -- te klingt Jazz }\nvocals = {')
  .replace('} \\vocals\n', '} \\new Voice = "singer" \\vocals\n      \\new Lyrics \\lyricsto "singer" \\verseOne\n')
const revised = written.replace('klingt', 'swingt')
const linked = revised.replace('swingt', 'lebt')
const heads = page => page.anchors.filter(a => a.role === 'note_head').map(a => a.a).sort()

test('lyrics · edit a jazz verse from the score and the linked vocal part, leaving the saxophone free of lyrics',
  { timeout: 60000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-jazz-lyrics-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Club'), initial)
    const read = () => fs.readFile(doc.path, 'utf8')
    const { midi } = await playback(initial)
    let printed = (await engrave(initial)).pages[0]
    const originalHeads = heads(printed)
    for (const stream of ['vocals', 'tenorSax', 'upper', 'lower', 'bassPart', 'drumPart'])
      assert.ok(originalHeads.some(id => id.startsWith('n:' + stream + '.1:')), stream)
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
    const dialog = page.locator('#modal.lyricsDialog')
    const feedback = page.locator('#editFeedback')
    const press = key => page.keyboard.press(key)
    const anchor = id => printed.anchors.find(item => item.a === id)
    async function pick(id) {
      const a = anchor(id)
      assert.ok(a?.width > 0 && a.height > 0, id)
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (a.left + a.width / 2) * rect.width, rect.y + (a.top + a.height / 2) * rect.height)
    }
    async function verify(expected, part) {
      const source = await read()
      assert.equal(source, expected)
      assert.equal(await page.locator('#partView').getAttribute('data-part'), part)
      const view = part ? (await projectPart(source, part)).source : source
      printed = (await engrave(view)).pages[0]
      assert.deepEqual(heads(printed), part ? originalHeads.filter(a => a.startsWith('n:' + part + '.')) : originalHeads)
      const words = [...printed.svg.matchAll(/data-role="lyric" data-a="l:\d+:\d+" aria-label="([^"]+)"/g)]
      const verb = expected === written ? 'klingt' : expected === revised ? 'swingt' : 'lebt'
      if (part === 'tenorSax') {
        assert.doesNotMatch(view, /\\lyricsto|\\lyricmode/)
        assert.ok(!printed.anchors.some(a => a.role === 'lyric'))
      }
      assert.deepEqual(words.map(m => m[1]), expected === initial || part === 'tenorSax' ? [] : ['Heu', 'te', verb, 'Jazz'])
    }
    async function choose(part, expected) {
      const history = await listHistory(doc.directory)
      const previous = await image.getAttribute('src')
      await page.locator('#partView').click()
      await page.locator(part ? '#partList [data-part="' + part + '"]' : '#partFullScore').click()
      await page.waitForFunction(({ previous, part }) => {
        const img = document.querySelector('#pages .paper > img')
        return document.querySelector('#scoreView').dataset.partId === part &&
          img?.naturalWidth > 0 && img.getAttribute('src') !== previous &&
          document.querySelector('#status[data-state=ready]') && !document.querySelector('#editStrip[aria-busy=true]')
      }, { previous, part })
      await verify(expected, part)
      assert.deepEqual(await listHistory(doc.directory), history)
    }
    async function save(button, expected, part = '') {
      const previous = await image.getAttribute('src')
      await page.locator(button).click()
      await dialog.waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src && document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      await verify(expected, part)
    }
    async function openWord(value) {
      // The syllable has index 2, the E4 it belongs to has event index 3.
      const word = anchor('l:0:2')
      assert.ok(word.top > anchor('n:vocals.1:3/h0').top)
      const sax = anchor('n:tenorSax.1:2/h0')
      if (sax) assert.ok(word.top + word.height < sax.top)
      await pick(word.a)
      await page.locator('#markTools').waitFor()
      await press('Enter')
      await dialog.locator('#lyricSyllable').waitFor()
      assert.equal(await dialog.locator('#lyricVerse').inputValue(), '1')
      assert.equal(await dialog.locator('#lyricSyllable').inputValue(), value)
      assert.match(await dialog.locator('#lyricSlot2[aria-pressed=true] small').innerText(), /1 · E4$/)
    }
    async function cancel() {
      await dialog.locator('#lyricCancel').click()
      await dialog.waitFor({ state: 'hidden' })
    }
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await pick('n:vocals.1:0/h0')
    await page.locator('.noteRing[data-anchor="n:vocals.1:0/h0"]').waitFor()
    await press(process.platform === 'darwin' ? 'Meta+l' : 'Control+l')
    await dialog.locator('#lyricText').fill('Heu-te klingt Jazz')
    assert.equal(await read(), initial)
    await save('#lyricApply', written)
    await openWord('klingt')
    await dialog.locator('#lyricSyllable').fill('swingt')
    assert.equal(await read(), written)
    await save('#lyricApply', revised)
    await openWord('swingt')
    await cancel()
    assert.deepEqual((await playback(await read())).midi, midi)
    await save('[data-cmd=undo]:enabled', written)
    await save('[data-cmd=undo]:enabled', initial)
    await save('[data-cmd=redo]:enabled', written)
    await save('[data-cmd=redo]:enabled', revised)

    await choose('vocals', revised)
    await openWord('swingt')
    await dialog.locator('#lyricSyllable').fill('lebt')
    assert.equal(await read(), revised)
    await save('#lyricApply', linked, 'vocals')
    await choose('', linked)
    await openWord('lebt')
    await cancel()
    await choose('tenorSax', linked)
    await pick('n:tenorSax.1:1/h0')
    await page.locator('.noteRing[data-anchor="n:tenorSax.1:1/h0"]').waitFor()
    await press(process.platform === 'darwin' ? 'Meta+l' : 'Control+l')
    await dialog.locator('#lyricText').waitFor()
    assert.equal(await dialog.locator('#lyricText').inputValue(), '')
    assert.equal(await dialog.locator('#lyricVerse option').count(), 1)
    await cancel()
    await choose('', linked)
    await save('[data-cmd=undo]:enabled', revised)
    await save('[data-cmd=redo]:enabled', linked)
    assert.deepEqual((await playback(await read())).midi, midi)
    assert.deepEqual(errors, [])
  })
