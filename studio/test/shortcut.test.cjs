'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { execFileSync } = require('node:child_process')
const { desktopEntry, install, windowsEnv } = require('../scripts/shortcut.cjs')
const { sandboxHelp } = require('../linux-sandbox.cjs')

function temp(t) {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "Ariolos' test & music $-"))
  t.after(() => fs.rmSync(home, { recursive: true, force: true }))
  const desktop = path.join(home, 'Desktop')
  fs.mkdirSync(desktop)
  return { home, desktop }
}

test('Linux installs in the app menu and respects an existing desktop file', t => {
  const { home, desktop } = temp(t)
  const data = path.join(home, 'XDG data')
  const options = { platform: 'linux', home, desktop, data }
  const link = path.join(desktop, 'Ariolos Studio.desktop')
  const menu = path.join(data, 'applications/com.ariolos.studio.desktop')
  const electron = '/opt/Studio 100%/electron'
  install(electron, options)
  assert.equal(fs.readFileSync(link, 'utf8'), desktopEntry(electron))
  assert.equal(fs.readFileSync(menu, 'utf8'), desktopEntry(electron))
  if (process.platform !== 'win32') fs.accessSync(link, fs.constants.X_OK)
  fs.writeFileSync(link, 'another shortcut')
  install('/elsewhere', options)
  assert.equal(fs.readFileSync(link, 'utf8'), 'another shortcut')
  assert.equal(fs.readFileSync(menu, 'utf8'), desktopEntry(electron))
  install(electron, { ...options, desktop: null, data: 'relative' })
  assert.ok(fs.existsSync(path.join(home, '.local/share/applications/com.ariolos.studio.desktop')))
})

test('Desktop Entry paths stay literal and cannot add fields or extra commands', () => {
  const entry = desktopEntry('/opt/100% ready/$user', '/root/a"b\\c', '/opt/Icons/Note.png')
  assert.equal(entry.split('\n')[3], 'Exec="/opt/100%% ready/\\\\$user" "/root/a\\\\"b\\\\\\\\c"')
  assert.throws(() => desktopEntry('/app', '/root\nExec=another'), /line breaks/)
})

test('the native shortcut opens this checkout and leaves existing files alone',
  { skip: !['darwin', 'win32'].includes(process.platform) }, t => {
    const { home, desktop } = temp(t)
    const folder = path.join(fs.realpathSync(home), 'Studio')
    const copy = file => {
      const dest = path.join(folder, file)
      fs.mkdirSync(path.dirname(dest), { recursive: true })
      fs.copyFileSync(path.resolve(__dirname, '..', file), dest)
    }
    for (const file of ['package.json', 'desktop-mode.cjs', 'launch.cjs', 'scripts/shortcut.cjs', 'assets/brand/favicon-192.png']) copy(file)
    fs.mkdirSync(path.join(folder, 'bin'))
    const { install } = require(path.join(folder, 'scripts/shortcut.cjs'))
    if (process.platform === 'darwin') {
      const app = path.join(desktop, 'Ariolos Studio.app/Contents')
      const exe = path.join(home, "Test 'runtime'")
      fs.writeFileSync(exe, '#!/bin/sh\nprintf "%s" "$1"\n', { mode: 0o755 })
      install(exe, { desktop })
      install('/another', { desktop })
      execFileSync('/usr/bin/plutil', ['-lint', path.join(app, 'Info.plist')])
      assert.equal(execFileSync(path.join(app, 'MacOS/launch'), { encoding: 'utf8' }), folder)
    } else {
      const file = path.join(desktop, 'Ariolos Studio.lnk')
      install(process.execPath, { desktop })
      install('C:\\another.exe', { desktop })
      const script = '$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:TEST_LINK); ' +
        'if ($s.TargetPath -ne $env:TEST_EXE -or $s.Arguments -ne ([string][char]34 + $env:TEST_ROOT + [char]34)) { exit 1 }'
      execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', script],
        { env: windowsEnv({ TEST_LINK: file, TEST_EXE: process.execPath, TEST_ROOT: folder }) })
    }
  })

test('a Linux with restricted namespaces gets a profile and the commands that install it', t => {
  const { home } = temp(t)
  const electron = "/home/lea/it's {new}/electron"
  const files = { '/proc/sys/kernel/apparmor_restrict_unprivileged_userns': '1\n' }
  const help = (platform = 'linux') =>
    sandboxHelp(electron, { platform, readFile: file => files[file] ?? '', folder: home })
  assert.equal(help('darwin'), null)
  const text = help()
  const written = fs.readFileSync(path.join(home, 'ariolos-studio.apparmor'), 'utf8')
  assert.match(written, /^profile ariolos-studio "\/home\/lea\/it's \\\{new\\\}\/electron" flags=\(unconfined\) \{\n  userns,\n\}$/m)
  assert.match(text, /sudo cp .+ariolos-studio\.apparmor' \/etc\/apparmor\.d\/ariolos-studio\n/)
  assert.match(text, /sudo apparmor_parser -r \/etc\/apparmor\.d\/ariolos-studio$/)
  files['/etc/apparmor.d/ariolos-studio'] = written
  assert.equal(help(), null)
  delete files['/etc/apparmor.d/ariolos-studio']
  files['/proc/sys/kernel/apparmor_restrict_unprivileged_userns'] = '0\n'
  assert.equal(help(), null)
})

test('Windows PowerShell does not inherit the module path of PowerShell 7', t => {
  const before = process.env.PSModulePath
  t.after(() => { if (before === undefined) delete process.env.PSModulePath; else process.env.PSModulePath = before })
  process.env.PSModulePath = 'C:\\Program Files\\PowerShell\\7\\Modules'
  const env = windowsEnv({ STUDIO_LINK: 'x' })
  assert.equal(Object.keys(env).some(name => /^psmodulepath$/i.test(name)), false)
  assert.equal(env.STUDIO_LINK, 'x')
})
