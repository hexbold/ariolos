'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('compose guide · a localized, editable starter, literal paths and no implicit actions', async t => {
  const score = emptyScore('piano', 'Morgen')
  const { $, window, until, session, read } = await openEditor(t, score)
  const { compose } = require('../renderer/compose.js')
  const { localize, dismiss } = require('../renderer/ui.js')
  const calls = []
  const click = async selector => {
    $(selector).click()
    await new Promise(resolve => setImmediate(resolve))
  }
  Object.assign(window.studio, {
    copy: async request => calls.push(request),
    show: async request => calls.push(request),
    openGuideLink: async id => calls.push(id),
  })
  compose(null)
  assert.equal($('.composeSteps').children.length, 3)
  assert.ok($('#modal [data-cmd=open]') && $('#modal [data-cmd=new]'))
  assert.equal($('#copyStarter'), null)
  assert.equal($('#copyPath'), null)
  assert.equal($('#showFolder'), null)
  assert.deepEqual(calls, [])
  for (const id of ['codex', 'claude']) await click('[data-provider=' + id + ']')
  assert.deepEqual(calls.splice(0), ['codex', 'claude'])

  const folder = session.document.directory
  compose(folder)
  assert.equal($('.composePath').textContent, folder)
  assert.equal($('#modalTitle').textContent, 'Mit KI komponieren')
  assert.equal($('#composeIdea').value, '')
  assert.match($('#composeIdea').placeholder, /Takte/)
  await click('#copyPath')
  await click('#showFolder')
  await click('#copyStarter')
  const text = $('.composePreview').textContent
  assert.deepEqual(calls.splice(0), [{ directory: folder, text: folder }, { directory: folder }, { directory: folder, text }])
  assert.match(text, /Ändere noch nichts/)
  assert.ok(!text.includes($('#composeIdea').placeholder))
  assert.equal($('#composeStatus').getAttribute('role'), 'status')
  assert.match($('#composeStatus').textContent, /Starttext kopiert/)

  const idea = 'Vier Takte in 7/8 & <br> eine Antwort im Bass.'
  $('#composeIdea').value = idea
  $('#composeIdea').dispatchEvent(new window.Event('input'))
  await click('#copyStarter')
  const edited = calls.pop().text
  assert.equal(edited, $('.composePreview').textContent)
  assert.ok(edited.endsWith(idea))
  assert.doesNotMatch(edited, /Ändere noch nichts/)
  assert.equal($('.composePreview').children.length, 0)
  dismiss()
  window.studio.mac = false
  localize(true)
  assert.equal($('#compose').title, 'Compose with AI · Ctrl+J')
  const directory = 'C:\\Music & <img>\\' + 'Eine lange Melodie '.repeat(15) + '\\L’été 🎵 #1'
  compose(directory)
  assert.equal($('#composeIdea').value, '')
  assert.equal($('.composePath').children.length, 0)
  assert.equal($('.composePath').textContent, directory)
  await click('#copyPath')
  await click('#copyStarter')
  assert.deepEqual(calls.shift(), { directory, text: directory })
  const english = calls.shift().text
  for (const part of [directory, 'AGENTS.md', 'ARIOLOS.md', 'score.ly', 'Strict LilyPond', 'ariolos check score.ly --json', 'if the Ariolos CLI is available', 'Make no changes'])
    assert.ok(english.includes(part), part)
  assert.ok(!english.includes(folder) && !english.includes(idea))

  window.studio.copy = async () => { throw new Error('test failure') }
  await click('#copyStarter')
  assert.match($('#composeStatus.failed').textContent, /Preview starter text/)
  assert.ok($('#modal').open)
  await click('#copyPath')
  assert.match($('#composeStatus.failed').textContent, /path/)
  const pending = Promise.withResolvers()
  window.studio.copy = () => pending.promise
  await click('#copyStarter')
  await click('[data-provider=codex]')
  pending.reject(new Error('late failure'))
  await until(() => calls.includes('codex'), 'open guide')
  assert.equal($('#composeStatus.failed'), null)
  dismiss()
  assert.equal(await read(), score)
})
