'use strict'

// Verifies a built release on the build Mac. Runs the packaged CLI under Node,
// so no app window, Electron session or user app is touched.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { execFileSync } = require('node:child_process')
const { productName, version } = require('../package.json')
const { hash, read, run } = require('./package.cjs')
const { filename, sourcesName } = require('./verify.cjs')
const { electron } = require('./inputs.json')

// A clean PATH is insufficient on a developer Mac. Fail even for explicit
// /opt/homebrew or /usr/local fallbacks, and record which programs did run.
const guard = `
const cp = require('node:child_process')
const fs = require('node:fs')
const path = require('node:path')
const spawn = cp.spawn
cp.spawn = (executable, ...args) => {
  const program = fs.realpathSync(executable)
  if (path.dirname(program) !== process.env.TEST_TOOLS) throw Error('External executable ' + program)
  fs.appendFileSync(process.env.TEST_LOG, path.basename(program) + '\\n')
  return spawn(executable, ...args)
}
`

function exercise(release, work) {
  const files = [filename, sourcesName, 'install.sh', 'README.md', 'THIRD-PARTY.txt']
  assert.deepEqual(fs.readdirSync(release).sort(), [...files, 'SHA256SUMS'].sort())
  assert.equal(read(path.join(release, 'SHA256SUMS')).toString(),
    files.map(file => hash(read(path.join(release, file))) + '  ' + file + '\n').join(''))
  run('unzip', ['-tq', path.join(release, sourcesName)])
  run('ditto', ['-x', '-k', path.join(release, filename), work])
  const app = path.join(work, productName + '.app')
  const contents = path.join(app, 'Contents')
  const resources = path.join(contents, 'Resources')
  const studio = path.join(resources, 'app/studio')
  const bin = path.join(studio, 'bin')
  assert.deepEqual(fs.readdirSync(work), [productName + '.app'])
  run('codesign', ['--verify', '--deep', '--strict', app])
  assert.equal(run('plutil', ['-extract', 'CFBundleExecutable', 'raw', '-o', '-', path.join(contents, 'Info.plist')]).trim(), productName)
  assert.ok(!fs.existsSync(path.join(resources, 'default_app.asar')))
  for (const file of ['LICENSE.electron.txt', 'LICENSES.chromium.html']) read(path.join(resources, file), electron[file])
  assert.equal(hash(read(path.join(resources, 'Licenses/THIRD-PARTY.txt'))), hash(read(path.join(release, 'THIRD-PARTY.txt'))))
  const framework = path.join(contents, 'Frameworks/Electron Framework.framework/Versions/A')
  assert.match(run('otool', ['-L', path.join(framework, 'Electron Framework')]), /@rpath\/libffmpeg\.dylib/)
  assert.match(run('otool', ['-D', path.join(framework, 'Libraries/libffmpeg.dylib')]), /@loader_path\/libffmpeg\.dylib/)
  const symbols = new Set(run('nm', ['-gUj', path.join(framework, 'Libraries/libffmpeg.dylib')]).trim().split('\n'))
  const imports = [...run('nm', ['-um', path.join(framework, 'Electron Framework')]).matchAll(/(\S+) \(from libffmpeg\)/g)]
  assert.ok(imports.length > 0)
  for (const [, name] of imports) assert.ok(symbols.has(name), name)
  for (const name of ['_ff_vorbis_decoder', '_ff_mp3_decoder', '_ff_wav_demuxer']) assert.ok(symbols.has(name), name)
  for (const name of ['_ff_h264_decoder', '_ff_aac_decoder']) assert.ok(!symbols.has(name), name)
  console.log(imports.length + ' Electron FFmpeg imports resolved')
  assert.deepEqual(fs.readdirSync(bin), ['ariolos'])
  const engine = path.join(bin, 'ariolos')
  run('codesign', ['--verify', '--strict', engine])
  for (const lib of run('otool', ['-L', engine]).trim().split('\n').slice(1))
    assert.match(lib.trim(), /^\/(?:usr\/lib|System\/Library\/Frameworks)\//)

  const score = path.join(work, 'Test score')
  const hook = path.join(work, 'local-only.cjs')
  const log = path.join(work, 'programs')
  fs.writeFileSync(hook, guard)
  const call = (...args) => execFileSync(process.execPath, ['--require', hook, path.join(studio, 'ariolos'), ...args], {
    cwd: work, encoding: 'utf8', timeout: 90000,
    env: { HOME: work, TMPDIR: work, PATH: '/usr/bin:/bin', TEST_TOOLS: bin, TEST_LOG: log },
  }).trim()
  assert.equal(call('--version'), version)
  call('new', score, '--template', 'example')
  assert.equal(JSON.parse(call('check', score, '--json')).engravable, true)
  for (const format of ['pdf', 'musicxml', 'midi', 'wav', 'mp3']) {
    fs.writeFileSync(log, '')
    const file = call('export', score, '--' + format)
    assert.equal(fs.realpathSync(path.dirname(file)), fs.realpathSync(path.join(score, 'exports')))
    const data = read(file)
    assert.ok(data.length > 32)
    const tools = fs.readFileSync(log, 'utf8').trim().split('\n')
    assert.deepEqual([...new Set(tools)], ['ariolos'])
    if (format === 'wav') {
      assert.equal(data.toString('ascii', 0, 4), 'RIFF')
      assert.equal(data.readUInt32LE(24), 44100)
      assert.ok(data.subarray(44).some(byte => byte !== 0))
    }
    if (format === 'mp3') {
      assert.match(run('afinfo', [file]), /44100 Hz/)
      assert.ok(data.length > 24000)
    }
    console.log(format, data.length)
  }
}

if (process.argv.length !== 3) throw Error('Usage: node release/check-install.cjs release-folder')
const work = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'ariolos-mac-app-')))
try { exercise(path.resolve(process.argv[2]), work) }
finally { fs.rmSync(work, { recursive: true, force: true }) }
