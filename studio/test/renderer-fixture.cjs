'use strict'

// One DOM per Node test process. Drive the real editor, native engine and
// file session without launching Electron or loading external resources.
// Geometry, native focus, sound and pointer gestures need a desktop test.
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { setTimeout: delay } = require('node:timers/promises')
const { JSDOM } = require('jsdom')
const { Session, previewEdit } = require('../session.cjs')
const { createProject } = require('../project.cjs')
const { listEvents } = require('../edit.cjs')

async function openEditor(t, source, language = 'de') {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-dom-'))
  let dispose
  t.after(async () => {
    try { await dispose?.() }
    finally { await fs.rm(root, { recursive: true, force: true }) }
  })
  const project = await createProject(path.join(root, 'Test'), source)
  const html = await fs.readFile(path.join(__dirname, '../renderer/index.html'), 'utf8')
  const { window } = new JSDOM(html, { url: 'https://studio.invalid/', pretendToBeVisual: true })
  const { document } = window
  const $ = selector => document.querySelector(selector)
  const tool = id => $('[data-tool="' + id + '"]')
  const read = () => fs.readFile(project.path, 'utf8')
  window.localStorage.language = language
  for (const name of ['window', 'document', 'Option', 'localStorage', 'Event', 'Element', 'Node', 'HTMLElement',
    'DOMParser', 'XMLSerializer', 'MutationObserver', 'requestAnimationFrame', 'cancelAnimationFrame'])
    globalThis[name] = window[name]
  globalThis.ResizeObserver = class { observe() {} }
  globalThis.matchMedia = () => ({ matches: false, addEventListener() {} })
  window.HTMLElement.prototype.scrollIntoView = window.HTMLElement.prototype.hidePopover = () => {}
  window.HTMLDialogElement.prototype.showModal = function () { this.open = true }
  window.HTMLDialogElement.prototype.close = function () { this.open = false }

  let error
  window.addEventListener('error', event => { error = event.error || new Error(event.message) })
  const session = new Session((type, data) => {
    if (type === 'error' || type === 'notice') error = new Error(data.message)
    if (type !== 'ready') return
    try {
      score.paint(data)
      editor.ready(project.path, data)
    } catch (e) { error = e }
  })
  dispose = async () => {
    editor.reset()
    session.close()
    await session.historyQueue
    score.clearPages()
    window.close()
    if (error) throw error
  }
  async function current({ file, hash }) {
    const doc = await session.checkedProject()
    assert.equal(doc.path, file)
    assert.equal(doc.hash, hash)
    return doc.source
  }
  window.studio = {
    mac: true, appearance: async () => {},
    editEvents: async request => JSON.stringify(await listEvents(await current(request), { sourceSpans: true })),
    previewEdit: async request => previewEdit(await current(request), request.change, { pages: true }),
    async edit(request) {
      await current(request)
      return session.edit(request.hash, request.change)
    },
  }
  const score = require('../renderer/score.js')
  const editor = require('../renderer/editor.js')
  require('../renderer/ui.js').localize()
  editor.labels()
  async function until(predicate, description) {
    const limit = Date.now() + 10000
    do {
      if (error) throw error
      if (await predicate()) return
      await delay(10)
    } while (Date.now() < limit)
    assert.fail([description, $('#editFeedback').textContent, $('.errorText')?.textContent].filter(Boolean).join(' · '))
  }
  async function key(key, options = {}) {
    assert.ok(editor.handleKey({ key, target: $('#pages'), ...options }), 'Editor handles ' + key)
    await new Promise(resolve => setImmediate(resolve))
  }
  await session.open(path.join(project.directory, 'Project.ariolos'))
  await until(() => session.valid && !$('#editToggle').disabled, 'Project opened')
  $('#editToggle').click()
  await until(() => editor.editPoint()?.bar && $('.noteRing'), 'First note selected')
  return { $, tool, key, until, read, editor, window, session }
}

module.exports = { openEditor }
