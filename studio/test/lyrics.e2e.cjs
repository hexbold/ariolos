'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')

const notes = "c'4 d'4 e'4 f'4"
const initial = emptyScore('empty', 'Lyrics').replace('R1', notes)
const first = ['Gu', 'ten', 'Mor', 'gen']
const revised = ['Gu', 'ten', 'Mor', 'gen!']
const second = ['Schö', 'ne', 'Tö', 'ne']
const id = index => 'n:melody.1:' + index

test('lyrics · enter a verse, correct a printed syllable and add, cancel and remove a second verse',
  { timeout: 90000 }, async t => {
    const { electron, engine } = paths()
    const { _electron } = require('playwright-core')
    const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-lyrics-')))
    const profile = path.join(run, 'profile')
    let app
    t.after(async () => {
      try { await app?.close() }
      finally { await fs.rm(run, { recursive: true, force: true }) }
    })
    await fs.mkdir(profile)
    const doc = await createProject(path.join(run, 'Lyrics'), initial)
    const source = () => fs.readFile(doc.path, 'utf8')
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
    const line = dialog.locator('#lyricText')
    const syllable = dialog.locator('#lyricSyllable')
    const verse = dialog.locator('#lyricVerse')
    const apply = () => dialog.locator('#lyricApply').click()
    const remove = () => dialog.locator('#lyricRemove').click()
    const feedback = page.locator('#editFeedback')
    const { makeIndex } = await import('../renderer/notation.js')

    // A named Voice can remain after a lyric edit. Check the notes, verse
    // bodies and attachments regardless of wrapper layout.
    async function read(...verses) {
      const text = await source()
      assert.ok(text.includes('melody.1 = { ' + notes + ' }'))
      assert.equal((text.match(/\\lyricsto\b/g) || []).length, verses.length)
      const bodies = Array.from(text.matchAll(/\\lyricmode\s*\{([^}]*)\}/g),
        m => m[1].replaceAll('"', '').trim().replace(/\s+/g, ' '))
      assert.deepEqual(bodies.sort(), verses.map(([a, b, c, d]) => [a, '--', b, c, '--', d].join(' ')).sort())
      assert.deepEqual((await check(text)).errors, [])
      const [layout, summary, events] = await Promise.all([engrave(text), inspect(text), listEvents(text)])
      const index = makeIndex({ ...layout, summary }, events)
      assert.deepEqual(index.ordered.map(e => e.id), [0, 1, 2, 3].map(id))
      assert.deepEqual(index.ordered.map(e => e.pitches), [["c'"], ["d'"], ["e'"], ["f'"]])
      // Hyphens and extenders may share a syllable's selection. Only the
      // text itself counts as a syllable or supplies our click position.
      const printed = layout.pages[0].anchors.filter(a => a.role === 'lyric' && !a.a.includes('/'))
      const marks = index.marks[0].filter(m => m.role === 'lyric' && !m.anchor.a.includes('/'))
      assert.equal(printed.length, verses.length * 4)
      assert.equal(marks.length, printed.length)
      const lines = text.split('\n')
      const anchors = verses.map((words, row) => words.map((value, i) => {
        const m = marks.find(m => m.verse === row + 1 && m.event.index === i)
        assert.ok(m?.editable, 'Expected editable syllable at verse ' + (row + 1) + ', note ' + (i + 1))
        assert.equal(m.value, value)
        assert.equal(m.event.id, id(i))
        const a = printed.find(a => a.a === m.anchor.a)
        assert.ok(a?.width > 0 && a.height > 0, 'Expected a printed anchor for ' + value)
        const token = Array.from(lines[a.line - 1]).slice(a.col).join('')
        assert.ok(token.startsWith(value) || token.startsWith('"' + value + '"'), a.a + ' should point to ' + value)
        return a
      }))
      if (anchors.length === 2) {
        assert.ok(anchors[1].every((a, i) => a.top > anchors[0][i].top), 'Second verse must be below the first')
      }
      return { text, anchors, head: index.byID.get(id(0)).heads[0] }
    }

    let current = await read()
    async function click(a) {
      await page.locator('#pages .bar').first().scrollIntoViewIfNeeded()
      const rect = await image.boundingBox()
      await page.mouse.click(rect.x + (a.left + a.width / 2) * rect.width,
        rect.y + (a.top + a.height / 2) * rect.height)
    }
    async function openSyllable(n, i, value) {
      await click(current.anchors[n - 1][i])
      await page.locator('#markTools').waitFor()
      await page.keyboard.press('Enter')
      await syllable.waitFor()
      assert.equal(await verse.inputValue(), String(n))
      assert.equal(await syllable.inputValue(), value)
      assert.equal(await dialog.locator('#lyricSlot' + i).getAttribute('aria-pressed'), 'true')
    }
    async function save(gesture, ...expected) {
      const previous = await image.getAttribute('src')
      await gesture()
      await dialog.waitFor({ state: 'hidden' })
      await page.waitForFunction(src => {
        const img = document.querySelector('#pages .paper > img')
        return !document.querySelector('#editFeedback').hidden ||
          (img?.naturalWidth > 0 && img.getAttribute('src') !== src &&
            document.querySelector('#status[data-state=ready]') &&
            document.querySelector('#editStrip[aria-busy=false]'))
      }, previous)
      assert.ok(await feedback.isHidden(), await feedback.textContent())
      current = await read(...expected)
    }

    await page.waitForFunction(() => document.querySelector('#status[data-state=ready]') &&
      document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    await page.evaluate(() => document.fonts.ready)
    await click(current.head)
    await page.locator('#pages .noteRing[data-anchor="' + id(0) + '/h0"]').waitFor()
    await page.locator('[data-tool=lyrics]').click()
    await line.fill('Gu-ten Mor-gen')
    assert.equal(await source(), initial)
    await save(apply, first)

    await openSyllable(1, 3, 'gen')
    await syllable.fill('gen!')
    await save(apply, revised)

    await openSyllable(1, 3, 'gen!')
    await verse.selectOption('2')
    await dialog.locator('#lyricLineMode').click()
    assert.equal(await line.inputValue(), '')
    await line.fill('Schö-ne Tö-ne')
    await save(apply, revised, second)

    await openSyllable(2, 2, 'Tö')
    await syllable.fill('Büh')
    await dialog.locator('#lyricCancel').click()
    await dialog.waitFor({ state: 'hidden' })
    assert.equal(await source(), current.text)

    await openSyllable(2, 2, 'Tö')
    await remove()
    assert.ok(await dialog.isVisible())
    assert.equal(await source(), current.text, 'The first click only asks for confirmation')
    await save(remove, revised)
    await openSyllable(1, 3, 'gen!')
    await dialog.locator('#lyricCancel').click()
    assert.equal(await source(), current.text)
    await click(current.head)
    await page.keyboard.press(process.platform === 'darwin' ? 'Meta+l' : 'Control+l')
    await verse.selectOption('2')
    await dialog.locator('#lyricNoteMode').click()
    await syllable.fill('Ah')
    await page.keyboard.press('Shift+Minus')
    assert.equal(await dialog.locator('#lyricSlot2').getAttribute('aria-pressed'), 'true')
    await syllable.fill('Hal')
    await page.keyboard.press('Minus')
    await syllable.fill('lo')
    await dialog.locator('#lyricLineMode').click()
    assert.equal(await line.inputValue(), 'Ah __ _ Hal-lo')
    await apply()
    await dialog.waitFor({ state: 'hidden' })
    await page.locator('#editStrip[aria-busy=false]').waitFor()
    const written = await source()
    assert.ok(written.includes('Ah __ _ Hal -- lo'))
    assert.ok((await engrave(written)).pages[0].anchors.some(a => a.a === 'l:1:0/extender'))
    assert.deepEqual(errors, [])
  })
