'use strict'

// Runs release/install.ps1 against a small stand-in for a release folder. The script writes
// to the Start menu and the PATH of the account, so this runs on a build server only.
const test = require('node:test')
const assert = require('node:assert/strict')
const { createHash } = require('node:crypto')
const { execFileSync, spawnSync, spawn } = require('node:child_process')
const { once } = require('node:events')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { pathToFileURL } = require('node:url')

const options = { skip: !(process.platform === 'win32' && process.env.CI) && 'changes the Windows account' }
const script = path.join(__dirname, '../release/install.ps1')
const name = 'Ariolos Studio'
const powershell = path.join(process.env.SystemRoot ?? '', 'System32/WindowsPowerShell/v1.0/powershell.exe')
const userPath = () => execFileSync('reg', ['query', 'HKCU\\Environment', '/v', 'Path'], { encoding: 'utf8' })
  .match(/Path\s+(REG_\w+)\s+(.*)/).slice(1).map(value => value.trim())

function release(dir, version, { product = name, packageVersion = version } = {}) {
  const app = path.join(dir, 'build', name)
  fs.mkdirSync(path.join(app, 'resources/app'), { recursive: true })
  fs.mkdirSync(path.join(app, 'resources/bin'))
  fs.copyFileSync(path.join(__dirname, '../bin/ariolos.exe'), path.join(app, name + '.exe'))
  fs.writeFileSync(path.join(app, 'resources/bin/ariolos.cmd'), '@echo ' + version + '\r\n')
  fs.writeFileSync(path.join(app, 'resources/app/package.json'), JSON.stringify({ productName: product, version: packageVersion }))
  const out = path.join(dir, 'release')
  fs.rmSync(out, { recursive: true, force: true })
  fs.mkdirSync(out)
  const zip = 'Ariolos-Studio-' + version + '-Windows-x64.zip'
  execFileSync(path.join(process.env.SystemRoot, 'System32/tar.exe'), ['-a', '-cf', path.join(out, zip), '-C', path.dirname(app), name])
  const sum = createHash('sha256').update(fs.readFileSync(path.join(out, zip))).digest('hex')
  fs.writeFileSync(path.join(out, 'SHA256SUMS'), sum + '  ' + zip + '\n' + '0'.repeat(64) + '  install.ps1\n')
  fs.rmSync(path.join(dir, 'build'), { recursive: true })
  return { url: pathToFileURL(out).href, zip: path.join(out, zip) }
}

test('the Windows script installs, updates, refuses bad downloads and uninstalls', options, async t => {
  // The long form of the path, and letters outside the code page of the machine.
  const dir = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'ariolos-install-')))
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }))
  const apps = path.join(dir, 'Łukasz Иван')
  const app = path.join(apps, name), bin = path.join(app, 'resources\\bin')
  const run = (url, args = '') => {
    // As text, the way "irm … | iex" hands it over.
    const command = `& ([scriptblock]::Create([IO.File]::ReadAllText($env:TEST_SCRIPT))) -Dir $env:TEST_DIR ${args}`
    const { status, stdout, stderr } = spawnSync(powershell, ['-NoProfile', '-NonInteractive', '-Command', command],
      { encoding: 'utf8', timeout: 60000, env: { ...process.env, PSModulePath: '', TEST_SCRIPT: script, TEST_DIR: apps, ARIOLOS_RELEASE_URL: url } })
    return { code: status, out: stdout, err: stderr.replace(/\s+/g, ' ') }
  }
  const command = () => execFileSync('cmd.exe', ['/d', '/c', 'ariolos.cmd'], { cwd: bin, encoding: 'utf8' }).trim()
  const [, before] = userPath()

  const first = run(release(dir, '1.0.0').url)
  assert.equal(first.code, 0, first.err)
  assert.match(first.out, /Downloading Ariolos Studio 1\.0\.0[\s\S]*Installed/)
  assert.equal(command(), '1.0.0')
  assert.equal(userPath()[1], [...before.split(';').filter(Boolean), bin].join(';'))

  const second = run(release(dir, '1.1.0').url)
  assert.equal(second.code, 0, second.err)
  assert.match(second.out, /Updating Ariolos Studio 1\.0\.0 to 1\.1\.0/)
  assert.equal(command(), '1.1.0')
  assert.equal(userPath()[1].split(bin).length, 2)

  for (const [make, message] of [
    [() => { const r = release(dir, '2.0.0'); fs.appendFileSync(r.zip, 'x'); return r }, /does not match its checksum/],
    [() => { const r = release(dir, '2.0.0'); fs.rmSync(r.zip); return r }, /Cannot download/],
    [() => release(dir, '2.0.0', { product: 'Other' }), /does not contain Ariolos Studio/],
    [() => release(dir, '2.0.0', { packageVersion: '1.9.0' }), /another version/],
  ]) {
    const result = run(make().url)
    assert.notEqual(result.code, 0, result.out)
    assert.match(result.err, message)
    assert.equal(command(), '1.1.0')
    assert.deepEqual(fs.readdirSync(apps), [name])
  }

  // It waits for a score on its standard input.
  const open = spawn(path.join(app, name + '.exe'), ['score', 'check', '--ly'])
  await once(open, 'spawn')
  for (const args of ['', '-Uninstall']) assert.match(run(release(dir, '1.2.0').url, args).err, /is open\. Quit it/)
  open.kill()
  await once(open, 'exit')

  const gone = run('file:///nowhere', '-Uninstall')
  assert.equal(gone.code, 0, gone.err)
  assert.deepEqual(fs.readdirSync(apps), [])
  assert.equal(userPath()[1], before.split(';').filter(Boolean).join(';'))

  fs.mkdirSync(app)
  assert.match(run('file:///nowhere').err, /is another program/)
  assert.deepEqual(fs.readdirSync(app), [])
})
