'use strict'

// Builds the Windows or Linux download on that system: node release/pack.cjs /absolute/new-directory
const fs = require('node:fs')
const path = require('node:path')
const { electronInput, hash, makePayload, read, run, soundBank, write } = require('./package.cjs')
const { payloadFiles, refusePrivate } = require('./verify.cjs')
const pins = require('./inputs.json')
const { productName, name, version } = require('../package.json')

const systems = {
  win32: { system: 'win32-x64', folder: productName, program: productName + '.exe', electron: 'electron.exe',
    codecs: 'ffmpeg.dll', archive: 'Ariolos-Studio-' + version + '-Windows-x64.zip', script: 'install.ps1',
    unpack: (zip, to) => run('tar', ['-xf', zip, '-C', to]),
    pack: (file, from, folder) => run('tar', ['-a', '-cf', file, '-C', from, folder]) },
  linux: { system: 'linux-x64', folder: name, program: name, electron: 'electron',
    codecs: 'libffmpeg.so', archive: 'Ariolos-Studio-' + version + '-Linux-x64.tar.gz', script: 'install.sh',
    unpack: (zip, to) => run('unzip', ['-q', zip, '-d', to]),
    pack: (file, from, folder) => run('tar', ['--owner=0', '--group=0', '--numeric-owner', '-czf', file, '-C', from, folder]) },
}
// The newest C library that Ubuntu 22.04 has. install.sh asks for the same version.
const glibc = 35

// What the engine asks of the system it runs on.
function portable(engine) {
  if (process.platform === 'win32') {
    const found = read(engine).toString('latin1').match(/(?:vcruntime|msvcp|ucrtbase|api-ms-win-crt)[\w-]*\.dll/i)
    if (found) throw Error('The engine needs ' + found[0] + '. Build it with npm run build:engine.')
    return
  }
  const needed = [...run('objdump', ['-T', engine]).matchAll(/GLIBC_2\.(\d+)/g)].map(m => Number(m[1]))
  if (!needed.length || Math.max(...needed) > glibc)
    throw Error('The engine needs glibc 2.' + Math.max(...needed) + '. Build it on Ubuntu 22.04.')
}

function files(folder) {
  return fs.readdirSync(folder, { recursive: true, withFileTypes: true }).filter(item => !item.isDirectory())
    .map(item => path.relative(folder, path.join(item.parentPath, item.name)).replaceAll('\\', '/')).sort()
}

function assemble(work, inputs, target) {
  const zips = pins.electronZIPs[target.system]
  const input = (kind, pin) => {
    const zip = electronInput(inputs, kind + '-v' + pins.electron.version + '-' + target.system + '.zip', pin)
    read(zip, pin.sha256)
    return zip
  }
  const app = path.join(work, target.folder)
  const codecs = path.join(work, 'codecs')
  for (const [folder, zip] of [[app, input('electron', zips.runtime)], [codecs, input('ffmpeg', zips.codecs)]]) {
    fs.mkdirSync(folder)
    target.unpack(zip, folder)
  }
  // Electron's own build of FFmpeg without proprietary codecs takes the place of the other one.
  const library = path.join(app, target.codecs)
  const { mode } = fs.lstatSync(library)
  fs.rmSync(library)
  fs.copyFileSync(path.join(codecs, target.codecs), library)
  fs.chmodSync(library, mode)
  fs.renameSync(path.join(app, target.electron), path.join(app, target.program))
  const resources = path.join(app, 'resources')
  fs.rmSync(path.join(resources, 'default_app.asar'))
  const manifest = makePayload(resources, app)
  for (const file of ['LICENSE', 'LICENSES.chromium.html']) fs.rmSync(path.join(app, file))
  const expected = payloadFiles(manifest, process.platform).sort()
  const found = files(resources)
  if (found.length !== expected.length || found.some((file, i) => file !== expected[i]))
    throw Error('Unexpected files in resources: ' + found.filter(file => !manifest[file]).join(', '))
  for (const file of found) refusePrivate(read(path.join(resources, file)), file)
  return app
}

function build(out, inputs) {
  const target = process.arch === 'x64' && systems[process.platform]
  if (!target) throw Error('Build on Windows or Linux with an x64 processor.')
  if (fs.existsSync(out)) throw Error('Choose a new folder.')
  read(soundBank(), pins.soundfont)
  portable(path.join(__dirname, '../bin', process.platform === 'win32' ? 'ariolos.exe' : 'ariolos'))
  const work = fs.mkdtempSync(path.join(path.dirname(out), '.ariolos-build-'))
  try {
    const assets = path.join(work, 'public')
    fs.mkdirSync(assets)
    const app = assemble(work, inputs, target)
    const archive = path.join(assets, target.archive)
    target.pack(archive, work, target.folder)
    // The archive must give back every file as it was.
    const copy = path.join(work, 'copy')
    fs.mkdirSync(copy)
    run('tar', ['-xf', archive, '-C', copy])
    const again = path.join(copy, target.folder)
    const names = files(app)
    if (names.join('\n') !== files(again).join('\n') || names.some(file => {
      const [a, b] = [path.join(app, file), path.join(again, file)]
      return fs.statSync(a).mode !== fs.statSync(b).mode || hash(fs.readFileSync(a)) !== hash(fs.readFileSync(b))
    })) throw Error('The archive differs from the app.')
    write(path.join(assets, target.script), read(path.join(__dirname, target.script)), 0o755)
    const hashes = [target.archive, target.script].map(file => hash(read(path.join(assets, file))) + '  ' + file)
    write(path.join(assets, 'SHA256SUMS'), hashes.join('\n') + '\n')
    fs.renameSync(assets, out)
    console.log(out + '\n' + hashes.join('\n'))
  } finally {
    fs.rmSync(work, { recursive: true, force: true, maxRetries: 5 })
  }
}

if (require.main === module) {
  const [out, ...rest] = process.argv.slice(2)
  const inputs = process.env.ARIOLOS_RELEASE_INPUTS || path.resolve(__dirname, '../../output/studio')
  try {
    if (!out || rest.length || !path.isAbsolute(out) || !path.isAbsolute(inputs))
      throw Error('Usage: node release/pack.cjs /absolute/new-directory')
    build(out, inputs)
  } catch (error) { console.error(error.message); process.exitCode = 1 }
}
module.exports = { systems, glibc }
