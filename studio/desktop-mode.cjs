'use strict'

// This check runs in the Node launcher. AppKit can abort in
// _RegisterApplication before main.cjs gets a chance to run.
function checkDesktopLaunch(platform = process.platform, env = process.env) {
  if (platform === 'darwin' && env.CODEX_SANDBOX === 'seatbelt') {
    throw new Error('Electron cannot start in this macOS sandbox. Run npm test for non-window tests.')
  }
}

// Only an unpackaged test process with its own profile may hide the macOS app UI.
// Other launches always show their window, also on open-file or second-instance.
function desktopMode(app, platform = process.platform, env = process.env) {
  const background = platform === 'darwin' && !app.isPackaged &&
    !!env.NODE_TEST_CONTEXT && !!env.ARIOLOS_STUDIO_PROFILE
  if (background) app.setActivationPolicy('accessory')
  function present(win) {
    if (background || !win || win.isDestroyed()) return
    if (win.isMinimized()) win.restore()
    win.show()
    win.focus()
  }
  function onReady(win) {
    if (!background) win.once('ready-to-show', () => win.show())
  }
  return { background, present, onReady }
}

module.exports = { checkDesktopLaunch, desktopMode }
