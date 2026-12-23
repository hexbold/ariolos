'use strict'

const fs = require('node:fs')
const path = require('node:path')
const { createHash } = require('node:crypto')
const { execFileSync } = require('node:child_process')
const { verify } = require('../native/build.cjs')
const { version, productName, name, desktopName } = require('../package.json')
const { checked, bundle } = require('./bundle.cjs')
const pins = require('./inputs.json')
const root = path.resolve(__dirname, '..')
const { branding } = require('../build-mac.cjs')
const runtimeZIP = 'electron-v' + pins.electron.version + '-darwin-arm64.zip'
const codecsZIP = 'ffmpeg-v' + pins.electron.version + '-darwin-arm64.zip'
const hash = data => createHash('sha256').update(data).digest('hex')
const tools = process.platform === 'win32' ? path.join(process.env.SystemRoot, 'System32') : '/usr/bin'
const run = (binary, args, input) => execFileSync(binary === 'spctl' ? '/usr/sbin/spctl' : path.join(tools, binary),
  args, { input, encoding: 'utf8' })

function read(file, expected) {
  if (!fs.lstatSync(file).isFile()) throw Error('Expected regular file ' + file)
  const data = fs.readFileSync(file)
  if (expected && hash(data) !== expected) throw Error('Review changed version or license of ' + path.basename(file))
  return data
}

function write(file, data, mode = 0o644) {
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file, data, { mode, flag: 'wx' })
}

// A pinned download of the Electron release, kept in the inputs folder.
function electronInput(inputs, name, pin) {
  const zip = path.join(inputs, 'runtime-inputs', name)
  if (fs.existsSync(zip)) return zip
  fs.mkdirSync(path.dirname(zip), { recursive: true })
  const scratch = fs.mkdtempSync(path.join(path.dirname(zip), 'download-'))
  try {
    const file = path.join(scratch, name)
    run('curl', ['-q', '--proto', '=https', '--proto-redir', '=https', '--fail', '--location',
      '--silent', '--show-error', '--max-time', '600', '--max-filesize', String(pin.bytes),
      '--output', file, 'https://github.com/electron/electron/releases/download/v' + pins.electron.version + '/' + name])
    read(file, pin.sha256)
    fs.renameSync(file, zip)
  } finally { fs.rmSync(scratch, { recursive: true, force: true }) }
  return zip
}

function stylesheets(html, load) {
  const sheets = new Map()
  function visit(file) {
    if (!/^[a-z][a-z0-9-]*\.css$/.test(file)) throw Error('Invalid stylesheet ' + file)
    if (sheets.has(file)) return
    const code = load(file)
    sheets.set(file, code)
    for (const [, ref] of code.matchAll(/@import\s+["'](?:\.\/)?([^"']+)["']/g)) visit(ref)
  }
  for (const [, file] of html.matchAll(/<link rel="stylesheet" href="([^"]+)"/g)) visit(file)
  if (!sheets.has('style.css')) throw Error('Missing renderer styles')
  return sheets
}

// The sound bank is fetched by npm run fetch:sounds and is not in the repository.
function soundBank() {
  const file = path.join(root, 'assets/MuseScore_General_HQ.sf3')
  if (!fs.existsSync(file)) throw Error('Missing studio/assets/MuseScore_General_HQ.sf3. Run npm run fetch:sounds in studio/ first.')
  return file
}

// The command of the packaged app: the program itself runs the command line as Node.js.
// Windows puts a folder on the PATH, so its two scripts have one to themselves. The
// second is for Git Bash, which does not find .cmd files.
const posix = (find, program, script) => ['#!/bin/sh', 'set -eu', find, 'export ELECTRON_RUN_AS_NODE=1',
  'exec "$here/' + program + '" "$here/' + script + '" "$@"', ''].join('\n')
const launchers = {
  darwin: { ariolos: [
    '#!/bin/zsh -f', 'set -eu', 'resources=$' + '{0:A:h}', 'export ELECTRON_RUN_AS_NODE=1',
    'exec "$resources/../MacOS/Ariolos Studio" "$resources/app/studio/ariolos" "$@"', '',
  ].join('\n') },
  linux: { ariolos: posix('here=$(dirname -- "$(readlink -f -- "$0")")', '../ariolos-studio', 'app/studio/ariolos') },
  win32: {
    'bin/ariolos.cmd': ['@echo off', 'setlocal', 'set ELECTRON_RUN_AS_NODE=1',
      '"%~dp0..\\..\\Ariolos Studio.exe" "%~dp0..\\app\\studio\\ariolos" %*',
      'if %errorlevel% neq 0 exit /b %errorlevel%', ''].join('\r\n'),
    'bin/ariolos': posix('if [ -n "$' + '{WSL_DISTRO_NAME:-}" ]; then echo "In WSL, install Ariolos for Linux." >&2; exit 1; fi\n' +
      'here=$(cygpath -ma -- "$(dirname -- "$0")")', '../../Ariolos Studio.exe', '../app/studio/ariolos'),
  },
}

// A Windows icon with the Ariolos mark as its one PNG image.
function windowsIcon() {
  const image = read(path.join(root, 'assets/brand/favicon-192.png'))
  const header = Buffer.from('000001000100c0c00000010020000000000016000000', 'hex')
  header.writeUInt32LE(image.length, 14)
  return Buffer.concat([header, image])
}

// `runtime` holds the licenses of the unpacked Electron. Only the Mac build signs.
function makePayload(dest, runtime, { platform = process.platform, sign } = {}) {
  const hashes = {}
  function add(relative, data, mode) {
    if (/^(?:\/|.*\.\.)|\.map$/.test(relative)) throw Error('Invalid payload path ' + relative)
    write(path.join(dest, relative), data, mode)
    hashes[relative] = hash(data)
  }
  const studio = 'app/studio/'
  const source = file => read(path.join(root, file))
  add('app/package.json', JSON.stringify({ name, productName, version, main: 'studio/main.cjs', preview: false,
    ...platform === 'linux' && { desktopName } }))
  add(studio + 'package.json', JSON.stringify({ version, type: 'module', private: true, release: true }))
  for (const file of ['main.cjs', 'preload.cjs', 'cli.cjs', 'renderer/app.js']) add(studio + file, bundle(file))
  add(studio + 'ariolos', checked('ariolos', source('ariolos').toString('utf8')), 0o755)
  for (const [file, script] of Object.entries(launchers[platform])) add(file, script, 0o755)
  if (platform === 'win32') add('ariolos.ico', windowsIcon())
  if (platform === 'linux') add(studio + 'linux-sandbox.cjs', bundle('linux-sandbox.cjs'))
  const html = source('renderer/index.html').toString('utf8')
  add(studio + 'renderer/index.html', html)
  for (const [file, css] of stylesheets(html, file => source('renderer/' + file).toString('utf8')))
    add(studio + 'renderer/' + file, checked('renderer/' + file, css))
  for (const file of ['AGENTS.md', 'ARIOLOS.md', 'score.ly', 'Project.ariolos'])
    add(studio + 'templates/' + file, source('templates/' + file))
  for (const file of ['studio.md', 'notation.md', 'editing.md']) add('app/docs/' + file, source('../docs/' + file))
  for (const [file, digest] of Object.entries(pins.assets))
    add(studio + 'assets/' + file, read(path.join(root, 'assets', file), digest))
  add(studio + 'assets/MuseScore_General_HQ.sf3', read(soundBank(), pins.soundfont))
  for (const [file, digest] of Object.entries(pins.licenses))
    add('Licenses/' + file, read(path.join(root, 'licenses', file), digest))
  add('Licenses/THIRD-PARTY.txt', read(path.join(__dirname, 'THIRD-PARTY.txt')))
  const program = platform === 'win32' ? 'ariolos.exe' : 'ariolos'
  const engine = path.join(root, 'bin', program)
  for (const file of verify(engine)) {
    const name = path.basename(file)
    add('Licenses/' + name, read(file, pins.fonts[name]))
  }
  const binary = studio + 'bin/' + program
  add(binary, read(engine), 0o755)
  sign?.(path.join(dest, binary))
  hashes[binary] = hash(read(path.join(dest, binary)))
  // Outside macOS these two are pinned by the hash of the Electron ZIP alone.
  for (const [name, source] of [['LICENSE.electron.txt', 'LICENSE'], ['LICENSES.chromium.html', 'LICENSES.chromium.html']])
    add(name, read(path.join(runtime, source), platform === 'darwin' ? pins.electron[name] : undefined))
  return hashes
}

// The Ariolos mark as PNG-backed icns members, so a headless build needs no iconutil or AppKit.
function makeIcon(work) {
  const image = path.join(root, 'assets/brand/favicon-192.png')
  read(image, pins.assets['brand/favicon-192.png'])
  const chunk = (id, data) => {
    const header = Buffer.alloc(8)
    header.write(id, 'ascii')
    header.writeUInt32BE(data.length + 8, 4)
    return Buffer.concat([header, data])
  }
  const images = [[32, 'icp5'], [64, 'icp6'], [128, 'ic07'], [256, 'ic08'], [512, 'ic09'], [1024, 'ic10']]
  return chunk('icns', Buffer.concat(images.map(([size, id]) => {
    const file = path.join(work, id + '.png')
    run('sips', ['-z', String(size), String(size), image, '--out', file])
    return chunk(id, read(file))
  })))
}

// Sign inside out. Under the hardened runtime only the Electron processes need JIT for V8.
function signer(work, identity) {
  const options = identity ? ['--options', 'runtime', '--timestamp', '--sign', identity] : ['--sign', '-']
  const jit = path.join(work, 'jit.plist')
  if (identity) write(jit, run('plutil', ['-convert', 'xml1', '-o', '-', '-'],
    JSON.stringify({ 'com.apple.security.cs.allow-jit': true })))
  return (file, usesJit = false) => {
    const extra = identity && usesJit ? ['--entitlements', jit] : []
    run('codesign', ['--force', ...options, ...extra, file])
  }
}

function buildApp(work, inputs, identity) {
  const zip = path.join(inputs, 'runtime-inputs', runtimeZIP)
  read(zip, pins.electron.sha256)
  run('ditto', ['-x', '-k', zip, work])
  const app = path.join(work, productName + '.app')
  fs.renameSync(path.join(work, 'Electron.app'), app)
  const contents = path.join(app, 'Contents')
  const resources = path.join(contents, 'Resources')
  const frameworks = path.join(contents, 'Frameworks')
  const electron = path.join(frameworks, 'Electron Framework.framework/Versions/A')
  // Replaced below by Electron's standalone build without proprietary codecs.
  const library = path.join(electron, 'Libraries/libffmpeg.dylib')
  read(library, pins.electron.ffmpeg)
  const codecs = path.join(inputs, 'runtime-inputs', codecsZIP)
  read(codecs, pins.electron.chromiumCodecs.sha256)
  run('ditto', ['-x', '-k', codecs, work])
  const replacement = path.join(work, 'libffmpeg.dylib')
  read(replacement, pins.electron.chromiumCodecs.library)
  fs.renameSync(replacement, library)
  fs.chmodSync(library, 0o755)
  fs.unlinkSync(path.join(resources, 'default_app.asar'))
  const sign = signer(work, identity)
  const manifest = makePayload(resources, work, { sign })
  branding(app, makeIcon(work))
  for (const file of ['Libraries/libffmpeg.dylib', 'Libraries/libvk_swiftshader.dylib',
    'Helpers/app_shim_loader', 'Helpers/chrome_crashpad_handler']) sign(path.join(electron, file))
  sign(path.join(frameworks, 'Squirrel.framework/Versions/A/Resources/ShipIt'))
  for (const name of ['Squirrel', 'ReactiveObjC', 'Mantle', 'Electron Framework']) sign(path.join(frameworks, name + '.framework'))
  for (const suffix of ['', ' (GPU)', ' (Plugin)', ' (Renderer)']) {
    sign(path.join(frameworks, productName + ' Helper' + suffix + '.app'), !suffix || suffix === ' (Renderer)')
  }
  sign(app, true)
  run('codesign', ['--verify', '--deep', '--strict', app])
  return { app, manifest }
}

module.exports = { buildApp, electronInput, makePayload, hash, read, run, runtimeZIP, codecsZIP, soundBank, stylesheets, write }
