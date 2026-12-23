'use strict'

// Exercise the real main-process entry point without launching Electron,
// opening a window, or registering an application with the window server.
const { test } = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const vm = require('node:vm')
const path = require('node:path')
const { EventEmitter } = require('node:events')
const { desktopMode } = require('../desktop-mode.cjs')

async function startup({ background = true, fail = false, platform = 'darwin' } = {}) {
  const calls = [], noop = () => {}
  const env = { ARIOLOS_STUDIO_PROFILE: '/test/profile', NODE_TEST_CONTEXT: background ? 'child-v8' : '' }
  const history = Promise.withResolvers()
  const app = Object.assign(new EventEmitter(), {
    isPackaged: false, setName: noop, setPath: noop, setAppUserModelId: noop, getLocale: () => 'de',
    setActivationPolicy: mode => calls.push(mode),
    dock: { setIcon: () => calls.push('dock') },
    requestSingleInstanceLock: () => true,
    whenReady: () => Promise.resolve(),
    quit() { calls.push('quit'); app.emit('will-quit') },
  })
  let win, handler, workspace
  const menu = () => electron.Menu.template
  class BrowserWindow extends EventEmitter {
    constructor(options) {
      super()
      win = this
      this.options = options
      this.webContents = {
        setWindowOpenHandler: noop, on: noop, mainFrame: {},
        send: (channel, type, data) => calls.push([channel, type, data.id]),
      }
    }
    isDestroyed() { return false }
    isMinimized() { return false }
    show() { calls.push('show') }
    focus() { calls.push('focus') }
    async loadURL(url) {
      if (fail) throw new Error('test startup')
      this.webContents.mainFrame.url = url
      this.emit('ready-to-show')
    }
  }
  const electron = {
    app, BrowserWindow, ipcMain: { handle(channel, fn) { assert.equal(channel, 'studio'); handler = fn } },
    dialog: { showErrorBox: () => calls.push('alert') },
    Menu: { buildFromTemplate: x => x, setApplicationMenu(template) { this.template = template; calls.push('menu') } },
    shell: { openExternal: async url => calls.push(['open', url]), showItemInFolder: file => calls.push(['show', file]) },
    clipboard: { writeText: text => calls.push(['copy', text]) },
    protocol: { handle: noop, registerSchemesAsPrivileged: noop },
    session: { defaultSession: { on: noop, setPermissionCheckHandler: noop, setPermissionRequestHandler: noop } },
  }
  const modules = {
    electron, 'node:path': path, 'node:fs': { mkdirSync: noop }, 'node:fs/promises': {},
    './desktop-mode.cjs': { desktopMode: app => desktopMode(app, platform, env) },
    './renderer/page-transfer.js': { packPages: (_, pages) => pages },
    './session.cjs': { Session: class {
      constructor() { workspace = this }
      historyQueue = history.promise
      async checkedProject() {
        if (!this.document?.project) throw new Error('No project')
        return this.document
      }
      close() { calls.push('close') }
    } },
    './library.cjs': { Library: class {} },
    './project.cjs': {}, './operations.cjs': {}, './engine.cjs': {},
  }
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, '../main.cjs'), 'utf8'), {
    __dirname, require: id => { assert.ok(Object.hasOwn(modules, id), id); return modules[id] },
    process: { env, platform, argv: ['electron'] }, Buffer, console: { error: e => calls.push(e.message) },
  })
  await new Promise(resolve => setImmediate(resolve))
  const invoke = (...args) => handler({ sender: win.webContents, senderFrame: win.webContents.mainFrame }, ...args)
  return { app, win, calls, history, menu, invoke, workspace }
}

test('Compose with AI menu follows the selected language on every platform, even before a project opens', async () => {
  for (const platform of ['darwin', 'win32', 'linux']) {
    const { invoke, menu, calls } = await startup({ background: false, platform })
    const entry = () => menu().flatMap(item => item.submenu || []).find(item => item.accelerator === 'CmdOrCtrl+J')
    assert.equal(entry().label, 'Mit KI komponieren')
    assert.ok((await invoke('init', 'en')).ok)
    assert.equal(entry().label, 'Compose with AI')
    entry().click()
    assert.deepEqual(calls.at(-1), ['studio:state', 'action', 'compose'])
    assert.ok((await invoke('language', 'de')).ok)
    assert.equal(entry().label, 'Mit KI komponieren')
  }
})

test('only fixed provider guides can be opened from the Studio page', async () => {
  const { win, invoke, calls } = await startup()
  for (const id of ['__proto__', 'constructor', 'CODEX', 'codex?x', 'https://example.com', 'file:///a', ['codex'], {}, null])
    assert.equal((await invoke('openGuideLink', id)).ok, false)
  assert.equal((await invoke('openGuideLink', 'codex', 'https://example.com')).ok, false)
  const frame = win.webContents.mainFrame
  const url = frame.url
  frame.url = 'about:blank'
  assert.equal((await invoke('openGuideLink', 'codex')).ok, false)
  frame.url = url
  assert.ok((await invoke('openGuideLink', 'codex')).ok)
  assert.ok((await invoke('openGuideLink', 'claude')).ok)
  assert.deepEqual(calls, ['accessory',
    ['open', 'https://learn.chatgpt.com/docs/quickstart'],
    ['open', 'https://code.claude.com/docs/en/desktop-quickstart'],
  ])
})

test('guide actions use the current project only, even when a stale request arrives', async () => {
  const { invoke, workspace, calls } = await startup()
  const directory = '/scores/Été & "July" 🎼'
  const text = 'Music\n' + directory
  const score = path.join(directory, 'score.ly')
  const project = { directory, path: score, project: true }
  for (const current of [null, { ...project, project: false }, { ...project, directory: '/scores/other' }]) {
    workspace.document = current
    assert.equal((await invoke('copy', { directory, text })).ok, false)
    assert.equal((await invoke('show', { directory })).ok, false)
  }
  workspace.document = project
  assert.ok((await invoke('copy', { directory, text })).ok)
  assert.ok((await invoke('show', { directory })).ok)
  assert.ok((await invoke('copy', 'simple')).ok)
  assert.ok((await invoke('show')).ok)
  assert.deepEqual(calls, ['accessory', ['copy', text], ['show', score], ['copy', 'simple'], ['show', score]])
})

test('isolated tests keep both startup and second-instance paths hidden, including a failed startup', async () => {
  const { win, app, calls } = await startup()
  app.emit('second-instance', {}, [])
  assert.equal(win.options.show, false)
  assert.equal(win.options.webPreferences.backgroundThrottling, false)
  assert.deepEqual(calls, ['accessory'])
  assert.deepEqual((await startup({ fail: true })).calls, ['accessory', 'test startup', 'quit'])
})

test('ordinary last-window close lets history finish and quits exactly once', async () => {
  const { win, app, calls, history } = await startup({ background: false })
  assert.deepEqual(calls, ['dock', 'menu', 'show'])
  win.emit('closed')
  app.emit('window-all-closed')
  assert.equal(calls.at(-1), 'close')
  assert.ok(!calls.includes('quit'))
  history.resolve()
  await new Promise(resolve => setImmediate(resolve))
  assert.deepEqual(calls.slice(3), ['close', 'quit'])
})

test('explicit quit during or before window teardown does not issue another quit', async () => {
  for (const alreadyClosing of [false, true]) {
    const { win, app, calls, history } = await startup()
    win.emit('closed')
    if (alreadyClosing) app.emit('window-all-closed')
    app.quit()
    history.resolve()
    await new Promise(resolve => setImmediate(resolve))
    assert.deepEqual(calls, ['accessory', 'close', 'quit'])
  }
})
