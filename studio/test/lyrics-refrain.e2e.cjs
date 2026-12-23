'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject, listHistory } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave } = require('../engine.cjs')

const initial = emptyScore('empty', 'Refrain')
  .replace('melody.1 = { R1 }', [
    "melody.1 = { c'4 d'4 e'4 r4 } % vor dem Refrain 🎵",
    "melody.2 = { g'4 a'4 g'4 c''4 }",
    'verseOne = \\lyricmode { Hörst du schon hel -- len Ton hier }',
    'verseTwo = \\lyricmode { Siehst du dort klei -- ne Vö -- gel }',
  ].join('\n'))
  .replace('\\melody.1 |', '\\melody.1 |\n  \\sectionLabel "Refrain" \\melody.2 |')
  .replace(/  (\\new Staff .*) \\melody/, [
    '  <<',
    '    $1 \\new Voice = "singer" \\melody',
    '    \\new Lyrics \\lyricsto "singer" \\verseOne',
    '    \\new Lyrics \\lyricsto "singer" \\verseTwo',
    '  >>',
  ].join('\n'))
const revised = initial.replace("e'4 r4", "e'4 f'4").replace('schon hel', 'schon den hel').replace('dort klei', 'dort die klei')
const verses = [
  ['Hörst', 'du', 'schon', 'den', 'hel', 'len', 'Ton', 'hier'],
  ['Siehst', 'du', 'dort', 'die', 'klei', 'ne', 'Vö', 'gel'],
]

function lyrics(svg) {
  assert.match(svg, /data-role="rehearsal_mark" data-a="m:2\/mark" aria-label="Refrain"/)
  return Array.from(svg.matchAll(/<g data-role="lyric" data-a="(l:\d+:\d+)" aria-label="([^"]+)" transform="([^"]+)"/g),
    ([, id, word, position]) => [id, word, position])
}

test('lyrics · refuse to displace a refrain, then save the new note and both verses together and export them',
  { timeout: 60000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-refrain-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Refrain'), initial)
    const read = () => fs.readFile(doc.path, 'utf8')
    const snapshot = async () => ({
      source: await read(),
      time: (await fs.stat(doc.path, { bigint: true })).mtimeNs,
      history: await listHistory(doc.directory),
    })
    let printed = (await engrave(initial)).pages[0]
    assert.deepEqual(lyrics(printed.svg).map(([, word]) => word), verses.flatMap(v => v.filter((_, i) => i !== 3)))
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
    const press = key => page.keyboard.press(key)
    const click = selector => page.locator(selector).click()
    async function pick(id) {
      const a = printed.anchors.find(item => item.a === id)
      assert.ok(a?.width > 0 && a.height > 0, id)
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (a.left + a.width / 2) * rect.width, rect.y + (a.top + a.height / 2) * rect.height)
    }
    async function save(selector, expected) {
      const src = await image.getAttribute('src')
      await click(selector)
      await page.locator('#modal').waitFor({ state: 'hidden' })
      await page.waitForFunction(previous => {
        const img = document.querySelector('#pages .paper > img')
        return img?.naturalWidth > 0 && img.getAttribute('src') !== previous && document.querySelector('#status[data-state=ready]')
      }, src)
      assert.equal(await read(), expected)
    }
    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await pick('n:melody.1:3')
    await page.locator('.noteRing[data-anchor="n:melody.1:3"]').waitFor()
    const before = await snapshot()
    const src = await image.getAttribute('src')
    for (const key of ['n', '5', 'f']) await press(key)
    await feedback.waitFor()
    assert.match(await feedback.textContent(), /Silben anderen Noten zuordnen|would shift the lyrics/)
    await page.locator('#editStrip[aria-busy=false]').waitFor()
    assert.equal(await image.getAttribute('src'), src)
    assert.deepEqual(await snapshot(), before)

    await press('Escape')
    await click('#sourceToggle')
    const area = page.locator('#sourceText')
    assert.equal(await area.inputValue(), initial)
    assert.equal(await area.evaluate(a => a.value.slice(a.selectionStart, a.selectionEnd)), 'r4')
    await area.fill(revised)
    assert.deepEqual(await snapshot(), before)
    await save('#sourceSave', revised)
    const after = await snapshot()
    const verdict = await check(after.source)
    assert.deepEqual(verdict.errors, [])
    assert.ok(!verdict.warnings.some(w => w.code === 'lyrics.count'))
    printed = (await engrave(after.source)).pages[0]
    const placed = lyrics(printed.svg)
    assert.deepEqual(placed.map(([id, word]) => [id, word]),
      verses.flatMap((line, v) => line.map((word, i) => ['l:' + v + ':' + i, word])))
    // Both added syllables belong to F4. The first words of the refrain must
    // still open on G4 in the following bar when clicked in the score.
    for (const [v, line] of verses.entries()) for (const i of [3, 4]) {
      await pick('l:' + v + ':' + i)
      await page.locator('#markTools').waitFor()
      await press('Enter')
      await page.locator('#lyricSyllable').waitFor()
      assert.equal(await page.inputValue('#lyricVerse'), String(v + 1))
      assert.equal(await page.inputValue('#lyricSyllable'), line[i])
      const slot = page.locator('#lyricSlot' + i + '[aria-pressed=true] small')
      assert.match(await slot.innerText(), i === 3 ? /1 · F4$/ : /2 · G4$/)
      await click('#lyricCancel')
      await page.locator('#modal').waitFor({ state: 'hidden' })
    }

    const out = path.join(doc.directory, 'exports')
    for (const format of ['svg', 'musicxml']) {
      await click('header [data-cmd=export]')
      await click('#modal.exportDialog [data-format=' + format + ']')
      await page.locator('#busy').waitFor({ state: 'hidden' })
    }
    assert.deepEqual(lyrics(await fs.readFile(path.join(out, 'Refrain.svg'), 'utf8')), placed)
    const xml = await fs.readFile(path.join(out, 'Refrain.musicxml'), 'utf8')
    const measures = await page.evaluate(text => {
      const music = new DOMParser().parseFromString(text, 'application/xml')
      return [...music.querySelectorAll('measure')].map(bar => ({
        label: bar.querySelector('words')?.textContent,
        notes: [...bar.querySelectorAll('note')].map(note => [
          note.querySelector('step').textContent + note.querySelector('octave').textContent,
          ...[...note.querySelectorAll('lyric')].map(l => [l.getAttribute('number'),
            l.querySelector('text').textContent, l.querySelector('syllabic').textContent]),
        ]),
      }))
    }, xml)
    assert.equal(measures.length, 2)
    assert.equal(measures[1].label, 'Refrain')
    assert.deepEqual(measures.map(bar => bar.notes.length), [4, 4])
    const syllabic = ['single', 'single', 'single', 'single', 'begin', 'end', 'single', 'single']
    const pitches = ['C4', 'D4', 'E4', 'F4', 'G4', 'A4', 'G4', 'C5']
    assert.deepEqual(measures.flatMap(bar => bar.notes), pitches.map((pitch, i) => [
      pitch, ['1', verses[0][i], syllabic[i]], ['2', verses[1][i], i === 6 ? 'begin' : i === 7 ? 'end' : syllabic[i]],
    ]))
    assert.deepEqual(await snapshot(), after)
    await save('[data-cmd=undo]:enabled', initial)
    await save('[data-cmd=redo]:enabled', revised)
    assert.deepEqual(errors, [])
  })
