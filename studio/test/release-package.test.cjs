'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { options, github } = require('../release/build.cjs')
const { hash, read, stylesheets } = require('../release/package.cjs')
const { payloadFiles } = require('../release/verify.cjs')
const { join, complete } = require('../release/join.cjs')
const { systems, glibc } = require('../release/pack.cjs')
const { assets, licenses, fonts, soundfont, electron } = require('../release/inputs.json')

const text = file => read(path.resolve(__dirname, '../release', file)).toString()

test('the Mac bundle uses the Studio runtime and its matching sources', () => {
  const sources = require('../release/runtime/sources.lock.json')
  assert.equal(electron.version, require('../package.json').devDependencies.electron)
  assert.equal(electron.version, require('../package-lock.json').packages['node_modules/electron'].version)
  assert.equal(sources.electron.version, electron.version)
  assert.equal(sources.external['third_party/ffmpeg'].commit, electron.ffmpegRevision)
  const notices = read(path.resolve(__dirname, '../release/THIRD-PARTY.txt')).toString()
  assert.ok(notices.includes('Chromium ' + sources.chromium.version))
  const instructions = read(path.resolve(__dirname, '../release/SOURCES.txt')).toString()
  assert.ok(instructions.includes('electron-' + electron.version + '-runtime-sources.tar.gz'))
})

test('a local build cannot implicitly upload to Apple or claim notarization', () => {
  const out = path.resolve('build')
  const env = { ARIOLOS_SIGN_IDENTITY: 'Developer ID Application: Example', ARIOLOS_NOTARY_PROFILE: 'profile' }
  assert.equal(options([out], env).identity, undefined)
  assert.throws(() => options([out, '--notarize'], {}), /IDENTITY/)
  assert.throws(() => options([out, '--publish'], env), /Usage/)
  assert.equal(options([out, '--notarize'], env).profile, 'profile')
  const info = github(false)
  assert.match(info, /ad hoc/)
  for (const file of complete.filter(name => !/^README|^SHA/.test(name))) assert.ok(info.includes(file), file)
  assert.doesNotMatch(info, /installer|download Electron/i)
  assert.doesNotMatch(info, /@[A-Z0-9]+@|\/Users\//)
  const notices = read(path.resolve(__dirname, '../release/THIRD-PARTY.txt')).toString()
  assert.ok(notices.includes('Electron ' + electron.version))
  for (const license of ['LGPL-2.1.txt', 'MPL-2.0.txt', 'Mantle.txt', 'ReactiveObjC.txt', 'MuseScore_General_HQ.txt'])
    assert.ok(notices.includes(license))
  for (const [file, digest] of Object.entries(licenses)) read(path.resolve(__dirname, '../licenses', file), digest)
})

test('the app inventory requires the engine and original credits and excludes private files', () => {
  const manifest = Object.fromEntries([
    'ariolos', 'app/package.json', 'app/studio/ariolos', 'app/studio/bin/ariolos',
    'app/studio/main.cjs', 'app/studio/cli.cjs', 'app/studio/preload.cjs', 'app/studio/package.json',
    'app/studio/renderer/index.html', 'app/studio/renderer/app.js', 'app/studio/renderer/style.css',
    'Licenses/Rust.txt', 'Licenses/Rust-library.html', 'Licenses/THIRD-PARTY.txt',
    ...['Project.ariolos', 'score.ly', 'AGENTS.md', 'ARIOLOS.md'].map(f => 'app/studio/templates/' + f),
    ...['studio.md', 'notation.md', 'editing.md'].map(f => 'app/docs/' + f),
  ].map(p => [p, 'a'.repeat(64)]))
  manifest['app/studio/assets/MuseScore_General_HQ.sf3'] = soundfont
  for (const file of ['LICENSE.electron.txt', 'LICENSES.chromium.html']) manifest[file] = electron[file]
  for (const [name, digest] of Object.entries(assets)) manifest['app/studio/assets/' + name] = digest
  for (const [name, digest] of Object.entries({ ...fonts, ...licenses })) manifest['Licenses/' + name] = digest
  assert.deepEqual(payloadFiles(manifest), Object.keys(manifest))
  for (const file of ['app/.git/config', 'app/studio/native/main.rs', 'app/studio/renderer/app.js.map',
    'app/studio/bin/extra', 'libffmpeg.dylib', 'Electron.app', 'app/node_modules/example/index.js', 'app/studio/edit.cjs'])
    assert.throws(() => payloadFiles({ ...manifest, [file]: soundfont }), /Unexpected/)
  for (const file of ['app/studio/bin/ariolos', 'LICENSES.chromium.html', 'Licenses/LGPL-2.1.txt', 'Licenses/Rust.txt']) {
    const copy = { ...manifest }
    delete copy[file]
    assert.throws(() => payloadFiles(copy), /Missing/)
  }
  assert.throws(() => payloadFiles({ ...manifest, 'Licenses/Bravura.txt': soundfont }), /digest/)
  delete manifest['Licenses/MuseScore_General_HQ.txt']
  assert.throws(() => payloadFiles(manifest), /Missing/)
})

test('the Windows and Linux apps have their own command files and no others', () => {
  const files = platform => {
    try { payloadFiles({}, platform) } catch (error) { return error.message.replace('Missing public files ', '').split(', ') }
  }
  const [mac, linux, windows] = ['darwin', 'linux', 'win32'].map(files)
  assert.deepEqual(linux.filter(file => !mac.includes(file)), ['app/studio/linux-sandbox.cjs'])
  assert.deepEqual(windows.filter(file => !mac.includes(file)),
    ['bin/ariolos', 'bin/ariolos.cmd', 'ariolos.ico', 'app/studio/bin/ariolos.exe'])
  const script = text('install.sh')
  assert.ok(script.includes('glibc 2.' + glibc) && script.includes('-ge ' + glibc))
  assert.ok(systems.linux.archive.endsWith(/archive_end=(Linux.*)/.exec(script)[1]))
  assert.ok(new RegExp('Windows-x64\\\\.zip').test(text('install.ps1')))
})

test('one release folder holds the three systems with one list of checksums', t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ariolos-join-'))
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }))
  const folder = (name, files) => {
    const target = path.join(dir, name)
    fs.mkdirSync(target)
    for (const [file, text] of Object.entries(files)) fs.writeFileSync(path.join(target, file), text)
    fs.writeFileSync(path.join(target, 'SHA256SUMS'), Object.entries(files).map(([file, text]) => hash(text) + '  ' + file + '\n').join(''))
    return target
  }
  const [macZip, windowsZip, linuxZip, ...rest] = complete
  const mac = folder('mac', Object.fromEntries([macZip, ...rest.filter(file => file !== 'install.ps1')].map(file => [file, file])))
  const windows = folder('windows', { [windowsZip]: 'w', 'install.ps1': 'p' })
  const linux = folder('linux', { [linuxZip]: 'l', 'install.sh': 'install.sh' })
  const out = path.join(dir, 'release')
  assert.throws(() => join(out, [mac, windows, windows]), /missing .*Linux/)
  assert.throws(() => join(out, [mac, windows, folder('other', { [linuxZip]: 'l', 'install.sh': 'changed' })]), /Two different/)
  join(out, [mac, windows, linux])
  assert.deepEqual(fs.readdirSync(out).sort(), [...complete, 'SHA256SUMS'].sort())
  assert.equal(fs.readFileSync(path.join(out, 'SHA256SUMS'), 'utf8').trimEnd().split('\n').length, complete.length)
  fs.appendFileSync(path.join(linux, linuxZip), 'x')
  assert.throws(() => join(path.join(dir, 'again'), [mac, windows, linux]), /Review changed/)
})

test('only local renderer stylesheets may be collected', () => {
  const html = '<link rel="stylesheet" href="style.css">'
  const sheets = stylesheets(html, file => file === 'style.css' ? '@import "./editor.css"' : '@import "style.css"')
  assert.deepEqual([...sheets.keys()], ['style.css', 'editor.css'])
  assert.throws(() => stylesheets(html, () => '@import "../secret.css"'), /Invalid stylesheet/)
})
