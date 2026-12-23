'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { EventEmitter } = require('node:events')
const { checkDesktopLaunch, desktopMode } = require('../desktop-mode.cjs')

const testEnv = { NODE_TEST_CONTEXT: 'child-v8', ARIOLOS_STUDIO_PROFILE: '/tmp/test-profile' }

function fixture(platform, env, isPackaged = false) {
  const calls = []
  const app = { isPackaged, setActivationPolicy: policy => calls.push(policy) }
  const win = Object.assign(new EventEmitter(), {
    isDestroyed: () => false,
    isMinimized: () => true,
    restore: () => calls.push('restore'),
    show: () => calls.push('show'),
    focus: () => calls.push('focus'),
  })
  const mode = desktopMode(app, platform, env)
  mode.onReady(win)
  win.emit('ready-to-show')
  mode.present(win)
  mode.present(null)
  win.isDestroyed = () => true
  mode.present(win)
  return { calls, background: mode.background }
}

test('reject a restricted macOS launch before spawning Electron or registering with AppKit', () => {
  assert.throws(() => checkDesktopLaunch('darwin', { CODEX_SANDBOX: 'seatbelt' }), /cannot start/)
  assert.doesNotThrow(() => checkDesktopLaunch('darwin', {}))
  assert.doesNotThrow(() => checkDesktopLaunch('linux', { CODEX_SANDBOX: 'seatbelt' }))
})

test('macOS tests with an isolated profile never present a window, even on a second activation', () => {
  assert.deepEqual(fixture('darwin', testEnv), { calls: ['accessory'], background: true })
})

test('packaged builds, ordinary development and other platforms keep their own UI', () => {
  for (const [platform, env, packaged] of [
    ['darwin', testEnv, true], ['darwin', {}], ['darwin', { NODE_TEST_CONTEXT: 'child-v8' }],
    ['darwin', { ARIOLOS_STUDIO_PROFILE: '/tmp/development' }], ['win32', testEnv], ['linux', testEnv],
  ]) {
    assert.deepEqual(fixture(platform, env, packaged), {
      calls: ['show', 'restore', 'show', 'focus'], background: false,
    })
  }
})

test('a Studio that stops at start is reported, a hand-over to an open window is not', async () => {
  const { spawn } = require('node:child_process')
  const { openStudio } = require('../launch.cjs')
  const start = code => () => spawn(process.execPath, ['-e', code], { stdio: 'ignore' })
  await openStudio('', start(''))
  await assert.rejects(openStudio('', start('process.exit(5)')), /could not start \(exit code 5\)/)
  await openStudio('', start('setTimeout(() => {}, 5000)'))
})
