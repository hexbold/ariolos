'use strict'

const fs = require('node:fs')
const path = require('node:path')
const { hash, read, run } = require('./package.cjs')
const pins = require('./inputs.json')
const { productName, version } = require('../package.json')
const filename = 'Ariolos-Studio-' + version + '-macOS-arm64.zip'
const prefix = productName + '.app/Contents/'
const sourcesName = 'Ariolos-Studio-' + version + '-Third-Party-Sources.zip'

const own = {
  darwin: ['ariolos', 'app/studio/bin/ariolos'],
  linux: ['ariolos', 'app/studio/bin/ariolos', 'app/studio/linux-sandbox.cjs'],
  win32: ['bin/ariolos', 'bin/ariolos.cmd', 'ariolos.ico', 'app/studio/bin/ariolos.exe'],
}

function payloadFiles(manifest, platform = 'darwin') {
  const required = new Set([...own[platform],
    'LICENSE.electron.txt', 'LICENSES.chromium.html', 'app/package.json', 'app/studio/ariolos',
    'app/studio/main.cjs', 'app/studio/cli.cjs', 'app/studio/preload.cjs', 'app/studio/package.json',
    'app/studio/renderer/index.html', 'app/studio/renderer/app.js', 'app/studio/renderer/style.css',
    'app/studio/assets/MuseScore_General_HQ.sf3', 'Licenses/Rust.txt', 'Licenses/Rust-library.html',
    'Licenses/THIRD-PARTY.txt',
    ...['Project.ariolos', 'score.ly', 'AGENTS.md', 'ARIOLOS.md'].map(f => 'app/studio/templates/' + f),
    ...['studio.md', 'notation.md', 'editing.md'].map(f => 'app/docs/' + f),
  ])
  const pinned = { 'app/studio/assets/MuseScore_General_HQ.sf3': pins.soundfont }
  if (platform === 'darwin') for (const file of ['LICENSE.electron.txt', 'LICENSES.chromium.html']) pinned[file] = pins.electron[file]
  for (const [dir, hashes] of [['app/studio/assets/', pins.assets], ['Licenses/', pins.licenses], ['Licenses/', pins.fonts]]) {
    for (const [name, digest] of Object.entries(hashes)) {
      required.add(dir + name)
      pinned[dir + name] = digest
    }
  }
  for (const [file, digest] of Object.entries(manifest)) {
    if (!required.delete(file) && !/^app\/studio\/renderer\/[a-z][a-z0-9-]*\.css$/.test(file))
      throw Error('Unexpected public file ' + file)
    if (!/^[\da-f]{64}$/.test(digest) || (pinned[file] && pinned[file] !== digest))
      throw Error('Unreviewed digest for ' + file)
  }
  if (required.size) throw Error('Missing public files ' + [...required].join(', '))
  return Object.keys(manifest)
}

function refusePrivate(contents, file) {
  // The folder of the build and the home folder of whoever builds stay out of the app.
  for (const term of ['/Users/', ':\\Users\\', path.resolve(__dirname, '../..'), '/private/var/folders/', '/home/',
    '.codex/worktrees', 'sourceMappingURL=', 'BEGIN PRIVATE KEY', 'BEGIN OPENSSH PRIVATE KEY']) {
    if (contents.includes(term)) throw Error('Private data or source reference in ' + file)
  }
}

function inventory(app, manifest) {
  const root = path.join(app, 'Contents')
  const resources = path.join(root, 'Resources')
  const payload = new Set(payloadFiles(manifest))
  const output = new Map()
  // Only the pinned upstream ZIP supplies the frameworks and their internal
  // symlinks. Never walk through links or accept links in Studio resources.
  function *walk(directory) {
    for (const item of fs.readdirSync(directory, { withFileTypes: true })) {
      const absolute = path.join(directory, item.name)
      if (item.isDirectory()) {
        output.set(prefix + path.relative(root, absolute) + '/', 'directory')
        yield* walk(absolute)
      } else yield [item, absolute]
    }
  }
  for (const [item, absolute] of walk(root)) {
    const file = path.relative(root, absolute)
    if (item.isSymbolicLink()) {
      const link = fs.readlinkSync(absolute)
      if (!file.startsWith('Frameworks/') || path.isAbsolute(link) ||
          !fs.realpathSync(absolute).startsWith(fs.realpathSync(path.join(root, 'Frameworks')) + '/'))
        throw Error('Unexpected link ' + file)
      output.set(prefix + file, 'link ' + link)
      continue
    }
    const contents = read(absolute)
    const digest = hash(contents)
    if (file.startsWith('Resources/')) {
      const name = path.relative(resources, absolute)
      if (payload.delete(name)) {
        if (manifest[name] !== digest) throw Error('Changed app file ' + file)
      } else if (name !== 'electron.icns' && !/^[a-zA-Z_-]+\.lproj\/locale\.pak$/.test(name))
        throw Error('Unexpected resource ' + file)
      refusePrivate(contents, file)
    } else if (!file.startsWith('Frameworks/') && !['Info.plist', 'PkgInfo', 'MacOS/' + productName,
      '_CodeSignature/CodeResources', 'CodeResources'].includes(file)) throw Error('Unexpected app file ' + file)
    output.set(prefix + file, digest)
  }
  if (payload.size) throw Error('Missing resources ' + [...payload].join(', '))
  const framework = 'Frameworks/Electron Framework.framework/Versions/A/'
  for (const file of ['MacOS/' + productName, 'Resources/electron.icns', framework + 'Electron Framework',
    framework + 'Libraries/libffmpeg.dylib']) {
    if (!output.has(prefix + file)) throw Error('Missing runtime file ' + file)
  }
  run('codesign', ['--verify', '--deep', '--strict', app])
  return output
}

function verifyArchive(zip, original, scratch, manifest) {
  const allowed = new Set(original.keys())
  allowed.add(productName + '.app/')
  allowed.add(prefix)
  for (const file of run('unzip', ['-Z1', zip]).trimEnd().split('\n')) {
    if (!allowed.delete(file)) throw Error('Unexpected ZIP entry ' + file)
  }
  if ([...allowed].some(name => !name.endsWith('/'))) throw Error('Incomplete ZIP')
  fs.mkdirSync(scratch)
  run('ditto', ['-x', '-k', zip, scratch])
  const app = path.join(scratch, productName + '.app')
  const actual = inventory(app, manifest)
  if (actual.size !== original.size || [...original].some(([file, digest]) => actual.get(file) !== digest))
    throw Error('ZIP differs from the signed app')
  return app
}

module.exports = { filename, sourcesName, inventory, payloadFiles, refusePrivate, verifyArchive }
