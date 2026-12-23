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

const source = emptyScore('piano', 'Dynamik')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
    "upper.1 = { c'4\\p\\< d'4 e'4\\f\\> f'4 }",
    'lower.1 = { c2 e4-. g4 } % bass',
    "upper.2 = { g'4 a'4\\p b'2 }",
    'lower.2 = { f4 r4 g2 }',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, (_, id) => '\\' + id + '.1 | \\' + id + '.2 |')
const expected = source.replace('c2 e4-. g4', 'c2\\p\\< e4\\f-.\\> g4').replace('f4 r4 g2', 'f4 r4\\p g2')

async function openScore(t, source, stream) {
  const { electron, engine } = paths()
  const { _electron } = require('playwright-core')
  const run = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-copy-dynamics-')))
  const profile = path.join(run, 'profile')
  let app
  t.after(async () => {
    try { await app?.close() }
    finally { await fs.rm(run, { recursive: true, force: true }) }
  })
  await fs.mkdir(profile)
  const doc = await createProject(path.join(run, 'Expression'), source)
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
  const photo = page.locator('#pages .paper > img')
  const click = selector => page.locator(selector).click()
  const pick = async (text, id) => {
    const anchor = (await engrave(text)).pages[0].anchors.find(a => a.a === 'n:' + stream + '.1:' + id)
    const box = await photo.boundingBox()
    await page.mouse.click(box.x + (anchor.left + anchor.width / 2) * box.width,
      box.y + (anchor.top + anchor.height / 2) * box.height)
  }
  await page.waitForSelector('#status[data-state=ready]')
  await click('#editToggle')
  await page.waitForSelector('.noteRing')
  const history = await listHistory(doc.directory)
  return { page, read, click, errors, press, pick, history, doc }
}

test('dynamics · copy two connected hairpins from the forte to another rhythm and preview a rest in bar two',
  { timeout: 50000 }, async t => {
    const { page, read, click, errors, press, pick, history, doc } = await openScore(t, source, 'upper')
    await pick(source, '2/m0')
    const copy = '[data-tool=copyDynamics]'
    await page.waitForSelector(copy)
    await checkLayout(page)
    await click(copy)
    assert.equal(await page.inputValue('#setting-dynamicStaff'), 'lower')
    assert.equal(await page.inputValue('#setting-dynamicVoice'), '1')
    assert.match(await page.locator('.dynamicSequence').textContent(), /p.*f.*p/)
    assert.equal(await page.locator('.dynamicSequence svg').count(), 2)
    await click('#passagePreview')
    await click('#rebarNext')
    assert.match(await page.locator('#rebarAfter figcaption').textContent(), /2$/)
    await click('#rebarBack')
    assert.equal(await page.inputValue('#setting-dynamicStaff'), 'lower')
    assert.equal(await read(), source)
    assert.deepEqual(await listHistory(doc.directory), history)
    await click('#passagePreview')
    await click('#rebarApply')
    await page.waitForSelector('.noteRing[data-anchor="n:lower.1:0/h0"]')
    assert.equal(await read(), expected)
    assert.equal((await listHistory(doc.directory)).length, history.length + 1)
    await pick(expected, '2/m0')
    await page.waitForSelector(copy)
    await press('Shift+Enter')
    await click('#passagePreview')
    await page.waitForSelector('.passageForm .errorText:not(:empty)')
    assert.match(await page.locator('.passageForm .errorText').textContent(), /bereits|already/)
    await press('Escape')
    await press(process.platform === 'darwin' ? 'Meta+z' : 'Control+z')
    await page.waitForSelector('#editStrip[aria-busy=false]')
    await page.waitForSelector('[data-cmd=redo]:enabled')
    assert.equal(await read(), source)
    await pick(source,'0/h0')
    await press('Shift+ArrowRight')
    await click('[data-tool=phraseTransform]')
    await click('[data-passage=dynamics]')
    await click('#passagePreview')
    await page.waitForSelector('.passageForm .errorText:not(:empty)')
    assert.match(await page.locator('.passageForm .errorText').textContent(), /Gabel|hairpin/)
    assert.equal(await read(), source)
    assert.deepEqual(errors, [])
  })

test('dynamics · one conflicting cello blocks the quartet, then preview and undo both chosen voices together',
  { timeout: 50000 }, async t => {
    const quartet = emptyScore('quartet', 'Quartett')
      .replace('violinOne.1 = { R1 }', "violinOne.1 = { c''4\\p\\< d''4 e''4\\f\\> f''4\\p }")
      .replace('violinTwo.1 = { R1 }', "violinTwo.1 = { << { g'2 a'2 } \\\\ { b4 c'4 d'4 e'4 } >> }")
      .replace('violaPart.1 = { R1 }', "violaPart.1 = { c'2 d'4-. e'4 }")
      .replace('celloPart.1 = { R1 }', 'celloPart.1 = { c4\\ff d4 e4 f4 }')
    const copied = quartet.replace("b4 c'4 d'4 e'4", "b4\\p\\< c'4 d'4\\f\\> e'4\\p")
      .replace("c'2 d'4-. e'4", "c'2\\p\\< d'4\\f-.\\> e'4\\p")
    const { page, read, click, errors, press, pick, history, doc } = await openScore(t, quartet, 'violinOne')
    const targets = page.locator('.dynamicDestinations')
    const boxes = targets.locator('input[type=checkbox]')
    const selected = () => boxes.evaluateAll(rows => rows.filter(row => row.checked).map(row => row.value))
    const voice = stream => targets.locator('select[data-stream="' + stream + '"]')
    const all = ['violinTwo', 'violaPart', 'celloPart']
    await pick(quartet, '2/m0')
    await page.waitForSelector('[data-tool=copyDynamics]')
    await press('Shift+Enter')
    await targets.waitFor()
    assert.deepEqual(await boxes.evaluateAll(rows => rows.map(row => row.value)), all)
    assert.deepEqual(await selected(), ['violinTwo'])
    await click('#dynamicAll')
    assert.deepEqual(await selected(), all)
    await click('#dynamicAll')
    assert.deepEqual(await selected(), [])
    await click('#dynamicAll')
    await voice('violinTwo').selectOption('2')
    await click('#passagePreview')
    await page.waitForSelector('.passageForm .errorText:not(:empty)')
    assert.match(await page.locator('.passageForm .errorText').textContent(), /[Cc]ello.*(andere Dynamik|different dynamic)/)
    assert.equal(await targets.locator('.invalid input').inputValue(), 'celloPart')
    assert.equal(await read(), quartet)
    assert.deepEqual(await listHistory(doc.directory), history)
    await targets.locator('input[value=celloPart]').uncheck()
    await click('#passagePreview')
    await page.locator('#rebarAfter img').evaluate(img => img.decode())
    await click('#rebarBack')
    await targets.waitFor()
    assert.deepEqual(await selected(), ['violinTwo', 'violaPart'])
    assert.equal(await voice('violinTwo').inputValue(), '2')
    assert.equal(await voice('violaPart').inputValue(), '1')
    assert.equal(await read(), quartet)
    assert.deepEqual(await listHistory(doc.directory), history)
    await click('#passagePreview')
    await click('#rebarApply')
    await page.waitForSelector('#editStrip[aria-busy=false]')
    await page.waitForSelector('.noteRing[data-anchor="n:violinTwo.1:2/h0"]')
    assert.equal(await read(), copied)
    assert.equal((await listHistory(doc.directory)).length, history.length + 1)
    await press(process.platform === 'darwin' ? 'Meta+z' : 'Control+z')
    await page.waitForSelector('[data-cmd=redo]:enabled')
    assert.equal(await read(), quartet)
    assert.deepEqual(errors, [])
  })
