'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { execFileSync } = require('node:child_process')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const vm = require('node:vm')
const { checked, bundle } = require('../release/bundle.cjs')

const root = path.resolve(__dirname, '..')

test('packaged scripts are refused with a build-machine path, a source map reference or an embedded license notice', () => {
  const output = checked('renderer/app.js', 'export const published = 3;\n')
  assert.ok(Buffer.isBuffer(output))
  assert.match(output.toString(), /published/)
  assert.throws(() => checked('main.cjs', 'module.exports = "/Users/sample/private"'), /Private path/)
  assert.throws(() => checked('renderer/app.js', 'export const published = 3;\n//# sourceMappingURL=app.js.map'), /source reference/)
  assert.throws(() => checked('main.cjs', 'module.exports = 1', true), /license notice/)
})

test('bundled preload preserves the sandbox bridge and gesture requirement without launching Electron', async () => {
  const exposed = {}, calls = []
  const electron = {
    contextBridge: { exposeInMainWorld(name, api) { exposed[name] = api } },
    ipcRenderer: { async invoke(...args) { calls.push(args); return { ok: true, value: 'ready' } } },
  }
  const context = {
    process: { platform: 'darwin' }, window: { addEventListener() {} },
    require(id) { assert.equal(id, 'electron'); return electron },
  }
  vm.runInNewContext(bundle('preload.cjs').toString(), context)
  assert.equal(await exposed.studio.init(), 'ready')
  await assert.rejects(exposed.studio.midiDiscovery(true), /picker/)
  assert.deepEqual(calls, [['studio', 'init']])
  const main = bundle('main.cjs').toString()
  assert.match(main, /__dirname/)
  assert.match(main, /preload\.cjs/)
  new vm.Script(main)
})

test('the release CLI runs with only the packaged entry point and version metadata', t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ariolos-bundled-'))
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }))
  const { version, type } = require('../package.json')
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ version, type }))
  fs.writeFileSync(path.join(dir, 'cli.cjs'), bundle('cli.cjs'))
  const executable = path.join(dir, 'ariolos')
  fs.writeFileSync(executable, checked('ariolos', fs.readFileSync(path.join(root, 'ariolos'), 'utf8')))
  assert.match(fs.readFileSync(executable, 'utf8'), /^#!\/usr\/bin\/env node\n/)
  assert.equal(execFileSync(process.execPath, [executable, '--version'], { encoding: 'utf8' }).trim(), version)
  assert.throws(() => bundle('build-mac.cjs'), /Unknown entry/)
})

test('the bundled renderer boots without external modules or a desktop window', async t => {
  const { JSDOM } = require('jsdom')
  const dom = new JSDOM(fs.readFileSync(path.join(root, 'renderer/index.html'), 'utf8'), {
    url: 'https://studio.invalid/', pretendToBeVisual: true, runScripts: 'outside-only',
  })
  const { window } = dom
  t.after(() => window.close())
  window.ResizeObserver = class { observe() {} }
  window.matchMedia = () => ({ matches: false, addEventListener() {} })
  window.HTMLElement.prototype.hidePopover = () => {}
  const calls = []
  window.studio = {
    mac: true, appearance: async () => {}, cover: async () => {},
    subscribe(fn) { calls.push(typeof fn) },
    init(lang) { calls.push(lang) },
    sample: () => new Promise(() => {}),
  }
  const renderer = bundle('renderer/app.js').toString()
  assert.doesNotMatch(renderer, /sourceMappingURL|\/Users\/|\bimport\s*\(/)
  assert.match(renderer, /window\.studio/)
  new vm.Script(renderer).runInContext(dom.getInternalVMContext())
  await new Promise(resolve => setImmediate(resolve))
  assert.deepEqual(calls, ['function', window.document.documentElement.lang])
})
