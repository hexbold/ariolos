'use strict'

// Runs release/install.sh against a small stand-in for a release folder, with a home
// folder of its own. Nothing outside the temporary folder is read or changed.
const test = require('node:test')
const assert = require('node:assert/strict')
const { createHash } = require('node:crypto')
const { execFileSync, spawnSync, spawn } = require('node:child_process')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')

const script = path.join(__dirname, '../release/install.sh')
const linux = process.platform === 'linux' && process.arch === 'x64'
const mac = process.platform === 'darwin' && process.arch === 'arm64'
const options = { skip: !mac && !linux && 'the script installs the Mac and the Linux app' }
const line = 'export PATH="$HOME/.local/bin:$PATH" # Added by the Ariolos installer\n'
const name = linux ? 'ariolos-studio' : 'Ariolos Studio.app'
const program = linux ? 'ariolos-studio' : 'Contents/MacOS/Ariolos Studio'
const shellFile = linux ? '.zshrc' : '.zprofile'
const settingsFolder = linux ? '.config/Ariolos Studio' : 'Library/Application Support/Ariolos Studio'

// The archive and the program inside are named as pack.cjs names them.
function linuxRelease(dir, version, { id, bundleVersion = version }) {
  const app = path.join(dir, 'build', name)
  fs.mkdirSync(path.join(app, 'resources/app/studio'), { recursive: true })
  fs.copyFileSync(path.join(__dirname, '../bin/ariolos'), path.join(app, name))
  fs.writeFileSync(path.join(app, 'resources/ariolos'), '#!/bin/sh\necho ' + version + '\n', { mode: 0o755 })
  fs.writeFileSync(path.join(app, 'resources/app/package.json'), JSON.stringify({
    name, productName: id ? 'Other' : 'Ariolos Studio', version: bundleVersion, main: 'studio/main.cjs' }))
  const file = 'Ariolos-Studio-' + version + '-Linux-x64.tar.gz'
  return [file, to => execFileSync('tar', ['-czf', path.join(to, file), '-C', path.dirname(app), name])]
}

function macRelease(dir, version, { id = 'com.ariolos.studio', bundleVersion = version }) {
  const build = path.join(dir, 'build')
  const contents = path.join(build, 'Ariolos Studio.app/Contents')
  fs.mkdirSync(path.join(contents, 'MacOS'), { recursive: true })
  fs.mkdirSync(path.join(contents, 'Resources'))
  // A real program, so that the bundle can be signed and can run as the open app.
  fs.copyFileSync(path.join(__dirname, '../bin/ariolos'), path.join(contents, 'MacOS/Ariolos Studio'))
  fs.writeFileSync(path.join(contents, 'Resources/ariolos'), '#!/bin/sh\necho ' + version + '\n', { mode: 0o755 })
  execFileSync('/usr/bin/plutil', ['-convert', 'xml1', '-o', path.join(contents, 'Info.plist'), '-'], {
    input: JSON.stringify({ CFBundleIdentifier: id, CFBundlePackageType: 'APPL',
      CFBundleExecutable: 'Ariolos Studio', CFBundleShortVersionString: bundleVersion }) })
  const app = path.dirname(contents)
  execFileSync('/usr/bin/codesign', ['--force', '--sign', '-', app], { stdio: 'pipe' })
  const file = 'Ariolos-Studio-' + version + '-macOS-arm64.zip'
  return [file, to => execFileSync('/usr/bin/ditto', ['-c', '-k', '--keepParent', app, path.join(to, file)])]
}

function release(dir, version, options = {}) {
  const [zip, pack] = (linux ? linuxRelease : macRelease)(dir, version, options)
  const out = path.join(dir, 'release')
  fs.rmSync(out, { recursive: true, force: true })
  fs.mkdirSync(out)
  pack(out)
  const sum = createHash('sha256').update(fs.readFileSync(path.join(out, zip))).digest('hex')
  const other = 'Ariolos-Studio-' + version + '-Third-Party-Sources.zip'
  fs.writeFileSync(path.join(out, 'SHA256SUMS'), sum + '  ' + zip + '\n' + '0'.repeat(64) + '  ' + other + '\n')
  fs.rmSync(path.join(dir, 'build'), { recursive: true })
  return { url: 'file://' + out, zip: path.join(out, zip) }
}

function setup(t) {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'ariolos-install-')))
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }))
  const home = path.join(dir, 'home folder')
  const apps = path.join(dir, 'My Apps')
  fs.mkdirSync(home)
  const app = path.join(apps, name)
  const run = (url, args = [], env = {}) => {
    // Through standard input, as with curl … | sh.
    const result = spawnSync('/bin/sh', ['-s', '--', '--dir', apps, ...args], {
      input: fs.readFileSync(script), encoding: 'utf8', timeout: 60000,
      env: { HOME: home, PATH: '/usr/bin:/bin', SHELL: '/bin/zsh', TMPDIR: dir, ARIOLOS_RELEASE_URL: url, ...env } })
    return { code: result.status, out: result.stdout, err: result.stderr }
  }
  const command = () => execFileSync(path.join(home, '.local/bin/ariolos'), { encoding: 'utf8' }).trim()
  const left = () => fs.existsSync(apps) ? fs.readdirSync(apps) : []
  return { dir, home, apps, app, run, command, left }
}

test('installs the app and its command, updates in place and removes both', options, t => {
  const { dir, home, app, run, command, left } = setup(t)
  const zprofile = path.join(home, shellFile)
  fs.writeFileSync(zprofile, 'export EDITOR=vi')
  const first = run(release(dir, '1.0.0').url)
  assert.equal(first.code, 0, first.err)
  assert.match(first.out, /Downloading Ariolos Studio 1\.0\.0[\s\S]*Installed .*(?:Ariolos Studio\.app|ariolos-studio)/)
  assert.equal(command(), '1.0.0')
  assert.equal(fs.readFileSync(zprofile, 'utf8'), 'export EDITOR=vi\n' + line)

  const second = run(release(dir, '1.1.0').url)
  assert.equal(second.code, 0, second.err)
  assert.match(second.out, /Updating Ariolos Studio 1\.0\.0 to 1\.1\.0/)
  assert.equal(command(), '1.1.0')
  assert.equal(fs.readFileSync(zprofile, 'utf8'), 'export EDITOR=vi\n' + line)
  assert.deepEqual(left(), [name])

  const menu = path.join(home, '.local/share/applications/com.ariolos.studio.desktop')
  if (linux) assert.ok(fs.readFileSync(menu, 'utf8').includes('\nExec="' + path.join(app, program) + '"\n'))
  assert.equal(fs.existsSync(menu), linux)

  const settings = path.join(home, settingsFolder)
  fs.mkdirSync(settings, { recursive: true })
  const gone = run('file:///nowhere', ['--uninstall'])
  assert.equal(gone.code, 0, gone.err)
  assert.ok(!fs.existsSync(app))
  assert.ok(!fs.existsSync(menu))
  assert.deepEqual(fs.readdirSync(path.join(home, '.local/bin')), [])
  assert.equal(fs.readFileSync(zprofile, 'utf8'), 'export EDITOR=vi\n')
  assert.ok(fs.existsSync(settings))
})

test('removes only what belongs to the named copy, also from a profile of its own making', options, t => {
  const { dir, home, apps, app, run, command } = setup(t)
  const url = release(dir, '1.0.0').url
  assert.equal(run(url).code, 0)
  const file = path.join(home, shellFile), linked = path.join(dir, 'linked')
  assert.equal(fs.readFileSync(file, 'utf8'), line)
  fs.mkdirSync(path.join(dir, 'other'))
  const other = run(url, ['--uninstall', '--dir', path.join(dir, 'other')])
  assert.equal(other.code, 0, other.err)
  assert.match(other.out, /is not installed in /)
  assert.equal(command(), '1.0.0')
  assert.equal(fs.readFileSync(file, 'utf8'), line)

  // The same folder by another name.
  fs.symlinkSync(apps, linked)
  const gone = run(url, ['--uninstall', '--dir', linked])
  assert.equal(gone.code, 0, gone.err)
  assert.ok(!fs.existsSync(app))
  assert.equal(fs.readFileSync(file, 'utf8'), '')
  assert.deepEqual(fs.readdirSync(path.join(home, '.local/bin')), [])

  fs.chmodSync(file, 0o444)
  const kept = run(url)
  assert.equal(kept.code, 0, kept.err)
  assert.match(kept.out, /to your PATH to run ariolos/)
  assert.match(kept.out, /or run: ariolos studio/)
})

test('a refused download leaves the installed app as it was', options, t => {
  const { dir, run, command, left } = setup(t)
  assert.equal(run(release(dir, '1.0.0').url).code, 0)
  const cases = [
    [() => { const r = release(dir, '2.0.0'); fs.appendFileSync(r.zip, 'x'); return r }, /does not match its checksum/],
    [() => { const r = release(dir, '2.0.0'); fs.rmSync(r.zip); return r }, /cannot download/],
    [() => release(dir, '2.0.0', { id: 'com.example.other' }), /does not contain Ariolos Studio/],
    [() => release(dir, '2.0.0', { bundleVersion: '1.9.0' }), /another version/],
    [() => ({ url: 'file://' + dir + '/missing' }), /cannot download/],
  ]
  for (const [make, message] of cases) {
    const result = run(make().url)
    assert.equal(result.code, 1, result.out)
    assert.match(result.err, message)
    assert.equal(command(), '1.0.0')
    assert.deepEqual(left(), [name])
  }
})

test('an update that fails in its last step puts the previous app back', options, t => {
  const { dir, run, command, left } = setup(t)
  assert.equal(run(release(dir, '1.0.0').url).code, 0)
  const tools = path.join(dir, 'tools')
  fs.mkdirSync(tools)
  fs.writeFileSync(path.join(tools, 'mv'), '#!/bin/sh\ncase $1 in */new/*) exit 1 ;; esac\nexec /bin/mv "$@"\n', { mode: 0o755 })
  const result = run(release(dir, '1.1.0').url, [], { PATH: tools + ':/usr/bin:/bin' })
  assert.equal(result.code, 1)
  assert.equal(command(), '1.0.0')
  assert.deepEqual(left(), [name])
})

test('does not touch an open app, another program or another ariolos command', options, async t => {
  const { dir, home, app, run, command, left } = setup(t)
  const url = release(dir, '1.0.0').url
  fs.mkdirSync(app, { recursive: true })
  assert.match(run(url).err, /is another program/)
  assert.deepEqual(fs.readdirSync(app), [])
  assert.match(run(url, ['--uninstall']).out, /not installed/)
  assert.ok(fs.existsSync(app))
  fs.rmSync(app, { recursive: true })

  const own = path.join(home, '.local/bin/ariolos')
  fs.mkdirSync(path.dirname(own), { recursive: true })
  fs.writeFileSync(own, '#!/bin/sh\necho mine\n', { mode: 0o755 })
  const kept = run(url, ['--no-path'])
  assert.equal(kept.code, 0, kept.err)
  assert.match(kept.out, /belongs to another installation/)
  assert.equal(command(), 'mine')
  assert.ok(!fs.existsSync(path.join(home, shellFile)))

  // It waits for a score on its standard input.
  const open = spawn(path.join(app, program), ['score', 'check', '--ly'])
  t.after(() => open.kill())
  await require('node:events').once(open, 'spawn')
  const next = release(dir, '1.1.0').url
  for (const args of [[], ['--uninstall']]) {
    const result = run(next, args)
    assert.equal(result.code, 1)
    assert.match(result.err, /is open\. Quit it/)
  }
  assert.deepEqual(left(), [name])
})

test('a script that arrives incomplete does nothing', options, t => {
  const { dir, home, left } = setup(t)
  const text = fs.readFileSync(script, 'utf8')
  const cut = text.slice(0, text.lastIndexOf('main "$@"'))
  const result = spawnSync('/bin/sh', ['-s'], { input: cut, encoding: 'utf8',
    env: { HOME: home, PATH: '/usr/bin:/bin', ARIOLOS_RELEASE_URL: release(dir, '1.0.0').url } })
  assert.equal(result.stdout, '')
  assert.deepEqual(left(), [])
  assert.deepEqual(fs.readdirSync(home), [])
})
