'use strict'

// Builds the release folder of the Mac app; pack.cjs builds the other two. Only an explicit
// --notarize run submits the app to Apple.
const fs = require('node:fs')
const path = require('node:path')
const { execFileSync } = require('node:child_process')
const { buildApp, electronInput, hash, read, run, write, runtimeZIP, codecsZIP, soundBank } = require('./package.cjs')
const { filename, sourcesName, inventory, verifyArchive } = require('./verify.cjs')
const { systems } = require('./pack.cjs')
const { electron, soundfont } = require('./inputs.json')
const { version } = require('../package.json')
const runtime = 'electron-' + electron.version + '-runtime-sources.tar.gz'
const kit = path.join(__dirname, 'runtime/kit.py')

function prepare(inputs) {
  for (const [name, pin] of [[runtimeZIP, electron], [codecsZIP, electron.chromiumCodecs]]) electronInput(inputs, name, pin)
  const directory = path.join(inputs, 'runtime-sources')
  if (!fs.existsSync(path.join(directory, runtime)))
    execFileSync('/usr/bin/python3', ['-B', kit, '--output', directory], { stdio: 'inherit' })
}

function options(args, env) {
  const [out, mode] = args
  if (!out || !path.isAbsolute(out) || args.length > 2 || (mode && mode !== '--notarize'))
    throw Error('Usage: node release/build.cjs /absolute/new-directory [--notarize]')
  const inputs = env.ARIOLOS_RELEASE_INPUTS || path.resolve(__dirname, '../../output/studio')
  if (!path.isAbsolute(inputs)) throw Error('ARIOLOS_RELEASE_INPUTS must be absolute')
  if (!mode) return { out, inputs }
  const { ARIOLOS_SIGN_IDENTITY: identity, ARIOLOS_NOTARY_PROFILE: profile } = env
  if (!/^Developer ID Application: .+/.test(identity) || !profile)
    throw Error('Set ARIOLOS_SIGN_IDENTITY and ARIOLOS_NOTARY_PROFILE for notarization')
  return { out, inputs, identity, profile }
}

function github(notarized) {
  const status = notarized
    ? 'Apple has notarized the Developer ID signed Mac app.'
    : 'The Mac app has an ad hoc signature and has not been notarized by Apple, so macOS may block a copy that was downloaded in the browser.'
  return read(path.join(__dirname, 'GITHUB.md')).toString()
    .replaceAll('@VERSION@', version).replaceAll('@ZIP@', filename).replace('@STATUS@', status)
    .replace('@WINDOWS@', systems.win32.archive).replace('@LINUX@', systems.linux.archive)
    .replaceAll('@ELECTRON@', electron.version).replaceAll('@SOURCES@', sourcesName)
}

function archive(app, zip, scratch, manifest) {
  const expected = inventory(app, manifest)
  run('ditto', ['-c', '-k', '--keepParent', '--norsrc', '--noextattr', app, zip])
  return verifyArchive(zip, expected, scratch, manifest)
}

// Stage the pinned third-party sources, build scripts and notices as the sources archive.
function sources(inputs, work, assets) {
  const stage = path.join(work, 'Third-Party-Sources')
  const lock = require('./runtime/sources.lock.json')
  if (lock.electron.version !== electron.version || lock.external['third_party/ffmpeg'].commit !== electron.ffmpegRevision)
    throw Error('Runtime and sources must have matching revisions')
  write(path.join(stage, runtime), read(path.join(inputs, 'runtime-sources', runtime)))
  console.log(run('python3', ['-B', kit, '--verify', path.join(stage, runtime)]).trim())
  write(path.join(stage, 'README.txt'), read(path.join(__dirname, 'SOURCES.txt')))
  const zip = path.join(assets, sourcesName)
  run('ditto', ['-c', '-k', '--keepParent', '--norsrc', '--noextattr', stage, zip])
  run('unzip', ['-tq', zip])
}

function build({ out, inputs, identity, profile }) {
  if (process.platform !== 'darwin' || process.arch !== 'arm64') throw Error('Build on Apple silicon')
  if (fs.existsSync(out)) throw Error('Choose a new release folder')
  read(soundBank(), soundfont)
  prepare(inputs)
  const work = fs.mkdtempSync(path.join(path.dirname(out), '.ariolos-build-'))
  try {
    const assets = path.join(work, 'public')
    fs.mkdirSync(assets)
    sources(inputs, work, assets)
    const { app, manifest } = buildApp(work, inputs, identity)
    if (identity) {
      const upload = path.join(work, 'notary.zip')
      archive(app, upload, path.join(work, 'preflight'), manifest)
      const report = JSON.parse(run('xcrun', ['notarytool', 'submit', upload, '--wait',
        '--keychain-profile', profile, '--output-format', 'json']))
      if (report.status !== 'Accepted') throw Error('Apple notarization failed, submission ' + report.id)
      run('xcrun', ['stapler', 'staple', app])
    }
    const zip = path.join(assets, filename)
    const unpacked = archive(app, zip, path.join(work, 'verification'), manifest)
    if (identity) {
      run('xcrun', ['stapler', 'validate', unpacked])
      run('spctl', ['--assess', '--type', 'execute', unpacked])
    }
    write(path.join(assets, 'README.md'), github(!!identity))
    write(path.join(assets, 'THIRD-PARTY.txt'), read(path.join(unpacked, 'Contents/Resources/Licenses/THIRD-PARTY.txt')))
    write(path.join(assets, 'install.sh'), read(path.join(__dirname, 'install.sh')), 0o755)
    const hashes = [filename, sourcesName, 'install.sh', 'README.md', 'THIRD-PARTY.txt'].map(f => hash(read(path.join(assets, f))) + '  ' + f)
    write(path.join(assets, 'SHA256SUMS'), hashes.join('\n') + '\n')
    fs.renameSync(assets, out)
    console.log(path.join(out, filename), '\n' + hashes.join('\n'))
  } finally {
    fs.rmSync(work, { recursive: true, force: true })
  }
}

if (require.main === module) {
  try { build(options(process.argv.slice(2), process.env)) }
  catch (error) { console.error(error.message); process.exitCode = 1 }
}
module.exports = { options, github }
