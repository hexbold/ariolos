'use strict'

// Puts the folders of release:mac and of pack.cjs on Windows and Linux into one release folder:
// node release/join.cjs /absolute/new-directory MAC WINDOWS LINUX
const fs = require('node:fs')
const path = require('node:path')
const { hash, read, write } = require('./package.cjs')
const { filename, sourcesName } = require('./verify.cjs')
const { systems } = require('./pack.cjs')

const complete = [filename, systems.win32.archive, systems.linux.archive, sourcesName,
  'install.sh', 'install.ps1', 'README.md', 'THIRD-PARTY.txt']

function join(out, folders) {
  const files = new Map()
  for (const folder of folders) {
    const sums = read(path.join(folder, 'SHA256SUMS')).toString().trimEnd().split('\n').map(line => line.split('  '))
    for (const [sum, file] of sums) {
      const data = read(path.join(folder, file), sum)
      if (files.has(file) && hash(files.get(file)) !== sum) throw Error('Two different files ' + file)
      files.set(file, data)
    }
  }
  const missing = complete.filter(file => !files.has(file))
  if (missing.length || files.size !== complete.length) throw Error('Not one release: missing ' + (missing.join(', ') || 'nothing') +
    ', found ' + [...files.keys()].join(', '))
  fs.mkdirSync(out)
  for (const file of complete) write(path.join(out, file), files.get(file), file === 'install.sh' ? 0o755 : 0o644)
  write(path.join(out, 'SHA256SUMS'), complete.map(file => hash(files.get(file)) + '  ' + file + '\n').join(''))
}

if (require.main === module) {
  const [out, ...folders] = process.argv.slice(2)
  try {
    if (!out || !path.isAbsolute(out) || folders.length !== 3)
      throw Error('Usage: node release/join.cjs /absolute/new-directory MAC WINDOWS LINUX')
    join(out, folders)
  } catch (error) { console.error(error.message); process.exitCode = 1 }
}
module.exports = { join, complete }
